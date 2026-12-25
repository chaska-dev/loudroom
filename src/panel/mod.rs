//! Native panel and tray icon. Everything here runs on the UI thread.

mod live;
mod thumbnails;

use std::{
    cell::RefCell,
    path::PathBuf,
    process,
    rc::{Rc, Weak},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use slint::winit_030::{
    EventResult, WinitWindowAccessor,
    winit::event::WindowEvent,
    winit::platform::windows::{Color, CornerPreference, WindowExtWindows},
};
use slint::{CloseRequestResponse, ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};
use tokio::{
    runtime::Handle,
    sync::{mpsc, watch},
    task::JoinHandle,
};

use self::live::{LivePreview, Message};
use self::thumbnails::{Portraits, Thumbnail, ThumbnailCache};
use crate::{
    app::{self, Command, ImageTarget, PanelState},
    autostart,
    color::Rgb,
    config::{self, Align, Canvas, Corner, ImageSource, Layout, Place, Row, Theme, VoiceFlag},
    credentials::AppCredentials,
    designs::{self, DesignKind, DesignStore, Picture, SavedDesign},
    i18n::{Language, tr},
    images::{BASE_IMAGE, EXTENSIONS, ImageStore},
    models,
    options::{Kind, Value},
    scene::{BadgeChange, Change, ImageSlot, PanelOption, PanelPerson},
    update::{UpdateState, UpdateStatus, Updater},
};

slint::include_modules!();

/// Larger designs, usually with embedded images, would freeze the text editor.
const MAX_EDITABLE_BYTES: usize = 200_000;

const AUTHOR_URL: &str = "https://github.com/chaska-dev";

/// How soon the preview notices that the window was minimized or restored.
const LIVE_INTERVAL: Duration = Duration::from_millis(300);

/// What the panel needs from the rest of the app.
pub struct Backend {
    pub runtime: Handle,
    pub commands: mpsc::UnboundedSender<Command>,
    pub state: watch::Receiver<PanelState>,
    pub images: ImageStore,
    pub designs: DesignStore,
    pub updater: Updater,
    pub port: u16,
}

impl Backend {
    fn send(&self, command: Command) {
        // The core only stops when the app is closing.
        let _ = self.commands.send(command);
    }

    fn edit(&self, id: &SharedString, change: Change) {
        self.send(Command::Edit {
            id: id.into(),
            change,
        });
    }

    fn edit_badges(&self, change: BadgeChange) {
        self.send(Command::EditBadges(change));
    }

    fn overlay_url(&self) -> String {
        format!("http://127.0.0.1:{}/overlay", self.port)
    }

    fn live_url(&self) -> String {
        let empty = tr!(
            "No hay nadie en el canal de voz.",
            "Nobody is in the voice channel.",
            "Não há ninguém no canal de voz."
        );
        let samples = tr!(
            "Probar con gente de ejemplo",
            "Try with sample people",
            "Testar com pessoas de exemplo"
        );
        let texts = [("empty", empty), ("samples", samples)];
        reqwest::Url::parse_with_params(&self.overlay_url(), texts)
            .expect("the address of the overlay is valid")
            .into()
    }

    fn open_page(&self, url: &str) {
        if let Err(error) = process::Command::new("explorer.exe").arg(url).spawn() {
            self.send(Command::ShowNotice(tr!(
                "No se pudo abrir el navegador: {error}",
                "Could not open the browser: {error}",
                "Não foi possível abrir o navegador: {error}"
            )));
        }
    }

    fn pick_image(&self, target: ImageTarget) {
        self.pick_file(
            tr!("Elegir imagen", "Choose an image", "Escolher imagem"),
            tr!("Imágenes", "Images", "Imagens"),
            &EXTENSIONS,
            move |path| Command::ImportImage { target, path },
        );
    }

    fn pick_design(&self, kind: DesignKind) {
        let (filter, extensions): (_, &[&str]) = match kind {
            DesignKind::Look => look_files(),
            DesignKind::Scene | DesignKind::Set => ("HTML".into(), &["html", "htm"]),
        };
        self.pick_file(
            tr!("Importar diseño", "Import a design", "Importar design"),
            filter,
            extensions,
            move |path| Command::ImportDesign(kind, path),
        );
    }

    fn pick_look_for(&self, person: String) {
        let (filter, extensions) = look_files();
        self.pick_file(
            tr!(
                "Importar un aspecto para esta persona",
                "Import a look for this person",
                "Importar um visual para esta pessoa"
            ),
            filter,
            extensions,
            move |path| Command::ImportLookFor { person, path },
        );
    }

    /// The dialog blocks and sets up COM, so it gets its own thread.
    fn pick_file(
        &self,
        title: String,
        filter: String,
        extensions: &'static [&'static str],
        to_command: impl FnOnce(PathBuf) -> Command + Send + 'static,
    ) {
        let commands = self.commands.clone();
        thread::spawn(move || {
            let file = rfd::FileDialog::new()
                .set_title(title)
                .add_filter(filter, extensions)
                .pick_file();
            if let Some(path) = file {
                let _ = commands.send(to_command(path));
            }
        });
    }
}

/// A look is a model or a page.
fn look_files() -> (String, &'static [&'static str]) {
    (
        tr!(
            "Modelo 3D (.glb) o HTML",
            "3D model (.glb) or HTML",
            "Modelo 3D (.glb) ou HTML"
        ),
        &[models::EXTENSION, "html", "htm"],
    )
}

struct OpenPanel {
    // The preview lives inside the window, so it goes first.
    _live: slint::Timer,
    window: Panel,
    updates: [JoinHandle<()>; 2],
}

impl Drop for OpenPanel {
    fn drop(&mut self) {
        for updates in &self.updates {
            updates.abort();
        }
    }
}

/// Owns the window only while it is open.
pub struct PanelHost {
    backend: Backend,
    open: RefCell<Option<OpenPanel>>,
}

