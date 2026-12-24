//! User settings stored as JSON in the app data directory.

use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    color::Rgb,
    designs::{self, DesignKind, IMAGE_LOOK, SavedDesign},
    i18n::{Language, tr},
    options::Values,
    voice::simulated,
};

const DATA_DIR_VARIABLE: &str = "LOUDROOM_DATA_DIR";
const DATA_DIR_NAME: &str = "loudroom";
/// Name used before the app was called Loudroom.
const OLD_DATA_DIR_NAME: &str = "discordgif";
const FILE_NAME: &str = "config.json";
const DEFAULT_PORT: u16 = 8573;

pub const DEFAULT_SIZE: u32 = 200;
const SIZE_RANGE: (u32, u32) = (40, 2000);
const BADGE_SIZE_RANGE: (u32, u32) = (10, 100);
const MAX_BADGE_CHARS: usize = 12;
const CANVAS_RANGE: (u32, u32) = (320, 7680);
const ROW_GAP_RANGE: (i32, i32) = (-200, 400);
/// Frames per second. The last one means the rate of the screen or of OBS.
pub const FRAME_RATES: [u32; 3] = [24, 30, 60];
const DEFAULT_FRAME_RATE: u32 = 30;
const ROW_MARGIN_RANGE: (i32, i32) = (-1000, 600);
/// Since version 1, people show their Discord avatar unless something else is chosen.
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Missing in files older than version 1.
    #[serde(default)]
    pub version: u32,
    pub port: u16,
    pub theme: Theme,
    /// `None` follows the language of Windows.
    pub language: Option<Language>,
    pub layout: Layout,
    pub row: Row,
    pub canvas: Canvas,
    /// How often the overlay is drawn. One of `FRAME_RATES`.
    pub frame_rate: u32,
    /// The panel shows the overlay. Without it, only the settings are there.
    pub preview: bool,
    /// ID of the set in use. While there is one, it replaces the scene and every look.
    pub set: Option<String>,
    /// ID of the scene in use, saved or built in.
    #[serde(alias = "active_mask")]
    pub scene: Option<String>,
    /// ID of the look of everyone without their own. `None` shows their images.
    pub look: Option<String>,
    #[serde(alias = "masks")]
    pub designs: Vec<SavedDesign>,
    pub badges: Badges,
    /// Known people by user ID, remembered between sessions.
    pub people: BTreeMap<String, PersonConfig>,
}

/// Colors of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Black,
    Light,
    Reddish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Automatic row, placed as `Row` says.
    Row,
    /// Everyone at their own position.
    Free,
}

/// How the automatic row is placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    pub horizontal: Align,
    pub vertical: Align,
    /// A column instead of a row.
    pub is_column: bool,
    pub reversed: bool,
    /// Pixels between people. Negative values overlap them.
    pub gap: i32,
    /// Pixels between the people and the edges of the canvas. Negative values cut them.
    pub margin: i32,
}

/// Side of the canvas, from left to right or from top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Start,
    Center,
    End,
}

/// Size of the OBS scene, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonConfig {
    pub name: String,
    /// Discord avatar hash.
    pub avatar: Option<String>,
    /// Given when they appear for the first time.
    pub hue: u16,
    /// Exact color chosen by the user, instead of the one of `hue`.
    pub paint: Option<Rgb>,
    pub source: ImageSource,
    /// ID of their own look, or `IMAGE_LOOK`. `None` follows everyone else.
    pub look: Option<String>,
    /// File names inside the custom images directory.
    pub idle_image: Option<String>,
    pub speaking_image: Option<String>,
    /// Without these, their usual image is shown with an icon.
    pub muted_image: Option<String>,
    pub deafened_image: Option<String>,
    /// What was changed in each look, by its ID.
    pub options: BTreeMap<String, Values>,
    pub jump: bool,
    pub color: bool,
    pub mirror: bool,
    pub hidden: bool,
    pub order: u32,
    /// Top left corner in the free layout. `None` until the person is dragged.
    pub place: Option<Place>,
    pub size: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageSource {
    Base,
    Avatar,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub x: i32,
    pub y: i32,
}

