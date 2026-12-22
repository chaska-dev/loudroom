//! Updates from the releases on GitHub. The whole app is one file, so an update replaces that
//! file where it is: nothing else is installed and nothing piles up.

use std::{
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use reqwest::{Client, StatusCode, header};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::{io::AsyncWriteExt, sync::watch};

use crate::i18n::tr;

/// Passed to the new version, so it waits for the old one to close.
pub const UPDATED_ARGUMENT: &str = "--updated";

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
/// Set while compiling to try an update against a local server.
const TEST_URL: Option<&str> = option_env!("LOUDROOM_TEST_UPDATE_URL");
const ASSET_NAME: &str = "loudroom.exe";
const MAX_DOWNLOAD_BYTES: u64 = 200 * 1024 * 1024;
const MAX_TITLE_CHARS: usize = 80;
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// Title of the release on GitHub.
    pub title: String,
    pub size: u64,
    url: String,
    sha256: String,
}

impl Release {
    pub fn page(&self) -> String {
        format!("{REPOSITORY}/releases/tag/v{}", self.version)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateStatus {
    #[default]
    Unchecked,
    Checking,
    UpToDate,
    Available,
    /// Percentage already downloaded.
    Downloading(u8),
    /// The file is already the new one. This process still runs the old one.
    Installed,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateState {
    pub status: UpdateStatus,
    /// Only set if it is newer than this version.
    pub release: Option<Release>,
}

impl UpdateState {
    fn is_busy(&self) -> bool {
        matches!(
            self.status,
            UpdateStatus::Checking | UpdateStatus::Downloading(_) | UpdateStatus::Installed
        )
    }
}

#[derive(Clone)]
pub struct Updater {
    http: Client,
    executable: Arc<PathBuf>,
    state: watch::Sender<UpdateState>,
    restart: Arc<AtomicBool>,
}

impl Updater {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let http = Client::builder()
            .user_agent(concat!("loudroom/", env!("CARGO_PKG_VERSION")))
            .https_only(TEST_URL.is_none())
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            http,
            executable: Arc::new(env::current_exe()?),
            state: watch::Sender::default(),
            restart: Arc::default(),
        })
    }

    pub fn updates(&self) -> watch::Receiver<UpdateState> {
        self.state.subscribe()
    }

    /// Checks from time to time. Without internet it says nothing, because nobody asked.
    pub async fn check_periodically(self) {
        let mut interval = tokio::time::interval(CHECK_INTERVAL);
        loop {
            interval.tick().await;
            let before = self.state.borrow().clone();
            if !self.begin(UpdateStatus::Checking) {
                continue;
            }
            match self.find_release().await {
                Ok(release) => self.show_release(release),
                Err(_) => drop(self.state.send_replace(before)),
            }
        }
    }

    pub async fn check(self) {
        if !self.begin(UpdateStatus::Checking) {
            return;
        }
        match self.find_release().await {
            Ok(release) => self.show_release(release),
            Err(error) => self.set_status(UpdateStatus::Failed(error)),
        }
    }

    /// Downloads the new version and puts it in the place of this one.
    pub async fn install(self) {
        if !self.begin(UpdateStatus::Downloading(0)) {
            return;
        }
        // The one on screen may be hours old.
        let release = match self.find_release().await {
            Ok(Some(release)) => release,
            Ok(None) => return self.show_release(None),
            Err(error) => return self.set_status(UpdateStatus::Failed(error)),
        };
        self.state
            .send_modify(|state| state.release = Some(release.clone()));
        let new = with_suffix(&self.executable, ".new");
        let result = match self.download(&release, &new).await {
            Ok(()) => replace(&self.executable, &new).map_err(|error| describe_write(&error)),
            Err(error) => Err(error),
        };
        self.set_status(match result {
            Ok(()) => UpdateStatus::Installed,
            Err(error) => {
                let _ = fs::remove_file(&new);
                UpdateStatus::Failed(error)
            }
        });
    }

    /// Errors keep the language they were told in. This also shows the rest in the new one.
    pub fn forget_error(&self) {
        self.state.send_modify(|state| {
            if matches!(state.status, UpdateStatus::Failed(_)) {
                state.status = if state.release.is_some() {
                    UpdateStatus::Available
                } else {
                    UpdateStatus::Unchecked
                };
            }
        });
    }

    pub fn request_restart(&self) {
        self.restart.store(true, Ordering::Relaxed);
    }

    /// Opens the new version, if a restart was requested. Call it right before closing.
    pub fn restart(&self, arguments: &[&str]) -> io::Result<()> {
        if self.restart.load(Ordering::Relaxed) {
            process::Command::new(&*self.executable)
                .arg(UPDATED_ARGUMENT)
                .args(arguments)
                .spawn()?;
        }
        Ok(())
    }

