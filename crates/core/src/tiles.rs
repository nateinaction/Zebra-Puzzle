//! Tile sets: the art and names of tiles, with a versioned, strict schema.
//!
//! A tile is only an emoji, or a shape from a fixed list plus a color. A
//! tile set is a list of tile families; each category on a board is drawn
//! from one family, and no two categories share a family.

use std::sync::OnceLock;

use crate::language::Language;
use crate::tile_data;

/// The only schema version so far.
pub const SCHEMA_VERSION: u8 = 1;
/// Every family has at least this many tiles, so it fits any board.
pub const MIN_FAMILY_SIZE: usize = 8;

/// Grammatical gender of a tile's name in one language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    /// Masculine.
    Masculine,
    /// Feminine.
    Feminine,
    /// Neuter (German, Russian), or no grammatical gender at all (English).
    Neuter,
}

/// The forms of a name that the sentences of some languages need. A form a
/// language does not use is the name's plain text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forms {
    /// After a definite article or as the subject (German "rote Kreis", where
    /// the plain text is "roter Kreis").
    pub nominative: String,
    /// Genitive (Russian "слева от кошки").
    pub genitive: String,
    /// Dative (German "neben dem Bären").
    pub dative: String,
    /// Instrumental (Russian "рядом с кошкой").
    pub instrumental: String,
}

/// A tile's name in one language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    /// The words by themselves, as in a list or a label, with any adjective
    /// already agreeing in gender.
    pub text: String,
    /// The gender of the noun, which clue sentences agree with.
    pub gender: Gender,
    /// True if an article elides before the name (French "l'ours"), which
    /// then takes the place of the gender in the article.
    pub elides: bool,
    /// The other forms of the name.
    pub forms: Forms,
}

/// A tile's name in every supported language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names {
    /// English.
    pub english: Name,
    /// Spanish.
    pub spanish: Name,
    /// French.
    pub french: Name,
    /// German.
    pub german: Name,
    /// Portuguese.
    pub portuguese: Name,
    /// Russian.
    pub russian: Name,
}

impl Names {
    /// The name in `language`.
    #[must_use]
    pub const fn get(&self, language: Language) -> &Name {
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

/// The fixed list of shapes. Shape is unique within a family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// A circle.
    Circle,
    /// A square.
    Square,
    /// A triangle.
    Triangle,
    /// A diamond.
    Diamond,
    /// A pentagon.
    Pentagon,
    /// A hexagon.
    Hexagon,
    /// A star.
    Star,
    /// A cross.
    Cross,
}

/// The fixed palette for shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    /// Red.
    Red,
    /// Blue.
    Blue,
    /// Green.
    Green,
    /// Orange.
    Orange,
    /// Purple.
    Purple,
    /// Yellow.
    Yellow,
}

/// What a tile looks like.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Art {
    /// An emoji.
    Emoji(String),
    /// A shape drawn in a color.
    Shape(Shape, Color),
}

/// One tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileDef {
    /// How it looks.
    pub art: Art,
    /// What it is called.
    pub names: Names,
}

/// A named group of tiles; each category on a board is drawn from one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Family {
    /// Stable identifier, unique within its set.
    pub id: String,
    /// The tiles, one per position at most.
    pub tiles: Vec<TileDef>,
}

/// A named collection of families that the player can enable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileSet {
    /// Schema version this set was written for.
    pub version: u8,
    /// Stable identifier.
    pub id: String,
    /// The families.
    pub families: Vec<Family>,
}

/// Why a tile set was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileSetError {
    /// The set names a schema version this build does not know.
    UnknownVersion(u8),
    /// The set or a family has an empty or blank identifier.
    EmptyId,
    /// The set contains no families.
    NoFamilies,
    /// Two families in the set share an identifier.
    DuplicateFamily(String),
    /// A family has fewer than [`MIN_FAMILY_SIZE`] tiles.
    TooFewTiles(String),
    /// A family mixes emoji and shapes.
    MixedArt(String),
    /// Two tiles in a family are the same emoji.
    DuplicateEmoji(String),
    /// Two tiles in a family have the same shape.
    DuplicateShape(String),
    /// Two tiles in a family share a name in the same language.
    DuplicateName {
        /// The family with the repeated name.
        family: String,
        /// The language in which the name is repeated.
        language: Language,
    },
    /// A tile has an empty or blank name, form or emoji.
    EmptyText(String),
}

fn name_text_ok(name: &Name) -> bool {
    [
        name.text.as_str(),
        name.forms.nominative.as_str(),
        name.forms.genitive.as_str(),
        name.forms.dative.as_str(),
        name.forms.instrumental.as_str(),
    ]
    .into_iter()
    .all(|s| !s.trim().is_empty())
}