/// What appears over people who are muted or deafened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Badges {
    pub muted: Badge,
    pub deafened: Badge,
    pub corner: Corner,
    /// Percentage of the size of the person.
    pub size: u32,
}

/// The text and the image are kept while another kind is in use.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Badge {
    pub kind: BadgeKind,
    pub text: String,
    /// File name inside the custom images directory.
    pub image: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BadgeKind {
    Hidden,
    #[default]
    Icon,
    Text,
    Image,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceFlag {
    Muted,
    Deafened,
}

impl Badges {
    pub fn get(&self, flag: VoiceFlag) -> &Badge {
        match flag {
            VoiceFlag::Muted => &self.muted,
            VoiceFlag::Deafened => &self.deafened,
        }
    }

    pub fn get_mut(&mut self, flag: VoiceFlag) -> &mut Badge {
        match flag {
            VoiceFlag::Muted => &mut self.muted,
            VoiceFlag::Deafened => &mut self.deafened,
        }
    }

    pub fn normalize(&mut self) {
        self.size = self.size.clamp(BADGE_SIZE_RANGE.0, BADGE_SIZE_RANGE.1);
        for badge in [&mut self.muted, &mut self.deafened] {
            badge.text = badge.text.chars().take(MAX_BADGE_CHARS).collect();
        }
    }
}

impl Default for Badges {
    fn default() -> Self {
        let with_text = |text: &str| Badge {
            text: text.into(),
            ..Badge::default()
        };
        Self {
            muted: with_text("🔇"),
            deafened: with_text("🙉"),
            corner: Corner::BottomRight,
            size: 32,
        }
    }
}

impl Default for Row {
    fn default() -> Self {
        Self {
            horizontal: Align::Center,
            vertical: Align::End,
            is_column: false,
            reversed: false,
            gap: 0,
            margin: 16,
        }
    }
}

impl Row {
    pub fn clamped(self) -> Self {
        Self {
            gap: self.gap.clamp(ROW_GAP_RANGE.0, ROW_GAP_RANGE.1),
            margin: self.margin.clamp(ROW_MARGIN_RANGE.0, ROW_MARGIN_RANGE.1),
            ..self
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: VERSION,
            port: DEFAULT_PORT,
            theme: Theme::default(),
            language: None,
            layout: Layout::Row,
            row: Row::default(),
            canvas: Canvas {
                width: 1920,
                height: 1080,
            },
            frame_rate: DEFAULT_FRAME_RATE,
            preview: true,
            set: None,
            scene: None,
            look: None,
            designs: Vec::new(),
            badges: Badges::default(),
            people: BTreeMap::new(),
        }
    }
}

impl Default for PersonConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            avatar: None,
            hue: 0,
            paint: None,
            source: ImageSource::Avatar,
            look: None,
            idle_image: None,
            speaking_image: None,
            muted_image: None,
            deafened_image: None,
            options: BTreeMap::new(),
            jump: true,
            color: true,
            mirror: false,
            hidden: false,
            order: 0,
            place: None,
            size: DEFAULT_SIZE,
        }
    }
}

impl PersonConfig {
    pub fn tint(&self) -> Rgb {
        self.paint.unwrap_or_else(|| Rgb::from_hue(self.hue))
    }

    pub fn images(&self) -> [Option<String>; 4] {
        [
            &self.idle_image,
            &self.speaking_image,
            &self.muted_image,
            &self.deafened_image,
        ]
        .map(Clone::clone)
    }
}

