//! The language in force, and every sentence in it.
//!
//! Only the starting language is parsed at boot; each remaining language is
//! parsed once on demand when first selected. `say` reads the language signal,
//! so any closure that calls it re-runs when the language changes.

use std::cell::OnceCell;

use leptos::prelude::*;
use zebra_core::clue::Clue;
use zebra_core::grid::Tile;
use zebra_core::language::Language;
use zebra_core::tiles::Name;
use zebra_core::tutorial::{DeadEnd, Reason};
use zebra_data::{Lang, PlayerData};
use zebra_text::{Arg, Text};

/// Compiled-in language bundles, loaded lazily on first use.
///
/// The starting language is parsed eagerly at boot so the first frame renders
/// without delay or missing strings. Each additional language is parsed once
/// on first switch and cached in its `OnceCell`.
pub struct Texts {
    initial_language: Language,
    initial: Box<Text>,
    english: OnceCell<Box<Text>>,
    spanish: OnceCell<Box<Text>>,
    french: OnceCell<Box<Text>>,
    german: OnceCell<Box<Text>>,
    portuguese: OnceCell<Box<Text>>,
    russian: OnceCell<Box<Text>>,
}

impl Texts {
    /// Loads only `initial` so boot avoids parsing unused message files.
    ///
    /// # Errors
    /// Returns a description if the compiled-in message file is unusable.
    pub fn load(initial: Language) -> Result<Self, String> {
        let loaded = Text::new(initial).map_err(|e| format!("{e:?}"))?;
        Ok(Self {
            initial_language: initial,
            initial: Box::new(loaded),
            english: OnceCell::new(),
            spanish: OnceCell::new(),
            french: OnceCell::new(),
            german: OnceCell::new(),
            portuguese: OnceCell::new(),
            russian: OnceCell::new(),
        })
    }

    const fn cell(&self, language: Language) -> &OnceCell<Box<Text>> {
        match language {
            Language::English => &self.english,
            Language::Spanish => &self.spanish,
            Language::French => &self.french,
            Language::German => &self.german,
            Language::Portuguese => &self.portuguese,
            Language::Russian => &self.russian,
        }
    }

    /// Reports whether `language` has already been parsed and cached.
    #[must_use]
    pub fn is_loaded(&self, language: Language) -> bool {
        language == self.initial_language || self.cell(language).get().is_some()
    }

    /// The starting language's text, always loaded at startup.
    #[must_use]
    pub fn fallback(&self) -> &Text {
        &self.initial
    }

    /// Returns `language`'s text, parsing and caching it on first access.
    ///
    /// # Errors
    /// Returns a description if the compiled-in message file is unusable.
    pub fn get_or_load(&self, language: Language) -> Result<&Text, String> {
        if language == self.initial_language {
            return Ok(&self.initial);
        }
        let cell = self.cell(language);
        if let Some(text) = cell.get() {
            return Ok(text);
        }
        let loaded = crate::perf::measure_scope("zebra:locale-load", || {
            Text::new(language).map_err(|e| format!("{e:?}"))
        })?;
        // Single-threaded cache: ignore `Err` if a re-entrant caller already set it.
        let _ = cell.set(Box::new(loaded));
        Ok(cell.get().map_or(&self.initial, Box::as_ref))
    }
}

/// A handle that is cheap to copy into closures.
#[derive(Clone, Copy)]
pub struct I18n {
    texts: StoredValue<Texts, LocalStorage>,
    lang: Memo<Language>,
    turned: RwSignal<bool>,
}

impl I18n {
    /// Wraps the loaded text, the derived language signal and the signal that
    /// says whether the board is turned (portrait).
    #[must_use]
    pub fn new(texts: Texts, lang: Memo<Language>, turned: RwSignal<bool>) -> Self {
        Self {
            texts: StoredValue::new_local(texts),
            lang,
            turned,
        }
    }

    /// The sentence for a clue, worded for the board's current orientation.
    #[must_use]
    pub fn clue(&self, clue: &Clue, name: impl Fn(Tile) -> Option<Name>) -> String {
        self.clue_dyn(*clue, &name)
    }

