//! Core task. Owns the scene and connects the voice source, the panel and the overlay.

use std::{collections::HashSet, future::pending, path::PathBuf, sync::Arc, time::Duration};

use tokio::{
    sync::{Mutex, mpsc, watch},
    task::JoinHandle,
    time::{Instant, sleep, sleep_until},
};

use crate::{
    capture::capture,
    config::{Badges, Canvas, ConfigStore, Layout, PersonConfig, Row, Theme, VoiceFlag},
    credentials::{self, AppCredentials},
    designs::{DesignKind, DesignStore, SavedDesign},
    i18n::{Language, tr},
    images::{Avatar, ImageStore},
    scene::{BadgeChange, Change, ImageSlot, PanelPerson, Scene},
    voice::{
        SourceError, VoiceEvent, VoiceSource, discord::DiscordSource, simulated::SimulatedSource,
    },
};

const SIMULATION_TIME: Duration = Duration::from_secs(3);
/// How long each sample person speaks.
const SAMPLE_TIME: Duration = Duration::from_millis(1500);
/// Groups the many changes of a drag into a few writes.
const SAVE_DELAY: Duration = Duration::from_millis(500);

/// Where an imported image goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageTarget {
    Person(String, ImageSlot),
    Badge(VoiceFlag),
}

/// Does not implement `Debug`, because it can carry the client secret.
pub enum Command {
    Edit {
        id: String,
        change: Change,
    },
    MovePerson {
        id: String,
        forward: bool,
    },
    /// Only for people who are not in the channel.
    RemovePerson(String),
    SetLayout(Layout),
    SetRow(Row),
    SetTheme(Theme),
    /// The new language is already the current one.
    SetLanguage(Language),
    SetCanvas(Canvas),
    SetFrameRate(u32),
    /// Whether the panel shows the overlay.
    SetPreview(bool),
    /// Sample people, only in the preview.
    SetSamples(bool),
    SelectDesign(DesignKind, Option<String>),
    SaveDesign {
        kind: DesignKind,
        /// Design being edited. Built-in designs are saved as a copy.
        replaces: Option<String>,
        name: String,
        html: String,
    },
    ImportDesign(DesignKind, PathBuf),
    /// A look for one person. Everyone else keeps theirs.
    ImportLookFor {
        person: String,
        path: PathBuf,
    },
    DeleteDesign(String),
    EditBadges(BadgeChange),
    ImportImage {
        target: ImageTarget,
        path: PathBuf,
    },
    SimulateSpeaking(String),
    SetCredentials(AppCredentials),
    Reconnect,
    ShowNotice(String),
    DismissNotice,
    Quit,
    /// Results of background work.
    ImageImported {
        target: ImageTarget,
        result: Result<String, String>,
    },
    SimulationEnded(String),
    CaptureEnded(Result<(), String>),
    AvatarDownloaded {
        file: String,
        result: Result<(), String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Waiting,
    NeedsAction,
    Connected,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub kind: StatusKind,
    pub text: String,
}

/// The text is written every time, so it follows the language.
struct CoreStatus {
    kind: StatusKind,
    text: Box<dyn Fn() -> String + Send + Sync>,
}

impl CoreStatus {
    fn new(kind: StatusKind, text: impl Fn() -> String + Send + Sync + 'static) -> Self {
        Self {
            kind,
            text: Box::new(text),
        }
    }

    fn render(&self) -> Status {
        Status {
            kind: self.kind,
            text: (self.text)(),
        }
    }
}

/// Everything the panel shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelState {
    pub status: Status,
    pub notice: Option<String>,
    pub client_id: Option<String>,
    pub theme: Theme,
    pub language: Language,
    pub layout: Layout,
    pub row: Row,
    pub canvas: Canvas,
    pub frame_rate: u32,
    pub preview: bool,
    pub has_samples: bool,
    pub designs: Vec<SavedDesign>,
    pub set: Option<String>,
    pub scene: Option<String>,
    pub look: Option<String>,
    pub last_saved: Option<SavedDesign>,
    pub badges: Badges,
    pub people: Vec<PanelPerson>,
}

