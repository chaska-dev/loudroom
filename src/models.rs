//! 3D models made elsewhere, for example in Blender. A `.glb` file becomes a look: the same
//! kind of file as any other, with the model inside and the options found in it.

use std::collections::{BTreeMap, HashSet};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;

use crate::{
    color::Rgb,
    i18n::tr,
    options::{self, Choice, Kind, LookOption, Name},
};

pub const MAX_BYTES: usize = 10 * 1024 * 1024;
pub const EXTENSION: &str = "glb";

const MAGIC: &[u8] = b"glTF";
const JSON_CHUNK: &[u8] = b"JSON";
/// More colors than these would not fit in the panel.
const MAX_COLORS: usize = 8;
const MAX_GROUPS: usize = 12;
/// Compressed files need decoders that designs are not allowed to run.
const COMPRESSED: [&str; 3] = [
    "KHR_draco_mesh_compression",
    "EXT_meshopt_compression",
    "KHR_texture_basisu",
];
/// Words, without accents, in the names given to materials and animations.
const PAINT_WORDS: [&str; 6] = ["color", "colour", "shirt", "camis", "main", "principal"];
const MUTED_WORDS: [&str; 5] = ["mute", "silenc", "mudo", "deaf", "ensord"];
const TALK_WORDS: [&str; 5] = ["talk", "speak", "habl", "fala", "voz"];
const QUIET_WORDS: [&str; 7] = [
    "idle", "quiet", "callad", "espera", "stand", "parad", "silent",
];

/// The part of the description of a model that is used here.
#[derive(Deserialize)]
struct Model {
    #[serde(default)]
    nodes: Vec<Named>,
    #[serde(default)]
    meshes: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    materials: Vec<Material>,
    #[serde(default)]
    animations: Vec<Named>,
    #[serde(default)]
    buffers: Vec<File>,
    #[serde(default)]
    images: Vec<File>,
    #[serde(default, rename = "extensionsRequired")]
    required: Vec<String>,
}

