//! The text module: every sentence the game says, built from Fluent files
//! compiled into the bundle.
//!
//! It is pure: a language and some values in, a string out. Gender and
//! article agreement live in the message files, so a language is added with a
//! message file, not with code.

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;
use zebra_core::clue::Clue;
use zebra_core::grid::Tile;
use zebra_core::language::Language;
use zebra_core::tiles::{Gender, Name};

const ENGLISH: &str = include_str!("../locales/en.ftl");
const SPANISH: &str = include_str!("../locales/es.ftl");

/// The message file for each built-in language. Add a language by adding a
/// file and a line here.
fn source(language: Language) -> (&'static str, &'static str) {
    match language {
        Language::English => ("en", ENGLISH),
        Language::Spanish => ("es", SPANISH),
    }
}

/// Why a sentence could not be built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextError {
    /// The message file could not be read.
    BadSource(String),
    /// The file has no message with this id.
    MissingMessage(String),
    /// A message could not be filled in.
    Format(String),
    /// A clue mentions a tile that has no name.
    UnnamedTile(Tile),
}

/// The sentences of one language.
pub struct Text {
    bundle: FluentBundle<FluentResource>,
}

impl Text {
    /// The text for a built-in language.
    ///
    /// # Errors
    /// Returns a [`TextError`] if the compiled-in message file is unusable.
    pub fn new(language: Language) -> Result<Self, TextError> {
        let (tag, ftl) = source(language);
        Self::from_source(tag, ftl)
    }

    /// The text for any language, from its language tag and message file.
    ///
    /// # Errors
    /// Returns [`TextError::BadSource`] for a bad tag or a file that does not parse.
    pub fn from_source(tag: &str, ftl: &str) -> Result<Self, TextError> {
        let id: LanguageIdentifier = tag
            .parse()
            .map_err(|e| TextError::BadSource(format!("{tag:?}: {e:?}")))?;
        let resource = FluentResource::try_new(ftl.to_string())
            .map_err(|(_, errors)| TextError::BadSource(format!("{errors:?}")))?;
        let mut bundle = FluentBundle::new(vec![id]);
        // No invisible direction marks around values: the text is read by
        // screen readers and compared in tests.
        bundle.set_use_isolating(false);
        bundle
            .add_resource(resource)
            .map_err(|errors| TextError::BadSource(format!("{errors:?}")))?;
        Ok(Self { bundle })
    }

    /// A message with the given text arguments.
    ///
    /// # Errors
    /// Returns a [`TextError`] if the message is missing or cannot be filled in.
    pub fn format(&self, id: &str, args: &[(&str, &str)]) -> Result<String, TextError> {
        let message = self
            .bundle
            .get_message(id)
            .ok_or_else(|| TextError::MissingMessage(id.to_string()))?;
        let pattern = message
            .value()
            .ok_or_else(|| TextError::MissingMessage(id.to_string()))?;
        let mut fluent_args = FluentArgs::new();
        for &(key, value) in args {
            fluent_args.set(key, value.to_string());
        }
        let mut errors = Vec::new();
        let text = self
            .bundle
            .format_pattern(pattern, Some(&fluent_args), &mut errors);
        if errors.is_empty() {
            Ok(text.into_owned())
        } else {
            Err(TextError::Format(format!("{id}: {errors:?}")))
        }
    }

    /// True if the file defines a message with this id.
    #[must_use]
    pub fn has_message(&self, id: &str) -> bool {
        self.bundle.has_message(id)
    }

    /// The name of a tile family, for example `animals` or `red`.
    ///
    /// # Errors
    /// As [`Text::format`].
    pub fn family_name(&self, id: &str) -> Result<String, TextError> {
        self.message(&format!("family-{id}"))
    }

    /// A message with no arguments.
    ///
    /// # Errors
    /// As [`Text::format`].
    pub fn message(&self, id: &str) -> Result<String, TextError> {
        self.format(id, &[])
    }

    fn tile_phrase(&self, kind: &str, name: &Name) -> Result<String, TextError> {
        let g = match name.gender {
            Gender::Masculine => "m",
            Gender::Feminine => "f",
            Gender::Neuter => "n",
        };
        self.format(kind, &[("name", &name.text), ("g", g)])
    }

