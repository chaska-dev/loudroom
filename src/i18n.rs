//! Language of the app. The panel keeps its texts in `ui/translations`. The texts of the Rust
//! side are written in the three languages where they are used, with `tr!`.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

/// Position of the current language in `Language::ALL`.
static CURRENT: AtomicU8 = AtomicU8::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "es")]
    Spanish,
    #[serde(rename = "en")]
    English,
    #[serde(rename = "pt-BR")]
    Portuguese,
}

impl Language {
    /// In the order of the panel.
    pub const ALL: [Self; 3] = [Self::Spanish, Self::English, Self::Portuguese];

    pub fn current() -> Self {
        Self::ALL[usize::from(CURRENT.load(Ordering::Relaxed))]
    }

    pub fn make_current(self) {
        CURRENT.store(self as u8, Ordering::Relaxed);
    }

    /// The language of Windows, or English if the app does not speak it.
    pub fn of_system() -> Self {
        Self::from_locale(&sys_locale::get_locale().unwrap_or_default())
    }

    fn from_locale(locale: &str) -> Self {
        match locale.split(['-', '_']).next() {
            Some("es") => Self::Spanish,
            Some("pt") => Self::Portuguese,
            _ => Self::English,
        }
    }

    /// Name of its folder in `ui/translations`. Spanish is the one written in the panel.
    pub fn translation(self) -> &'static str {
        match self {
            Self::Spanish => "",
            Self::English => "en",
            Self::Portuguese => "pt-BR",
        }
    }

    /// Picks a text written in the order of `ALL`.
    pub fn pick(self, texts: [&'static str; 3]) -> &'static str {
        texts[self as usize]
    }
}

/// Like `format!`, with the text in Spanish, English and Portuguese.
macro_rules! tr {
    ($spanish:literal, $english:literal, $portuguese:literal $(, $argument:expr)* $(,)?) => {
        match $crate::i18n::Language::current() {
            $crate::i18n::Language::Spanish => format!($spanish $(, $argument)*),
            $crate::i18n::Language::English => format!($english $(, $argument)*),
            $crate::i18n::Language::Portuguese => format!($portuguese $(, $argument)*),
        }
    };
}
pub(crate) use tr;

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, fs, path::Path};

    use super::*;

    #[test]
    fn follows_the_language_of_windows() {
        assert_eq!(Language::from_locale("es-MX"), Language::Spanish);
        assert_eq!(Language::from_locale("pt-PT"), Language::Portuguese);
        assert_eq!(Language::from_locale("fr-FR"), Language::English);
        assert_eq!(Language::from_locale(""), Language::English);
        for (index, language) in Language::ALL.into_iter().enumerate() {
            assert_eq!(language as usize, index);
        }
    }

    /// A text without a translation would show up in Spanish.
    #[test]
    fn translates_every_text_of_the_panel() {
        let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
        let sources: Vec<_> = fs::read_dir(&ui)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "slint")
            })
            .map(|path| fs::read_to_string(path).unwrap())
            .collect();
        let texts: Vec<_> = sources
            .iter()
            .flat_map(|source| source.split("@tr(\"").skip(1))
            .map(|rest| rest.split('"').next().unwrap())
            .collect();
        assert!(texts.len() > 100);

        for language in [Language::English, Language::Portuguese] {
            let file = format!(
                "translations/{}/LC_MESSAGES/loudroom.po",
                language.translation()
            );
            let file = fs::read_to_string(ui.join(file)).unwrap();
            let value = |line: &'static str, text: &str| {
                text.lines()
                    .filter_map(|found| found.strip_prefix(line)?.strip_suffix('"'))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            let translations: HashMap<_, _> = value("msgid \"", &file)
                .into_iter()
                .zip(value("msgstr \"", &file))
                .collect();
            for text in &texts {
                let translation = translations.get(*text).map_or("", String::as_str);
                assert!(!translation.is_empty(), "{language:?}: {text}");
                assert_eq!(
                    translation.matches("{}").count(),
                    text.matches("{}").count(),
                    "{language:?}: {text}"
                );
            }
        }
    }
}