impl PanelHost {
    pub fn new(backend: Backend) -> Rc<Self> {
        Rc::new(Self {
            backend,
            open: RefCell::new(None),
        })
    }

    /// Creates the tray icon. It disappears when the returned value is dropped.
    pub fn create_tray(self: &Rc<Self>) -> Result<Tray, slint::PlatformError> {
        let tray = Tray::new()?;
        show_language();
        let host = self.clone();
        tray.on_open_panel(move || host.show());
        tray.on_quit(|| {
            let _ = slint::quit_event_loop();
        });
        tray.show()?;
        Ok(tray)
    }

    /// Opens the panel, or brings it to the front.
    pub fn show(self: &Rc<Self>) {
        if self.open.borrow().is_none() {
            match self.create() {
                Ok(panel) => *self.open.borrow_mut() = Some(panel),
                Err(error) => {
                    eprintln!("Could not create the panel: {error}");
                    return;
                }
            }
        }
        if let Some(panel) = &*self.open.borrow() {
            panel.window.window().set_minimized(false);
            if let Err(error) = panel.window.show() {
                eprintln!("Could not show the panel: {error}");
            }
            // It may be open behind other windows.
            panel
                .window
                .window()
                .with_winit_window(|window| window.focus_window());
        }
    }

    pub fn close(&self) {
        self.backend.send(Command::SetSamples(false));
        self.open.borrow_mut().take();
    }

    fn create(self: &Rc<Self>) -> Result<OpenPanel, slint::PlatformError> {
        let window = Panel::new()?;
        show_language();
        window.set_overlay_url(self.backend.overlay_url().into());
        window.set_autostart(autostart::is_enabled());
        window.set_people(ModelRc::new(VecModel::<PersonItem>::default()));
        window.set_person_options(ModelRc::new(VecModel::<OptionItem>::default()));
        let mut state = self.backend.state.clone();
        // Set before the first frame, so the window never flashes.
        window.set_theme(to_theme_kind(state.borrow().theme));
        window.set_live(state.borrow().preview);
        if state.borrow_and_update().status.kind == app::StatusKind::NeedsAction {
            window.set_page(Page::Settings);
        }
        state.mark_changed();
        connect_callbacks(&window, self);

        let host = Rc::downgrade(self);
        window.window().on_close_requested(move || {
            let host = host.clone();
            // The window cannot be dropped inside its own callback.
            slint::Timer::single_shot(Duration::ZERO, move || {
                if let Some(host) = host.upgrade() {
                    host.close();
                }
            });
            CloseRequestResponse::HideWindow
        });

        let runtime = &self.backend.runtime;
        let updates = [
            runtime.spawn(forward_updates(
                window.as_weak(),
                state,
                ThumbnailCache::new(self.backend.images.clone(), self.backend.designs.clone()),
                self.backend.designs.clone(),
            )),
            runtime.spawn(forward_app_updates(
                window.as_weak(),
                self.backend.updater.updates(),
            )),
        ];
        let live = follow_live(&window, self);
        Ok(OpenPanel {
            _live: live,
            window,
            updates,
        })
    }
}

/// Keeps the preview in step with the panel until the returned timer is dropped.
fn follow_live(window: &Panel, host: &Rc<PanelHost>) -> slint::Timer {
    let with = with_panel(window, host);
    let run = with.clone();
    let live = Rc::new_cyclic(|live: &Weak<RefCell<LivePreview>>| {
        let live = live.clone();
        RefCell::new(LivePreview::new(Rc::new(move |message| {
            let (live, run) = (live.clone(), run.clone());
            // The preview cannot be used inside its own callback.
            slint::Timer::single_shot(Duration::ZERO, move || {
                run(&|window, app| {
                    if let Some(live) = live.upgrade() {
                        answer_live(window, app, &live, message.clone());
                    }
                });
            });
        })))
    });
    let sync = move || {
        with(&|window, app| {
            // Creating the preview handles window messages, which can lead back here.
            let Ok(mut live) = live.try_borrow_mut() else {
                return;
            };
            if let Err(error) = live.sync(window, &app.live_url()) {
                window.set_live(false);
                app.send(Command::ShowNotice(tr!(
                    "No se pudo abrir la vista previa. Necesita WebView2 de Microsoft: {error}",
                    "Could not open the preview. It needs WebView2 from Microsoft: {error}",
                    "Não foi possível abrir a prévia. Ela precisa do WebView2 da Microsoft: {error}"
                )));
            }
        });
    };
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, LIVE_INTERVAL, sync.clone());
    let at_once = sync.clone();
    window.on_live_changed(sync);
    // Without waiting for the timer, so it comes back together with the window.
    window.window().on_winit_window_event(move |_, event| {
        if matches!(event, WindowEvent::Focused(true) | WindowEvent::Resized(_)) {
            slint::Timer::single_shot(Duration::ZERO, at_once.clone());
        }
        EventResult::Propagate
    });
    timer
}

/// Does what was asked in the preview.
fn answer_live(window: &Panel, app: &Backend, live: &RefCell<LivePreview>, message: Message) {
    match message {
        Message::Ready => {
            if let Ok(mut live) = live.try_borrow_mut()
                && let Err(error) = live.page_is_ready(window)
            {
                eprintln!("Could not reach the preview: {error}");
            }
        }
        Message::Drawn => {
            if let Ok(mut live) = live.try_borrow_mut() {
                live.page_is_drawn();
            }
            window.invoke_live_changed();
        }
        Message::Focus => {
            if let Ok(live) = live.try_borrow() {
                live.return_focus();
            }
        }
        Message::Select { id } => window.invoke_press_person(id.into()),
        Message::Place { id, x, y } => {
            app.edit(&id.into(), Change::Place(Place { x, y }));
        }
        Message::Resize { id, x, y, size } => {
            app.edit(&id.into(), Change::Box(Place { x, y }, size));
        }
        Message::Order { id, other } => app.send(Command::TakePlace { id, other }),
        Message::Samples => app.send(Command::SetSamples(true)),
    }
}

