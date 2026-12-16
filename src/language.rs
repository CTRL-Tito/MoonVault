use std::borrow::Cow;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LanguageSetting {
    #[default]
    System,
    Portuguese,
    English,
}

impl LanguageSetting {
    pub fn resolve(self) -> Language {
        match self {
            Self::System => Language::system(),
            Self::Portuguese => Language::Portuguese,
            Self::English => Language::English,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Portuguese,
    English,
}

impl Language {
    pub fn system() -> Self {
        #[cfg(windows)]
        {
            use windows::Win32::Globalization::GetUserDefaultUILanguage;

            Self::from_windows_id(unsafe { GetUserDefaultUILanguage() })
        }
        #[cfg(not(windows))]
        {
            let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
                .into_iter()
                .filter_map(|name| std::env::var(name).ok())
                .find(|value| !value.is_empty())
                .unwrap_or_default();
            if locale
                .split(['-', '_', '.', '@'])
                .next()
                .is_some_and(|code| code.eq_ignore_ascii_case("pt"))
            {
                Self::Portuguese
            } else {
                Self::English
            }
        }
    }

    #[cfg(windows)]
    fn from_windows_id(id: u16) -> Self {
        // The primary language occupies the low ten bits of a Windows LANGID.
        const LANG_PORTUGUESE: u16 = 0x16;
        if id & 0x03ff == LANG_PORTUGUESE {
            Self::Portuguese
        } else {
            Self::English
        }
    }

    pub fn text<'a>(self, portuguese: &'a str, english: &'a str) -> &'a str {
        match self {
            Self::Portuguese => portuguese,
            Self::English => english,
        }
    }
}

// Keep generated UI messages translatable after switching languages. Raw process
// output has only one value and is displayed as returned by the tool.
#[derive(Clone, Debug, Default)]
pub struct Text {
    portuguese: Cow<'static, str>,
    english: Option<Cow<'static, str>>,
}

impl Text {
    pub fn new(
        portuguese: impl Into<Cow<'static, str>>,
        english: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            portuguese: portuguese.into(),
            english: Some(english.into()),
        }
    }

    pub fn get(&self, language: Language) -> &str {
        language.text(
            &self.portuguese,
            self.english.as_deref().unwrap_or(&self.portuguese),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.portuguese.is_empty()
    }

    pub fn map(&self, format: impl Fn(&str) -> String) -> Self {
        Self {
            portuguese: format(&self.portuguese).into(),
            english: self.english.as_deref().map(|text| format(text).into()),
        }
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Self {
            portuguese: text.into(),
            english: None,
        }
    }
}

macro_rules! message {
    ($portuguese:literal, $english:literal $(, $argument:expr)* $(,)?) => {
        $crate::language::Text::new(
            format!($portuguese $(, $argument)*),
            format!($english $(, $argument)*),
        )
    };
}

pub(crate) use message;

#[cfg(test)]
mod tests {
    use super::{Language, LanguageSetting};
    use crate::store::Settings;

    #[cfg(windows)]
    #[test]
    fn windows_display_language_selects_portuguese_or_english() {
        assert_eq!(Language::from_windows_id(0x0416), Language::Portuguese); // pt-BR
        assert_eq!(Language::from_windows_id(0x0816), Language::Portuguese); // pt-PT
        assert_eq!(Language::from_windows_id(0x0409), Language::English); // en-US
        assert_eq!(Language::from_windows_id(0x040c), Language::English); // fr-FR
    }

    #[test]
    fn settings_default_to_system_and_keep_manual_selection() {
        let existing: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(existing.language, LanguageSetting::System);

        for (language, expected) in [
            (LanguageSetting::Portuguese, Language::Portuguese),
            (LanguageSetting::English, Language::English),
        ] {
            let settings = Settings {
                language,
                ..existing.clone()
            };
            let saved = serde_json::to_string(&settings).unwrap();
            let restored: Settings = serde_json::from_str(&saved).unwrap();
            assert_eq!(restored.language, language);
            assert_eq!(restored.language.resolve(), expected);
        }
    }
}