impl TileSet {
    /// Checks the set against the schema.
    ///
    /// # Errors
    /// Returns a [`TileSetError`] for an unknown version or a malformed set.
    pub fn validate(&self) -> Result<(), TileSetError> {
        if self.version != SCHEMA_VERSION {
            return Err(TileSetError::UnknownVersion(self.version));
        }
        if self.id.trim().is_empty() {
            return Err(TileSetError::EmptyId);
        }
        if self.families.is_empty() {
            return Err(TileSetError::NoFamilies);
        }
        for (i, family) in self.families.iter().enumerate() {
            if family.id.trim().is_empty() {
                return Err(TileSetError::EmptyId);
            }
            if self.families.iter().skip(i + 1).any(|f| f.id == family.id) {
                return Err(TileSetError::DuplicateFamily(family.id.clone()));
            }
            family.validate()?;
        }
        Ok(())
    }
}

impl Family {
    fn validate(&self) -> Result<(), TileSetError> {
        if self.tiles.len() < MIN_FAMILY_SIZE {
            return Err(TileSetError::TooFewTiles(self.id.clone()));
        }
        let all_emoji = self.tiles.iter().all(|t| matches!(t.art, Art::Emoji(_)));
        let all_shapes = self.tiles.iter().all(|t| matches!(t.art, Art::Shape(..)));
        if !all_emoji && !all_shapes {
            return Err(TileSetError::MixedArt(self.id.clone()));
        }
        for (i, tile) in self.tiles.iter().enumerate() {
            let names_ok = Language::ALL
                .iter()
                .all(|&l| name_text_ok(tile.names.get(l)));
            if !names_ok {
                return Err(TileSetError::EmptyText(self.id.clone()));
            }
            let later = self.tiles.iter().skip(i + 1);
            match &tile.art {
                Art::Emoji(e) if e.trim().is_empty() => {
                    return Err(TileSetError::EmptyText(self.id.clone()));
                }
                Art::Emoji(e) => {
                    if later.into_iter().any(|t| t.art == Art::Emoji(e.clone())) {
                        return Err(TileSetError::DuplicateEmoji(self.id.clone()));
                    }
                }
                Art::Shape(shape, _) => {
                    if later
                        .into_iter()
                        .any(|t| matches!(t.art, Art::Shape(s, _) if s == *shape))
                    {
                        return Err(TileSetError::DuplicateShape(self.id.clone()));
                    }
                }
            }
        }
        for language in Language::ALL {
            for (i, tile) in self.tiles.iter().enumerate() {
                let text = tile.names.get(language).text.as_str();
                if self
                    .tiles
                    .iter()
                    .skip(i + 1)
                    .any(|other| other.names.get(language).text == text)
                {
                    return Err(TileSetError::DuplicateName {
                        family: self.id.clone(),
                        language,
                    });
                }
            }
        }
        Ok(())
    }
}

/// A family chosen for a category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FamilyRef<'a> {
    /// The set it belongs to.
    pub set: &'a str,
    /// The family itself.
    pub family: &'a Family,
}

/// Why families could not be drawn for a board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawError {
    /// The enabled sets do not hold enough families that can share a board.
    /// Two families cannot share a board when they hold the same emoji.
    NotEnoughFamilies {
        /// How many were needed.
        needed: usize,
        /// The most the enabled sets can put on one board together.
        available: usize,
    },
}

/// The most search steps a draw may take before it gives up. The pool is a few
/// dozen families, so a board is found in a handful of steps; the ceiling only
/// matters for settings that cannot be met, where it ends the search.
const SEARCH_BUDGET: u32 = 200_000;

/// True if two families hold an emoji in common, so they cannot be on one board.
fn overlaps(a: &Family, b: &Family) -> bool {
    a.tiles
        .iter()
        .any(|t| matches!(&t.art, Art::Emoji(_)) && b.tiles.iter().any(|u| u.art == t.art))
}

fn clashes(clash: &[Vec<bool>], chosen: &[usize], candidate: usize) -> bool {
    chosen.iter().any(|&c| {
        clash
            .get(c)
            .and_then(|row| row.get(candidate))
            .copied()
            .unwrap_or(true)
    })
}