/// Slint starts with the language of Windows, so this follows the creation of a component.
fn show_language() {
    let language = Language::current().translation();
    if let Err(error) = slint::select_bundled_translation(language) {
        eprintln!("Could not change the language of the panel: {error}");
    }
}

/// Prepares every state in the background and hands it to the UI thread.
async fn forward_updates(
    window: slint::Weak<Panel>,
    mut state: watch::Receiver<PanelState>,
    mut cache: ThumbnailCache,
    store: DesignStore,
) {
    while state.changed().await.is_ok() {
        let current = state.borrow_and_update().clone();
        let rendered = tokio::task::spawn_blocking(move || {
            let badges = [&current.badges.muted, &current.badges.deafened];
            let thumbnails = cache.render(
                &current.people,
                &current.designs,
                badges.map(|badge| badge.image.as_deref()),
            );
            (cache, current, thumbnails)
        })
        .await;
        let Ok((returned, current, (portraits, badges))) = rendered else {
            return;
        };
        cache = returned;
        let store = store.clone();
        if window
            .upgrade_in_event_loop(move |window| {
                apply_designs(&window, &current, &store);
                apply_badges(&window, &current, badges);
                apply_state(&window, &current, portraits);
            })
            .is_err()
        {
            return;
        }
    }
}

/// Shows whether there is a new version of the app.
async fn forward_app_updates(
    window: slint::Weak<Panel>,
    mut updates: watch::Receiver<UpdateState>,
) {
    let mut was_downloading = false;
    updates.mark_changed();
    while updates.changed().await.is_ok() {
        let state = updates.borrow_and_update().clone();
        let has_finished = was_downloading && state.status == UpdateStatus::Installed;
        was_downloading = matches!(state.status, UpdateStatus::Downloading(_));
        let shown = window.upgrade_in_event_loop(move |window| {
            window.set_app_update(to_update_item(&state));
            // A design that is not saved would be lost.
            if has_finished && !(window.get_editor_open() && window.get_editor_dirty()) {
                window.invoke_update_app(UpdateAction::Restart);
            }
        });
        if shown.is_err() {
            return;
        }
    }
}

fn to_update_item(state: &UpdateState) -> UpdateItem {
    const CURRENT: &str = env!("CARGO_PKG_VERSION");
    let (message, label, action) = match (&state.status, &state.release) {
        (UpdateStatus::Checking, _) => (
            tr!(
                "Tienes la versión {CURRENT}.",
                "You have version {CURRENT}.",
                "Você tem a versão {CURRENT}."
            ),
            tr!("Buscando…", "Checking…", "Procurando…"),
            UpdateAction::Wait,
        ),
        (UpdateStatus::Downloading(percent), _) => (
            tr!(
                "Loudroom se reinicia al terminar la descarga.",
                "Loudroom restarts when the download ends.",
                "O Loudroom reinicia quando o download terminar."
            ),
            tr!(
                "Descargando {percent} %",
                "Downloading {percent}%",
                "Baixando {percent}%"
            ),
            UpdateAction::Wait,
        ),
        (UpdateStatus::Installed, _) => (
            tr!(
                "La versión nueva está lista. Reinicia Loudroom para usarla.",
                "The new version is ready. Restart Loudroom to use it.",
                "A versão nova está pronta. Reinicie o Loudroom para usá-la."
            ),
            tr!("Reiniciar ahora", "Restart now", "Reiniciar agora"),
            UpdateAction::Restart,
        ),
        (UpdateStatus::Failed(reason), Some(_)) => (
            reason.clone(),
            tr!("Actualizar", "Update", "Atualizar"),
            UpdateAction::Install,
        ),
        (_, Some(release)) => (
            tr!(
                "Hay una versión nueva: {}. Tienes la {CURRENT}. Son {} MB y Loudroom se reinicia al terminar.",
                "There is a new version: {}. You have {CURRENT}. It is {} MB and Loudroom restarts at the end.",
                "Há uma versão nova: {}. Você tem a {CURRENT}. São {} MB e o Loudroom reinicia no final.",
                release.title,
                release.size.div_ceil(1024 * 1024)
            ),
            tr!("Actualizar", "Update", "Atualizar"),
            UpdateAction::Install,
        ),
        (status, None) => (
            match status {
                UpdateStatus::Failed(reason) => reason.clone(),
                UpdateStatus::UpToDate => tr!(
                    "Tienes la versión más reciente, la {CURRENT}.",
                    "You have the latest version, {CURRENT}.",
                    "Você tem a versão mais recente, a {CURRENT}."
                ),
                _ => tr!(
                    "Tienes la versión {CURRENT}.",
                    "You have version {CURRENT}.",
                    "Você tem a versão {CURRENT}."
                ),
            },
            tr!(
                "Buscar actualizaciones",
                "Check for updates",
                "Procurar atualizações"
            ),
            UpdateAction::Check,
        ),
    };
    UpdateItem {
        message: message.into(),
        label: label.into(),
        action,
        available: state.release.is_some(),
    }
}

fn apply_badges(window: &Panel, state: &PanelState, images: [Option<Thumbnail>; 2]) {
    let badges = &state.badges;
    let [muted, deafened] = images;
    window.set_muted_badge(to_badge_item(&badges.muted, muted));
    window.set_deafened_badge(to_badge_item(&badges.deafened, deafened));
    window.set_badge_corner(match badges.corner {
        Corner::TopLeft => 0,
        Corner::TopRight => 1,
        Corner::BottomLeft => 2,
        Corner::BottomRight => 3,
    });
    window.set_badge_size(badges.size as i32);
}

fn to_badge_item(badge: &config::Badge, image: Option<Thumbnail>) -> BadgeItem {
    BadgeItem {
        kind: match badge.kind {
            config::BadgeKind::Hidden => BadgeKind::Hidden,
            config::BadgeKind::Icon => BadgeKind::Icon,
            config::BadgeKind::Text => BadgeKind::Text,
            config::BadgeKind::Image => BadgeKind::Image,
        },
        text: badge.text.as_str().into(),
        has_image: image.is_some(),
        image: image.map(Image::from_rgba8).unwrap_or_default(),
    }
}