    /// The sentence for a clue. `name` says what each tile is called.
    ///
    /// # Errors
    /// Returns a [`TextError`] if a tile has no name or a message is unusable.
    pub fn clue(
        &self,
        clue: &Clue,
        name: impl Fn(Tile) -> Option<Name>,
    ) -> Result<String, TextError> {
        self.clue_turned(clue, false, name)
    }

    /// The sentence for a clue on a board that may be turned. Positions run
    /// left to right on a wide screen and top to bottom once the board is
    /// turned (portrait), so a "left of" clue reads "above" there.
    ///
    /// # Errors
    /// As [`Text::clue`].
    pub fn clue_turned(
        &self,
        clue: &Clue,
        turned: bool,
        name: impl Fn(Tile) -> Option<Name>,
    ) -> Result<String, TextError> {
        let named = |t: Tile| name(t).ok_or(TextError::UnnamedTile(t));
        match *clue {
            Clue::Near(a, b) => self.two("clue-near", &named(a)?, &named(b)?),
            Clue::Directional { left, right } => {
                let id = if turned {
                    "clue-directional-turned"
                } else {
                    "clue-directional"
                };
                self.two(id, &named(left)?, &named(right)?)
            }
            Clue::Vertical(a, b) => self.two("clue-vertical", &named(a)?, &named(b)?),
            Clue::Between { middle, a, b } => {
                let (m, a, b) = (named(middle)?, named(a)?, named(b)?);
                self.format(
                    "clue-between",
                    &[
                        ("a", &self.tile_phrase("tile-subject", &m)?),
                        ("b", &self.tile_phrase("tile-def", &a)?),
                        ("c", &self.tile_phrase("tile-def", &b)?),
                    ],
                )
            }
            Clue::Open { tile, position } => {
                let n = named(tile)?;
                self.format(
                    "clue-open",
                    &[
                        ("a", &self.tile_phrase("tile-subject", &n)?),
                        ("position", &(u16::from(position) + 1).to_string()),
                    ],
                )
            }
        }
    }