pub struct Core {
    store: ConfigStore,
    images: ImageStore,
    designs: DesignStore,
    scene: Scene,
    simulate: bool,
    status: CoreStatus,
    notice: Option<String>,
    last_saved: Option<SavedDesign>,
    client_id: Option<String>,
    source: Option<RunningSource>,
    save_at: Option<Instant>,
    /// Turns taken by the sample people, while there are any.
    sample_step: Option<usize>,
    next_sample: Option<Instant>,
    /// Avatars being downloaded, or that failed during this session.
    requested_avatars: HashSet<String>,
    http: reqwest::Client,
    /// One browser at a time takes pictures of designs.
    camera: Arc<Mutex<()>>,
    commands: mpsc::UnboundedSender<Command>,
    scene_output: watch::Sender<String>,
    preview_output: watch::Sender<String>,
    panel_output: watch::Sender<PanelState>,
}

struct RunningSource {
    events: mpsc::Receiver<VoiceEvent>,
    task: JoinHandle<Result<(), SourceError>>,
}

impl Drop for RunningSource {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Core {
    pub fn new(
        store: ConfigStore,
        images: ImageStore,
        designs: DesignStore,
        scene: Scene,
        simulate: bool,
        commands: mpsc::UnboundedSender<Command>,
    ) -> Self {
        let status = CoreStatus::new(StatusKind::Waiting, || {
            tr!("Iniciando...", "Starting...", "Iniciando...")
        });
        let panel = PanelState {
            status: status.render(),
            notice: None,
            client_id: None,
            theme: scene.config().theme,
            language: Language::current(),
            layout: scene.config().layout,
            row: scene.config().row,
            canvas: scene.config().canvas,
            frame_rate: scene.config().frame_rate,
            preview: scene.config().preview,
            has_samples: false,
            designs: scene.config().designs.clone(),
            set: scene.config().set.clone(),
            scene: scene.config().scene.clone(),
            look: scene.config().look.clone(),
            last_saved: None,
            badges: scene.config().badges.clone(),
            people: scene.panel_people(),
        };
        Self {
            store,
            images,
            designs,
            simulate,
            status,
            notice: None,
            last_saved: None,
            client_id: None,
            source: None,
            save_at: None,
            sample_step: None,
            next_sample: None,
            requested_avatars: HashSet::new(),
            http: reqwest::Client::new(),
            camera: Arc::default(),
            commands,
            scene_output: watch::channel(scene.to_json()).0,
            preview_output: watch::channel(scene.to_json()).0,
            panel_output: watch::channel(panel).0,
            scene,
        }
    }

    pub fn scene_updates(&self) -> watch::Receiver<String> {
        self.scene_output.subscribe()
    }

    /// The same scene, with the sample people of the panel.
    pub fn preview_updates(&self) -> watch::Receiver<String> {
        self.preview_output.subscribe()
    }

    pub fn panel_updates(&self) -> watch::Receiver<PanelState> {
        self.panel_output.subscribe()
    }