fn apply_designs(window: &Panel, state: &PanelState, store: &DesignStore) {
    let language = state.language as i32;
    if window.get_language() != language {
        window.set_language(language);
        // The included designs change their names.
        for clear in [Panel::set_sets, Panel::set_scenes, Panel::set_looks] {
            clear(window, ModelRc::default());
        }
    }
    let sets = refresh_designs(&window.get_sets(), DesignKind::Set, &state.designs, store);
    if let Some(sets) = sets {
        window.set_sets(sets);
    }
    let scenes = refresh_designs(
        &window.get_scenes(),
        DesignKind::Scene,
        &state.designs,
        store,
    );
    if let Some(scenes) = scenes {
        window.set_scenes(scenes);
    }
    let looks = refresh_designs(&window.get_looks(), DesignKind::Look, &state.designs, store);
    if let Some(looks) = looks {
        window.set_looks(looks);
    }
    window.set_active_set(find_design(&window.get_sets(), state.set.as_deref()));
    window.set_active_scene(find_design(&window.get_scenes(), state.scene.as_deref()));
    window.set_active_look(find_design(&window.get_looks(), state.look.as_deref()));

    // Saving gives the design a new ID, which the editor must follow.
    if let Some(saved) = &state.last_saved
        && window.get_editor_open()
        && !window.get_editor_dirty()
        && !state
            .designs
            .iter()
            .any(|design| window.get_editor_id() == design.id)
        && kind_of(window.get_page()) == saved.kind
    {
        window.set_editor_id(saved.id.as_str().into());
        window.set_editor_can_delete(true);
        window.set_editor_name(saved.name.as_str().into());
    }
}

/// Returns a new list only if it changed, because it decodes the thumbnails again.
fn refresh_designs(
    current: &ModelRc<DesignItem>,
    kind: DesignKind,
    saved: &[SavedDesign],
    store: &DesignStore,
) -> Option<ModelRc<DesignItem>> {
    let saved: Vec<_> = saved.iter().filter(|design| design.kind == kind).collect();
    let is_same = current.row_count() > 0
        && current
            .iter()
            .filter(|item| !item.built_in)
            .map(|item| {
                (
                    item.id.to_string(),
                    item.name.to_string(),
                    item.has_thumbnail,
                )
            })
            .eq(saved
                .iter()
                .map(|design| (design.id.clone(), design.name.clone(), design.captured)));
    if is_same {
        return None;
    }
    let none = match kind {
        DesignKind::Scene => DesignItem {
            name: tr!("Sin escena", "No scene", "Sem cena").into(),
            description: tr!("Solo las personas", "Only the people", "Só as pessoas").into(),
            built_in: true,
            ..DesignItem::default()
        },
        DesignKind::Look => DesignItem {
            name: tr!("Su imagen", "Their image", "Sua imagem").into(),
            description: tr!(
                "La de Discord, o la que elijas",
                "The one from Discord, or yours",
                "A do Discord, ou a que escolher"
            )
            .into(),
            built_in: true,
            ..DesignItem::default()
        },
        DesignKind::Set => DesignItem {
            name: tr!("Sin conjunto", "No set", "Sem conjunto").into(),
            description: tr!(
                "Con tu escena y tus aspectos",
                "With your scene and looks",
                "Com sua cena e seus visuais"
            )
            .into(),
            built_in: true,
            ..DesignItem::default()
        },
    };
    let own = saved.into_iter().map(|design| {
        let main = match kind {
            DesignKind::Look => Picture::Speaking,
            DesignKind::Scene | DesignKind::Set => Picture::Whole,
        };
        let read = |picture, decode: fn(&[u8]) -> Option<Thumbnail>| {
            store
                .picture(&design.id, picture)
                .filter(|_| design.captured)
                .and_then(|bytes| decode(&bytes))
                .map(Image::from_rgba8)
        };
        let whole = read(main, thumbnails::decode);
        // People alone would be tiny, but a place needs its surroundings.
        let thumbnail = match kind {
            DesignKind::Scene => None,
            DesignKind::Look | DesignKind::Set => read(main, thumbnails::decode_trimmed),
        }
        .or(whole)
        .unwrap_or_default();
        let portrait = read(Picture::Speaking, thumbnails::decode_trimmed);
        DesignItem {
            id: design.id.as_str().into(),
            name: design.name.as_str().into(),
            description: tr!("Creado por ti", "Made by you", "Criado por você").into(),
            // The capture of an empty design still counts, or this list would never settle.
            has_thumbnail: design.captured,
            portrait: portrait.unwrap_or_else(|| thumbnail.clone()),
            thumbnail,
            places_people: design.traits.places_people,
            built_in: false,
        }
    });
    let built_in = designs::BUILT_IN
        .iter()
        .filter(|design| design.kind == kind)
        .map(|design| {
            let thumbnail = decode_thumbnail(design.thumbnail);
            DesignItem {
                id: design.id.into(),
                name: design.name().into(),
                description: design.description().into(),
                portrait: design.portraits.map_or_else(
                    || thumbnail.clone(),
                    |[_, speaking]| decode_thumbnail(speaking),
                ),
                thumbnail,
                has_thumbnail: true,
                places_people: design.traits().places_people,
                built_in: true,
            }
        });
    let items: Vec<_> = [none].into_iter().chain(own).chain(built_in).collect();
    Some(ModelRc::new(VecModel::from(items)))
}

/// The first item of every list stands for "none".
fn find_design(designs: &ModelRc<DesignItem>, id: Option<&str>) -> DesignItem {
    let id = id.unwrap_or_default();
    designs
        .iter()
        .find(|design| design.id == id)
        .unwrap_or_default()
}

fn decode_thumbnail(bytes: &[u8]) -> Image {
    thumbnails::decode(bytes).map_or_else(Image::default, Image::from_rgba8)
}

