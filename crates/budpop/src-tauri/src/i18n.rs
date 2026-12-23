//! Interface language, taken from the Windows display language.

use std::sync::OnceLock;

use serde::Serialize;

/// Languages the interface is translated to. English is the fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "es")]
    Spanish,
}

impl Language {
    /// Language of the Windows interface, read once per run.
    pub fn current() -> Language {
        static CURRENT: OnceLock<Language> = OnceLock::new();
        *CURRENT.get_or_init(detect)
    }

    /// Any regional variant (es-ES, es-MX, ...) maps to its base language.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn from_langid(langid: u16) -> Language {
        /// The low 10 bits of a LANGID hold the primary language.
        const PRIMARY_MASK: u16 = 0x3FF;
        const LANG_SPANISH: u16 = 0x0A;
        if langid & PRIMARY_MASK == LANG_SPANISH {
            Language::Spanish
        } else {
            Language::English
        }
    }

    /// Picks the text for this language.
    pub fn tr<'a>(self, en: &'a str, es: &'a str) -> &'a str {
        match self {
            Language::English => en,
            Language::Spanish => es,
        }
    }

    /// Name of a coarse battery step reported as a percentage.
    pub fn battery_step(self, level: u8) -> &'static str {
        match level {
            0..=10 => self.tr("Empty", "Vacía"),
            11..=40 => self.tr("Low", "Baja"),
            41..=70 => self.tr("Medium", "Media"),
            _ => self.tr("Full", "Llena"),
        }
    }

    /// Model name with its generation suffix translated.
    pub fn model_name(self, model: &str) -> String {
        match self {
            Language::English => model.to_string(),
            Language::Spanish => model
                .replace("(2nd gen)", "(2.ª gen.)")
                .replace("(3rd gen)", "(3.ª gen.)"),
        }
    }
}

/// `tr` for the current language.
pub fn tr<'a>(en: &'a str, es: &'a str) -> &'a str {
    Language::current().tr(en, es)
}

#[cfg(windows)]
fn detect() -> Language {
    use windows::Win32::Globalization::GetUserDefaultUILanguage;
    // SAFETY: takes no arguments and has no preconditions.
    Language::from_langid(unsafe { GetUserDefaultUILanguage() })
}

#[cfg(not(windows))]
fn detect() -> Language {
    Language::English
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_variants_use_spanish() {
        // es-ES (traditional and modern sort), es-MX, es-CO, es-US.
        for langid in [0x040A, 0x0C0A, 0x080A, 0x240A, 0x540A] {
            assert_eq!(Language::from_langid(langid), Language::Spanish);
        }
    }

    #[test]
    fn other_languages_use_english() {
        // en-US, pt-BR, fr-FR, ca-ES.
        for langid in [0x0409, 0x0416, 0x040C, 0x0403] {
            assert_eq!(Language::from_langid(langid), Language::English);
        }
    }

    #[test]
    fn translates_model_generation() {
        assert_eq!(
            Language::Spanish.model_name("AirPods (2nd gen)"),
            "AirPods (2.ª gen.)"
        );
        assert_eq!(
            Language::English.model_name("AirPods (2nd gen)"),
            "AirPods (2nd gen)"
        );
    }
}
