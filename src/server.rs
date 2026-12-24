//! Local HTTP and WebSocket server for the overlay.

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io,
    net::Ipv4Addr,
    sync::LazyLock,
    time::Duration,
};

use axum::{
    Router,
    extract::{
        Path, RawQuery, Request, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use tokio::{net::TcpListener, sync::watch};

use crate::{
    designs::DesignStore,
    images::{BASE_IMAGE, ImageStore},
};

const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const SVG: &str = "image/svg+xml";
const JS: &str = "text/javascript; charset=utf-8";

const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
     img-src 'self'; connect-src 'self'; frame-src 'self'; base-uri 'none'; form-action 'none'";

const OVERLAY_PAGE: &[u8] = include_bytes!("../overlay/index.html");
/// Page that src/capture.rs photographs.
const CAPTURE_PAGE: &[u8] = include_bytes!("../overlay/capture.html");
/// Time for a design to load, finish its entrance and react to a voice.
const CAPTURE_DELAY: Duration = Duration::from_millis(4500);

/// Overlay files served under `/overlay/`. Register new effects here.
static ASSETS: &[(&str, &str, &[u8])] = &[
    ("overlay.css", CSS, include_bytes!("../overlay/overlay.css")),
    ("main.js", JS, include_bytes!("../overlay/main.js")),
    (
        "frame-host.js",
        JS,
        include_bytes!("../overlay/frame-host.js"),
    ),
    (
        "frame-rate.js",
        JS,
        include_bytes!("../overlay/frame-rate.js"),
    ),
    ("editor.js", JS, include_bytes!("../overlay/editor.js")),
    ("editor.css", CSS, include_bytes!("../overlay/editor.css")),
    ("capture.js", JS, include_bytes!("../overlay/capture.js")),
    ("frame.js", JS, include_bytes!("../overlay/frame.js")),
    (
        "three/three.js",
        JS,
        include_bytes!("../overlay/three/three.js"),
    ),
    (
        "three/characters.js",
        JS,
        include_bytes!("../overlay/three/characters.js"),
    ),
    (
        "three/model.js",
        JS,
        include_bytes!("../overlay/three/model.js"),
    ),
    ("people.js", JS, include_bytes!("../overlay/people.js")),
    (
        "effects/index.js",
        JS,
        include_bytes!("../overlay/effects/index.js"),
    ),
    (
        "effects/presence.js",
        JS,
        include_bytes!("../overlay/effects/presence.js"),
    ),
    (
        "effects/presence.css",
        CSS,
        include_bytes!("../overlay/effects/presence.css"),
    ),
    (
        "effects/jump.js",
        JS,
        include_bytes!("../overlay/effects/jump.js"),
    ),
    (
        "effects/jump.css",
        CSS,
        include_bytes!("../overlay/effects/jump.css"),
    ),
    (
        "effects/color.js",
        JS,
        include_bytes!("../overlay/effects/color.js"),
    ),
    (
        "effects/color.css",
        CSS,
        include_bytes!("../overlay/effects/color.css"),
    ),
    (
        "effects/badge.js",
        JS,
        include_bytes!("../overlay/effects/badge.js"),
    ),
    (
        "effects/badge.css",
        CSS,
        include_bytes!("../overlay/effects/badge.css"),
    ),
    (
        "badges/muted.svg",
        SVG,
        include_bytes!("../overlay/badges/muted.svg"),
    ),
    (
        "badges/deafened.svg",
        SVG,
        include_bytes!("../overlay/badges/deafened.svg"),
    ),
];

/// Identifies the overlay files, so a page left open by an older version can reload.
static BUILD_MESSAGE: LazyLock<String> = LazyLock::new(|| {
    let mut hasher = DefaultHasher::new();
    OVERLAY_PAGE.hash(&mut hasher);
    ASSETS.hash(&mut hasher);
    format!(r#"{{"build":"{:x}"}}"#, hasher.finish())
});

#[derive(Clone)]
struct ServerState {
    port: u16,
    scene: watch::Receiver<String>,
    preview: watch::Receiver<String>,
    images: ImageStore,
    designs: DesignStore,
}

/// Binds only to the loopback interface.
pub async fn bind(port: u16) -> io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await
}

pub async fn serve(
    listener: TcpListener,
    scene: watch::Receiver<String>,
    preview: watch::Receiver<String>,
    images: ImageStore,
    designs: DesignStore,
) -> io::Result<()> {
    let state = ServerState {
        port: listener.local_addr()?.port(),
        scene,
        preview,
        images,
        designs,
    };
    let router = Router::new()
        .route("/overlay", get(|| async { file(HTML, OVERLAY_PAGE) }))
        .route("/capture", get(|| async { file(HTML, CAPTURE_PAGE) }))
        .route("/capture/delay", get(delay_capture))
        .route("/overlay/{*path}", get(serve_asset))
        .route(
            "/images/base.png",
            get(|| async { file("image/png", BASE_IMAGE) }),
        )
        .route("/images/{kind}/{file}", get(serve_image))
        .route("/scenes/{id}", get(serve_scene))
        .route("/looks/{id}", get(serve_look))
        .route("/ws", get(open_socket))
        .layer(middleware::from_fn_with_state(state.clone(), protect))
        .with_state(state);
    axum::serve(listener, router).await
}

/// The browser takes the picture when the page finishes loading, and this holds it back.
async fn delay_capture() -> StatusCode {
    tokio::time::sleep(CAPTURE_DELAY).await;
    StatusCode::NO_CONTENT
}

async fn serve_asset(Path(path): Path<String>) -> Response {
    ASSETS.iter().find(|(name, ..)| *name == path).map_or_else(
        || StatusCode::NOT_FOUND.into_response(),
        |(_, content_type, body)| {
            // Public code. Scenes load it from an isolated frame, which needs CORS.
            let cors = [(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")];
            (cors, file(content_type, body)).into_response()
        },
    )
}

async fn serve_image(
    State(state): State<ServerState>,
    Path((kind, file)): Path<(String, String)>,
) -> Response {
    let Some((path, content_type)) = state.images.resolve(&kind, &file) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(path).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, content_type)], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Scenes can come from anywhere, so they run isolated and without network access.
async fn serve_scene(
    State(state): State<ServerState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let designs = state.designs.clone();
    let page = tokio::task::spawn_blocking(move || designs.scene_page(&id)).await;
    let (Ok(Ok(page)), Some(Ok(host))) = (page, headers.get(header::HOST).map(HeaderValue::to_str))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // `'self'` never matches inside an isolated frame. The host was already validated.
    let code = format!("http://{host}/overlay/");
    let policy = format!(
        "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline' {code}; \
         style-src 'unsafe-inline' {code}; img-src data: blob:; font-src data:; \
         media-src data: blob:; base-uri 'none'; form-action 'none'"
    );
    (
        [
            (header::CONTENT_TYPE, HTML.to_owned()),
            (header::CONTENT_SECURITY_POLICY, policy),
        ],
        page,
    )
        .into_response()
}

/// Looks are sent as text, because only the isolated frame may treat them as HTML.
async fn serve_look(State(state): State<ServerState>, Path(id): Path<String>) -> Response {
    let designs = state.designs.clone();
    match tokio::task::spawn_blocking(move || designs.read(&id)).await {
        Ok(Ok(html)) => html.into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

fn file(content_type: &'static str, body: &'static [u8]) -> Response {
    ([(header::CONTENT_TYPE, content_type)], body).into_response()
}

/// Blocks DNS rebinding through `Host` and adds security headers.
async fn protect(State(state): State<ServerState>, request: Request, next: Next) -> Response {
    if !has_local_value(request.headers(), header::HOST, "", state.port) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(request).await;
    // Scenes bring their own stricter policy.
    response
        .headers_mut()
        .entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(HeaderValue::from_static(CONTENT_SECURITY_POLICY));
    for (name, value) in [
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CACHE_CONTROL, "no-cache"),
        (
            header::HeaderName::from_static("cross-origin-resource-policy"),
            "same-origin",
        ),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}

/// CORS does not cover WebSockets, so other websites are rejected by `Origin`.
async fn open_socket(
    State(state): State<ServerState>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    if !has_local_value(&headers, header::ORIGIN, "http://", state.port) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let scene = if query.as_deref() == Some("preview") {
        state.preview
    } else {
        state.scene
    };
    upgrade
        .max_message_size(1024)
        .on_upgrade(move |socket| push_scene(socket, scene))
}

fn has_local_value(headers: &HeaderMap, name: header::HeaderName, prefix: &str, port: u16) -> bool {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix(prefix))
        .is_some_and(|host| {
            host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
        })
}

/// Sends the current scene and then every change. Skipped states are harmless.
async fn push_scene(mut socket: WebSocket, mut scene: watch::Receiver<String>) {
    let build = Message::Text(BUILD_MESSAGE.as_str().into());
    if socket.send(build).await.is_err() {
        return;
    }
    scene.mark_changed();
    loop {
        tokio::select! {
            changed = scene.changed() => {
                if changed.is_err() {
                    return;
                }
                let json = scene.borrow_and_update().clone();
                if socket.send(Message::Text(json.into())).await.is_err() {
                    return;
                }
            }
            // The overlay never sends data. This only detects a closed connection.
            message = socket.recv() => {
                if !matches!(message, Some(Ok(_))) {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use reqwest::{Client, RequestBuilder};

    use super::*;

    async fn start() -> (String, watch::Sender<String>) {
        let listener = bind(0).await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let (sender, receiver) = watch::channel("{}".into());
        let missing = std::env::temp_dir().join("loudroom-missing");
        tokio::spawn(serve(
            listener,
            receiver.clone(),
            receiver,
            ImageStore::new(&missing),
            DesignStore::new(&missing),
        ));
        (address, sender)
    }

    async fn status(request: RequestBuilder) -> u16 {
        request.send().await.unwrap().status().as_u16()
    }

    #[tokio::test]
    async fn serves_every_asset_only_to_local_hosts() {
        let (address, _sender) = start().await;
        let client = Client::new();
        for path in ["overlay", "capture", "images/base.png"] {
            assert_eq!(
                status(client.get(format!("http://{address}/{path}"))).await,
                200
            );
        }
        for (path, content_type, _) in ASSETS {
            let url = format!("http://{address}/overlay/{path}");
            let response = client.get(url).send().await.unwrap();
            assert_eq!(response.headers()["content-type"], *content_type);
            assert_eq!(response.status(), 200);
        }
        let url = format!("http://{address}/overlay");
        for path in [
            "overlay/missing",
            "images/custom/1.png",
            "images/custom/..%2Fconfig.json",
        ] {
            assert_eq!(
                status(client.get(format!("http://{address}/{path}"))).await,
                404
            );
        }
        assert_eq!(
            status(client.get(url).header("host", "evil.test")).await,
            403
        );
    }

    #[tokio::test]
    async fn designs_are_isolated() {
        let (address, _sender) = start().await;
        let url = format!("http://{address}/scenes/casa");
        let response = Client::new().get(url).send().await.unwrap();
        assert_eq!(response.status(), 200);
        let policies: Vec<_> = response
            .headers()
            .get_all("content-security-policy")
            .iter()
            .collect();
        assert_eq!(policies.len(), 1);
        let policy = policies[0].to_str().unwrap();
        assert!(policy.starts_with("sandbox allow-scripts; default-src 'none'"));
        assert!(policy.contains(&format!("http://{address}/overlay/")));
        let look = Client::new()
            .get(format!("http://{address}/looks/luma"))
            .send()
            .await
            .unwrap();
        assert_eq!(look.headers()["content-type"], "text/plain; charset=utf-8");
        let missing = format!("http://{address}/scenes/..%2Fconfig");
        assert_eq!(status(Client::new().get(missing)).await, 404);
    }

    #[tokio::test]
    async fn socket_requires_the_overlay_origin() {
        let (address, _sender) = start().await;
        let client = Client::new();
        let connect = || {
            client
                .get(format!("http://{address}/ws"))
                .header("connection", "upgrade")
                .header("upgrade", "websocket")
                .header("sec-websocket-version", "13")
                .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
        };
        let local = format!("http://{address}");
        assert_eq!(status(connect().header("origin", local)).await, 101);
        assert_eq!(
            status(connect().header("origin", "https://evil.test")).await,
            403
        );
        assert_eq!(status(connect()).await, 403);
    }
}
