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
const FRENCH: &str = include_str!("../locales/fr.ftl");
const GERMAN: &str = include_str!("../locales/de.ftl");
const PORTUGUESE: &str = include_str!("../locales/pt.ftl");
const RUSSIAN: &str = include_str!("../locales/ru.ftl");

/// The message file for each built-in language. Add a language by adding a
/// file and a line here.
fn source(language: Language) -> &'static str {
    match language {
        Language::English => ENGLISH,
        Language::Spanish => SPANISH,
        Language::French => FRENCH,
        Language::German => GERMAN,
        Language::Portuguese => PORTUGUESE,
        Language::Russian => RUSSIAN,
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
        Self::from_source(language.tag(), source(language))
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
            Clue::Near(a, b) => self.sentence("clue-near", &named(a)?, &[("b", &named(b)?)], &[]),
            Clue::Directional { left, right } => {
                let id = if turned {
                    "clue-directional-turned"
                } else {
                    "clue-directional"
                };
                self.sentence(id, &named(left)?, &[("b", &named(right)?)], &[])
            }
            Clue::Vertical(a, b) => {
                self.sentence("clue-vertical", &named(a)?, &[("b", &named(b)?)], &[])
            }
            Clue::Between { middle, a, b } => self.sentence(
                "clue-between",
                &named(middle)?,
                &[("b", &named(a)?), ("c", &named(b)?)],
                &[],
            ),
            Clue::Open { tile, position } => self.sentence(
                "clue-open",
                &named(tile)?,
                &[],
                &[("position", (u16::from(position) + 1).to_string())],
            ),
        }
    }

    /// One tile in a sentence, by the message `kind` names. The message sees
    /// the name in every form it has, and the gender as `m`, `f` or `n`, or
    /// `e` where an article elides.
    fn tile_phrase(&self, kind: &str, name: &Name) -> Result<String, TextError> {
        let g = match (name.elides, name.gender) {
            (true, _) => "e",
            (false, Gender::Masculine) => "m",
            (false, Gender::Feminine) => "f",
            (false, Gender::Neuter) => "n",
        };
        self.format(
            kind,
            &[
                ("name", &name.text),
                ("nom", &name.forms.nominative),
                ("gen", &name.forms.genitive),
                ("dat", &name.forms.dative),
                ("ins", &name.forms.instrumental),
                ("g", g),
            ],
        )
    }

    /// The phrases for a tile that is not the subject of its sentence, as the
    /// arguments of the clue message: `{key}` after a plain preposition or
    /// conjunction, `{key}_of` after one that takes "of", and `{key}_dat` and
    /// `{key}_ins` where the language has a dative or instrumental case (a
    /// language that has none simply does not define those messages).
    fn object_phrases(&self, key: &str, name: &Name) -> Result<Vec<(String, String)>, TextError> {
        let mut phrases = vec![
            (key.to_string(), self.tile_phrase("tile-def", name)?),
            (format!("{key}_of"), self.tile_phrase("tile-of", name)?),
        ];
        for (suffix, message) in [("dat", "tile-dat"), ("ins", "tile-ins")] {
            if self.has_message(message) {
                phrases.push((format!("{key}_{suffix}"), self.tile_phrase(message, name)?));
            }
        }
        Ok(phrases)
    }

    /// A clue message with a subject tile and some other tiles, named `b`, `c`.
    fn sentence(
        &self,
        id: &str,
        subject: &Name,
        others: &[(&str, &Name)],
        extra: &[(&str, String)],
    ) -> Result<String, TextError> {
        let mut owned = vec![("a".to_string(), self.tile_phrase("tile-subject", subject)?)];
        for (key, name) in others {
            owned.extend(self.object_phrases(key, name)?);
        }
        owned.extend(extra.iter().map(|(k, v)| ((*k).to_string(), v.clone())));
        let args: Vec<(&str, &str)> = owned
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        self.format(id, &args).map(capitalized)
    }
}