impl Config {
    /// Fixes values edited by hand or written by an older version.
    pub fn normalize(&mut self) {
        self.canvas = self.canvas.clamped();
        if !FRAME_RATES.contains(&self.frame_rate) {
            self.frame_rate = DEFAULT_FRAME_RATE;
        }
        self.row = self.row.clamped();
        self.badges.normalize();
        if self.version < 1 {
            let people = std::mem::take(&mut self.people);
            self.people = people
                .into_iter()
                .map(|(id, person)| (rename_simulated(id), person))
                .collect();
        }
        for person in self.people.values_mut() {
            person.hue %= 360;
            person.size = clamp_size(person.size);
            // The base image was the default, so nobody chose it on purpose.
            if self.version < 1 && person.source == ImageSource::Base {
                person.source = ImageSource::Avatar;
            }
        }
        self.version = VERSION;
        self.set_order(&self.ordered_ids());
        if self.scene.as_deref() == Some("lumas") {
            // It was a scene before looks existed.
            self.scene = None;
            self.look = Some("luma".into());
        }
        self.set = self
            .set
            .take()
            .filter(|id| self.has_design(DesignKind::Set, id));
        self.scene = self
            .scene
            .take()
            .filter(|id| self.has_design(DesignKind::Scene, id));
        self.look = self
            .look
            .take()
            .filter(|id| self.has_design(DesignKind::Look, id));
        let mut people = std::mem::take(&mut self.people);
        for person in people.values_mut() {
            person.look = person.look.take().filter(|id| self.is_person_look(id));
        }
        self.people = people;
    }

    pub fn has_design(&self, kind: DesignKind, id: &str) -> bool {
        designs::built_in(id).is_some_and(|design| design.kind == kind)
            || self
                .designs
                .iter()
                .any(|design| design.kind == kind && design.id == id)
    }

    pub fn is_person_look(&self, id: &str) -> bool {
        id == IMAGE_LOOK || self.has_design(DesignKind::Look, id)
    }

    pub fn ordered_ids(&self) -> Vec<String> {
        let mut people: Vec<_> = self.people.iter().collect();
        people.sort_by_key(|(_, person)| person.order);
        people.into_iter().map(|(id, _)| id.clone()).collect()
    }

    pub fn set_order(&mut self, ids: &[String]) {
        for (order, id) in (0..).zip(ids) {
            if let Some(person) = self.people.get_mut(id) {
                person.order = order;
            }
        }
    }
}

impl Canvas {
    pub fn clamped(self) -> Self {
        Self {
            width: self.width.clamp(CANVAS_RANGE.0, CANVAS_RANGE.1),
            height: self.height.clamp(CANVAS_RANGE.0, CANVAS_RANGE.1),
        }
    }
}

/// Simulated people got IDs like the ones of Discord in version 1, so they have an avatar.
fn rename_simulated(id: String) -> String {
    id.strip_prefix("sim-")
        .and_then(|number| number.parse().ok())
        .map(simulated::person_id)
        .unwrap_or(id)
}

pub fn clamp_size(size: u32) -> u32 {
    size.clamp(SIZE_RANGE.0, SIZE_RANGE.1)
}

pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(directory: &Path) -> Self {
        Self {
            path: directory.join(FILE_NAME),
        }
    }

    /// An invalid file is reported instead of replaced, so no settings are lost.
    pub fn load(&self) -> io::Result<Config> {
        let mut config: Config = match fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    tr!(
                        "{} no es válido: {error}",
                        "{} is not valid: {error}",
                        "{} não é válido: {error}",
                        self.path.display()
                    ),
                )
            })?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Config::default(),
            Err(error) => return Err(error),
        };
        config.normalize();
        Ok(config)
    }

    /// Writes to a temporary file first, so a crash never leaves a partial config.
    pub fn save(&self, config: &Config) -> io::Result<()> {
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(config)?)?;
        fs::rename(temporary, &self.path)
    }
}

pub fn data_directory() -> io::Result<PathBuf> {
    if let Some(directory) = env::var_os(DATA_DIR_VARIABLE) {
        return Ok(directory.into());
    }
    let parent = env::var_os("APPDATA").ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            tr!(
                "Falta la variable APPDATA",
                "The APPDATA variable is missing",
                "Falta a variável APPDATA"
            ),
        )
    })?;
    Ok(find_directory(Path::new(&parent)))
}

