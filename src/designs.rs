//! Designs written in HTML: scenes, where people are placed, looks, which draw a person, and
//! sets, which decide everything at once.

use std::{
    collections::HashMap,
    fs, io,
    io::Read,
    path::{Path, PathBuf},
    sync::LazyLock,
    time::{SystemTime, UNIX_EPOCH},
};

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::{
    i18n::{Language, tr},
    models,
    options::{self, LookOption},
};

/// A model of `models::MAX_BYTES` fits, once it is written as text.
const MAX_FILE_BYTES: u64 = 15 * 1024 * 1024;
const MAX_NAME_CHARS: usize = 60;
/// Name used since the first version. Changing it would lose the saved designs.
const DIRECTORY: &str = "masks";
/// Loads the code that places people. It goes first, so a broken scene cannot stop it.
const PRELUDE: &str = "<!doctype html><meta charset=\"utf-8\">\
<link rel=\"stylesheet\" crossorigin=\"anonymous\" href=\"/overlay/overlay.css\">\
<script type=\"importmap\">{\"imports\":{\"three\":\"/overlay/three/three.js\"}}</script>\
<script type=\"module\" src=\"/overlay/frame.js\"></script>\n";

/// Scene without content, used to show looks when no scene is chosen.
pub const EMPTY_SCENE: &str = "none";
/// Look of a person who keeps their own image, whatever everyone else uses.
pub const IMAGE_LOOK: &str = "image";
/// Instructions for an AI agent that writes designs.
pub const AGENT_GUIDE: &str = include_str!("../overlay/designs/AGENTS.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DesignKind {
    #[default]
    Scene,
    Look,
    /// Loaded like a scene, but it also draws the people.
    Set,
}

impl DesignKind {
    /// Starting point for a new design.
    pub fn template(self) -> &'static str {
        match self {
            Self::Scene => include_str!("../overlay/designs/scenes/nueva.html"),
            Self::Look => include_str!("../overlay/designs/looks/nuevo.html"),
            Self::Set => include_str!("../overlay/designs/sets/nuevo.html"),
        }
    }
}

/// Starting point for a look drawn with Three.js.
pub const TEMPLATE_3D: &str = include_str!("../overlay/designs/looks/nuevo-3d.html");

pub struct BuiltIn {
    pub id: &'static str,
    pub kind: DesignKind,
    /// In the order of `Language::ALL`.
    names: [&'static str; 3],
    descriptions: [&'static str; 3],
    pub thumbnail: &'static [u8],
    /// A person, silent and speaking. Drawn with a hue of zero, so the panel can recolor them.
    pub portraits: Option<[&'static [u8]; 2]>,
    html: &'static str,
}

impl BuiltIn {
    pub fn name(&self) -> &'static str {
        Language::current().pick(self.names)
    }

    pub fn description(&self) -> &'static str {
        Language::current().pick(self.descriptions)
    }

    /// Some looks frame the image of the person instead of drawing them.
    pub fn shows_image(&self) -> bool {
        Traits::of(self.html).shows_image
    }

    pub fn options(&self) -> &'static [LookOption] {
        static OPTIONS: LazyLock<HashMap<&str, Vec<LookOption>>> = LazyLock::new(|| {
            let read = |design: &BuiltIn| options::read(design.html).ok();
            BUILT_IN
                .iter()
                .filter_map(|design| Some((design.id, read(design)?)))
                .collect()
        });
        OPTIONS.get(self.id).map_or(&[], Vec::as_slice)
    }

    pub fn traits(&self) -> Traits {
        Traits::of(self.html)
    }
}

/// What the app needs to know about the HTML of a design.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Traits {
    /// Frames the image of the person instead of drawing them.
    pub shows_image: bool,
    /// Says where people go. Otherwise they stay where the user placed them.
    pub places_people: bool,
    /// Reacts to the voice by itself, without the jump and the gray of the app.
    pub own_effects: bool,
    /// Drawn with Three.js.
    pub is_3d: bool,
}

/// The scripts of a look do not run, except the one of a 3D character. A viewer made with its
/// own copy of Three.js would be saved and never show anything.
fn has_own_engine(html: &str) -> bool {
    html.contains("WebGL") && !Traits::of(html).is_3d
}