    /// False if something is already in progress.
    fn begin(&self, status: UpdateStatus) -> bool {
        self.state.send_if_modified(|state| {
            let is_free = !state.is_busy();
            if is_free {
                state.status = status;
            }
            is_free
        })
    }

    fn set_status(&self, status: UpdateStatus) {
        self.state.send_modify(|state| state.status = status);
    }

    fn show_release(&self, release: Option<Release>) {
        self.state.send_replace(UpdateState {
            status: if release.is_some() {
                UpdateStatus::Available
            } else {
                UpdateStatus::UpToDate
            },
            release,
        });
    }

    async fn find_release(&self) -> Result<Option<Release>, String> {
        let url = TEST_URL.map_or_else(latest_release_url, Into::into);
        let response = self
            .http
            .get(url)
            .header(header::ACCEPT, "application/vnd.github+json")
            .send()
            .await
            .map_err(|_| {
                tr!(
                    "No se pudo conectar con GitHub. Revisa tu internet.",
                    "Could not connect to GitHub. Check your internet.",
                    "Não foi possível conectar ao GitHub. Verifique sua internet."
                )
            })?;
        match response.status() {
            StatusCode::OK => {}
            StatusCode::NOT_FOUND => {
                return Err(tr!(
                    "Todavía no hay versiones publicadas en GitHub.",
                    "There are no versions published on GitHub yet.",
                    "Ainda não há versões publicadas no GitHub."
                ));
            }
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
                return Err(tr!(
                    "GitHub recibió demasiadas consultas. Prueba en una hora.",
                    "GitHub got too many requests. Try again in an hour.",
                    "O GitHub recebeu consultas demais. Tente em uma hora."
                ));
            }
            status => {
                return Err(tr!(
                    "GitHub respondió con un error ({status}).",
                    "GitHub answered with an error ({status}).",
                    "O GitHub respondeu com um erro ({status})."
                ));
            }
        }
        let body = response.bytes().await.map_err(|_| {
            tr!(
                "Se cortó la conexión con GitHub.",
                "The connection with GitHub was lost.",
                "A conexão com o GitHub caiu."
            )
        })?;
        newer_release(&body, env!("CARGO_PKG_VERSION"))
    }

    async fn download(&self, release: &Release, target: &Path) -> Result<(), String> {
        let lost = |_| {
            tr!(
                "Se cortó la descarga. Prueba otra vez.",
                "The download was cut off. Try again.",
                "O download foi interrompido. Tente de novo."
            )
        };
        let mut response = self
            .http
            .get(&release.url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(lost)?;
        let mut file = tokio::fs::File::create(target)
            .await
            .map_err(|error| describe_write(&error))?;
        let mut hash = Sha256::new();
        let mut received = 0;
        while let Some(chunk) = response.chunk().await.map_err(lost)? {
            received += chunk.len() as u64;
            if received > release.size {
                break;
            }
            hash.update(&chunk);
            file.write_all(&chunk)
                .await
                .map_err(|error| describe_write(&error))?;
            let status = UpdateStatus::Downloading((received * 100 / release.size) as u8);
            self.state.send_if_modified(|state| {
                let is_new = state.status != status;
                state.status = status;
                is_new
            });
        }
        file.sync_all()
            .await
            .map_err(|error| describe_write(&error))?;
        if received != release.size || to_hex(&hash.finalize()) != release.sha256 {
            return Err(tr!(
                "La descarga llegó dañada. Prueba otra vez.",
                "The download arrived damaged. Try again.",
                "O download chegou danificado. Tente de novo."
            ));
        }
        Ok(())
    }
}

/// Waits until the version that opened this one has closed and freed its port.
pub fn wait_for_old_version() {
    let Ok(executable) = env::current_exe() else {
        return;
    };
    let old = with_suffix(&executable, ".old");
    let start = Instant::now();
    // Windows does not delete a program while it runs.
    while old.exists() && fs::remove_file(&old).is_err() && start.elapsed() < CLOSE_TIMEOUT {
        thread::sleep(Duration::from_millis(100));
    }
}

/// Deletes what an earlier update may have left next to the app.
pub fn remove_leftovers() {
    if let Ok(executable) = env::current_exe() {
        for suffix in [".old", ".new"] {
            let _ = fs::remove_file(with_suffix(&executable, suffix));
        }
    }
}

fn latest_release_url() -> String {
    let path = REPOSITORY.trim_start_matches("https://github.com/");
    format!("https://api.github.com/repos/{path}/releases/latest")
}

