//! Tile sets: the art and names of tiles, with a versioned, strict schema.
//!
//! A tile is only an emoji, or a shape from a fixed list plus a color. A
//! tile set is a list of tile families; each category on a board is drawn
//! from one family, and no two categories share a family.

use crate::language::Language;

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
    /// The language has no grammatical gender (English).
    Neuter,
}

/// A tile's name in one language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    /// The words, with any adjective already agreeing in gender.
    pub text: String,
    /// The gender of the noun, which clue sentences agree with.
    pub gender: Gender,
}

/// A tile's name in every supported language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names {
    /// English.
    pub english: Name,
    /// Spanish.
    pub spanish: Name,
}

impl Names {
    /// The name in `language`.
    #[must_use]
    pub const fn get(&self, language: Language) -> &Name {
        match language {
            Language::English => &self.english,
            Language::Spanish => &self.spanish,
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
    /// The set or a family has an empty identifier.
    EmptyId,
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
    /// A tile has an empty name or an empty emoji.
    EmptyText(String),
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
        if self.id.is_empty() {
            return Err(TileSetError::EmptyId);
        }
        for (i, family) in self.families.iter().enumerate() {
            if family.id.is_empty() {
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
                .all(|&l| !tile.names.get(l).text.is_empty());
            if !names_ok {
                return Err(TileSetError::EmptyText(self.id.clone()));
            }
            let later = self.tiles.iter().skip(i + 1);
            match &tile.art {
                Art::Emoji(e) if e.is_empty() => {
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
    /// The enabled sets hold fewer families than the board has categories.
    NotEnoughFamilies {
        /// How many were needed.
        needed: usize,
        /// How many the enabled sets hold.
        available: usize,
    },
}

/// Draws one distinct family per category from the enabled sets.
///
/// The choice is presentational: it is a function of `key` only, so a front
/// end can vary it without touching the puzzle.
///
/// # Errors
/// Returns [`DrawError::NotEnoughFamilies`] when too few families are enabled.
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
    if pool.len() < needed {
        return Err(DrawError::NotEnoughFamilies {
            needed,
            available: pool.len(),
        });
    }
    let mut state = key;
    for i in (1..pool.len()).rev() {
        let j = usize::try_from(splitmix(&mut state) % (i as u64 + 1)).unwrap_or_default();
        pool.swap(i, j);
    }
    pool.truncate(needed);
    Ok(pool)
}

/// `SplitMix64`: integer-only, so every target agrees.
fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn name(text: &str, gender: Gender) -> Name {
    Name {
        text: text.to_string(),
        gender,
    }
}

fn emoji(glyph: &str, en: &str, es: &str, es_gender: Gender) -> TileDef {
    TileDef {
        art: Art::Emoji(glyph.to_string()),
        names: Names {
            english: name(en, Gender::Neuter),
            spanish: name(es, es_gender),
        },
    }
}

fn family(id: &str, tiles: Vec<TileDef>) -> Family {
    Family {
        id: id.to_string(),
        tiles,
    }
}

/// Glyph, English name, Spanish name, Spanish gender.
type EmojiRow = (&'static str, &'static str, &'static str, Gender);

const M: Gender = Gender::Masculine;
const F: Gender = Gender::Feminine;

const ANIMALS: [EmojiRow; 8] = [
    ("🐶", "dog", "perro", M),
    ("🐱", "cat", "gato", M),
    ("🐭", "mouse", "ratón", M),
    ("🐰", "rabbit", "conejo", M),
    ("🦊", "fox", "zorro", M),
    ("🐻", "bear", "oso", M),
    ("🐼", "panda", "panda", M),
    ("🐸", "frog", "rana", F),
];

const FRUIT: [EmojiRow; 8] = [
    ("🍎", "apple", "manzana", F),
    ("🍌", "banana", "plátano", M),
    ("🍇", "grape", "uva", F),
    ("🍓", "strawberry", "fresa", F),
    ("🍊", "orange", "naranja", F),
    ("🍐", "pear", "pera", F),
    ("🍒", "cherry", "cereza", F),
    ("🍍", "pineapple", "piña", F),
];

const FOOD: [EmojiRow; 8] = [
    ("🍕", "pizza", "pizza", F),
    ("🍔", "burger", "hamburguesa", F),
    ("🍞", "bread", "pan", M),
    ("🧀", "cheese", "queso", M),
    ("🍩", "donut", "rosquilla", F),
    ("🍪", "cookie", "galleta", F),
    ("🥕", "carrot", "zanahoria", F),
    ("🌽", "corn", "maíz", M),
];

const VEHICLES: [EmojiRow; 8] = [
    ("🚗", "car", "coche", M),
    ("🚲", "bicycle", "bicicleta", F),
    ("✈️", "airplane", "avión", M),
    ("🚂", "train", "tren", M),
    ("⛵", "sailboat", "velero", M),
    ("🚀", "rocket", "cohete", M),
    ("🚌", "bus", "autobús", M),
    ("🛵", "scooter", "moto", F),
];

const NATURE: [EmojiRow; 8] = [
    ("🌳", "tree", "árbol", M),
    ("🌸", "flower", "flor", F),
    ("🍄", "mushroom", "seta", F),
    ("🌵", "cactus", "cactus", M),
    ("⭐", "star", "estrella", F),
    ("🌙", "moon", "luna", F),
    ("☀️", "sun", "sol", M),
    ("❄️", "snowflake", "copo de nieve", M),
];

const OBJECTS: [EmojiRow; 8] = [
    ("⚽", "ball", "balón", M),
    ("🎸", "guitar", "guitarra", F),
    ("📚", "book", "libro", M),
    ("🔑", "key", "llave", F),
    ("🎈", "balloon", "globo", M),
    ("🎁", "gift", "regalo", M),
    ("🔔", "bell", "campana", F),
    ("🏆", "trophy", "trofeo", M),
];

const SEA: [EmojiRow; 8] = [
    ("🐟", "fish", "pez", M),
    ("🐙", "octopus", "pulpo", M),
    ("🐢", "turtle", "tortuga", F),
    ("🐬", "dolphin", "delfín", M),
    ("🦀", "crab", "cangrejo", M),
    ("🐚", "shell", "concha", F),
    ("🦈", "shark", "tiburón", M),
    ("🐳", "whale", "ballena", F),
];

const CLOTHES: [EmojiRow; 8] = [
    ("👕", "shirt", "camiseta", F),
    ("👖", "trousers", "pantalón", M),
    ("🧢", "cap", "gorra", F),
    ("👟", "sneaker", "zapatilla", F),
    ("🧦", "sock", "calcetín", M),
    ("🧤", "glove", "guante", M),
    ("👒", "hat", "sombrero", M),
    ("🧣", "scarf", "bufanda", F),
];

fn emoji_family(id: &str, rows: &[EmojiRow]) -> Family {
    family(
        id,
        rows.iter()
            .map(|&(glyph, en, es, gender)| emoji(glyph, en, es, gender))
            .collect(),
    )
}

fn emoji_set() -> TileSet {
    TileSet {
        version: SCHEMA_VERSION,
        id: "emoji".to_string(),
        families: vec![
            emoji_family("animals", &ANIMALS),
            emoji_family("fruit", &FRUIT),
            emoji_family("food", &FOOD),
            emoji_family("vehicles", &VEHICLES),
            emoji_family("nature", &NATURE),
            emoji_family("objects", &OBJECTS),
            emoji_family("sea", &SEA),
            emoji_family("clothes", &CLOTHES),
        ],
    }
}

/// Shapes with their English and Spanish nouns and the Spanish gender.
const SHAPES: [(Shape, &str, &str, Gender); 8] = [
    (Shape::Circle, "circle", "círculo", Gender::Masculine),
    (Shape::Square, "square", "cuadrado", Gender::Masculine),
    (Shape::Triangle, "triangle", "triángulo", Gender::Masculine),
    (Shape::Diamond, "diamond", "rombo", Gender::Masculine),
    (Shape::Pentagon, "pentagon", "pentágono", Gender::Masculine),
    (Shape::Hexagon, "hexagon", "hexágono", Gender::Masculine),
    (Shape::Star, "star", "estrella", Gender::Feminine),
    (Shape::Cross, "cross", "cruz", Gender::Feminine),
];

/// Colors with the English word and the Spanish masculine and feminine forms.
const COLORS: [(Color, &str, &str, &str); 6] = [
    (Color::Red, "red", "rojo", "roja"),
    (Color::Blue, "blue", "azul", "azul"),
    (Color::Green, "green", "verde", "verde"),
    (Color::Orange, "orange", "naranja", "naranja"),
    (Color::Purple, "purple", "morado", "morada"),
    (Color::Yellow, "yellow", "amarillo", "amarilla"),
];

fn shape_set() -> TileSet {
    let families = COLORS
        .iter()
        .map(|&(color, en, es_m, es_f)| {
            let tiles = SHAPES
                .iter()
                .map(|&(shape, noun_en, noun_es, gender)| {
                    let adjective = if gender == Gender::Feminine {
                        es_f
                    } else {
                        es_m
                    };
                    TileDef {
                        art: Art::Shape(shape, color),
                        names: Names {
                            english: name(&format!("{en} {noun_en}"), Gender::Neuter),
                            spanish: name(&format!("{noun_es} {adjective}"), gender),
                        },
                    }
                })
                .collect();
            family(en, tiles)
        })
        .collect();
    TileSet {
        version: SCHEMA_VERSION,
        id: "shapes".to_string(),
        families,
    }
}

/// The built-in tile sets.
#[must_use]
pub fn builtin() -> Vec<TileSet> {
    vec![emoji_set(), shape_set()]
}

#[cfg(test)]
mod tests {
    use super::{
        builtin, draw_families, Art, DrawError, Family, Gender, Shape, TileSet, TileSetError,
        MIN_FAMILY_SIZE, SCHEMA_VERSION,
    };
    use crate::language::Language;

    fn shape_family() -> Family {
        builtin()[1].families[0].clone()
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
        let set = &builtin()[1];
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

        let mut twin = builtin().remove(1);
        twin.families[1].id = twin.families[0].id.clone();
        assert!(matches!(
            twin.validate(),
            Err(TileSetError::DuplicateFamily(_))
        ));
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
    fn a_board_never_draws_one_family_twice() {
        let sets = builtin();
        for key in 0..200 {
            let drawn = draw_families(&sets, &["emoji", "shapes"], 8, key).expect("enough");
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
}