impl Traits {
    pub fn of(html: &str) -> Self {
        // A comment can explain an attribute without using it.
        let mut code = String::with_capacity(html.len());
        let mut rest = html;
        while let Some((before, comment)) = rest.split_once("<!--") {
            code.push_str(before);
            rest = comment.split_once("-->").map_or("", |(_, after)| after);
        }
        code.push_str(rest);
        let is_3d = code.contains("data-character") || code.contains("data-model");
        Self {
            shows_image: code.contains("data-image"),
            places_people: code.contains("data-people"),
            own_effects: is_3d && !code.contains("data-app-effects")
                || code.contains("data-own-effects"),
            is_3d,
        }
    }
}

/// Pictures of a saved design, taken by src/capture.rs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Picture {
    /// A scene or a set with sample people.
    Whole,
    /// One person. Drawn with a hue of zero, so the panel can recolor them.
    Silent,
    Speaking,
}

impl Picture {
    const ALL: [Self; 3] = [Self::Whole, Self::Silent, Self::Speaking];

    fn name(self) -> &'static str {
        match self {
            Self::Whole => "whole",
            Self::Silent => "silent",
            Self::Speaking => "speaking",
        }
    }
}

macro_rules! built_in {
    ($kind:ident, $path:expr, $id:literal, $names:expr, $descriptions:expr, $portraits:expr) => {
        BuiltIn {
            id: $id,
            kind: DesignKind::$kind,
            names: $names,
            descriptions: $descriptions,
            thumbnail: include_bytes!(concat!("../overlay/designs/", $path, ".png")),
            portraits: $portraits,
            html: include_str!(concat!("../overlay/designs/", $path, ".html")),
        }
    };
}

macro_rules! scene {
    ($id:literal, $names:expr, $descriptions:expr) => {
        built_in!(
            Scene,
            concat!("scenes/", $id),
            $id,
            $names,
            $descriptions,
            None
        )
    };
}

macro_rules! look {
    ($id:literal, $names:expr, $descriptions:expr) => {
        built_in!(
            Look,
            concat!("looks/", $id),
            $id,
            $names,
            $descriptions,
            Some([
                include_bytes!(concat!("../overlay/designs/looks/", $id, ".png")),
                include_bytes!(concat!("../overlay/designs/looks/", $id, "-speaking.png")),
            ])
        )
    };
}

pub static BUILT_IN: &[BuiltIn] = &[
    scene!(
        "casa",
        ["Casa", "House", "Casa"],
        [
            "Cada quien en su pieza",
            "Everyone in their own room",
            "Cada um no seu quarto"
        ]
    ),
    scene!(
        "fogata",
        ["Fogata", "Campfire", "Fogueira"],
        [
            "Todos junto al fuego",
            "Everyone around the fire",
            "Todos em volta do fogo"
        ]
    ),
    scene!(
        "cielo",
        ["Cielo", "Sky", "Céu"],
        [
            "Flotando entre estrellas",
            "Floating among the stars",
            "Flutuando entre estrelas"
        ]
    ),
    look!(
        "pixel",
        ["Pixel", "Pixel", "Pixel"],
        [
            "Personaje 3D a tu gusto",
            "A 3D character to customize",
            "Personagem 3D do seu jeito"
        ]
    ),
    look!(
        "luma",
        ["Luma", "Luma", "Luma"],
        ["Gira al hablar", "Spins while speaking", "Gira ao falar"]
    ),
    look!(
        "fantasma",
        ["Fantasma", "Ghost", "Fantasma"],
        [
            "Flota y abre la boca",
            "Floats and talks",
            "Flutua e abre a boca"
        ]
    ),
    look!(
        "gato",
        ["Gato", "Cat", "Gato"],
        [
            "Despierta al hablar",
            "Wakes up to speak",
            "Acorda ao falar",
        ]
    ),
];

/// A design saved by the user. The ID changes on every save, so the overlay reloads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedDesign {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: DesignKind,
    #[serde(default)]
    pub traits: Traits,
    /// What can be changed for each person. Read from the file.
    #[serde(skip)]
    pub options: Vec<LookOption>,
    /// Its pictures are ready.
    #[serde(skip)]
    pub captured: bool,
}