#[derive(Deserialize)]
struct Named {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct File {
    uri: Option<String>,
}

#[derive(Deserialize)]
struct Material {
    #[serde(default)]
    name: String,
    #[serde(default, rename = "pbrMetallicRoughness")]
    surface: Surface,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Surface {
    #[serde(rename = "baseColorFactor")]
    color: Option<[f32; 4]>,
    #[serde(rename = "baseColorTexture")]
    picture: Option<serde::de::IgnoredAny>,
}

pub fn is_model(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// Returns the HTML of a look that shows the model.
pub fn to_look(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_BYTES {
        return Err(tr!(
            "El modelo supera los 10 MB. Usa texturas más pequeñas",
            "The model is over 10 MB. Use smaller textures",
            "O modelo passa de 10 MB. Use texturas menores"
        ));
    }
    let model = read(bytes).ok_or_else(|| {
        tr!(
            "El modelo está dañado o no es un .glb versión 2",
            "The model is damaged or is not a version 2 .glb",
            "O modelo está danificado ou não é um .glb versão 2"
        )
    })?;
    if let Some(name) = model
        .required
        .iter()
        .find(|name| COMPRESSED.contains(&name.as_str()))
    {
        return Err(tr!(
            "El modelo está comprimido ({name}). Expórtalo sin compresión",
            "The model is compressed ({name}). Export it without compression",
            "O modelo está comprimido ({name}). Exporte sem compressão"
        ));
    }
    let has_loose_files = model
        .buffers
        .iter()
        .chain(&model.images)
        .filter_map(|file| file.uri.as_deref())
        .any(|uri| !uri.starts_with("data:"));
    if has_loose_files {
        return Err(tr!(
            "Al modelo le faltan archivos. Expórtalo como glTF binario (.glb)",
            "The model needs other files. Export it as glTF Binary (.glb)",
            "O modelo precisa de outros arquivos. Exporte como glTF binário (.glb)"
        ));
    }
    if model.meshes.is_empty() {
        return Err(tr!(
            "El archivo no tiene ningún modelo",
            "The file has no model",
            "O arquivo não tem nenhum modelo"
        ));
    }
    Ok(format!(
        "<!-- Loudroom look made from a 3D model. -->\n{}\n<script type=\"model/gltf-binary\" data-model>{}</script>\n",
        options::write(&find_options(&model)),
        STANDARD.encode(bytes)
    ))
}

/// A header of 12 bytes, and then a chunk with the description.
fn read(bytes: &[u8]) -> Option<Model> {
    let number = |start: usize| -> Option<usize> {
        let bytes = bytes.get(start..start + 4)?;
        usize::try_from(u32::from_le_bytes(bytes.try_into().ok()?)).ok()
    };
    if !is_model(bytes) || number(4)? != 2 || bytes.get(16..20)? != JSON_CHUNK {
        return None;
    }
    let json = bytes.get(20..20usize.checked_add(number(12)?)?)?;
    serde_json::from_slice(json).ok()
}

fn find_options(model: &Model) -> Vec<LookOption> {
    let mut options = Vec::new();
    let text = |names: [&str; 3]| Name::Each(names.map(str::to_owned));

    if !model.materials.is_empty() {
        let named = model.materials.iter().enumerate();
        let painted = named
            .clone()
            .find(|(_, material)| has_word(&material.name, &PAINT_WORDS))
            .map_or("none".to_owned(), |(index, _)| index.to_string());
        let none = Choice {
            id: "none".into(),
            name: text(["Ninguna", "None", "Nenhuma"]),
        };
        let parts = named.clone().map(|(index, material)| Choice {
            id: index.to_string(),
            name: Name::One(material_name(material, index)),
        });
        options.push(LookOption {
            id: "tint".into(),
            name: text([
                "Parte con su color",
                "Part in their color",
                "Parte com sua cor",
            ]),
            kind: Kind::Choice {
                choices: [none].into_iter().chain(parts).collect(),
                default: Some(painted),
            },
        });
        // A picture already has its colors.
        let plain = named.filter(|(_, material)| material.surface.picture.is_none());
        for (index, material) in plain.take(MAX_COLORS) {
            options.push(LookOption {
                id: format!("material-{index}"),
                name: Name::One(material_name(material, index)),
                kind: Kind::Color {
                    colors: Vec::new(),
                    default: Some(to_screen(material.surface.color.unwrap_or([1.0; 4]))),
                },
            });
        }
    }

    let mut groups: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for node in &model.nodes {
        if let Some((group, choice)) = split_name(&node.name) {
            let choices = groups.entry(group).or_default();
            if !choices.contains(&choice) {
                choices.push(choice);
            }
        }
    }
    for (group, choices) in groups.into_iter().take(MAX_GROUPS) {
        options.push(LookOption {
            id: format!("part-{group}"),
            name: Name::One(group.into()),
            kind: Kind::Choice {
                choices: choices
                    .into_iter()
                    .map(|choice| Choice {
                        id: choice.into(),
                        name: Name::One(choice.into()),
                    })
                    .collect(),
                default: None,
            },
        });
    }

    if !model.animations.is_empty() {
        let find = |words: &[&str]| {
            model
                .animations
                .iter()
                .position(|animation| has_word(&animation.name, words))
        };
        let [talk, muted] = [find(&TALK_WORDS), find(&MUTED_WORDS)];
        let taken: HashSet<_> = [talk, muted].into_iter().flatten().collect();
        let quiet = find(&QUIET_WORDS)
            .filter(|index| !taken.contains(index))
            .or_else(|| (0..model.animations.len()).find(|index| !taken.contains(index)));
        for (id, name, found) in [
            (
                "clip-quiet",
                ["Al callar", "When silent", "Em silêncio"],
                quiet,
            ),
            (
                "clip-talk",
                ["Al hablar", "When speaking", "Ao falar"],
                talk,
            ),
            (
                "clip-muted",
                ["Silenciado", "When muted", "Silenciado"],
                muted,
            ),
        ] {
            let none = Choice {
                id: "none".into(),
                name: text(["Ninguna", "None", "Nenhuma"]),
            };
            let clips = model.animations.iter().enumerate();
            let clips = clips.map(|(index, clip)| Choice {
                id: index.to_string(),
                name: if clip.name.is_empty() {
                    Name::One(format!("{}", index + 1))
                } else {
                    Name::One(clip.name.clone())
                },
            });
            options.push(LookOption {
                id: id.into(),
                name: text(name),
                kind: Kind::Choice {
                    choices: [none].into_iter().chain(clips).collect(),
                    default: Some(found.map_or("none".into(), |index| index.to_string())),
                },
            });
        }
    }

    options.push(LookOption {
        id: "turn".into(),
        name: text(["Girar", "Turn", "Girar"]),
        kind: Kind::Range {
            min: -180,
            max: 180,
            step: 5,
            default: Some(0),
        },
    });
    options
}

fn material_name(material: &Material, index: usize) -> String {
    if material.name.is_empty() {
        format!("Material {}", index + 1)
    } else {
        material.name.clone()
    }
}

/// Parts to choose from are called `group:choice`. Must match `splitName` in
/// overlay/three/model.js.
fn split_name(name: &str) -> Option<(&str, &str)> {
    let name = match name.rsplit_once('.') {
        Some((before, number))
            if !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            before
        }
        _ => name,
    };
    let mut pieces = name.split(':').map(str::trim);
    let (group, choice) = (pieces.next()?, pieces.next()?);
    (!group.is_empty() && !choice.is_empty()).then_some((group, choice))
}

fn has_word(name: &str, words: &[&str]) -> bool {
    let name = name.to_lowercase();
    words.iter().any(|word| name.contains(word))
}

/// Models keep their colors in linear light.
fn to_screen(color: [f32; 4]) -> Rgb {
    let [red, green, blue, _] = color.map(|channel| {
        let channel = channel.clamp(0.0, 1.0);
        let curved = if channel <= 0.003_130_8 {
            channel * 12.92
        } else {
            1.055 * channel.powf(1.0 / 2.4) - 0.055
        };
        (curved * 255.0).round() as u8
    });
    Rgb([red, green, blue])
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::options::Value;

    pub fn glb(json: &str) -> Vec<u8> {
        let mut bytes = b"glTF".to_vec();
        for number in [2, 20 + json.len() as u32, json.len() as u32] {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend(b"JSON");
        bytes.extend(json.bytes());
        bytes
    }

    #[test]
    fn finds_what_can_be_changed() {
        let file = glb(r#"{
            "meshes": [{}],
            "nodes": [{ "name": "Body" }, { "name": "hair:short" }, { "name": "hair:long.001" }, {}],
            "materials": [
                { "name": "Skin", "pbrMetallicRoughness": { "baseColorFactor": [1, 0.2, 0, 1] } },
                { "name": "MainColor" },
                { "name": "Photo", "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }
            ],
            "animations": [{ "name": "Hablar" }, { "name": "Idle" }, { "name": "Silenciado" }]
        }"#);
        let html = to_look(&file).unwrap();
        let found = options::read(&html).unwrap();
        let value = |id: &str| {
            let option = found.iter().find(|option| option.id == id).unwrap();
            option.value("7", None)
        };
        let text = |text: &str| Value::Text(text.into());
        assert_eq!(value("tint"), text("1"));
        assert_eq!(value("material-0"), text("#ff7c00"));
        assert!(!found.iter().any(|option| option.id == "material-2"));
        assert!([text("short"), text("long")].contains(&value("part-hair")));
        assert_eq!(value("clip-talk"), text("0"));
        assert_eq!(value("clip-quiet"), text("1"));
        assert_eq!(value("clip-muted"), text("2"));
        assert!(html.contains(&format!("data-model>{}</script>", STANDARD.encode(&file))));
    }

    #[test]
    fn explains_models_that_cannot_work() {
        assert!(to_look(b"glTF").is_err());
        assert!(to_look(&glb("{")).is_err());
        assert!(to_look(&glb("{}")).is_err());
        let mut short = glb(r#"{ "meshes": [{}] }"#);
        assert!(to_look(&short).is_ok());
        short.truncate(25);
        assert!(to_look(&short).is_err());
        let draco = r#"{ "meshes": [{}], "extensionsRequired": ["KHR_draco_mesh_compression"] }"#;
        assert!(to_look(&glb(draco)).unwrap_err().contains("draco"));
        let loose = r#"{ "meshes": [{}], "images": [{ "uri": "skin.png" }] }"#;
        assert!(to_look(&glb(loose)).unwrap_err().contains(".glb"));
    }
}