fn kind_of(page: Page) -> DesignKind {
    match page {
        Page::Sets => DesignKind::Set,
        Page::Looks => DesignKind::Look,
        _ => DesignKind::Scene,
    }
}

/// Opens the editor. An empty ID starts a new design.
fn open_editor(window: &Panel, store: &DesignStore, id: &str) {
    open_editor_with(window, store, id, kind_of(window.get_page()).template());
}

fn open_editor_with(window: &Panel, store: &DesignStore, id: &str, template: &str) {
    let kind = kind_of(window.get_page());
    let designs = match kind {
        DesignKind::Scene => window.get_scenes(),
        DesignKind::Look => window.get_looks(),
        DesignKind::Set => window.get_sets(),
    };
    let design = find_design(&designs, Some(id));
    let html = if id.is_empty() {
        template.into()
    } else {
        store.read(id).unwrap_or_default()
    };
    let is_new = id.is_empty() || design.built_in;
    let too_large = html.len() > MAX_EDITABLE_BYTES;
    window.set_editor_id(id.into());
    window.set_editor_can_delete(!is_new);
    window.set_editor_too_large(too_large);
    window.set_editor_name(match (id.is_empty(), design.built_in) {
        (true, _) => SharedString::new(),
        (false, true) => tr!("{} (copia)", "{} (copy)", "{} (cópia)", design.name).into(),
        (false, false) => design.name,
    });
    window.set_editor_code(if too_large { "".into() } else { html.into() });
    window.set_editor_dirty(is_new);
    window.set_editor_open(true);
}

fn apply_state(window: &Panel, state: &PanelState, portraits: Vec<Portraits>) {
    let theme = to_theme_kind(state.theme);
    if window.get_theme() != theme {
        window.set_theme(theme);
        window.set_frame_ready(false);
    }
    match_frame(window);
    window.set_status_text(state.status.text.as_str().into());
    window.set_status_kind(match state.status.kind {
        app::StatusKind::Waiting => StatusKind::Waiting,
        app::StatusKind::NeedsAction => StatusKind::NeedsAction,
        app::StatusKind::Connected => StatusKind::Connected,
        app::StatusKind::Failed => StatusKind::Failed,
    });
    window.set_notice(state.notice.as_deref().unwrap_or_default().into());
    window.set_client_id(state.client_id.as_deref().unwrap_or_default().into());
    window.set_free_layout(state.layout == Layout::Free);
    window.set_row_settings(to_row_item(state.row));
    window.set_scene_width(state.canvas.width as i32);
    window.set_scene_height(state.canvas.height as i32);
    window.set_frame_rate(state.frame_rate as i32);
    window.set_has_samples(state.has_samples);

    let items = state
        .people
        .iter()
        .zip(portraits)
        .map(|(person, portraits)| to_item(person, portraits, &state.designs))
        .collect();
    let had_people = first_listed(window).is_some();
    update_model(&window.get_people(), items);
    if !had_people && !window.get_has_current() {
        select_first(window);
    }
    let sample = window.get_people().row_data(0);
    window.set_sample_person(
        sample.map_or_else(|| decode_thumbnail(BASE_IMAGE), |person| person.image),
    );
    if window.get_has_current() {
        let id = window.get_current().id;
        select(window, &id);
        if !window.get_has_current() {
            // They were removed.
            select_first(window);
        }
    }
    apply_options(window, state);
}

/// Shows what can be changed in the look of the selected person.
fn apply_options(window: &Panel, state: &PanelState) {
    let id = window.get_current().id;
    let person = state
        .people
        .iter()
        .find(|person| window.get_has_current() && id == person.id);
    let options = person.map_or(&[][..], |person| &person.options);
    update_model(
        &window.get_person_options(),
        options.iter().map(to_option_item).collect(),
    );
}

fn to_option_item(shown: &PanelOption) -> OptionItem {
    let option = &shown.option;
    let mut item = OptionItem {
        id: option.id.as_str().into(),
        name: option.name.text().into(),
        chosen: shown.is_chosen,
        ..OptionItem::default()
    };
    match (&option.kind, &shown.value) {
        (Kind::Color { .. }, Value::Text(text)) => {
            item.kind = OptionKind::Color;
            item.color = to_color(Rgb::parse(text).unwrap_or(Rgb::BASE));
            item.text = text.into();
        }
        (Kind::Choice { choices, .. }, Value::Text(id)) => {
            item.kind = OptionKind::Choice;
            let choice = choices.iter().find(|choice| choice.id == *id);
            item.text = choice.map_or("", |choice| choice.name.text()).into();
        }
        (Kind::Range { min, max, step, .. }, Value::Number(value)) => {
            item.kind = OptionKind::Range;
            (item.minimum, item.maximum, item.step) = (*min, *max, *step);
            item.value = *value;
        }
        (_, value) => {
            item.kind = OptionKind::Toggle;
            item.value = i32::from(*value == Value::Switch(true));
        }
    }
    item
}

fn to_color(Rgb([red, green, blue]): Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(red, green, blue)
}

/// Changes rows in place, so a drag in progress is not interrupted.
fn update_model<T: Clone + PartialEq + 'static>(model: &ModelRc<T>, items: Vec<T>) {
    let model = model
        .as_any()
        .downcast_ref::<VecModel<T>>()
        .expect("the panel always uses a VecModel");
    if model.row_count() != items.len() {
        model.set_vec(items);
        return;
    }
    for (row, item) in items.into_iter().enumerate() {
        if model.row_data(row).as_ref() != Some(&item) {
            model.set_row_data(row, item);
        }
    }
}