/// The text with its first letter in capitals, for a language whose sentences
/// begin with a name that has no article (Russian "собака" is "Собака").
fn capitalized(text: String) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => text,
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
            let family = sets
                .iter()
                .flat_map(|s| s.families.iter())
                .find(|f| f.id == *id)?;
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

    /// The five kinds of clue over the same tiles, and the turned wording.
    /// Animals: dog 0, cat 1, rabbit 3, bear 5, frog 7. Fruit: apple 0,
    /// orange 4. Food: pizza 0.
    fn five_sentences(language: Language) -> [String; 6] {
        let text = Text::new(language).expect("text");
        let names = name_in(language);
        let say =
            |clue: &Clue, turned: bool| text.clue_turned(clue, turned, &names).expect("sentence");
        let directional = Clue::Directional {
            left: tile(0, 0),
            right: tile(0, 1),
        };
        [
            say(&Clue::Near(tile(0, 0), tile(0, 1)), false),
            say(&directional, false),
            say(&directional, true),
            say(&Clue::Vertical(tile(0, 0), tile(1, 0)), false),
            say(
                &Clue::Between {
                    middle: tile(0, 0),
                    a: tile(1, 0),
                    b: tile(2, 0),
                },
                false,
            ),
            say(
                &Clue::Open {
                    tile: tile(0, 0),
                    position: 2,
                },
                false,
            ),
        ]
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn golden_sentences_in_the_other_languages() {
        for (language, expected) in [
            (
                Language::French,
                [
                    "Le chien est à côté du chat.",
                    "Le chien est quelque part à gauche du chat.",
                    "Le chien est quelque part au-dessus du chat.",
                    "Le chien est dans la même position que la pomme.",
                    "Le chien est juste entre la pomme et la pizza.",
                    "Le chien est en position 3.",
                ],
            ),
            (
                Language::German,
                [
                    "Der Hund ist neben der Katze.",
                    "Der Hund ist irgendwo links von der Katze.",
                    "Der Hund ist irgendwo oberhalb von der Katze.",
                    "Der Hund ist in derselben Position wie der Apfel.",
                    "Der Hund ist direkt zwischen dem Apfel und der Pizza.",
                    "Der Hund ist in Position 3.",
                ],
            ),
            (
                Language::Portuguese,
                [
                    "O cão está ao lado do gato.",
                    "O cão está em algum lugar à esquerda do gato.",
                    "O cão está em algum lugar acima do gato.",
                    "O cão está na mesma posição que a maçã.",
                    "O cão está exatamente entre a maçã e a pizza.",
                    "O cão está na posição 3.",
                ],
            ),
            (
                Language::Russian,
                [
                    "Собака рядом с кошкой.",
                    "Собака где-то слева от кошки.",
                    "Собака где-то выше кошки.",
                    "Собака в той же позиции, что и яблоко.",
                    "Собака точно между яблоком и пиццей.",
                    "Собака в позиции 3.",
                ],
            ),
        ] {
            assert_eq!(five_sentences(language), expected, "{language:?}");
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn french_articles_elide_and_agree() {
        let l = Language::French;
        // Elision before a vowel, whatever the gender: l'ours, de l'ours, l'orange.
        assert_eq!(
            say(l, Clue::Near(tile(0, 5), tile(0, 0))),
            "L'ours est à côté du chien."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(0, 5))),
            "Le chien est à côté de l'ours."
        );
        assert_eq!(
            say(l, Clue::Vertical(tile(0, 0), tile(1, 4))),
            "Le chien est dans la même position que l'orange."
        );
        // Feminine before a consonant and before a vowel.
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(1, 4))),
            "La grenouille est à côté de l'orange."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(1, 0))),
            "La grenouille est à côté de la pomme."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn german_names_take_the_case_the_clue_needs() {
        let l = Language::German;
        assert_eq!(
            say(l, Clue::Near(tile(0, 1), tile(0, 0))),
            "Die Katze ist neben dem Hund."
        );
        // A neuter noun, as subject and after "neben".
        assert_eq!(
            say(l, Clue::Near(tile(0, 3), tile(0, 1))),
            "Das Kaninchen ist neben der Katze."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(0, 3))),
            "Der Hund ist neben dem Kaninchen."
        );
        // A weak noun takes -n in the dative, but not as the subject.
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(0, 5))),
            "Der Hund ist neben dem Bären."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 5), tile(0, 0))),
            "Der Bär ist neben dem Hund."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn portuguese_articles_agree_with_every_gender_pairing() {
        let l = Language::Portuguese;
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(0, 0))),
            "A rã está ao lado do cão."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 0), tile(1, 0))),
            "O cão está ao lado da maçã."
        );
        assert_eq!(
            say(l, Clue::Near(tile(0, 7), tile(1, 0))),
            "A rã está ao lado da maçã."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn russian_names_take_the_case_the_clue_needs() {
        let l = Language::Russian;
        // The first letter is a capital, though the name is not.
        assert_eq!(
            say(l, Clue::Near(tile(0, 5), tile(0, 3))),
            "Медведь рядом с кроликом."
        );
        // Genitive after "слева от", instrumental after "рядом с" and "между".
        assert_eq!(
            say(
                l,
                Clue::Directional {
                    left: tile(0, 5),
                    right: tile(0, 3)
                }
            ),
            "Медведь где-то слева от кролика."
        );
        assert_eq!(
            say(
                l,
                Clue::Between {
                    middle: tile(0, 7),
                    a: tile(0, 5),
                    b: tile(0, 3)
                }
            ),
            "Лягушка точно между медведем и кроликом."
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn interface_strings_exist_in_every_language() {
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
                .format("warning-broken", &[("clue", "x")])
                .expect("warning");
            assert!(warning.ends_with('x'));
        }
    }

    // A message that names an argument nobody passes, or a message with a typo
    // in a variable, only fails when it is used. Format every message once with
    // every argument the game ever passes, in every language.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_message_formats_in_every_language() {
        let names = [
            "name",
            "nom",
            "gen",
            "dat",
            "ins",
            "g",
            "a",
            "b",
            "c",
            "b_of",
            "c_of",
            "b_dat",
            "c_dat",
            "b_ins",
            "c_ins",
            "position",
            "count",
            "family",
            "tile",
            "tiles",
            "clues",
            "clue",
            "max",
            "min",
            "kind",
            "wins",
            "losses",
            "sizes",
            "sets",
            "tips",
            "detail",
            "section",
            "needed",
            "available",
            "topic",
        ];
        let args: Vec<(&str, &str)> = names.iter().map(|&n| (n, "x")).collect();
        let ids: Vec<&str> = super::ENGLISH
            .lines()
            .filter(|l| l.starts_with(|c: char| c.is_ascii_lowercase()))
            .filter_map(|l| l.split_once(" =").map(|(id, _)| id))
            .collect();
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            for id in &ids {
                text.format(id, &args)
                    .unwrap_or_else(|e| panic!("{l:?} {id}: {e:?}"));
            }
        }
    }

    // Every clue over every pair of tiles of a family reads as a sentence, in
    // every language: no tile lacks a form, and no sentence is empty.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_clue_over_every_built_in_tile_makes_a_sentence() {
        let sets = builtin();
        for l in Language::ALL {
            let text = Text::new(l).expect("text");
            for set in &sets {
                for family in &set.families {
                    let name = |t: Tile| {
                        family
                            .tiles
                            .get(usize::from(t.index))
                            .map(|d| d.names.get(l).clone())
                    };
                    let count = u8::try_from(family.tiles.len()).expect("small");
                    for a in 0..count {
                        let b = (a + 1) % count;
                        let c = (a + 2) % count;
                        for clue in [
                            Clue::Near(tile(0, a), tile(0, b)),
                            Clue::Vertical(tile(0, a), tile(0, b)),
                            Clue::Between {
                                middle: tile(0, a),
                                a: tile(0, b),
                                b: tile(0, c),
                            },
                            Clue::Open {
                                tile: tile(0, a),
                                position: 0,
                            },
                        ] {
                            let sentence = text.clue(&clue, name).expect("sentence");
                            assert!(sentence.ends_with('.'), "{l:?} {sentence}");
                            assert!(
                                sentence.chars().next().is_some_and(char::is_uppercase),
                                "{l:?} {sentence}"
                            );
                        }
                    }
                }
            }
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