    pub async fn run(mut self, mut commands: mpsc::UnboundedReceiver<Command>) {
        self.start_source();
        for design in self.scene.refresh_designs(&self.designs) {
            self.capture(design);
        }
        loop {
            self.request_avatars();
            self.publish();
            let (save_at, next_sample) = (self.save_at, self.next_sample);
            tokio::select! {
                command = commands.recv() => match command {
                    Some(Command::Quit) | None => break,
                    Some(command) => self.handle(command),
                },
                event = next_event(&mut self.source) => match event {
                    Some(event) => self.handle_voice(&event),
                    None => self.finish_source().await,
                },
                () = wait_until(save_at) => self.save(),
                () = wait_until(next_sample) => self.advance_samples(),
            }
        }
        if self.save_at.is_some() {
            self.save();
        }
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Edit { id, change } => self.edit(&id, change),
            Command::MovePerson { id, forward } => {
                self.scene.move_person(&id, forward);
                self.schedule_save();
            }
            Command::RemovePerson(id) => self.remove_person(&id),
            Command::SetLayout(layout) => {
                self.scene.set_layout(layout);
                self.schedule_save();
            }
            Command::SetRow(row) => {
                self.scene.set_row(row);
                self.schedule_save();
            }
            Command::SetTheme(theme) => {
                self.scene.set_theme(theme);
                self.schedule_save();
            }
            Command::SetLanguage(language) => {
                self.scene.set_language(language);
                self.schedule_save();
                // What went wrong was told in the old language. Trying again tells it in the new one.
                self.notice = None;
                if matches!(self.status.kind, StatusKind::Waiting | StatusKind::Failed) {
                    self.start_source();
                }
            }
            Command::SetCanvas(canvas) => {
                self.scene.set_canvas(canvas);
                self.schedule_save();
            }
            Command::SetFrameRate(rate) => {
                self.scene.set_frame_rate(rate);
                self.schedule_save();
            }
            Command::SetPreview(preview) => {
                self.scene.set_preview(preview);
                self.schedule_save();
            }
            Command::SetSamples(true) => self.advance_samples(),
            Command::SetSamples(false) => (self.sample_step, self.next_sample) = (None, None),
            Command::SelectDesign(kind, id) => {
                self.scene.select_design(kind, id);
                self.schedule_save();
            }
            Command::SaveDesign {
                kind,
                replaces,
                name,
                html,
            } => {
                let saved = self.designs.save(kind, &name, &html);
                self.add_design(saved, replaces.as_deref());
            }
            Command::ImportDesign(kind, path) => {
                let saved = self.designs.import(kind, &path);
                self.add_design(saved, None);
            }
            Command::ImportLookFor { person, path } => {
                match self.designs.import(DesignKind::Look, &path) {
                    Ok(design) => {
                        self.notice = None;
                        self.capture(design.clone());
                        self.scene.save_look_for(design, &person);
                        self.schedule_save();
                    }
                    Err(reason) => self.notice = Some(reason),
                }
            }
            Command::DeleteDesign(id) => {
                if self.scene.remove_design(&id) {
                    self.designs.delete(&id);
                    self.schedule_save();
                }
            }
            Command::EditBadges(change) => self.edit_badges(change),
            Command::ImportImage { target, path } => {
                let images = self.images.clone();
                let commands = self.commands.clone();
                tokio::task::spawn_blocking(move || {
                    let result = images.import(&path);
                    let _ = commands.send(Command::ImageImported { target, result });
                });
            }
            Command::ImageImported { target, result } => match result {
                Ok(file) => {
                    self.notice = None;
                    match target {
                        ImageTarget::Person(id, slot) => {
                            self.edit(&id, Change::Image(slot, Some(file)));
                        }
                        ImageTarget::Badge(flag) => {
                            self.edit_badges(BadgeChange::Image(flag, file));
                        }
                    }
                }
                Err(reason) => self.notice = Some(reason),
            },
            Command::SimulateSpeaking(id) => {
                self.scene.start_simulation(&id);
                let commands = self.commands.clone();
                tokio::spawn(async move {
                    sleep(SIMULATION_TIME).await;
                    let _ = commands.send(Command::SimulationEnded(id));
                });
            }
            Command::SimulationEnded(id) => self.scene.stop_simulation(&id),
            Command::CaptureEnded(result) => {
                if let Err(error) = result {
                    eprintln!("Could not take a picture of a design: {error}");
                }
                self.scene.refresh_designs(&self.designs);
            }
            Command::AvatarDownloaded { file, result } => match result {
                Ok(()) => {
                    self.requested_avatars.remove(&file);
                    self.scene.set_cached_avatars(self.images.cached_avatars());
                }
                Err(reason) => self.notice = Some(reason),
            },
            Command::SetCredentials(app) => {
                match credentials::clear_tokens().and_then(|()| credentials::save_app(&app)) {
                    Ok(()) => self.start_source(),
                    Err(error) => {
                        self.notice = Some(tr!(
                            "No se pudieron guardar las credenciales: {error}",
                            "Could not save the credentials: {error}",
                            "Não foi possível salvar as credenciais: {error}"
                        ));
                    }
                }
            }
            Command::Reconnect => self.start_source(),
            Command::ShowNotice(text) => self.notice = Some(text),
            Command::DismissNotice => self.notice = None,
            Command::Quit => {}
        }
    }

    fn advance_samples(&mut self) {
        self.sample_step = Some(self.sample_step.map_or(0, |step| step.wrapping_add(1)));
        self.next_sample = Some(Instant::now() + SAMPLE_TIME);
    }