fn to_item(person: &PanelPerson, portraits: Portraits, saved: &[SavedDesign]) -> PersonItem {
    let config = &person.config;
    PersonItem {
        id: person.id.as_str().into(),
        name: config.name.as_str().into(),
        image: Image::from_rgba8(portraits.normal),
        silent_image: Image::from_rgba8(portraits.silent),
        speaking_image: Image::from_rgba8(portraits.speaking),
        muted_image: Image::from_rgba8(portraits.muted),
        deafened_image: Image::from_rgba8(portraits.deafened),
        shows_image: person.look.as_deref().is_none_or(|look| {
            designs::built_in(look).map_or_else(
                || {
                    saved
                        .iter()
                        .any(|design| design.id == look && design.traits.shows_image)
                },
                |design| design.shows_image(),
            )
        }),
        muted: person.muted,
        deafened: person.deafened,
        present: person.present,
        speaking: person.speaking,
        hidden: config.hidden,
        jump: config.jump,
        turns_gray: config.color,
        mirror: config.mirror,
        source: match config.source {
            ImageSource::Avatar => 0,
            ImageSource::Custom => 1,
            ImageSource::Base => 2,
        },
        look: config.look.as_deref().unwrap_or_default().into(),
        shown_look: person.look.as_deref().unwrap_or_default().into(),
        has_custom_idle: config.idle_image.is_some(),
        has_speaking: config.speaking_image.is_some(),
        has_muted: config.muted_image.is_some(),
        has_deafened: config.deafened_image.is_some(),
        color: to_color(config.tint()),
        hex: config.tint().to_string().into(),
        size: config.size as i32,
    }
}

fn to_theme_kind(theme: Theme) -> ThemeKind {
    match theme {
        Theme::Black => ThemeKind::Black,
        Theme::Light => ThemeKind::Light,
        Theme::Reddish => ThemeKind::Reddish,
    }
}

/// The header replaces the title bar, but Windows still draws the shadow, the
/// corners and the outer line.
fn match_frame(window: &Panel) {
    if window.get_frame_ready() {
        return;
    }
    let line = window.get_frame_color();
    // There is no native window until the first frame.
    let done = window.window().with_winit_window(|window| {
        window.set_undecorated_shadow(true);
        window.set_corner_preference(CornerPreference::Round);
        window.set_border_color(Some(Color::from_rgb(line.red(), line.green(), line.blue())));
    });
    window.set_frame_ready(done.is_some());
}

const ALIGNMENTS: [Align; 3] = [Align::Start, Align::Center, Align::End];

fn to_row_item(row: Row) -> RowItem {
    let index = |align| ALIGNMENTS.iter().position(|other| *other == align);
    let index = |align| index(align).unwrap_or_default() as i32;
    RowItem {
        horizontal: index(row.horizontal),
        vertical: index(row.vertical),
        is_column: row.is_column,
        reversed: row.reversed,
        gap: row.gap,
        margin: row.margin,
    }
}

fn to_row(item: &RowItem) -> Row {
    let align = |index: i32| ALIGNMENTS[index.clamp(0, 2) as usize];
    Row {
        horizontal: align(item.horizontal),
        vertical: align(item.vertical),
        is_column: item.is_column,
        reversed: item.reversed,
        gap: item.gap,
        margin: item.margin,
    }
}

fn select(window: &Panel, id: &str) {
    let person = window.get_people().iter().find(|person| person.id == id);
    window.set_has_current(person.is_some());
    if let Some(person) = person
        && window.get_current() != person
    {
        window.set_current(person);
    }
}

/// First person of the list on screen: the people in the channel, or the saved ones.
fn first_listed(window: &Panel) -> Option<PersonItem> {
    let wants_present = !window.get_saved_list();
    window
        .get_people()
        .iter()
        .find(|person| person.present == wants_present)
}

fn select_first(window: &Panel) {
    let id = first_listed(window).map(|person| person.id);
    select(window, &id.unwrap_or_default());
}

fn to_slot(moment: Moment) -> ImageSlot {
    match moment {
        Moment::Silent => ImageSlot::Idle,
        Moment::Speaking => ImageSlot::Speaking,
        Moment::Muted => ImageSlot::Muted,
        Moment::Deafened => ImageSlot::Deafened,
    }
}

/// Without an option, it is the color of the person.
fn paint(option: &str, color: Rgb) -> Change {
    if option.is_empty() {
        Change::Paint(color)
    } else {
        Change::Option(option.into(), Some(Value::Text(color.to_string())))
    }
}

fn find_option<'a>(state: &'a PanelState, person: &str, option: &str) -> Option<&'a PanelOption> {
    let person = state.people.iter().find(|other| other.id == person)?;
    person
        .options
        .iter()
        .find(|shown| shown.option.id == option)
}

type PanelAction<'a> = &'a dyn Fn(&Panel, &Backend);

/// Runs a callback with the window and the host while both exist.
fn with_panel(window: &Panel, host: &Rc<PanelHost>) -> impl Fn(PanelAction) + Clone + 'static {
    let window = window.as_weak();
    let host: Weak<PanelHost> = Rc::downgrade(host);
    move |action| {
        if let (Some(window), Some(host)) = (window.upgrade(), host.upgrade()) {
            action(&window, &host.backend);
        }
    }
}