/// Reads the answer from GitHub. Returns `None` if `current` is already the latest.
fn newer_release(body: &[u8], current: &str) -> Result<Option<Release>, String> {
    #[derive(Deserialize)]
    struct Latest {
        tag_name: String,
        name: Option<String>,
        assets: Vec<Asset>,
    }

    #[derive(Deserialize)]
    struct Asset {
        name: String,
        size: u64,
        digest: Option<String>,
        browser_download_url: String,
    }

    fn unreadable<E>(_: E) -> String {
        tr!(
            "No se entendió la respuesta de GitHub.",
            "The answer from GitHub makes no sense.",
            "Não foi possível entender a resposta do GitHub."
        )
    }

    let latest: Latest = serde_json::from_slice(body).map_err(unreadable)?;
    let version = latest.tag_name.trim_start_matches('v');
    let version = Version::parse(version).map_err(unreadable)?;
    if Version::parse(current).is_ok_and(|current| version <= current) {
        return Ok(None);
    }
    let asset = latest
        .assets
        .into_iter()
        .find(|asset| asset.name == ASSET_NAME)
        .ok_or_else(|| {
            tr!(
                "La versión nueva no trae el programa.",
                "The new version does not include the program.",
                "A versão nova não traz o programa."
            )
        })?;
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .ok_or_else(|| {
            tr!(
                "La versión nueva no se puede comprobar.",
                "The new version cannot be verified.",
                "Não é possível verificar a versão nova."
            )
        })?
        .to_ascii_lowercase();
    if !(1..=MAX_DOWNLOAD_BYTES).contains(&asset.size) {
        return Err(tr!(
            "La versión nueva tiene un tamaño inesperado.",
            "The new version has an unexpected size.",
            "A versão nova tem um tamanho inesperado."
        ));
    }
    let title = latest.name.unwrap_or_default();
    let title: String = title.trim().chars().take(MAX_TITLE_CHARS).collect();
    Ok(Some(Release {
        title: if title.is_empty() {
            format!("Loudroom {version}")
        } else {
            title
        },
        version,
        size: asset.size,
        url: asset.browser_download_url,
        sha256,
    }))
}

/// Windows lets a running program be renamed, but not overwritten.
fn replace(executable: &Path, new: &Path) -> io::Result<()> {
    let old = with_suffix(executable, ".old");
    fs::rename(executable, &old)?;
    fs::rename(new, executable).inspect_err(|_| {
        let _ = fs::rename(&old, executable);
    })
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(suffix);
    name.into()
}

fn describe_write(error: &io::Error) -> String {
    if error.kind() == io::ErrorKind::PermissionDenied {
        tr!(
            "Windows no deja escribir en la carpeta de la app. Muévela a otra, por ejemplo Documentos.",
            "Windows does not allow writing in the folder of the app. Move it to another, such as Documents.",
            "O Windows não deixa gravar na pasta do app. Mova-o para outra, por exemplo Documentos."
        )
    } else {
        tr!(
            "No se pudo guardar la versión nueva: {error}",
            "Could not save the new version: {error}",
            "Não foi possível salvar a versão nova: {error}"
        )
    }
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, asset: &str, digest: &str) -> String {
        format!(
            r#"{{"tag_name":"{tag}","name":"Título","assets":[{{"name":"{asset}","size":5,
            "digest":{digest},"browser_download_url":"https://example.com/a"}}]}}"#
        )
    }

    #[test]
    fn offers_only_newer_versions() {
        let find = |tag| {
            let body = answer(tag, ASSET_NAME, r#""sha256:AB""#);
            newer_release(body.as_bytes(), "0.9.0").unwrap()
        };
        assert_eq!(find("v0.9.0"), None);
        assert_eq!(find("v0.8.9"), None);
        let release = find("v0.10.0").unwrap();
        assert_eq!(release.title, "Título");
        assert_eq!(release.sha256, "ab");
        assert!(release.page().ends_with("/loudroom/releases/tag/v0.10.0"));
    }

    #[test]
    fn rejects_releases_it_cannot_verify() {
        for body in [
            answer("v2.0.0", ASSET_NAME, "null"),
            answer("v2.0.0", "other.zip", r#""sha256:ab""#),
            answer("latest", ASSET_NAME, r#""sha256:ab""#),
            "<html>".into(),
        ] {
            assert!(newer_release(body.as_bytes(), "1.0.0").is_err(), "{body}");
        }
    }

    #[test]
    fn replaces_the_program_or_leaves_it_as_it_was() {
        let directory = env::temp_dir().join(format!("loudroom-update-{}", process::id()));
        fs::create_dir_all(&directory).unwrap();
        let executable = directory.join("loudroom.exe");
        let new = with_suffix(&executable, ".new");
        fs::write(&executable, "1").unwrap();

        assert!(replace(&executable, &new).is_err());
        assert_eq!(fs::read(&executable).unwrap(), b"1");

        for version in ["2", "3"] {
            fs::write(&new, version).unwrap();
            replace(&executable, &new).unwrap();
            assert_eq!(fs::read(&executable).unwrap(), version.as_bytes());
        }
        // Only the previous version stays, until the next start.
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
        fs::remove_dir_all(directory).unwrap();
    }
}