    #[inline(never)]
    fn clue_dyn(&self, clue: Clue, name: &dyn Fn(Tile) -> Option<Name>) -> String {
        let (language, turned) = (self.lang.get(), self.turned.get());
        self.texts.with_value(|t| {
            let text = match t.get_or_load(language) {
                Ok(text) => text,
                Err(e) => {
                    tracing::error!(?language, error = %e, "a locale could not be loaded");
                    return format!("[{e}]");
                }
            };
            text.clue_turned(&clue, turned, name).unwrap_or_else(|e| {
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

    /// True when the board is currently turned (portrait orientation).
    #[must_use]
    pub fn is_turned(&self) -> bool {
        self.turned.get()
    }

    /// Formats a structured tutorial [`Reason`] for the current language and
    /// board orientation.
    #[must_use]
    pub fn tutorial_reason(
        &self,
        reason: Reason,
        positions: &[u8],
        name: &dyn Fn(Tile) -> Option<Name>,
    ) -> String {
        let turned = self.turned.get();
        self.text(|t| {
            t.tutorial_reason(reason, positions, turned, name)
                .unwrap_or_else(|e| {
                    tracing::error!(error = ?e, "a tutorial reason could not be worded");
                    format!("[{e:?}]")
                })
        })
    }

    /// Formats a tutorial [`DeadEnd`] for the current language and orientation.
    #[must_use]
    pub fn tutorial_dead_end(&self, end: DeadEnd, name: &dyn Fn(Tile) -> Option<Name>) -> String {
        let turned = self.turned.get();
        self.text(|t| {
            t.tutorial_dead_end(end, turned, name).unwrap_or_else(|e| {
                tracing::error!(error = ?e, "a dead end could not be worded");
                format!("[{e:?}]")
            })
        })
    }

    /// Formats why `tile` still fits at `position` under the current clue.
    #[must_use]
    pub fn tutorial_still_fits(
        &self,
        tile: Tile,
        position: u8,
        witness: Option<&[(Tile, u8)]>,
        name: &dyn Fn(Tile) -> Option<Name>,
    ) -> String {
        self.text(|t| {
            t.tutorial_still_fits(tile, position, witness, name)
                .unwrap_or_else(|e| {
                    tracing::error!(error = ?e, "a tutorial witness could not be worded");
                    format!("[{e:?}]")
                })
        })
    }

    /// Formats a tutorial message naming 1-3 tiles with grammatical agreement.
    #[must_use]
    pub fn tutorial_tile_message(
        &self,
        id: &str,
        a: Tile,
        b: Option<Tile>,
        c: Option<Tile>,
        extra: &[(&str, Arg<'_>)],
        name: &dyn Fn(Tile) -> Option<Name>,
    ) -> String {
        self.text(|t| {
            t.tutorial_tile_message(id, a, b, c, extra, name)
                .unwrap_or_else(|e| {
                    tracing::error!(id, error = ?e, "a tutorial message could not be worded");
                    format!("[{e:?}]")
                })
        })
    }

    /// A message, or its error shown in brackets so it is never silent.
    ///
    /// On a turned board a message may have a `-turned` variant, which is used
    /// in its place.
    #[must_use]
    pub fn say(&self, id: &str, args: &[(&str, Arg<'_>)]) -> String {
        let (language, turned) = (self.lang.get(), self.turned.get());
        self.texts.with_value(|t| {
            let text = match t.get_or_load(language) {
                Ok(text) => text,
                Err(e) => {
                    tracing::error!(?language, error = %e, "a locale could not be loaded");
                    return format!("[{e}]");
                }
            };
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
        self.texts.with_value(|t| {
            let text = t.get_or_load(language).unwrap_or_else(|e| {
                tracing::error!(?language, error = %e, "a locale could not be loaded");
                t.fallback()
            });
            f(text)
        })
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
    setting.to_language()
}

/// The settings value for a language.
#[must_use]
pub const fn lang_setting(language: Language) -> Lang {
    Lang::from_language(language)
}

/// The `lang` attribute value for a language.
#[must_use]
pub const fn html_lang(language: Language) -> &'static str {
    language.tag()
}

#[cfg(test)]
mod tests {
    use super::{html_lang, initial_language, lang_setting, language_of_setting, Texts};
    use zebra_core::language::Language;
    use zebra_data::{Lang, PlayerData};
    use zebra_text::Text;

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

    #[test]
    fn lazy_load_only_parses_the_initial_language_until_switched() {
        let texts = Texts::load(Language::French).expect("initial French bundle");
        assert!(texts.is_loaded(Language::French));
        for other in Language::ALL.into_iter().filter(|&l| l != Language::French) {
            assert!(
                !texts.is_loaded(other),
                "{other:?} should remain unloaded at boot"
            );
        }

        let fr_direct = Text::new(Language::French).expect("direct French");
        assert_eq!(
            texts
                .get_or_load(Language::French)
                .expect("cached French")
                .message("title")
                .expect("title"),
            fr_direct.message("title").expect("title")
        );

        let es_first = texts.get_or_load(Language::Spanish).expect("lazy Spanish");
        assert!(texts.is_loaded(Language::Spanish));
        assert!(!texts.is_loaded(Language::English));
        assert!(!texts.is_loaded(Language::German));
        assert!(!texts.is_loaded(Language::Portuguese));
        assert!(!texts.is_loaded(Language::Russian));

        let es_second = texts
            .get_or_load(Language::Spanish)
            .expect("cached Spanish");
        assert!(std::ptr::eq(es_first, es_second));
    }

    #[test]
    fn every_language_loads_lazily_and_matches_direct_text() {
        let texts = Texts::load(Language::English).expect("initial English bundle");
        for language in Language::ALL {
            let lazy = texts.get_or_load(language).expect("lazy bundle");
            assert!(texts.is_loaded(language));
            let direct = Text::new(language).expect("direct bundle");
            assert_eq!(
                lazy.message("title").expect("lazy title"),
                direct.message("title").expect("direct title"),
                "{language:?}"
            );
        }
    }
}