    fn add_design(&mut self, saved: Result<SavedDesign, String>, replaces: Option<&str>) {
        match saved {
            Ok(design) => {
                self.notice = None;
                self.last_saved = Some(design.clone());
                self.capture(design.clone());
                if let Some(old) = self.scene.save_design(design, replaces) {
                    self.designs.delete(&old);
                }
                self.schedule_save();
            }
            Err(reason) => self.notice = Some(reason),
        }
    }

    /// Takes pictures of a design in the background.
    fn capture(&self, design: SavedDesign) {
        let store = self.designs.clone();
        let port = self.scene.config().port;
        let camera = self.camera.clone();
        let commands = self.commands.clone();
        tokio::spawn(async move {
            let _turn = camera.lock().await;
            let result = capture(store, design, port).await;
            let _ = commands.send(Command::CaptureEnded(result));
        });
    }

    fn edit_badges(&mut self, change: BadgeChange) {
        let badges = &self.scene.config().badges;
        let old_images = [badges.muted.image.clone(), badges.deafened.image.clone()];
        self.scene.edit_badges(change);
        self.schedule_save();
        self.delete_unused_images(old_images);
    }

    fn delete_unused_images(&self, files: impl IntoIterator<Item = Option<String>>) {
        for file in files.into_iter().flatten() {
            if !self.scene.uses_custom_image(&file) {
                self.images.delete_custom(&file);
            }
        }
    }

    fn edit(&mut self, id: &str, change: Change) {
        if matches!(change, Change::Source(_)) {
            // Choosing the avatar again retries a failed download.
            self.requested_avatars.clear();
        }
        let old_images = self.scene.config().people.get(id).map(PersonConfig::images);
        if !self.scene.edit(id, change) {
            return;
        }
        self.schedule_save();
        self.delete_unused_images(old_images.into_iter().flatten());
    }

    fn remove_person(&mut self, id: &str) {
        let Some(person) = self.scene.remove_person(id) else {
            return;
        };
        if let Some(avatar) = Avatar::new(id, person.avatar.as_deref()) {
            self.images.delete_avatar(&avatar.file);
            self.requested_avatars.remove(&avatar.file);
            self.scene.set_cached_avatars(self.images.cached_avatars());
        }
        self.delete_unused_images(person.images());
        self.schedule_save();
    }

    fn handle_voice(&mut self, event: &VoiceEvent) {
        match event {
            VoiceEvent::Connected { user } => {
                let user = user.clone();
                self.set_status(StatusKind::Connected, move || {
                    tr!(
                        "Conectado como {user}",
                        "Connected as {user}",
                        "Conectado como {user}"
                    )
                });
            }
            VoiceEvent::AuthorizationRequired => {
                self.set_status(StatusKind::NeedsAction, || {
                    tr!(
                        "Acepta la autorización en Discord",
                        "Accept the authorization in Discord",
                        "Aceite a autorização no Discord"
                    )
                });
            }
            VoiceEvent::Disconnected { reason } => {
                let reason = reason.clone();
                self.set_status(StatusKind::Waiting, move || {
                    tr!(
                        "{reason}. Reintentando...",
                        "{reason}. Trying again...",
                        "{reason}. Tentando de novo..."
                    )
                });
            }
            VoiceEvent::ChannelChanged { channel, .. } => {
                let name = channel.as_ref().map(|channel| channel.name.clone());
                self.set_status(StatusKind::Connected, move || match &name {
                    Some(name) => tr!("En {name}", "In {name}", "Em {name}"),
                    None => tr!(
                        "Conectado. No estás en un canal de voz",
                        "Connected. You are not in a voice channel",
                        "Conectado. Você não está em um canal de voz"
                    ),
                });
            }
            _ => {}
        }
        if self.scene.apply(event) {
            self.schedule_save();
        }
    }

    /// Replaces any running source.
    fn start_source(&mut self) {
        self.stop_source();
        let source: Box<dyn VoiceSource> = if self.simulate {
            Box::new(SimulatedSource)
        } else {
            match credentials::load_app() {
                Ok(Some(app)) => {
                    self.client_id = Some(app.client_id.clone());
                    Box::new(DiscordSource::new(app))
                }
                Ok(None) => {
                    self.set_status(StatusKind::NeedsAction, || {
                        tr!(
                            "Falta conectar tu app de Discord",
                            "Your Discord app is not connected yet",
                            "Falta conectar seu app do Discord"
                        )
                    });
                    return;
                }
                Err(error) => {
                    self.set_status(StatusKind::Failed, move || {
                        tr!(
                            "Error en el Administrador de credenciales: {error}",
                            "Error in Credential Manager: {error}",
                            "Erro no Gerenciador de Credenciais: {error}"
                        )
                    });
                    return;
                }
            }
        };
        self.set_status(StatusKind::Waiting, || {
            tr!(
                "Conectando con Discord...",
                "Connecting to Discord...",
                "Conectando ao Discord..."
            )
        });
        let (sender, events) = mpsc::channel(256);
        self.source = Some(RunningSource {
            events,
            task: tokio::spawn(source.run(sender)),
        });
    }

