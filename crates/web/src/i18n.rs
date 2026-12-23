//! The language in force, and every sentence in it.
//!
//! Every language is loaded once. `say` reads the language signal, so any
//! closure that calls it re-runs when the language changes.

use leptos::prelude::*;
use zebra_core::clue::Clue;
use zebra_core::grid::Tile;
use zebra_core::language::Language;
use zebra_core::tiles::Name;
use zebra_data::{Lang, PlayerData};
use zebra_text::{Arg, Text};

/// Every language's text.
pub struct Texts {
    english: Text,
    spanish: Text,
    french: Text,
    german: Text,
    portuguese: Text,
    russian: Text,
}

impl Texts {
    /// Loads every language.
    ///
    /// # Errors
    /// Returns a description if a compiled-in message file is unusable.
    pub fn load() -> Result<Self, String> {
        let load = |l| Text::new(l).map_err(|e| format!("{e:?}"));
        Ok(Self {
            english: load(Language::English)?,
            spanish: load(Language::Spanish)?,
            french: load(Language::French)?,
            german: load(Language::German)?,
            portuguese: load(Language::Portuguese)?,
            russian: load(Language::Russian)?,
        })
    }

    const fn get(&self, language: Language) -> &Text {
        match language {
            Language::English => &self.english,
            Language::Spanish => &self.spanish,
            Language::French => &self.french,
            Language::German => &self.german,
            Language::Portuguese => &self.portuguese,
            Language::Russian => &self.russian,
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
                .unwrap_or_else(|e| {
                    tracing::error!(error = ?e, "a clue could not be worded");
                    format!("[{e:?}]")
                })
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
    pub fn say(&self, id: &str, args: &[(&str, Arg<'_>)]) -> String {
        let (language, turned) = (self.lang.get(), self.turned.get());
        self.texts.with_value(|t| {
            let text = t.get(language);
            let variant = format!("{id}-turned");
            let id = if turned && text.has_message(&variant) {
                variant.as_str()
            } else {
                id
            };
            // Only the message id is logged; the arguments may hold what the
            // player typed.
            text.format(id, args).unwrap_or_else(|e| {
                tracing::error!(id, error = ?e, "a message could not be formatted");
                format!("[{e:?}]")
            })
        })
    }

    /// Runs `f` with the current language's text.
    pub fn text<R>(&self, f: impl FnOnce(&Text) -> R) -> R {
        let language = self.lang.get();
        self.texts.with_value(|t| f(t.get(language)))
    }
}

/// The language to start in: the player's choice, else the first of the
/// browser's preferred languages the game speaks, else English.
#[must_use]
pub fn initial_language(data: &PlayerData, browser: &[String]) -> Language {
    match data.settings.language {
        Some(chosen) => language_of_setting(chosen),
        None => browser
            .iter()
            .find_map(|tag| Language::from_tag(tag))
            .unwrap_or(Language::English),
    }
}

/// The language a saved setting names.
#[must_use]
pub const fn language_of_setting(setting: Lang) -> Language {
    match setting {
        Lang::English => Language::English,
        Lang::Spanish => Language::Spanish,
        Lang::French => Language::French,
        Lang::German => Language::German,
        Lang::Portuguese => Language::Portuguese,
        Lang::Russian => Language::Russian,
    }
}

/// The settings value for a language.
#[must_use]
pub const fn lang_setting(language: Language) -> Lang {
    match language {
        Language::English => Lang::English,
        Language::Spanish => Lang::Spanish,
        Language::French => Lang::French,
        Language::German => Lang::German,
        Language::Portuguese => Lang::Portuguese,
        Language::Russian => Lang::Russian,
    }
}

/// The `lang` attribute value for a language.
#[must_use]
pub const fn html_lang(language: Language) -> &'static str {
    language.tag()
}

#[cfg(test)]
mod tests {
    use super::{html_lang, initial_language, lang_setting, language_of_setting};
    use zebra_core::language::Language;
    use zebra_data::{Lang, PlayerData};

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|t| (*t).to_owned()).collect()
    }

    #[test]
    fn a_stored_choice_wins_over_the_browser() {
        let mut data = PlayerData::default();
        data.settings.language = Some(Lang::English);
        assert_eq!(
            initial_language(&data, &tags(&["es-MX"])),
            Language::English
        );
        data.settings.language = Some(Lang::Russian);
        assert_eq!(
            initial_language(&data, &tags(&["en-US"])),
            Language::Russian
        );
    }

    #[test]
    fn without_a_choice_the_browser_decides_and_english_is_the_fallback() {
        let data = PlayerData::default();
        for (tag, expected) in [
            ("es-ES", Language::Spanish),
            ("ES", Language::Spanish),
            ("fr-FR", Language::French),
            ("de-AT", Language::German),
            ("pt-BR", Language::Portuguese),
            ("pt-PT", Language::Portuguese),
            ("ru-RU", Language::Russian),
            ("ja-JP", Language::English),
        ] {
            assert_eq!(initial_language(&data, &tags(&[tag])), expected, "{tag}");
        }
        assert_eq!(initial_language(&data, &[]), Language::English);
    }

    #[test]
    fn the_first_supported_preference_wins() {
        let data = PlayerData::default();
        assert_eq!(
            initial_language(&data, &tags(&["ja", "fr-CA", "en"])),
            Language::French
        );
        assert_eq!(
            initial_language(&data, &tags(&["zh-CN", "pt-BR", "es", "en"])),
            Language::Portuguese
        );
    }

    #[test]
    fn only_the_primary_subtag_counts() {
        let data = PlayerData::default();
        for tag in ["es", "es-MX", "es-419", "es_AR", "ES-es"] {
            assert_eq!(
                initial_language(&data, &tags(&[tag])),
                Language::Spanish,
                "{tag}"
            );
        }
        // Other languages that merely start with the same letters.
        for tag in ["est", "et", "deu", "pl", ""] {
            assert_eq!(
                initial_language(&data, &tags(&[tag])),
                Language::English,
                "{tag}"
            );
        }
    }

    #[test]
    fn every_language_survives_being_saved_and_read_back() {
        for language in Language::ALL {
            assert_eq!(language_of_setting(lang_setting(language)), language);
            assert_eq!(html_lang(language), language.tag());
        }
    }
}