    fn two(&self, id: &str, a: &Name, b: &Name) -> Result<String, TextError> {
        self.format(
            id,
            &[
                ("a", &self.tile_phrase("tile-subject", a)?),
                ("b", &self.tile_phrase("tile-def", b)?),
                ("b_of", &self.tile_phrase("tile-of", b)?),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Text, TextError};
    use zebra_core::clue::Clue;
    use zebra_core::grid::Tile;
    use zebra_core::language::Language;
    use zebra_core::tiles::{builtin, Name};

    const EMOJI_FAMILIES: [&str; 3] = ["animals", "fruit", "food"];

    /// Category 0 is animals, 1 fruit, 2 food.
    fn name_in(language: Language) -> impl Fn(Tile) -> Option<Name> {
        let sets = builtin();
        move |t: Tile| {
            let id = EMOJI_FAMILIES.get(usize::from(t.category))?;
            let family = sets[0].families.iter().find(|f| f.id == *id)?;
            Some(
                family
                    .tiles
                    .get(usize::from(t.index))?
                    .names
                    .get(language)
                    .clone(),
            )
        }
    }

    fn tile(category: u8, index: u8) -> Tile {
        Tile { category, index }
    }

    fn say(language: Language, clue: Clue) -> String {
        Text::new(language)
            .expect("text")
            .clue(&clue, name_in(language))
            .expect("sentence")
    }

    // Animals: dog 0, cat 1, frog 7. Fruit: apple 0. Food: pizza 0.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn golden_english_sentences() {
        let l = Language::English;
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(0, 1))),
            "The dog is next to the cat."
        );
        assert_eq!(
            say(
                l,
                Clue::Directional {
                    left: tile(0, 0),
                    right: tile(0, 1)
                }
            ),
            "The dog is somewhere to the left of the cat."
        );
        assert_eq!(
            say(l, Clue::Vertical(tile(0, 0), tile(1, 0))),
            "The dog is in the same position as the apple."
        );
        assert_eq!(
            say(
                l,
                Clue::Between {
                    middle: tile(0, 0),
                    a: tile(1, 0),
                    b: tile(2, 0)
                }
            ),
            "The dog is directly between the apple and the pizza."
        );
        assert_eq!(
            say(
                l,
                Clue::Open {
                    tile: tile(0, 0),
                    position: 2
                }
            ),
            "The dog is in position 3."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_turned_board_reads_above_where_a_wide_one_reads_left() {
        let directional = Clue::Directional {
            left: tile(0, 0),
            right: tile(0, 1),
        };
        for (language, expected) in [
            (Language::English, "The dog is somewhere above the cat."),
            (
                Language::Spanish,
                "El perro está en algún lugar por encima del gato.",
            ),
        ] {
            let text = Text::new(language).expect("text");
            assert_eq!(
                text.clue_turned(&directional, true, name_in(language))
                    .expect("sentence"),
                expected
            );
            // Orientation does not change the other kinds.
            let near = Clue::Near(tile(0, 0), tile(0, 1));
            assert_eq!(
                text.clue_turned(&near, true, name_in(language)),
                text.clue(&near, name_in(language))
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn golden_spanish_sentences() {
        let l = Language::Spanish;
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(0, 1))),
            "El perro está al lado del gato."
        );
        assert_eq!(
            say(
                l,
                Clue::Directional {
                    left: tile(0, 0),
                    right: tile(0, 1)
                }
            ),
            "El perro está en algún lugar a la izquierda del gato."
        );
        assert_eq!(
            say(l, Clue::Vertical(tile(0, 0), tile(1, 0))),
            "El perro está en la misma posición que la manzana."
        );
        assert_eq!(
            say(
                l,
                Clue::Between {
                    middle: tile(0, 0),
                    a: tile(1, 0),
                    b: tile(2, 0)
                }
            ),
            "El perro está justo entre la manzana y la pizza."
        );
        assert_eq!(
            say(
                l,
                Clue::Open {
                    tile: tile(0, 0),
                    position: 2
                }
            ),
            "El perro está en la posición 3."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn spanish_articles_agree_with_every_gender_pairing() {
        let l = Language::Spanish;
        // masculine -> feminine, feminine -> masculine, feminine -> feminine
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(1, 0))),
            "El perro está al lado de la manzana."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(0, 0))),
            "La rana está al lado del perro."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(1, 0))),
            "La rana está al lado de la manzana."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn interface_strings_exist_in_both_languages() {
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            for id in [
                "title",
                "warning-unknown",
                "won",
                "lost",
                "failure-warning-only",
                "failure-loss-on-fail",
                "failure-quiet",
            ] {
                assert!(!text.message(id).expect(id).is_empty());
            }
            let warning = text
                .format("warning-broken", &[("number", "3"), ("clue", "x")])
                .expect("warning");
            assert!(warning.contains('3') && warning.ends_with('x'));
        }
    }

    // Every message English defines must exist in every other language.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_language_defines_every_message() {
        let ids: Vec<&str> = super::ENGLISH
            .lines()
            .filter(|l| l.starts_with(|c: char| c.is_ascii_lowercase()))
            .filter_map(|l| l.split_once(" =").map(|(id, _)| id))
            .collect();
        assert!(ids.len() > 40);
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            for id in &ids {
                assert!(text.has_message(id), "{l:?} lacks {id}");
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_built_in_family_has_a_name() {
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            for set in builtin() {
                for family in &set.families {
                    assert!(text.family_name(&family.id).is_ok(), "{l:?} {}", family.id);
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn an_unnamed_tile_and_a_missing_message_are_errors() {
        let text = Text::new(Language::English).expect("text");
        let clue = Clue::Near(tile(0, 0), tile(0, 1));
        assert_eq!(
            text.clue(&clue, |_| None),
            Err(TextError::UnnamedTile(tile(0, 0)))
        );
        assert!(matches!(
            text.message("nope"),
            Err(TextError::MissingMessage(_))
        ));
    }

    // The sentences come from the message file alone: a made-up language
    // needs no code.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_new_language_needs_only_a_message_file() {
        let ftl = "tile-subject = <{ $name }>\ntile-def = [{ $name }]\ntile-of = ({ $name })\nclue-near = { $a } ~ { $b } ~ { $b_of }\n";
        let text = Text::from_source("tlh", ftl).expect("text");
        let sentence = text
            .clue(
                &Clue::Near(tile(0, 0), tile(0, 1)),
                name_in(Language::English),
            )
            .expect("sentence");
        assert_eq!(sentence, "<dog> ~ [cat] ~ (cat)");
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn bad_sources_are_rejected() {
        assert!(matches!(
            Text::from_source("en", "this is = = not ftl {"),
            Err(TextError::BadSource(_))
        ));
        assert!(matches!(
            Text::from_source("!!", ""),
            Err(TextError::BadSource(_))
        ));
    }
}
