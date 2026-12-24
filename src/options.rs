//! What can be changed in a look for each person. The look declares it as JSON, in
//! `<script type="application/json" data-options>`, and the panel shows a control for each one.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{color::Rgb, i18n::Language};

const MARK: &str = "data-options";
const MAX_OPTIONS: usize = 40;

/// Values chosen for a person, by option ID. What is missing is picked by itself.
pub type Values = BTreeMap<String, Value>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookOption {
    pub id: String,
    pub name: Name,
    #[serde(flatten)]
    pub kind: Kind,
}

/// One text, or the same one in the order of `Language::ALL`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Name {
    One(String),
    Each([String; 3]),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Kind {
    Color {
        /// Each person gets one of these, always the same.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        colors: Vec<Rgb>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<Rgb>,
    },
    Choice {
        choices: Vec<Choice>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<String>,
    },
    Range {
        min: i32,
        max: i32,
        #[serde(default = "one")]
        step: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<i32>,
    },
    Toggle {
        #[serde(default)]
        default: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub name: Name,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Switch(bool),
    Number(i32),
    Text(String),
}

fn one() -> i32 {
    1
}

impl Name {
    pub fn text(&self) -> &str {
        match self {
            Self::One(text) => text,
            Self::Each(texts) => &texts[Language::current() as usize],
        }
    }
}

impl LookOption {
    /// The value of a person: the chosen one while it is still valid, or the one they get.
    pub fn value(&self, person: &str, chosen: Option<&Value>) -> Value {
        chosen
            .filter(|value| self.accepts(value))
            .cloned()
            .unwrap_or_else(|| self.pick(spread(person, &self.id)))
    }

    pub fn accepts(&self, value: &Value) -> bool {
        match (&self.kind, value) {
            (Kind::Color { .. }, Value::Text(text)) => Rgb::parse(text).is_some(),
            (Kind::Choice { choices, .. }, Value::Text(id)) => {
                choices.iter().any(|choice| choice.id == *id)
            }
            (Kind::Range { min, max, .. }, Value::Number(number)) => (min..=max).contains(&number),
            (Kind::Toggle { .. }, Value::Switch(_)) => true,
            _ => false,
        }
    }

    /// A value without asking: the default of the look, or one that depends on the seed.
    fn pick(&self, seed: u64) -> Value {
        match &self.kind {
            Kind::Color {
                default: Some(color),
                ..
            } => Value::Text(color.to_string()),
            Kind::Choice {
                default: Some(id), ..
            } => Value::Text(id.clone()),
            Kind::Range { min, default, .. } => Value::Number(default.unwrap_or(*min)),
            Kind::Toggle { default } => Value::Switch(*default),
            _ => self.surprise(seed),
        }
    }

    /// Tells people apart, instead of fixing a look.
    pub fn is_varied(&self) -> bool {
        match &self.kind {
            Kind::Color { default, .. } => default.is_none(),
            Kind::Choice { default, .. } => default.is_none(),
            Kind::Range { .. } | Kind::Toggle { .. } => false,
        }
    }

    /// Any value, when the user asks for luck.
    pub fn surprise(&self, seed: u64) -> Value {
        match &self.kind {
            Kind::Color { colors, .. } => {
                let color = match colors.len() {
                    0 => Rgb::from_hue((seed % 360) as u16),
                    count => colors[(seed % count as u64) as usize],
                };
                Value::Text(color.to_string())
            }
            Kind::Choice { choices, .. } => {
                Value::Text(choices[(seed % choices.len() as u64) as usize].id.clone())
            }
            Kind::Range { .. } | Kind::Toggle { .. } => self.pick(seed),
        }
    }

    /// The next or the previous choice. Goes around at the ends.
    pub fn step(&self, current: &Value, forward: bool) -> Option<Value> {
        let (Kind::Choice { choices, .. }, Value::Text(id)) = (&self.kind, current) else {
            return None;
        };
        let index = choices.iter().position(|choice| choice.id == *id)?;
        let change = if forward { 1 } else { choices.len() - 1 };
        Some(Value::Text(
            choices[(index + change) % choices.len()].id.clone(),
        ))
    }

    fn is_valid(&self) -> bool {
        let has_values = match &self.kind {
            Kind::Choice { choices, default } => {
                !choices.is_empty()
                    && default
                        .as_ref()
                        .is_none_or(|id| choices.iter().any(|choice| choice.id == *id))
            }
            Kind::Range {
                min,
                max,
                step,
                default,
            } => {
                min < max && *step > 0 && default.is_none_or(|value| (*min..=*max).contains(&value))
            }
            Kind::Color { .. } | Kind::Toggle { .. } => true,
        };
        has_values && !self.id.is_empty()
    }
}

/// A number that only depends on both texts, now and in later versions (FNV-1a).
pub fn spread(person: &str, option: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in person.bytes().chain([0]).chain(option.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    // The low bits decide, so the high ones are mixed in.
    hash ^ (hash >> 32)
}

/// Reads the options of a look. An error explains what is wrong in its JSON.
pub fn read(html: &str) -> Result<Vec<LookOption>, String> {
    let Some(json) = html
        .split_once(MARK)
        .and_then(|(_, rest)| rest.split_once('>'))
        .and_then(|(_, rest)| rest.split_once("</script"))
        .map(|(json, _)| json)
    else {
        return Ok(Vec::new());
    };
    let options: Vec<LookOption> = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let mut ids = HashSet::new();
    if options.len() > MAX_OPTIONS {
        return Err(format!("{} > {MAX_OPTIONS}", options.len()));
    }
    match options
        .iter()
        .find(|option| !option.is_valid() || !ids.insert(&option.id))
    {
        Some(option) => Err(format!("\"{}\"", option.id)),
        None => Ok(options),
    }
}

/// Writes options so that `read` finds them.
pub fn write(options: &[LookOption]) -> String {
    let json = serde_json::to_string(options).expect("options always serialize");
    // Names come from files, and must not close the script.
    let json = json.replace('<', "\\u003c");
    format!("<script type=\"application/json\" {MARK}>{json}</script>")
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: &str = r##"<script type="application/json" data-options>[
        { "id": "skin", "name": ["Piel", "Skin", "Pele"], "type": "color", "colors": ["#ffddbb", "#553311"] },
        { "id": "hat", "name": "Hat", "type": "choice",
          "choices": [{ "id": "none", "name": "No" }, { "id": "cap", "name": "Cap" }] },
        { "id": "turn", "name": "Turn", "type": "range", "min": -90, "max": 90, "default": 0 },
        { "id": "tail", "name": "Tail", "type": "toggle" }
    ]</script>"##;

    #[test]
    fn everyone_gets_their_own_values_and_keeps_them() {
        let options = read(LOOK).unwrap();
        assert_eq!(options.len(), 4);
        let [skin, hat, turn, tail] = &options[..] else {
            panic!()
        };
        assert_eq!(skin.value("7", None), skin.value("7", None));
        let hats: Vec<_> = (0..20).map(|id| hat.value(&id.to_string(), None)).collect();
        assert!(hats.iter().any(|value| *value != hats[0]));
        assert_eq!(turn.value("7", None), Value::Number(0));
        assert_eq!(tail.value("7", None), Value::Switch(false));

        let cap = Value::Text("cap".into());
        assert_eq!(hat.value("7", Some(&cap)), cap);
        assert_eq!(hat.step(&cap, true), Some(Value::Text("none".into())));
        assert_eq!(hat.step(&cap, false), Some(Value::Text("none".into())));
        // What no longer exists is ignored.
        assert_ne!(
            hat.value("7", Some(&Value::Text("crown".into()))),
            Value::Text("crown".into())
        );
        assert_eq!(turn.value("7", Some(&Value::Number(900))), Value::Number(0));
        assert!(!skin.accepts(&Value::Text("red".into())));
    }

    #[test]
    fn rejects_options_that_cannot_work() {
        assert_eq!(read("<p>no options</p>"), Ok(Vec::new()));
        for json in [
            "[",
            r#"[{ "id": "a", "name": "A", "type": "choice", "choices": [] }]"#,
            r#"[{ "id": "a", "name": "A", "type": "range", "min": 5, "max": 5 }]"#,
            r#"[{ "id": "", "name": "A", "type": "toggle" }]"#,
            r#"[{ "id": "a", "name": "A", "type": "toggle" }, { "id": "a", "name": "B", "type": "toggle" }]"#,
        ] {
            let html = format!("<script type=\"application/json\" data-options>{json}</script>");
            assert!(read(&html).is_err(), "{json}");
        }
    }

    #[test]
    fn written_options_are_read_again() {
        let mut options = read(LOOK).unwrap();
        options[1].name = Name::One("</script><b>".into());
        let html = write(&options);
        assert_eq!(html.matches("</script").count(), 1);
        assert_eq!(read(&html), Ok(options));
    }
}
