//! The language in force, and every sentence in it.
//!
//! Both languages are loaded once. `say` reads the language signal, so any
//! closure that calls it re-runs when the language changes.

use leptos::prelude::*;
use zebra_core::clue::Clue;
use zebra_core::grid::Tile;
use zebra_core::language::Language;
use zebra_core::tiles::Name;
use zebra_data::{Lang, PlayerData};
use zebra_text::Text;

/// Both languages' text.
pub struct Texts {
    english: Text,
    spanish: Text,
}

impl Texts {
    /// Loads both languages.
    ///
    /// # Errors
    /// Returns a description if a compiled-in message file is unusable.
    pub fn load() -> Result<Self, String> {
        let load = |l| Text::new(l).map_err(|e| format!("{e:?}"));
        Ok(Self {
            english: load(Language::English)?,
            spanish: load(Language::Spanish)?,
        })
    }

    const fn get(&self, language: Language) -> &Text {
        match language {
            Language::English => &self.english,
            Language::Spanish => &self.spanish,
        }
    }
}

/// A handle that is cheap to copy into closures.
#[derive(Clone, Copy)]
pub struct I18n {
    texts: StoredValue<Texts, LocalStorage>,
    lang: RwSignal<Language>,
    turned: RwSignal<bool>,
}

impl I18n {
    /// Wraps the loaded text, the language signal and the signal that says
    /// whether the board is turned (portrait).
    #[must_use]
    pub fn new(texts: Texts, lang: RwSignal<Language>, turned: RwSignal<bool>) -> Self {
        Self {
            texts: StoredValue::new_local(texts),
            lang,
            turned,
        }
    }

    /// The sentence for a clue, worded for the board's current orientation.
    #[must_use]
    pub fn clue(&self, clue: &Clue, name: impl Fn(Tile) -> Option<Name>) -> String {
        let (language, turned) = (self.lang.get(), self.turned.get());
        self.texts.with_value(|t| {
            t.get(language)
                .clue_turned(clue, turned, name)
                .unwrap_or_else(|e| format!("[{e:?}]"))
        })
    }
    /// The current language. Reading it inside a closure subscribes to changes.
    #[must_use]
    pub fn language(&self) -> Language {
        self.lang.get()
    }

    /// Sets the language.
    pub fn set(&self, language: Language) {
        self.lang.set(language);
    }

    /// A message, or its error shown in brackets so it is never silent.
    #[must_use]
    ///
    /// On a turned board a message may have a `-turned` variant, which is used
    /// in its place.
    pub fn say(&self, id: &str, args: &[(&str, &str)]) -> String {
        let (language, turned) = (self.lang.get(), self.turned.get());
        self.texts.with_value(|t| {
            let text = t.get(language);
            let variant = format!("{id}-turned");
            let id = if turned && text.has_message(&variant) {
                variant.as_str()
            } else {
                id
            };
            text.format(id, args).unwrap_or_else(|e| format!("[{e:?}]"))
        })
    }

    /// Runs `f` with the current language's text.
    pub fn text<R>(&self, f: impl FnOnce(&Text) -> R) -> R {
        let language = self.lang.get();
        self.texts.with_value(|t| f(t.get(language)))
    }
}

/// The language to start in: the player's choice, else the browser's, else
/// English.
#[must_use]
pub fn initial_language(data: &PlayerData, browser: Option<&str>) -> Language {
    match data.settings.language {
        Some(Lang::English) => Language::English,
        Some(Lang::Spanish) => Language::Spanish,
        None => match browser {
            Some(tag) if tag.to_ascii_lowercase().starts_with("es") => Language::Spanish,
            _ => Language::English,
        },
    }
}

/// The settings value for a language.
#[must_use]
pub const fn lang_setting(language: Language) -> Lang {
    match language {
        Language::English => Lang::English,
        Language::Spanish => Lang::Spanish,
    }
}

/// The `lang` attribute value for a language.
#[must_use]
pub const fn html_lang(language: Language) -> &'static str {
    match language {
        Language::English => "en",
        Language::Spanish => "es",
    }
}

#[cfg(test)]
mod tests {
    use super::{html_lang, initial_language};
    use zebra_core::language::Language;
    use zebra_data::{Lang, PlayerData};

    #[test]
    fn a_stored_choice_wins_over_the_browser() {
        let mut data = PlayerData::default();
        data.settings.language = Some(Lang::English);
        assert_eq!(initial_language(&data, Some("es-MX")), Language::English);
        data.settings.language = Some(Lang::Spanish);
        assert_eq!(initial_language(&data, Some("en-US")), Language::Spanish);
    }

    #[test]
    fn without_a_choice_the_browser_decides_and_english_is_the_fallback() {
        let data = PlayerData::default();
        assert_eq!(initial_language(&data, Some("es-ES")), Language::Spanish);
        assert_eq!(initial_language(&data, Some("ES")), Language::Spanish);
        assert_eq!(initial_language(&data, Some("fr")), Language::English);
        assert_eq!(initial_language(&data, None), Language::English);
    }

    #[test]
    fn html_lang_matches_the_language() {
        assert_eq!(html_lang(Language::English), "en");
        assert_eq!(html_lang(Language::Spanish), "es");
    }
}