/// Chooses `needed` families that pairwise do not overlap, trying them in the
/// order given. `best` tracks the largest partial board reached along the way.
fn pick(
    pool: &[FamilyRef<'_>],
    clash: &[Vec<bool>],
    chosen: &mut Vec<usize>,
    from: usize,
    needed: usize,
    budget: &mut u32,
    best: &mut usize,
) -> bool {
    *best = (*best).max(chosen.len());
    if chosen.len() == needed {
        return true;
    }
    for i in from..pool.len() {
        if chosen.len() + (pool.len() - i) < needed {
            break;
        }
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        if clashes(clash, chosen, i) {
            continue;
        }
        chosen.push(i);
        if pick(pool, clash, chosen, i + 1, needed, budget, best) {
            return true;
        }
        chosen.pop();
    }
    false
}

/// Finds the largest pairwise-compatible subset size in `pool` (below
/// `needed`), pruning any branch that cannot beat `best`.
fn max_available(
    pool: &[FamilyRef<'_>],
    clash: &[Vec<bool>],
    chosen: &mut Vec<usize>,
    from: usize,
    needed: usize,
    budget: &mut u32,
    best: &mut usize,
) {
    *best = (*best).max(chosen.len());
    if *best + 1 >= needed {
        return;
    }
    for i in from..pool.len() {
        if chosen.len() + (pool.len() - i) <= *best {
            break;
        }
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        if clashes(clash, chosen, i) {
            continue;
        }
        chosen.push(i);
        max_available(pool, clash, chosen, i + 1, needed, budget, best);
        chosen.pop();
        if *best + 1 >= needed {
            return;
        }
    }
}

/// Draws one distinct family per category from the enabled sets, none of which
/// shares an emoji with another.
///
/// The choice is presentational: it is a function of `key` only, so a front
/// end can vary it without touching the puzzle. Whether a board can be drawn
/// does not depend on `key`.
///
/// # Errors
/// Returns [`DrawError::NotEnoughFamilies`] when the enabled sets cannot fill
/// the board.
pub fn draw_families<'a>(
    sets: &'a [TileSet],
    enabled: &[&str],
    categories: u8,
    key: u64,
) -> Result<Vec<FamilyRef<'a>>, DrawError> {
    let mut pool: Vec<FamilyRef<'a>> = sets
        .iter()
        .filter(|s| enabled.contains(&s.id.as_str()))
        .flat_map(|s| {
            s.families
                .iter()
                .map(|family| FamilyRef { set: &s.id, family })
        })
        .collect();
    let needed = usize::from(categories);
    let mut state = key;
    for i in (1..pool.len()).rev() {
        let j = usize::try_from(splitmix(&mut state) % (i as u64 + 1)).unwrap_or_default();
        pool.swap(i, j);
    }
    let clash: Vec<Vec<bool>> = pool
        .iter()
        .map(|a| pool.iter().map(|b| overlaps(a.family, b.family)).collect())
        .collect();
    let mut chosen = Vec::with_capacity(needed);
    let mut best = 0;
    let mut budget = SEARCH_BUDGET;
    if pick(
        &pool,
        &clash,
        &mut chosen,
        0,
        needed,
        &mut budget,
        &mut best,
    ) {
        Ok(chosen
            .into_iter()
            .filter_map(|i| pool.get(i).copied())
            .collect())
    } else {
        chosen.clear();
        let mut available_budget = SEARCH_BUDGET;
        max_available(
            &pool,
            &clash,
            &mut chosen,
            0,
            needed,
            &mut available_budget,
            &mut best,
        );
        Err(DrawError::NotEnoughFamilies {
            needed,
            available: best.min(needed.saturating_sub(1)),
        })
    }
}

/// `SplitMix64`: integer-only, so every target agrees.
fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The identifiers of every built-in tile set, in display order, without
/// building the full tile definitions.
#[must_use]
pub const fn builtin_ids() -> &'static [&'static str] {
    tile_data::BUILTIN_IDS
}

/// The built-in tile sets, built once and cached for the lifetime of the
/// process.
#[must_use]
pub fn builtin_sets() -> &'static [TileSet] {
    static BUILTIN: OnceLock<Vec<TileSet>> = OnceLock::new();
    BUILTIN.get_or_init(|| {
        let mut sets = tile_data::emoji_sets();
        sets.push(tile_data::shape_set());
        sets
    })
}

/// The built-in tile sets.
#[must_use]
pub fn builtin() -> Vec<TileSet> {
    builtin_sets().to_vec()
}

#[cfg(test)]
mod tests {
    use super::{
        builtin, draw_families, overlaps, splitmix, Art, DrawError, Family, Gender, Shape, TileSet,
        TileSetError, MIN_FAMILY_SIZE, SCHEMA_VERSION,
    };
    use crate::language::Language;

    fn all_ids(sets: &[TileSet]) -> Vec<&str> {
        sets.iter().map(|s| s.id.as_str()).collect()
    }