fn connect_callbacks(window: &Panel, host: &Rc<PanelHost>) {
    let with = with_panel(window, host);

    // While something is animated, Slint 1.19 takes back a change of its own
    // `minimized` property, so this goes straight to the native window.
    let run = with.clone();
    window.on_minimize(move || {
        run(&|window, _| {
            window
                .window()
                .with_winit_window(|window| window.set_minimized(true));
        });
    });

    let run = with.clone();
    window.on_select(move |id| {
        run(&|window, app| {
            select(window, &id);
            if window.get_has_current() {
                window.set_saved_list(!window.get_current().present);
            }
            apply_options(window, &app.state.borrow());
        });
    });

    let run = with.clone();
    window.on_show_list(move |saved| {
        run(&|window, app| {
            window.set_saved_list(saved);
            select_first(window);
            apply_options(window, &app.state.borrow());
        });
    });

    let run = with.clone();
    window.on_remove_person(move |id| {
        run(&|_, app| app.send(Command::RemovePerson(id.to_string())));
    });

    let run = with.clone();
    window.on_set_look(move |id, look| {
        let look = (!look.is_empty()).then(|| look.to_string());
        run(&|_, app| app.edit(&id, Change::Look(look.clone())));
    });

    let run = with.clone();
    window.on_paint(move |id, option, color| {
        let color = Rgb([color.red(), color.green(), color.blue()]);
        run(&|_, app| app.edit(&id, paint(&option, color)));
    });

    let run = with.clone();
    window.on_paint_hex(move |id, option, text| {
        // Half a color is not an error, only someone who is still writing.
        if let Some(color) = Rgb::parse(&text) {
            run(&|_, app| app.edit(&id, paint(&option, color)));
        }
    });

    let run = with.clone();
    window.on_set_option(move |id, option, value| {
        run(&|_, app| {
            let state = app.state.borrow();
            let Some(shown) = find_option(&state, &id, &option) else {
                return;
            };
            let value = match shown.option.kind {
                Kind::Toggle { .. } => Value::Switch(value != 0),
                _ => Value::Number(value),
            };
            app.edit(&id, Change::Option(option.to_string(), Some(value)));
        });
    });

    let run = with.clone();
    window.on_step_option(move |id, option, forward| {
        run(&|_, app| {
            let state = app.state.borrow();
            let value = find_option(&state, &id, &option)
                .and_then(|shown| shown.option.step(&shown.value, forward));
            if value.is_some() {
                app.edit(&id, Change::Option(option.to_string(), value));
            }
        });
    });

    let run = with.clone();
    window.on_mix_options(move |id| {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos() as u64);
        run(&|_, app| app.edit(&id, Change::MixOptions(nanos)));
    });

    let run = with.clone();
    window.on_reset_options(move |id| run(&|_, app| app.edit(&id, Change::ResetOptions)));

    let run = with.clone();
    window.on_import_look(move |id| run(&|_, app| app.pick_look_for(id.to_string())));

    let run = with.clone();
    window.on_set_size(move |id, size| run(&|_, app| app.edit(&id, Change::Size(size as u32))));

    let run = with.clone();
    window.on_set_source(move |id, source| {
        let source = match source {
            1 => ImageSource::Custom,
            2 => ImageSource::Base,
            _ => ImageSource::Avatar,
        };
        run(&|_, app| app.edit(&id, Change::Source(source)));
    });

    let run = with.clone();
    window.on_set_flag(move |id, flag, value| {
        let change = match flag {
            Flag::Jump => Change::Jump(value),
            Flag::Gray => Change::Color(value),
            Flag::Mirror => Change::Mirror(value),
            Flag::Hidden => Change::Hidden(value),
        };
        run(&|_, app| app.edit(&id, change.clone()));
    });

    let run = with.clone();
    window.on_set_live(move |live| {
        run(&|_, app| app.send(Command::SetPreview(live)));
    });

    let run = with.clone();
    window.on_set_samples(move |samples| {
        run(&|_, app| app.send(Command::SetSamples(samples)));
    });

    let run = with.clone();
    window.on_set_frame_rate(move |rate| {
        run(&|_, app| app.send(Command::SetFrameRate(rate as u32)));
    });

    let run = with.clone();
    window.on_pick_image(move |id, moment| {
        let slot = to_slot(moment);
        run(&|_, app| app.pick_image(ImageTarget::Person(id.to_string(), slot)));
    });

    let run = with.clone();
    window.on_clear_image(move |id, moment| {
        run(&|_, app| app.edit(&id, Change::Image(to_slot(moment), None)));
    });

    let run = with.clone();
    window.on_move(move |id, places| {
        run(&|_, app| {
            app.send(Command::MovePerson {
                id: id.to_string(),
                places,
            });
        });
    });

    let run = with.clone();
    window.on_simulate(move |id| {
        run(&|_, app| app.send(Command::SimulateSpeaking(id.to_string())));
    });

    let run = with.clone();
    window.on_set_free_layout(move |free| {
        let layout = if free { Layout::Free } else { Layout::Row };
        run(&|_, app| app.send(Command::SetLayout(layout)));
    });

    let run = with.clone();
    window.on_set_theme(move |theme| {
        let theme = match theme {
            ThemeKind::Black => Theme::Black,
            ThemeKind::Light => Theme::Light,
            ThemeKind::Reddish => Theme::Reddish,
        };
        run(&|_, app| app.send(Command::SetTheme(theme)));
    });

    let run = with.clone();
    window.on_set_language(move |index| {
        let Some(language) = usize::try_from(index)
            .ok()
            .and_then(|index| Language::ALL.get(index))
        else {
            return;
        };
        run(&|_, app| {
            language.make_current();
            show_language();
            app.updater.forget_error();
            app.send(Command::SetLanguage(*language));
        });
    });

    let run = with.clone();
    window.on_set_row(move |row| run(&|_, app| app.send(Command::SetRow(to_row(&row)))));

    let run = with.clone();
    window.on_set_scene_size(move |width, height| {
        run(&|_, app| {
            app.send(match (width.trim().parse(), height.trim().parse()) {
                (Ok(width), Ok(height)) => Command::SetCanvas(Canvas { width, height }),
                _ => Command::ShowNotice(tr!(
                    "El ancho y el alto deben ser números enteros",
                    "The width and height must be whole numbers",
                    "A largura e a altura devem ser números inteiros"
                )),
            });
        });
    });

    let run = with.clone();
    window.on_save_credentials(move |client_id, client_secret| {
        run(
            &|window, app| match parse_credentials(&client_id, &client_secret) {
                Ok(credentials) => {
                    app.send(Command::DismissNotice);
                    app.send(Command::SetCredentials(credentials));
                    window.set_page(Page::People);
                }
                Err(reason) => app.send(Command::ShowNotice(reason)),
            },
        );
    });

    connect_design_callbacks(window, &with);
    connect_badge_callbacks(window, &with);

    let run = with.clone();
    window.on_reconnect(move || run(&|_, app| app.send(Command::Reconnect)));

    let run = with.clone();
    window.on_set_autostart(move |enabled| {
        run(&|window, app| {
            if let Err(error) = autostart::set_enabled(enabled) {
                app.send(Command::ShowNotice(tr!(
                    "No se pudo cambiar el inicio con Windows: {error}",
                    "Could not change the start with Windows: {error}",
                    "Não foi possível mudar o início com o Windows: {error}"
                )));
            }
            window.set_autostart(autostart::is_enabled());
        });
    });

    let run = with.clone();
    window.on_update_app(move |action| {
        run(&|_, app| {
            let updater = app.updater.clone();
            match action {
                UpdateAction::Wait => {}
                UpdateAction::Check => drop(app.runtime.spawn(updater.check())),
                UpdateAction::Install => drop(app.runtime.spawn(updater.install())),
                UpdateAction::Restart => {
                    updater.request_restart();
                    let _ = slint::quit_event_loop();
                }
            }
        });
    });

    let run = with.clone();
    window.on_open_release(move || {
        run(&|_, app| {
            if let Some(release) = &app.updater.updates().borrow().release {
                app.open_page(&release.page());
            }
        });
    });

    let run = with.clone();
    window.on_open_author(move || run(&|_, app| app.open_page(AUTHOR_URL)));

    window.on_dismiss_notice(move || with(&|_, app| app.send(Command::DismissNotice)));
}