impl SavedDesign {
    /// A set that chooses where people go has no picture of one alone.
    pub fn has_portraits(&self) -> bool {
        match self.kind {
            DesignKind::Scene => false,
            DesignKind::Look => true,
            DesignKind::Set => !self.traits.places_people,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DesignStore {
    directory: PathBuf,
}

impl DesignStore {
    pub fn new(directory: &Path) -> Self {
        Self {
            directory: directory.join(DIRECTORY),
        }
    }

    /// Returns the HTML exactly as the user wrote it.
    pub fn read(&self, id: &str) -> io::Result<String> {
        if let Some(design) = built_in(id) {
            return Ok(design.html.into());
        }
        let path = self
            .path(id)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        fs::read_to_string(path)
    }

    /// Returns the page loaded by the overlay for a scene.
    pub fn scene_page(&self, id: &str) -> io::Result<String> {
        if id == EMPTY_SCENE {
            return Ok(PRELUDE.into());
        }
        Ok(format!("{PRELUDE}{}", self.read(id)?))
    }

    pub fn save(&self, kind: DesignKind, name: &str, html: &str) -> Result<SavedDesign, String> {
        if html.trim().is_empty() {
            return Err(tr!(
                "El diseño está vacío",
                "The design is empty",
                "O design está vazio"
            ));
        }
        if html.len() as u64 > MAX_FILE_BYTES {
            return Err(tr!(
                "El diseño supera los 15 MB",
                "The design is over 15 MB",
                "O design passa de 15 MB"
            ));
        }
        let options = options::read(html).map_err(|error| {
            tr!(
                "Las opciones del diseño tienen un error: {error}",
                "The options of the design have an error: {error}",
                "As opções do design têm um erro: {error}"
            )
        })?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let id = format!("{nanos:x}");
        fs::create_dir_all(&self.directory)
            .and_then(|()| fs::write(self.directory.join(format!("{id}.html")), html))
            .map_err(|error| {
                tr!(
                    "No se pudo guardar el diseño: {error}",
                    "Could not save the design: {error}",
                    "Não foi possível salvar o design: {error}"
                )
            })?;
        let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
        Ok(SavedDesign {
            id,
            name: if name.is_empty() {
                tr!("Sin nombre", "Unnamed", "Sem nome")
            } else {
                name
            },
            kind,
            traits: Traits::of(html),
            options,
            captured: false,
        })
    }

    pub fn import(&self, kind: DesignKind, source: &Path) -> Result<SavedDesign, String> {
        let mut bytes = Vec::new();
        fs::File::open(source)
            // One extra byte is enough to notice a file over the limit.
            .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|error| {
                tr!(
                    "No se pudo leer el archivo: {error}",
                    "Could not read the file: {error}",
                    "Não foi possível ler o arquivo: {error}"
                )
            })?;
        let name = source.file_stem().unwrap_or_default().to_string_lossy();
        if kind == DesignKind::Look && models::is_model(&bytes) {
            return self.save(kind, &name, &models::to_look(&bytes)?);
        }
        let html = String::from_utf8(bytes).map_err(|_| {
            tr!(
                "El archivo no es un HTML en UTF-8",
                "The file is not HTML in UTF-8",
                "O arquivo não é um HTML em UTF-8"
            )
        })?;
        let html = html.trim_start_matches('\u{feff}');
        if !html.contains('<') {
            return Err(tr!(
                "El archivo no contiene HTML",
                "The file has no HTML",
                "O arquivo não contém HTML"
            ));
        }
        if kind == DesignKind::Look && has_own_engine(html) {
            return Err(tr!(
                "Este HTML es una página completa con su propio motor 3D. Importa el .glb del personaje, o adáptalo con la guía para IA",
                "This HTML is a whole page with its own 3D engine. Import the .glb of the character, or adapt it with the guide for AI",
                "Este HTML é uma página completa com seu próprio motor 3D. Importe o .glb do personagem, ou adapte com o guia para IA"
            ));
        }
        self.save(kind, &name, html)
    }

    pub fn delete(&self, id: &str) {
        if let Some(path) = self.path(id) {
            // A leftover file is harmless.
            let _ = fs::remove_file(path);
        }
        for picture in Picture::ALL {
            if let Some(path) = self.picture_path(id, picture) {
                let _ = fs::remove_file(path);
            }
        }
    }

    /// Reads again what depends on the files, which an older version may not have saved.
    pub fn refresh(&self, design: &mut SavedDesign) {
        if let Ok(html) = self.read(&design.id) {
            design.traits = Traits::of(&html);
            design.options = options::read(&html).unwrap_or_default();
        }
        let last = if design.has_portraits() {
            Picture::Speaking
        } else {
            Picture::Whole
        };
        design.captured = self
            .picture_path(&design.id, last)
            .is_some_and(|path| path.is_file());
    }

    pub fn save_picture(&self, id: &str, picture: Picture, pixels: &RgbaImage) -> io::Result<()> {
        let path = self
            .picture_path(id, picture)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        pixels.save(path).map_err(io::Error::other)
    }

    pub fn picture(&self, id: &str, picture: Picture) -> Option<Vec<u8>> {
        fs::read(self.picture_path(id, picture)?).ok()
    }

    fn picture_path(&self, id: &str, picture: Picture) -> Option<PathBuf> {
        self.file(id, &format!("-{}.png", picture.name()))
    }

    fn path(&self, id: &str) -> Option<PathBuf> {
        self.file(id, ".html")
    }

    fn file(&self, id: &str, ending: &str) -> Option<PathBuf> {
        let is_safe = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_hexdigit());
        is_safe.then(|| self.directory.join(format!("{id}{ending}")))
    }
}

pub fn built_in(id: &str) -> Option<&'static BuiltIn> {
    BUILT_IN.iter().find(|design| design.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_pages_with_their_own_engine() {
        assert!(has_own_engine("<script>new THREE.WebGLRenderer()</script>"));
        assert!(!has_own_engine(
            "<script data-character>/* WebGL */</script>"
        ));
        assert!(!has_own_engine("<p>Hello</p>"));
    }

    #[test]
    fn saves_imports_and_rejects_unsafe_ids() {
        let directory =
            std::env::temp_dir().join(format!("loudroom-design-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let store = DesignStore::new(&directory);

        let saved = store
            .save(DesignKind::Scene, "  Casa azul ", "<p>hola</p>")
            .unwrap();
        assert_eq!(saved.name, "Casa azul");
        assert_eq!(store.read(&saved.id).unwrap(), "<p>hola</p>");
        let page = store.scene_page(&saved.id).unwrap();
        assert!(page.starts_with("<!doctype html>") && page.ends_with("<p>hola</p>"));
        assert!(store.scene_page(EMPTY_SCENE).is_ok());

        let mut set = store
            .save(
                DesignKind::Set,
                "x",
                "<!-- no data-people --><p data-own-effects>",
            )
            .unwrap();
        assert!(!set.traits.places_people && set.traits.own_effects && set.has_portraits());
        store.refresh(&mut set);
        assert!(!set.captured);
        store
            .save_picture(&set.id, Picture::Speaking, &RgbaImage::new(1, 1))
            .unwrap();
        store.refresh(&mut set);
        assert!(set.captured);
        store.delete(&set.id);
        assert_eq!(store.picture(&set.id, Picture::Speaking), None);
        assert!(store.save(DesignKind::Look, "x", "  ").is_err());

        let source = directory.join("mi casa.html");
        fs::write(&source, "\u{feff}<b>x</b>").unwrap();
        let imported = store.import(DesignKind::Look, &source).unwrap();
        assert_eq!(
            (imported.name.as_str(), imported.kind),
            ("mi casa", DesignKind::Look)
        );
        assert_eq!(store.read(&imported.id).unwrap(), "<b>x</b>");
        fs::write(&source, [0xff, 0xfe, 0x00]).unwrap();
        assert!(store.import(DesignKind::Look, &source).is_err());

        let source = directory.join("mi robot.glb");
        let model = r#"{ "meshes": [{}], "materials": [{ "name": "Shirt" }] }"#;
        fs::write(&source, models::tests::glb(model)).unwrap();
        let mut robot = store.import(DesignKind::Look, &source).unwrap();
        assert_eq!(robot.name, "mi robot");
        assert!(robot.traits.is_3d && robot.traits.own_effects);
        let options = std::mem::take(&mut robot.options);
        assert!(options.iter().any(|option| option.id == "material-0"));
        // They come back from the file when the app opens again.
        store.refresh(&mut robot);
        assert_eq!(robot.options, options);
        assert!(store.import(DesignKind::Scene, &source).is_err());

        for id in ["../config", "", "a.b", "c:x", "casa/.."] {
            assert!(store.read(id).is_err(), "{id}");
        }
        store.delete(&saved.id);
        assert!(store.read(&saved.id).is_err());
        assert!(store.read("casa").is_ok());
        fs::remove_dir_all(directory).unwrap();
    }
}