/// Prefers the current name. Data with the old name stays in use until it is renamed.
fn find_directory(parent: &Path) -> PathBuf {
    let current = parent.join(DATA_DIR_NAME);
    let old = parent.join(OLD_DATA_DIR_NAME);
    if !current.exists() && old.is_dir() {
        old
    } else {
        current
    }
}

/// Gives the data the current name and returns where it is now. Call it only when no other
/// copy of the app is running. If it fails, the old directory keeps working.
pub fn rename_old_directory(directory: PathBuf) -> PathBuf {
    if !directory.ends_with(OLD_DATA_DIR_NAME) || env::var_os(DATA_DIR_VARIABLE).is_some() {
        return directory;
    }
    let current = directory.with_file_name(DATA_DIR_NAME);
    match fs::rename(&directory, &current) {
        Ok(()) => current,
        Err(_) => directory,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_data_of_the_old_name() {
        let parent = env::temp_dir().join(format!("loudroom-rename-{}", std::process::id()));
        let current = parent.join(DATA_DIR_NAME);
        fs::create_dir_all(&parent).unwrap();
        assert_eq!(find_directory(&parent), current);

        let old = parent.join(OLD_DATA_DIR_NAME);
        fs::create_dir_all(old.join("images")).unwrap();
        fs::write(old.join("images/a.png"), "a").unwrap();
        assert_eq!(find_directory(&parent), old);
        assert_eq!(rename_old_directory(old.clone()), current);
        assert!(current.join("images/a.png").exists() && !old.exists());
        assert_eq!(rename_old_directory(current.clone()), current);

        // Never mixes two directories.
        fs::create_dir_all(&old).unwrap();
        assert_eq!(find_directory(&parent), current);
        fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn survives_a_round_trip_and_rejects_invalid_files() {
        let directory = env::temp_dir().join(format!("loudroom-config-{}", std::process::id()));
        let store = ConfigStore::new(&directory);
        assert_eq!(store.load().unwrap(), Config::default());

        let mut config = Config::default();
        let person = PersonConfig {
            name: "Ana".into(),
            place: Some(Place { x: -5, y: 9 }),
            ..PersonConfig::default()
        };
        config.people.insert("1".into(), person);
        store.save(&config).unwrap();
        store.save(&config).unwrap();
        assert_eq!(store.load().unwrap(), config);

        fs::write(directory.join(FILE_NAME), "{").unwrap();
        assert!(store.load().is_err());
        assert_eq!(fs::read(directory.join(FILE_NAME)).unwrap(), b"{");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reads_the_first_config_version() {
        let old = r#"{"port":9000,"people":{"7":{"name":"Ana","hue":180,"source":"base"},"sim-2":{"name":"Bruno"},"8":{"name":"Beto","hue":400}}}"#;
        let mut config: Config = serde_json::from_str(old).unwrap();
        config.normalize();
        let ana = &config.people["7"];
        assert_eq!((config.port, ana.hue, ana.order), (9000, 180, 0));
        assert!(ana.jump && ana.color && !ana.hidden);
        assert_eq!((config.version, ana.source), (VERSION, ImageSource::Avatar));
        // From now on, the base image is only used by those who choose it.
        config.people.get_mut("7").unwrap().source = ImageSource::Base;
        config.normalize();
        assert_eq!(config.people["7"].source, ImageSource::Base);
        assert_eq!(config.people["8388608"].name, "Bruno");
        let beto = &config.people["8"];
        assert_eq!((beto.hue, beto.order, beto.size), (40, 1, DEFAULT_SIZE));
    }

    #[test]
    fn reads_masks_as_scenes() {
        let old = r#"{"active_mask":"a1","masks":[{"id":"a1","name":"Nave"}]}"#;
        let mut config: Config = serde_json::from_str(old).unwrap();
        config.normalize();
        assert_eq!(config.scene.as_deref(), Some("a1"));
        assert_eq!(config.designs[0].kind, DesignKind::Scene);

        let mut lumas: Config = serde_json::from_str(r#"{"active_mask":"lumas"}"#).unwrap();
        lumas.normalize();
        assert_eq!((lumas.scene, lumas.look.as_deref()), (None, Some("luma")));
    }
}