    fn shapes() -> TileSet {
        builtin().pop().expect("the shapes set comes last")
    }

    fn shape_family() -> Family {
        shapes().families[0].clone()
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn built_in_ids_match_built_in_sets() {
        let sets = super::builtin_sets();
        let ids: Vec<&str> = sets.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(super::builtin_ids(), ids.as_slice());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn built_in_sets_pass_their_own_schema() {
        for set in builtin() {
            assert_eq!(set.validate(), Ok(()), "{}", set.id);
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_tile_is_named_in_every_language() {
        for set in builtin() {
            for fam in &set.families {
                assert!(fam.tiles.len() >= MIN_FAMILY_SIZE);
                for tile in &fam.tiles {
                    for l in Language::ALL {
                        assert!(!tile.names.get(l).text.is_empty());
                    }
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn spanish_adjectives_agree_with_the_noun() {
        let set = &shapes();
        let names: Vec<(String, Gender)> = set.families[0]
            .tiles
            .iter()
            .map(|t| (t.names.spanish.text.clone(), t.names.spanish.gender))
            .collect();
        assert!(names.contains(&("círculo rojo".to_string(), Gender::Masculine)));
        assert!(names.contains(&("estrella roja".to_string(), Gender::Feminine)));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn names_carry_the_forms_each_language_needs() {
        let sets = builtin();
        let animals = &sets[0].families[0];
        let (dog, bear) = (&animals.tiles[0].names, &animals.tiles[5].names);
        // French: an article elides before a vowel (l'ours), not before a consonant.
        assert!(bear.french.elides && !dog.french.elides);
        assert_eq!(bear.french.text, "ours");
        // German: a weak noun takes -n in the dative.
        assert_eq!(bear.german.text, "Bär");
        assert_eq!(bear.german.forms.dative, "Bären");
        assert_eq!(dog.german.forms.dative, "Hund");
        // Russian: genitive and instrumental forms, and a gender.
        assert_eq!(dog.russian.forms.genitive, "собаки");
        assert_eq!(dog.russian.forms.instrumental, "собакой");
        assert_eq!(dog.russian.gender, Gender::Feminine);
        // A language that does not use a form has the plain text there.
        assert_eq!(dog.english.forms.genitive, "dog");
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn shape_names_agree_in_every_language_that_has_agreement() {
        let shapes = &shapes().families;
        let (red, blue) = (&shapes[0].tiles, &shapes[1].tiles);
        let (circle, diamond, star) = (&red[0].names, &red[3].names, &red[6].names);
        // German: strong by itself, weak after the article (-e), weak in the dative (-en).
        assert_eq!(circle.german.text, "roter Kreis");
        assert_eq!(diamond.german.text, "rote Raute");
        assert_eq!(red[1].names.german.text, "rotes Quadrat");
        assert_eq!(circle.german.forms.nominative, "rote Kreis");
        assert_eq!(circle.german.forms.dative, "roten Kreis");
        // Russian: adjective and noun agree in gender and case.
        assert_eq!(circle.russian.text, "красный круг");
        assert_eq!(circle.russian.forms.genitive, "красного круга");
        assert_eq!(circle.russian.forms.instrumental, "красным кругом");
        assert_eq!(star.russian.text, "красная звезда");
        assert_eq!(star.russian.forms.genitive, "красной звезды");
        assert_eq!(star.russian.forms.instrumental, "красной звездой");
        assert_eq!(blue[0].names.russian.text, "синий круг");
        assert_eq!(blue[0].names.russian.forms.genitive, "синего круга");
        assert_eq!(blue[6].names.russian.text, "синяя звезда");
        assert_eq!(blue[6].names.russian.forms.instrumental, "синей звездой");
        // French and Portuguese: the adjective follows the noun and agrees.
        assert_eq!(blue[6].names.french.text, "étoile bleue");
        assert!(blue[6].names.french.elides);
        assert_eq!(blue[0].names.french.text, "cercle bleu");
        assert_eq!(blue[6].names.portuguese.text, "estrela azul");
        assert_eq!(red[6].names.portuguese.text, "estrela vermelha");
        assert_eq!(red[0].names.portuguese.text, "círculo vermelho");
        // Unused forms still carry the full colored shape name, not the bare noun.
        assert_eq!(circle.english.forms.nominative, "red circle");
        assert_eq!(circle.spanish.forms.nominative, "círculo rojo");
        assert_eq!(blue[6].names.french.forms.nominative, "étoile bleue");
        assert_eq!(red[6].names.portuguese.forms.nominative, "estrela vermelha");
        assert_eq!(circle.german.forms.genitive, "roter Kreis");
        assert_eq!(circle.german.forms.instrumental, "roter Kreis");
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_tile_honors_the_forms_contract_in_every_language() {
        for set in builtin() {
            for fam in &set.families {
                for tile in &fam.tiles {
                    for language in Language::ALL {
                        let name = tile.names.get(language);
                        let forms = &name.forms;
                        for form in [
                            &forms.nominative,
                            &forms.genitive,
                            &forms.dative,
                            &forms.instrumental,
                        ] {
                            assert!(!form.is_empty(), "{}/{}: empty form", set.id, fam.id);
                            if matches!(tile.art, Art::Shape(..)) {
                                assert!(
                                    form.contains(' '),
                                    "{}/{} {language:?}: shape form {form:?} dropped its color",
                                    set.id,
                                    fam.id
                                );
                            }
                        }
                        match language {
                            Language::English
                            | Language::Spanish
                            | Language::French
                            | Language::Portuguese => {
                                assert_eq!(forms.nominative, name.text, "{language:?}");
                                assert_eq!(forms.genitive, name.text, "{language:?}");
                                assert_eq!(forms.dative, name.text, "{language:?}");
                                assert_eq!(forms.instrumental, name.text, "{language:?}");
                            }
                            Language::German => {
                                assert_eq!(forms.genitive, name.text, "German genitive");
                                assert_eq!(forms.instrumental, name.text, "German instrumental");
                            }
                            Language::Russian => {
                                assert_eq!(forms.nominative, name.text, "Russian nominative");
                                assert_eq!(forms.dative, name.text, "Russian dative");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn an_unknown_version_is_rejected() {
        let mut set = builtin().remove(0);
        set.version = SCHEMA_VERSION + 1;
        assert_eq!(
            set.validate(),
            Err(TileSetError::UnknownVersion(SCHEMA_VERSION + 1))
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn malformed_sets_are_rejected() {
        let make = |f: Family| TileSet {
            version: SCHEMA_VERSION,
            id: "x".into(),
            families: vec![f],
        };

        let mut dup_shape = shape_family();
        dup_shape.tiles[1].art = dup_shape.tiles[0].art.clone();
        assert_eq!(
            make(dup_shape).validate(),
            Err(TileSetError::DuplicateShape("red".into()))
        );

        let mut few = shape_family();
        few.tiles.pop();
        assert_eq!(
            make(few).validate(),
            Err(TileSetError::TooFewTiles("red".into()))
        );

        let mut mixed = shape_family();
        mixed.tiles[0].art = Art::Emoji("🐶".into());
        assert_eq!(
            make(mixed).validate(),
            Err(TileSetError::MixedArt("red".into()))
        );

        let mut unnamed = shape_family();
        unnamed.tiles[2].names.spanish.text.clear();
        assert_eq!(
            make(unnamed).validate(),
            Err(TileSetError::EmptyText("red".into()))
        );

        let mut dup_emoji = builtin().remove(0).families.remove(0);
        dup_emoji.tiles[1].art = dup_emoji.tiles[0].art.clone();
        assert_eq!(
            make(dup_emoji).validate(),
            Err(TileSetError::DuplicateEmoji("animals".into()))
        );

        let mut twin = shapes();
        twin.families[1].id = twin.families[0].id.clone();
        assert!(matches!(
            twin.validate(),
            Err(TileSetError::DuplicateFamily(_))
        ));

        let empty_set = TileSet {
            version: SCHEMA_VERSION,
            id: "empty".into(),
            families: Vec::new(),
        };
        assert_eq!(empty_set.validate(), Err(TileSetError::NoFamilies));

        let blank_set_id = TileSet {
            version: SCHEMA_VERSION,
            id: "   ".into(),
            families: vec![shape_family()],
        };
        assert_eq!(blank_set_id.validate(), Err(TileSetError::EmptyId));

        let mut blank_family_id = shape_family();
        blank_family_id.id = " \t ".into();
        assert_eq!(make(blank_family_id).validate(), Err(TileSetError::EmptyId));

        let mut blank_text = shape_family();
        blank_text.tiles[0].names.french.text = "  ".into();
        assert_eq!(
            make(blank_text).validate(),
            Err(TileSetError::EmptyText("red".into()))
        );

        let mut blank_emoji = builtin().remove(0).families.remove(0);
        blank_emoji.tiles[0].art = Art::Emoji(" \n ".into());
        assert_eq!(
            make(blank_emoji).validate(),
            Err(TileSetError::EmptyText("animals".into()))
        );

        for clear in [
            |f: &mut Family| f.tiles[0].names.german.forms.nominative = String::new(),
            |f: &mut Family| f.tiles[0].names.german.forms.nominative = "   ".into(),
            |f: &mut Family| f.tiles[0].names.russian.forms.genitive = String::new(),
            |f: &mut Family| f.tiles[0].names.russian.forms.genitive = "\t".into(),
            |f: &mut Family| f.tiles[0].names.german.forms.dative = String::new(),
            |f: &mut Family| f.tiles[0].names.german.forms.dative = " ".into(),
            |f: &mut Family| f.tiles[0].names.russian.forms.instrumental = String::new(),
            |f: &mut Family| f.tiles[0].names.russian.forms.instrumental = " \n".into(),
        ] {
            let mut fam = shape_family();
            clear(&mut fam);
            assert_eq!(
                make(fam).validate(),
                Err(TileSetError::EmptyText("red".into()))
            );
        }

        let mut dup_name = shape_family();
        dup_name.tiles[1].names.german.text = dup_name.tiles[0].names.german.text.clone();
        assert_eq!(
            make(dup_name).validate(),
            Err(TileSetError::DuplicateName {
                family: "red".into(),
                language: Language::German,
            })
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn shape_is_unique_within_a_family() {
        for set in builtin() {
            for fam in &set.families {
                let shapes: Vec<Shape> = fam
                    .tiles
                    .iter()
                    .filter_map(|t| {
                        if let Art::Shape(s, _) = t.art {
                            Some(s)
                        } else {
                            None
                        }
                    })
                    .collect();
                for (i, s) in shapes.iter().enumerate() {
                    assert!(!shapes[i + 1..].contains(s));
                }
            }
        }
    }

    // ADR 0001: tiles are told apart by more than colour. Within a family each
    // tile has its own name in each language (and its own shape or emoji).
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn tiles_in_a_family_are_distinguishable_by_name_in_every_language() {
        for set in builtin() {
            for fam in &set.families {
                for language in Language::ALL {
                    let mut names: Vec<&str> = fam
                        .tiles
                        .iter()
                        .map(|t| t.names.get(language).text.as_str())
                        .collect();
                    names.sort_unstable();
                    let before = names.len();
                    names.dedup();
                    assert_eq!(
                        before,
                        names.len(),
                        "{} / {} repeats a name in {language:?}",
                        set.id,
                        fam.id
                    );
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn families_that_can_share_a_board_never_share_a_tile_name() {
        let sets = builtin();
        let families: Vec<(&str, &Family)> = sets
            .iter()
            .flat_map(|s| s.families.iter().map(move |f| (s.id.as_str(), f)))
            .collect();
        for (i, (set_a, fam_a)) in families.iter().enumerate() {
            for (set_b, fam_b) in &families[i + 1..] {
                if overlaps(fam_a, fam_b) {
                    continue;
                }
                for language in Language::ALL {
                    for tile_a in &fam_a.tiles {
                        let name_a = tile_a.names.get(language).text.to_lowercase();
                        for tile_b in &fam_b.tiles {
                            let name_b = tile_b.names.get(language).text.to_lowercase();
                            assert_ne!(
                                name_a, name_b,
                                "{set_a}/{} and {set_b}/{} can share a board and both name a tile {name_a:?} in {language:?}",
                                fam_a.id, fam_b.id
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_board_never_draws_one_family_twice() {
        let sets = builtin();
        let all = all_ids(&sets);
        for key in 0..200 {
            let drawn = draw_families(&sets, &all, 8, key).expect("enough");
            let mut ids: Vec<(&str, &str)> = drawn
                .iter()
                .map(|f| (f.set, f.family.id.as_str()))
                .collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), 8);
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn drawing_respects_the_enabled_sets_and_is_deterministic() {
        let sets = builtin();
        let a = draw_families(&sets, &["shapes"], 5, 42).expect("enough");
        assert!(a.iter().all(|f| f.set == "shapes"));
        assert_eq!(a, draw_families(&sets, &["shapes"], 5, 42).expect("enough"));
        assert_eq!(
            draw_families(&sets, &["shapes"], 8, 1),
            Err(DrawError::NotEnoughFamilies {
                needed: 8,
                available: 6
            })
        );
        assert_eq!(
            draw_families(&sets, &[], 3, 1),
            Err(DrawError::NotEnoughFamilies {
                needed: 3,
                available: 0
            })
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_mixer_is_splitmix64() {
        // The first outputs of the published algorithm from a state of zero.
        let mut state = 0;
        let drawn = [0; 3].map(|_: u64| splitmix(&mut state));
        assert_eq!(
            drawn,
            [
                0xE220_A839_7B1D_CDAF,
                0x6E78_9E6A_A1B9_65F4,
                0x06C4_5D18_8009_454F
            ]
        );
    }

    /// A shared puzzle shows the same pictures to everyone, so a key must go on
    /// drawing the same families. The shapes set is used because new emoji
    /// families would rightly change what the full pool draws.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_key_always_draws_the_same_families() {
        let sets = builtin();
        for (key, expected) in [
            (0, ["purple", "green", "yellow", "orange"]),
            (42, ["purple", "orange", "red", "green"]),
            (u64::MAX, ["orange", "yellow", "red", "blue"]),
        ] {
            let drawn = draw_families(&sets, &["shapes"], 4, key).expect("enough");
            let ids: Vec<&str> = drawn.iter().map(|f| f.family.id.as_str()).collect();
            assert_eq!(ids, expected, "key {key}");
        }
    }

    fn emoji_of(f: &Family) -> Vec<&Art> {
        f.tiles.iter().map(|t| &t.art).collect()
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_themed_set_is_one_family_of_distinct_emoji() {
        let sets = builtin();
        for set in sets.iter().filter(|s| s.id != "shapes") {
            assert_eq!(set.families.len(), 1, "{}", set.id);
            assert_eq!(set.families[0].id, set.id);
            assert!(set.families[0].tiles.len() >= MIN_FAMILY_SIZE, "{}", set.id);
        }
        assert!(sets.len() > 30);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_built_in_emoji_family_has_at_least_nine_tiles_and_draws_cleanly() {
        let sets = builtin();
        let emoji_sets: Vec<&TileSet> = sets.iter().filter(|s| s.id != "shapes").collect();
        assert_eq!(emoji_sets.len(), 34);
        for set in &emoji_sets {
            for family in &set.families {
                assert!(
                    family.tiles.len() >= 9,
                    "{}/{} has only {} tiles; expected at least 9",
                    set.id,
                    family.id,
                    family.tiles.len()
                );
                assert!(
                    family
                        .tiles
                        .iter()
                        .all(|t| t.art != Art::Emoji("\u{1FAC8}".into())),
                    "{}/{} still uses Unicode 17.0 sasquatch emoji",
                    set.id,
                    family.id
                );
            }
        }
        let emoji_ids: Vec<&str> = emoji_sets.iter().map(|s| s.id.as_str()).collect();
        for categories in crate::params::MIN_CATEGORIES..=crate::grid::MAX_DIMENSION {
            for key in 0..20 {
                let drawn = draw_families(&sets, &emoji_ids, categories, key).expect("enough");
                assert_eq!(drawn.len(), usize::from(categories));
                for fam in &drawn {
                    for positions in crate::params::MIN_POSITIONS..=crate::grid::MAX_DIMENSION {
                        let subset = fam
                            .family
                            .tiles
                            .get(..usize::from(positions))
                            .expect("family has enough tiles for any valid board");
                        assert_eq!(subset.len(), usize::from(positions));
                    }
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_requested_themes_exist_and_split_nature_in_two() {
        let ids: Vec<String> = builtin().into_iter().map(|s| s.id).collect();
        for want in [
            "plants",
            "weather",
            "weapons",
            "birds",
            "occupations",
            "flags",
            "bugs",
            "farm",
            "wildlife",
            "ungulates",
            "herbivores",
            "carnivores",
            "mythical",
            "halloween",
            "christmas",
            "winter",
            "astronomy",
            "moon-phases",
            "fruit",
            "vegetables",
            "drinks",
            "desserts",
            "breakfast",
            "handheld",
            "sports",
            "music",
            "technology",
            "health",
            "sea",
        ] {
            assert!(ids.iter().any(|i| i == want), "missing {want}");
        }
        assert!(!ids.iter().any(|i| i == "nature"));
        let sets = builtin();
        let plants = emoji_of(
            &sets
                .iter()
                .find(|s| s.id == "plants")
                .expect("plants")
                .families[0],
        );
        assert!(
            plants.contains(&&Art::Emoji("🌻".into()))
                && plants.contains(&&Art::Emoji("🍀".into()))
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn jellyfish_is_among_the_first_sea_tiles_so_small_boards_have_it() {
        let sets = builtin();
        let sea = &sets.iter().find(|s| s.id == "sea").expect("sea").families[0];
        let at = sea
            .tiles
            .iter()
            .position(|t| t.names.english.text == "jellyfish")
            .expect("jellyfish");
        assert!(at < usize::from(crate::params::MIN_POSITIONS));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn no_board_shows_two_flags_that_look_alike_and_small_boards_have_the_us_flag() {
        let sets = builtin();
        let flags = &sets
            .iter()
            .find(|s| s.id == "flags")
            .expect("flags")
            .families[0];
        let at = |name: &str| {
            flags
                .tiles
                .iter()
                .position(|t| t.names.english.text == name)
        };
        assert!(
            at("flag of the United States").expect("US")
                < usize::from(crate::params::MIN_POSITIONS)
        );
        // Three upright bands with a white middle: Italy and Mexico beside France.
        assert_eq!(at("flag of Italy"), None);
        assert!(at("flag of France").expect("France") < usize::from(crate::grid::MAX_DIMENSION));
        assert!(at("flag of Mexico").expect("Mexico") >= usize::from(crate::grid::MAX_DIMENSION));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn sets_that_share_an_emoji_are_never_on_one_board() {
        let sets = builtin();
        let all = all_ids(&sets);
        for key in 0..100 {
            let drawn = draw_families(&sets, &all, 8, key).expect("enough");
            for (i, a) in drawn.iter().enumerate() {
                for b in &drawn[i + 1..] {
                    let (x, y) = (emoji_of(a.family), emoji_of(b.family));
                    assert!(
                        x.iter().all(|art| !y.contains(art)),
                        "{} and {} share an emoji",
                        a.family.id,
                        b.family.id
                    );
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn overlapping_sets_alone_cannot_fill_a_board_and_the_answer_ignores_the_key() {
        let sets = builtin();
        // Farm animals, ungulates and herbivores all share emoji, so only one fits.
        let three = ["farm", "ungulates", "herbivores"];
        assert!(draw_families(&sets, &three, 1, 5).is_ok());
        for key in 0..20 {
            assert_eq!(
                draw_families(&sets, &three, 2, key),
                Err(DrawError::NotEnoughFamilies {
                    needed: 2,
                    available: 1
                })
            );
        }
        // Overlap does not make a board impossible when others fill it.
        let mixed = ["farm", "ungulates", "herbivores", "music", "sports"];
        for key in 0..20 {
            assert!(draw_families(&sets, &mixed, 3, key).is_ok());
        }
        // When `needed` exceeds what can share a board, `available` still
        // reports the exact maximum compatible count.
        for key in 0..20 {
            assert_eq!(
                draw_families(&sets, &mixed, 4, key),
                Err(DrawError::NotEnoughFamilies {
                    needed: 4,
                    available: 3,
                })
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn draw_families_prunes_unreachable_branches_on_dense_overlap_graphs() {
        let base = builtin().remove(0).families.remove(0);
        // Build 28 families: 7 disjoint cliques of 4 mutually overlapping families
        // (max independent set is 7). Without remaining-pool pruning, searching for
        // 8 families explores far more nodes than with pruning.
        let mut families = Vec::new();
        for clique in 0..7usize {
            let shared = format!("C{clique}");
            for member in 0..4usize {
                let mut fam = base.clone();
                fam.id = format!("f-{clique}-{member}");
                for (t_idx, tile) in fam.tiles.iter_mut().enumerate() {
                    tile.art = if t_idx == 0 {
                        Art::Emoji(shared.clone())
                    } else {
                        Art::Emoji(format!("U-{clique}-{member}-{t_idx}"))
                    };
                }
                families.push(fam);
            }
        }
        let set = TileSet {
            version: SCHEMA_VERSION,
            id: "dense".into(),
            families,
        };
        let pool: Vec<super::FamilyRef<'_>> = set
            .families
            .iter()
            .map(|family| super::FamilyRef {
                set: &set.id,
                family,
            })
            .collect();
        let clash: Vec<Vec<bool>> = pool
            .iter()
            .map(|a| {
                pool.iter()
                    .map(|b| super::overlaps(a.family, b.family))
                    .collect()
            })
            .collect();
        let mut chosen = Vec::new();
        let mut best = 0;
        let mut budget = super::SEARCH_BUDGET;
        assert!(!super::pick(
            &pool,
            &clash,
            &mut chosen,
            0,
            8,
            &mut budget,
            &mut best
        ));
        assert!(
            budget > 0,
            "pruning should finish without exhausting SEARCH_BUDGET"
        );
        // Asking for 7 succeeds, and asking for 8 reports available = 7.
        assert!(draw_families(std::slice::from_ref(&set), &["dense"], 7, 1).is_ok());
        assert_eq!(
            draw_families(std::slice::from_ref(&set), &["dense"], 8, 1),
            Err(DrawError::NotEnoughFamilies {
                needed: 8,
                available: 7,
            })
        );
    }
}