    fn stop_source(&mut self) {
        self.source = None;
        self.scene.apply(&VoiceEvent::Disconnected {
            reason: String::new(),
        });
    }

    /// The source only ends by itself after a fatal error.
    async fn finish_source(&mut self) {
        let reason = match &mut self.source {
            Some(source) => match (&mut source.task).await {
                Ok(Err(error)) => error.to_string(),
                _ => tr!(
                    "La conexión con Discord se detuvo",
                    "The connection with Discord stopped",
                    "A conexão com o Discord parou"
                ),
            },
            None => return,
        };
        self.stop_source();
        self.set_status(StatusKind::Failed, move || reason.clone());
    }

    fn request_avatars(&mut self) {
        for avatar in self.scene.missing_avatars() {
            if self.requested_avatars.insert(avatar.file.clone()) {
                tokio::spawn(download(
                    self.images.clone(),
                    self.http.clone(),
                    avatar,
                    self.commands.clone(),
                ));
            }
        }
    }

    fn set_status(&mut self, kind: StatusKind, text: impl Fn() -> String + Send + Sync + 'static) {
        self.status = CoreStatus::new(kind, text);
    }

    fn schedule_save(&mut self) {
        self.save_at
            .get_or_insert_with(|| Instant::now() + SAVE_DELAY);
    }

    fn save(&mut self) {
        self.save_at = None;
        if let Err(error) = self.store.save(self.scene.config()) {
            self.notice = Some(tr!(
                "No se pudo guardar la configuración: {error}",
                "Could not save the settings: {error}",
                "Não foi possível salvar as configurações: {error}"
            ));
        }
    }

    /// Notifies the overlay and the panel only when something visible changed.
    fn publish(&self) {
        let scene = self.scene.to_json();
        let preview = self
            .sample_step
            .map_or_else(|| scene.clone(), |step| self.scene.sample_json(step));
        send_if_different(&self.scene_output, scene);
        send_if_different(&self.preview_output, preview);
        let state = PanelState {
            status: self.status.render(),
            notice: self.notice.clone(),
            client_id: self.client_id.clone(),
            theme: self.scene.config().theme,
            language: Language::current(),
            layout: self.scene.config().layout,
            row: self.scene.config().row,
            canvas: self.scene.config().canvas,
            frame_rate: self.scene.config().frame_rate,
            preview: self.scene.config().preview,
            has_samples: self.sample_step.is_some(),
            designs: self.scene.config().designs.clone(),
            set: self.scene.config().set.clone(),
            scene: self.scene.config().scene.clone(),
            look: self.scene.config().look.clone(),
            last_saved: self.last_saved.clone(),
            badges: self.scene.config().badges.clone(),
            people: self.scene.panel_people(),
        };
        send_if_different(&self.panel_output, state);
    }
}

async fn download(
    images: ImageStore,
    http: reqwest::Client,
    avatar: Avatar,
    commands: mpsc::UnboundedSender<Command>,
) {
    let result = images.download_avatar(&http, &avatar).await;
    let _ = commands.send(Command::AvatarDownloaded {
        file: avatar.file,
        result,
    });
}

async fn next_event(source: &mut Option<RunningSource>) -> Option<VoiceEvent> {
    match source {
        Some(source) => source.events.recv().await,
        None => pending().await,
    }
}

async fn wait_until(instant: Option<Instant>) {
    match instant {
        Some(instant) => sleep_until(instant).await,
        None => pending().await,
    }
}

fn send_if_different<T: PartialEq>(sender: &watch::Sender<T>, value: T) {
    sender.send_if_modified(|current| {
        let changed = *current != value;
        *current = value;
        changed
    });
}