fn connect_design_callbacks(window: &Panel, with: &(impl Fn(PanelAction) + Clone + 'static)) {
    let run = with.clone();
    window.on_use_design(move |id| {
        run(&|window, app| {
            app.send(Command::SelectDesign(
                kind_of(window.get_page()),
                (!id.is_empty()).then(|| id.to_string()),
            ));
        });
    });

    let run = with.clone();
    window.on_remove_set(move || {
        run(&|_, app| app.send(Command::SelectDesign(DesignKind::Set, None)));
    });

    let run = with.clone();
    window.on_edit_design(move |id| run(&|window, app| open_editor(window, &app.designs, &id)));

    let run = with.clone();
    window.on_create_3d(move || {
        run(&|window, app| open_editor_with(window, &app.designs, "", designs::TEMPLATE_3D));
    });

    let run = with.clone();
    window.on_import_design(move || {
        run(&|window, app| app.pick_design(kind_of(window.get_page())));
    });

    let run = with.clone();
    window.on_save_design(move || {
        run(&|window, app| {
            window.set_editor_dirty(false);
            let editing = window.get_editor_id();
            app.send(Command::SaveDesign {
                kind: kind_of(window.get_page()),
                replaces: (!editing.is_empty()).then(|| editing.to_string()),
                name: window.get_editor_name().into(),
                html: window.get_editor_code().into(),
            });
        });
    });

    let run = with.clone();
    window.on_delete_design(move |id| {
        run(&|window, app| {
            app.send(Command::DeleteDesign(id.to_string()));
            window.set_editor_open(false);
        });
    });

    let weak = window.as_weak();
    window.on_guide(move || {
        let page = weak.upgrade().map(|window| window.get_page());
        let kind = page.map(kind_of);
        let wanted = match kind {
            _ if page == Some(Page::Settings) => return designs::AGENT_GUIDE.into(),
            Some(DesignKind::Look) => "look",
            Some(DesignKind::Set) => "set",
            _ => "scene",
        };
        format!(
            "{}\n## Your task now\n\nThe user wants a **{wanted}**. If they have not said what it \
             should look like, ask them in their language.\n",
            designs::AGENT_GUIDE
        )
        .into()
    });
}

fn connect_badge_callbacks(window: &Panel, with: &(impl Fn(PanelAction) + Clone + 'static)) {
    fn flag(deafened: bool) -> VoiceFlag {
        if deafened {
            VoiceFlag::Deafened
        } else {
            VoiceFlag::Muted
        }
    }

    let run = with.clone();
    window.on_set_badge_kind(move |deafened, kind| {
        let kind = match kind {
            BadgeKind::Hidden => config::BadgeKind::Hidden,
            BadgeKind::Icon => config::BadgeKind::Icon,
            BadgeKind::Text => config::BadgeKind::Text,
            BadgeKind::Image => config::BadgeKind::Image,
        };
        run(&|_, app| app.edit_badges(BadgeChange::Kind(flag(deafened), kind)));
    });

    let run = with.clone();
    window.on_set_badge_text(move |deafened, text| {
        run(&|_, app| app.edit_badges(BadgeChange::Text(flag(deafened), text.to_string())));
    });

    let run = with.clone();
    window.on_pick_badge_image(move |deafened| {
        run(&|_, app| app.pick_image(ImageTarget::Badge(flag(deafened))));
    });

    let run = with.clone();
    window.on_set_badge_corner(move |corner| {
        let corner = match corner {
            0 => Corner::TopLeft,
            1 => Corner::TopRight,
            2 => Corner::BottomLeft,
            _ => Corner::BottomRight,
        };
        run(&|_, app| app.edit_badges(BadgeChange::Corner(corner)));
    });

    let run = with.clone();
    window.on_set_badge_size(move |size| {
        run(&|_, app| app.edit_badges(BadgeChange::Size(size as u32)));
    });
}

fn parse_credentials(client_id: &str, client_secret: &str) -> Result<AppCredentials, String> {
    let client_id = client_id.trim();
    let client_secret = client_secret.trim();
    if !(17..=20).contains(&client_id.len()) || !client_id.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(tr!(
            "El Client ID debe tener entre 17 y 20 dígitos",
            "The Client ID must have between 17 and 20 digits",
            "O Client ID deve ter entre 17 e 20 dígitos"
        ));
    }
    if client_secret.is_empty() {
        return Err(tr!(
            "El Client Secret está vacío",
            "The Client Secret is empty",
            "O Client Secret está vazio"
        ));
    }
    Ok(AppCredentials {
        client_id: client_id.into(),
        client_secret: client_secret.into(),
    })
}
