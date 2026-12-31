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
pub const MIN_FAMILY_SIZE: usize = 9;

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
    /// A half circle, flat side down.
    Semicircle,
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

impl Color {
    /// Every color in the fixed shape palette, in canonical order.
    pub const ALL: [Self; 6] = [
        Self::Red,
        Self::Blue,
        Self::Green,
        Self::Orange,
        Self::Purple,
        Self::Yellow,
    ];

    /// Stable lowercase identifier for this color (for example, as its shape
    /// family ID).
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Blue => "blue",
            Self::Green => "green",
            Self::Orange => "orange",
            Self::Purple => "purple",
            Self::Yellow => "yellow",
        }
    }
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

/// The most times one count may branch before it settles for the best it has.
/// The built-in sets need a few dozen at most; the ceiling is for sets whose
/// overlaps are much denser.
const BRANCH_BUDGET: u32 = 10_000;

/// Bitset over any number of families in a pool.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PoolBits(Vec<u64>);

impl PoolBits {
    fn full(len: usize) -> Self {
        let words = len.div_ceil(64);
        let mut out = vec![u64::MAX; words];
        let rem = len % 64;
        if rem != 0 {
            if let Some(last) = out.last_mut() {
                *last = (1u64 << rem) - 1;
            }
        }
        Self(out)
    }

    fn empty(len: usize) -> Self {
        Self(vec![0; len.div_ceil(64)])
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(|&w| w == 0)
    }

    fn set(&mut self, index: usize) {
        if let Some(w) = self.0.get_mut(index / 64) {
            *w |= 1u64 << (index % 64);
        }
    }

    fn clear(&mut self, index: usize) {
        if let Some(w) = self.0.get_mut(index / 64) {
            *w &= !(1u64 << (index % 64));
        }
    }

    fn contains(&self, index: usize) -> bool {
        self.0
            .get(index / 64)
            .is_some_and(|&w| (w >> (index % 64)) & 1 != 0)
    }

    fn without_row_and(&self, row: &Self, index: usize) -> Self {
        let mut out = self.clone();
        out.clear_row_and(row, index);
        out
    }

    fn clear_row_and(&mut self, row: &Self, index: usize) {
        for (w, &r) in self.0.iter_mut().zip(&row.0) {
            *w &= !r;
        }
        self.clear(index);
    }

    fn count_intersection(&self, other: &Self) -> u32 {
        self.0
            .iter()
            .zip(&other.0)
            .map(|(&a, &b)| (a & b).count_ones())
            .sum()
    }

    /// True when every family in `self & open` is either `extra` or in `neighbor_row`.
    fn intersection_subset_of_or(&self, open: &Self, neighbor_row: &Self, extra: usize) -> bool {
        for (wi, (&a, &b)) in self.0.iter().zip(&open.0).enumerate() {
            let mut allowed = neighbor_row.0.get(wi).copied().unwrap_or(0);
            if wi == extra / 64 {
                allowed |= 1u64 << (extra % 64);
            }
            if (a & b) & !allowed != 0 {
                return false;
            }
        }
        true
    }

    fn ones(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(wi, &word)| {
            let base = wi * 64;
            let mut bits = word;
            std::iter::from_fn(move || {
                if bits == 0 {
                    return None;
                }
                let tz = usize::try_from(bits.trailing_zeros()).ok()?;
                bits &= bits - 1;
                Some(base + tz)
            })
        })
    }
}

/// True if two families hold an emoji in common, so they cannot be on one board.
fn overlaps(a: &Family, b: &Family) -> bool {
    a.tiles
        .iter()
        .any(|t| matches!(&t.art, Art::Emoji(_)) && b.tiles.iter().any(|u| u.art == t.art))
}

/// The color of a monochromatic shape family, or `None` for emoji or mixed sets.
fn shape_color(family: &Family) -> Option<Color> {
    let first = match family.tiles.first()?.art {
        Art::Shape(_, color) => color,
        Art::Emoji(_) => return None,
    };
    family
        .tiles
        .iter()
        .all(|t| matches!(t.art, Art::Shape(_, c) if c == first))
        .then_some(first)
}

/// Relative pairwise perceptual separation between two shape colors across
/// common forms of color-vision deficiency (higher means more distinct;
/// `0` for identical colors).
///
/// Used by [`draw_families_for_board`] to prefer high-separation shape subsets
/// when fewer than all six shape families appear on a board.
#[must_use]
pub const fn color_separation(a: Color, b: Color) -> u16 {
    use Color::{Blue, Green, Orange, Purple, Red, Yellow};
    match (a, b) {
        (Red, Red)
        | (Blue, Blue)
        | (Green, Green)
        | (Orange, Orange)
        | (Purple, Purple)
        | (Yellow, Yellow) => 0,
        (Blue, Orange) | (Orange, Blue) => 251,
        (Red, Blue) | (Blue, Red) => 200,
        (Green, Purple) | (Purple, Green) => 194,
        (Purple, Yellow) | (Yellow, Purple) => 175,
        (Red, Purple) | (Purple, Red) => 174,
        (Blue, Yellow) | (Yellow, Blue) => 144,
        (Orange, Purple) | (Purple, Orange) => 112,
        (Red, Orange) | (Orange, Red) => 77,
        (Blue, Purple) | (Purple, Blue) => 61,
        (Green, Orange) | (Orange, Green) => 54,
        (Red, Yellow) | (Yellow, Red) => 49,
        (Green, Yellow) | (Yellow, Green) => 42,
        (Blue | Red, Green) | (Green, Blue | Red) => 39,
        (Orange, Yellow) | (Yellow, Orange) => 30,
    }
}

/// Evaluates the minimum and total pairwise [`color_separation`] among the
/// colors selected by `mask` in `available`.
fn subset_separation<T>(available: &[(T, Color)], mask: u8) -> (u16, u32) {
    let mut min_sep = u16::MAX;
    let mut sum_sep = 0u32;
    for (i, &(_, a)) in available.iter().enumerate() {
        if mask & (1u8 << i) == 0 {
            continue;
        }
        for (j, &(_, b)) in available.iter().enumerate().skip(i + 1) {
            if mask & (1u8 << j) == 0 {
                continue;
            }
            let sep = color_separation(a, b);
            min_sep = min_sep.min(sep);
            sum_sep += u32::from(sep);
        }
    }
    (min_sep, sum_sep)
}

/// When a draw includes multiple monochromatic shape families and the pool
/// holds spares, replaces the chosen shape categories with the exact max-min
/// separation subset that keeps the first drawn shape family.
///
/// Monochromatic shape families hold no emoji, so they never clash in
/// [`overlaps`] and swapping among pool shape families preserves clash-freeness
/// and board capacity.
fn prefer_separated_shapes<'a>(pool: &[FamilyRef<'a>], chosen: &mut [FamilyRef<'a>]) {
    let shape_categories: Vec<usize> = chosen
        .iter()
        .enumerate()
        .filter_map(|(cat, fam)| shape_color(fam.family).map(|_| cat))
        .collect();
    let available: Vec<(FamilyRef<'a>, Color)> = pool
        .iter()
        .filter_map(|&fam| shape_color(fam.family).map(|color| (fam, color)))
        .collect();
    let count = shape_categories.len();
    let total = available.len();
    if total > Color::ALL.len() {
        return;
    }
    let Some(first_category) = shape_categories.first().copied() else {
        return;
    };
    let Some(first_chosen) = chosen.get(first_category).copied() else {
        return;
    };
    if available
        .first()
        .is_none_or(|(fam, _)| fam != &first_chosen)
    {
        return;
    }

    let Some(best_mask) = (1u8..(1u8 << total))
        .filter(|&mask| mask & 1 != 0 && usize::try_from(mask.count_ones()) == Ok(count))
        .max_by_key(|&mask| {
            let (min_sep, sum_sep) = subset_separation(&available, mask);
            // Reversed bit order ranks earlier shuffled pool indices higher on ties.
            (min_sep, sum_sep, mask.reverse_bits())
        })
    else {
        return;
    };

    let picked = (0..total).filter(|&i| best_mask & (1u8 << i) != 0);
    for (category, idx) in shape_categories.into_iter().zip(picked) {
        if let (Some(dest), Some(&(fam, _))) = (chosen.get_mut(category), available.get(idx)) {
            *dest = fam;
        }
    }
}

/// The families of the enabled sets with at least `min_tiles` tiles, in display order.
fn enabled_families<'a>(
    sets: &'a [TileSet],
    enabled: &[&str],
    min_tiles: usize,
) -> Vec<FamilyRef<'a>> {
    sets.iter()
        .filter(|s| enabled.contains(&s.id.as_str()))
        .flat_map(|s| {
            s.families
                .iter()
                .filter(move |family| family.tiles.len() >= min_tiles)
                .map(|family| FamilyRef { set: &s.id, family })
        })
        .collect()
}

/// For each family, the others in the pool it cannot share a board with.
fn clash_rows(pool: &[FamilyRef<'_>]) -> Vec<PoolBits> {
    let n = pool.len();
    pool.iter()
        .enumerate()
        .map(|(i, a)| {
            let mut row = PoolBits::empty(n);
            for (j, b) in pool.iter().enumerate() {
                if i != j && overlaps(a.family, b.family) {
                    row.set(j);
                }
            }
            row
        })
        .collect()
}

/// The most families of `open` that can share one board. Exact unless `budget`
/// runs out, and never more than the truth.
fn most_together(rows: &[PoolBits], mut open: PoolBits, budget: &mut u32) -> usize {
    let empty = PoolBits::empty(rows.len());
    let row = |i: usize| rows.get(i).unwrap_or(&empty);
    let mut taken = 0;
    // Each turn removes at least one family from `open`.
    while !open.is_empty() {
        // A family whose clashes all clash with one another costs nothing to
        // take: at most one of that group could be on the board anyway.
        let free = open.ones().find(|&i| {
            let ri = row(i);
            // Check every neighbor `n` in `ri & open`: its clashes plus itself
            // must cover all of `ri & open`.
            open.ones()
                .filter(|&n| ri.contains(n))
                .all(|n| ri.intersection_subset_of_or(&open, row(n), n))
        });
        if let Some(i) = free {
            open.clear_row_and(row(i), i);
            taken += 1;
            continue;
        }
        let Some(i) = open
            .ones()
            .max_by_key(|&i| row(i).count_intersection(&open))
        else {
            break;
        };
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let mut without = open;
        without.clear(i);
        let with_open = without.without_row_and(row(i), i);
        let with = 1 + most_together(rows, with_open, budget);
        return taken + with.max(most_together(rows, without, budget));
    }
    taken
}

/// The most categories a board with `positions` positions drawn from the
/// enabled sets can have: the largest number of enabled families with at least
/// `positions` tiles of which no two share an emoji.
#[must_use]
pub fn largest_board_for(sets: &[TileSet], enabled: &[&str], positions: u8) -> usize {
    let pool = enabled_families(sets, enabled, usize::from(positions));
    let rows = clash_rows(&pool);
    most_together(&rows, PoolBits::full(pool.len()), &mut { BRANCH_BUDGET })
}

/// The most categories a board drawn from the enabled sets can have: the
/// largest number of their families of which no two share an emoji.
#[must_use]
pub fn largest_board(sets: &[TileSet], enabled: &[&str]) -> usize {
    largest_board_for(sets, enabled, 0)
}

/// The most positions a board drawn from the enabled sets can have, bounded by
/// [`crate::grid::MAX_POSITIONS`].
///
/// Returns the largest `p` for which at least [`crate::params::MIN_CATEGORIES`]
/// non-clashing enabled families have at least `p` tiles, falling back to the
/// largest family size present when fewer than `MIN_CATEGORIES` families fit,
/// or `0` when no sets are enabled.
#[must_use]
pub fn max_positions(sets: &[TileSet], enabled: &[&str]) -> u8 {
    let cap = usize::from(crate::grid::MAX_POSITIONS);
    let mut lengths: Vec<usize> = sets
        .iter()
        .filter(|s| enabled.contains(&s.id.as_str()))
        .flat_map(|s| s.families.iter().map(|f| f.tiles.len().min(cap)))
        .collect();
    if lengths.is_empty() {
        return 0;
    }
    lengths.sort_unstable();
    lengths.dedup();
    let min_cats = usize::from(crate::params::MIN_CATEGORIES);
    for &len in lengths.iter().rev() {
        if let Ok(p) = u8::try_from(len) {
            if largest_board_for(sets, enabled, p) >= min_cats {
                return p;
            }
        }
    }
    lengths
        .last()
        .and_then(|&n| u8::try_from(n).ok())
        .unwrap_or(0)
}

/// Draws one distinct family per category from the enabled sets, none of which
/// shares an emoji with another, requiring every drawn family to hold at least
/// `positions` tiles.
///
/// The choice is presentational: it is a function of `key` only, so a front
/// end can vary it without touching the puzzle. Whether a board can be drawn
/// does not depend on `key`.
///
/// # Errors
/// Returns [`DrawError::NotEnoughFamilies`] when the enabled sets cannot fill
/// the board.
pub fn draw_families_for_board<'a>(
    sets: &'a [TileSet],
    enabled: &[&str],
    categories: u8,
    positions: u8,
    key: u64,
) -> Result<Vec<FamilyRef<'a>>, DrawError> {
    let mut pool = enabled_families(sets, enabled, usize::from(positions));
    let needed = usize::from(categories);
    let mut state = key;
    for i in (1..pool.len()).rev() {
        let j = usize::try_from(splitmix(&mut state) % (i as u64 + 1)).unwrap_or_default();
        pool.swap(i, j);
    }
    let rows = clash_rows(&pool);
    let mut open = PoolBits::full(pool.len());
    let available = most_together(&rows, open.clone(), &mut { BRANCH_BUDGET });
    if available < needed {
        return Err(DrawError::NotEnoughFamilies { needed, available });
    }
    // Take each family in turn, unless the ones left could then not fill the
    // board.
    let mut chosen = Vec::with_capacity(needed);
    for ((i, &family), row) in pool.iter().enumerate().zip(&rows) {
        if chosen.len() == needed {
            break;
        }
        if !open.contains(i) {
            continue;
        }
        open.clear(i);
        let left = open.without_row_and(row, i);
        if chosen.len() + 1 + most_together(&rows, left.clone(), &mut { BRANCH_BUDGET }) >= needed {
            chosen.push(family);
            open = left;
        }
    }
    if chosen.len() == needed {
        prefer_separated_shapes(&pool, &mut chosen);
        Ok(chosen)
    } else {
        Err(DrawError::NotEnoughFamilies {
            needed,
            available: chosen.len(),
        })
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
    draw_families_for_board(sets, enabled, categories, 0, key)
}

/// Two enabled tile sets that cannot be on one board, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetClash<'a> {
    /// The set listed first.
    pub first: &'a str,
    /// The set listed second.
    pub second: &'a str,
    /// The art both hold, in the first set's order. Never empty.
    pub shared: Vec<&'a Art>,
}

/// Every pair of enabled sets that share an emoji, in display order. A set
/// never clashes with itself, so families of one set are not compared.
#[must_use]
pub fn clashing_sets<'a>(sets: &'a [TileSet], enabled: &[&str]) -> Vec<SetClash<'a>> {
    let on: Vec<&TileSet> = sets
        .iter()
        .filter(|s| enabled.contains(&s.id.as_str()))
        .collect();
    let emoji = |set: &'a TileSet| {
        set.families
            .iter()
            .flat_map(|f| &f.tiles)
            .map(|t| &t.art)
            .filter(|art| matches!(art, Art::Emoji(_)))
    };
    on.iter()
        .enumerate()
        .flat_map(|(i, &a)| on.iter().skip(i + 1).map(move |&b| (a, b)))
        .filter_map(|(a, b)| {
            let shared: Vec<&Art> = emoji(a)
                .filter(|art| emoji(b).any(|other| other == *art))
                .collect();
            (!shared.is_empty()).then_some(SetClash {
                first: &a.id,
                second: &b.id,
                shared,
            })
        })
        .collect()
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
        builtin, clashing_sets, draw_families, overlaps, splitmix, Art, DrawError, Family, Gender,
        Shape, TileSet, TileSetError, MIN_FAMILY_SIZE, SCHEMA_VERSION,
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
    fn shape_colors_have_unique_ids_matching_shape_families() {
        let ids: Vec<&str> = super::Color::ALL
            .into_iter()
            .map(super::Color::id)
            .collect();
        for (i, id) in ids.iter().enumerate() {
            assert!(!id.is_empty());
            assert!(!ids[i + 1..].contains(id), "duplicate color id {id}");
        }
        let shape_set = shapes();
        let family_ids: Vec<&str> = shape_set.families.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(family_ids, ids);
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
            (0, ["purple", "orange", "red", "blue"]),
            (u64::MAX, ["orange", "red", "blue", "purple"]),
        ] {
            let drawn = draw_families(&sets, &["shapes"], 4, key).expect("enough");
            let ids: Vec<&str> = drawn.iter().map(|f| f.family.id.as_str()).collect();
            assert_eq!(ids, expected, "key {key}");
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn color_separation_is_symmetric_and_positive_for_distinct_colors() {
        use super::{color_separation, Color};
        for &a in &Color::ALL {
            assert_eq!(color_separation(a, a), 0);
            for &b in &Color::ALL {
                assert_eq!(color_separation(a, b), color_separation(b, a));
                if a != b {
                    assert!(color_separation(a, b) > 0);
                }
            }
        }
        assert!(
            color_separation(Color::Blue, Color::Orange)
                > color_separation(Color::Red, Color::Green)
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn drawing_two_or_three_shape_families_avoids_confusable_pairs() {
        let sets = builtin();
        let mut seen_starts = std::collections::BTreeSet::new();
        let mut checked_purple_3 = false;
        let mut checked_purple_4 = false;
        let mut checked_red_3 = false;
        for key in 0..200u64 {
            let two = draw_families(&sets, &["shapes"], 2, key).expect("2 shapes fit");
            let ids2: Vec<&str> = two.iter().map(|f| f.family.id.as_str()).collect();
            seen_starts.insert(ids2[0]);
            for (a, b) in [
                ("red", "green"),
                ("orange", "yellow"),
                ("blue", "green"),
                ("green", "yellow"),
                ("red", "yellow"),
                ("green", "orange"),
                ("blue", "purple"),
                ("red", "orange"),
            ] {
                assert!(
                    !(ids2.contains(&a) && ids2.contains(&b)),
                    "key {key} drew confusable 2-shape pair ({a}, {b}): {ids2:?}"
                );
            }

            let three = draw_families(&sets, &["shapes"], 3, key).expect("3 shapes fit");
            let ids3: Vec<&str> = three.iter().map(|f| f.family.id.as_str()).collect();
            for (a, b) in [
                ("red", "green"),
                ("orange", "yellow"),
                ("blue", "green"),
                ("green", "yellow"),
                ("red", "yellow"),
            ] {
                assert!(
                    !(ids3.contains(&a) && ids3.contains(&b)),
                    "key {key} drew confusable pair ({a}, {b}) in 3-shape board: {ids3:?}"
                );
            }
            if ids3[0] == "purple" {
                checked_purple_3 = true;
                let mut sorted = ids3.clone();
                sorted.sort_unstable();
                assert_eq!(
                    sorted,
                    ["orange", "purple", "red"],
                    "key {key}: optimal 3-shape subset starting from purple has min_sep=77"
                );
            }
            if ids3[0] == "red" {
                checked_red_3 = true;
                let mut sorted = ids3.clone();
                sorted.sort_unstable();
                assert_eq!(
                    sorted,
                    ["blue", "orange", "red"],
                    "key {key}: optimal 3-shape subset starting from red maximizes sum_sep (527 > 363)"
                );
            }

            let four = draw_families(&sets, &["shapes"], 4, key).expect("4 shapes fit");
            let ids4: Vec<&str> = four.iter().map(|f| f.family.id.as_str()).collect();
            if ids4[0] == "purple" {
                checked_purple_4 = true;
                let mut sorted = ids4.clone();
                sorted.sort_unstable();
                assert_eq!(
                    sorted,
                    ["blue", "orange", "purple", "red"],
                    "key {key}: optimal 4-shape subset starting from purple has min_sep=61"
                );
            }
        }
        assert_eq!(
            seen_starts.len(),
            6,
            "all 6 shape colors can still appear across keys"
        );
        assert!(
            checked_purple_3 && checked_purple_4 && checked_red_3,
            "tested optimal subsets for purple (k=3, k=4) and red (k=3)"
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn drawing_all_six_shape_families_still_succeeds_and_mixed_draws_stay_separated() {
        let sets = builtin();
        assert_eq!(super::largest_board(&sets, &["shapes"]), 6);
        let mut purple_orders: Vec<Vec<&str>> = Vec::new();
        for key in 0..40u64 {
            let all_six = draw_families(&sets, &["shapes"], 6, key).expect("all 6 fit");
            let ids: Vec<&str> = all_six.iter().map(|f| f.family.id.as_str()).collect();
            if ids[0] == "purple" {
                purple_orders.push(ids.clone());
            }
            let mut unique = ids;
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), 6);
        }
        assert!(
            purple_orders.len() >= 2 && purple_orders.iter().any(|o| o != &purple_orders[0]),
            "6-of-6 shape draws must preserve shuffled order across keys starting with the same color: {purple_orders:?}"
        );

        // Mixed emoji + shapes: when 2 or 3 shape families land on the board,
        // they still avoid Red+Green and Orange+Yellow while staying
        // deterministic and overlap-free.
        let mixed = ["animals", "music", "shapes"];
        let mut saw_two_shapes = false;
        let mut saw_three_shapes = false;
        for key in 0..100u64 {
            let drawn = draw_families(&sets, &mixed, 4, key).expect("mixed 4 fit");
            assert_eq!(drawn, draw_families(&sets, &mixed, 4, key).expect("same"));
            let shape_ids: Vec<&str> = drawn
                .iter()
                .filter(|f| f.set == "shapes")
                .map(|f| f.family.id.as_str())
                .collect();
            if shape_ids.len() == 2 {
                saw_two_shapes = true;
            }
            if shape_ids.len() == 3 {
                saw_three_shapes = true;
            }
            if (2..=3).contains(&shape_ids.len()) {
                assert!(
                    !(shape_ids.contains(&"red") && shape_ids.contains(&"green")),
                    "mixed key {key} drew red+green: {shape_ids:?}"
                );
                assert!(
                    !(shape_ids.contains(&"orange") && shape_ids.contains(&"yellow")),
                    "mixed key {key} drew orange+yellow: {shape_ids:?}"
                );
            }
        }
        assert!(
            saw_two_shapes && saw_three_shapes,
            "mixed pool exercised 2- and 3-shape subsets"
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn tied_separation_follows_pool_order_and_oversized_shape_sets_do_not_overflow() {
        let sets = builtin();
        // In a 3-family {green, red, blue} set, green-red and green-blue both
        // have separation 39, so earlier shuffled pool order wins.
        let shapes_set = sets.iter().find(|s| s.id == "shapes").expect("shapes");
        let tied_set = TileSet {
            version: SCHEMA_VERSION,
            id: "tied-shapes".into(),
            families: shapes_set
                .families
                .iter()
                .filter(|f| matches!(f.id.as_str(), "green" | "red" | "blue"))
                .cloned()
                .collect(),
        };
        let mut saw_green_red = false;
        let mut saw_green_blue = false;
        for key in 0..60u64 {
            let full = draw_families(std::slice::from_ref(&tied_set), &["tied-shapes"], 3, key)
                .expect("3 tied shapes fit");
            let full_ids: Vec<&str> = full.iter().map(|f| f.family.id.as_str()).collect();
            let drawn = draw_families(std::slice::from_ref(&tied_set), &["tied-shapes"], 2, key)
                .expect("2 tied shapes fit");
            let ids: Vec<&str> = drawn.iter().map(|f| f.family.id.as_str()).collect();
            if full_ids[0] == "green" {
                assert_eq!(
                    ids,
                    &full_ids[..2],
                    "key {key}: tied separation must keep earlier shuffled pool order"
                );
                if ids == ["green", "red"] {
                    saw_green_red = true;
                } else if ids == ["green", "blue"] {
                    saw_green_blue = true;
                }
            }
        }
        assert!(
            saw_green_red && saw_green_blue,
            "tied separation must follow shuffled pool order (saw red={saw_green_red}, blue={saw_green_blue})"
        );

        // Synthetic shape set with > Color::ALL.len() families exits cleanly without overflow.
        let mut extra_families = shapes_set.families.clone();
        for extra in 0..3usize {
            let mut fam = shapes_set.families[extra].clone();
            fam.id = format!("extra-{extra}");
            extra_families.push(fam);
        }
        let oversized_set = TileSet {
            version: SCHEMA_VERSION,
            id: "many-shapes".into(),
            families: extra_families,
        };
        let drawn = draw_families(std::slice::from_ref(&oversized_set), &["many-shapes"], 3, 7)
            .expect("oversized shape set still draws");
        assert_eq!(drawn.len(), 3);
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
        assert_eq!(emoji_sets.len(), 41);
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
        let most = u8::try_from(super::largest_board(&sets, &emoji_ids)).expect("small");
        for categories in crate::params::MIN_CATEGORIES..=most {
            for key in 0..20 {
                let drawn = draw_families(&sets, &emoji_ids, categories, key).expect("enough");
                assert_eq!(drawn.len(), usize::from(categories));
                for fam in &drawn {
                    for positions in
                        crate::params::MIN_POSITIONS..=u8::try_from(MIN_FAMILY_SIZE).expect("small")
                    {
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
            "faces",
            "cat-faces",
            "hands",
            "night-out",
            "amusement-park",
            "office",
            "street-signs",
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
        // Three upright bands with a white middle, like France's.
        assert!(at("flag of France").is_some());
        assert_eq!(at("flag of Italy"), None);
        assert_eq!(at("flag of Mexico"), None);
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
    fn clashing_sets_name_each_pair_and_what_it_shares() {
        let sets = builtin();
        let clashes = clashing_sets(&sets, &["herbivores", "shapes", "music", "ungulates"]);
        assert_eq!(clashes.len(), 1);
        assert_eq!(
            (clashes[0].first, clashes[0].second),
            ("ungulates", "herbivores")
        );
        let shared = ["🦌", "🐪", "🦒", "🦓"].map(|e| Art::Emoji(e.into()));
        assert_eq!(clashes[0].shared, shared.iter().collect::<Vec<_>>());
        assert_eq!(clashing_sets(&sets, &["music", "sports", "shapes"]), []);
        assert_eq!(clashing_sets(&sets, &[]), []);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_carnivore_is_a_mammal_and_no_land_turtle_is_in_the_sea() {
        let sets = builtin();
        let names = |id: &str| -> Vec<&str> {
            let set = sets.iter().find(|s| s.id == id).expect("a built-in set");
            set.families[0]
                .tiles
                .iter()
                .map(|t| t.names.english.text.as_str())
                .collect()
        };
        assert_eq!(
            names("carnivores"),
            [
                "lion",
                "tiger",
                "wolf",
                "leopard",
                "seal",
                "otter",
                "polar bear",
                "fox",
                "badger"
            ]
        );
        assert!(!names("sea").contains(&"turtle"));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn groups_that_all_clash_give_one_family_each() {
        let base = builtin().remove(0).families.remove(0);
        // Build 28 families: 7 disjoint cliques of 4 mutually overlapping families
        // (one from each can share a board, so 7).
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
        assert_eq!(
            super::largest_board(std::slice::from_ref(&set), &["dense"]),
            7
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

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_set_together_fills_its_largest_board_and_max_positions() {
        let sets = super::builtin_sets();
        let all = super::builtin_ids();
        let most = super::largest_board(sets, all);
        assert_eq!(most, 41);
        assert_eq!(
            super::max_positions(sets, all),
            u8::try_from(MIN_FAMILY_SIZE).expect("small")
        );
        let cats = u8::try_from(most).expect("fits u8");
        for key in 0..20 {
            let drawn = draw_families(sets, all, cats, key).expect("fits");
            assert_eq!(drawn.len(), most);
            for (i, a) in drawn.iter().enumerate() {
                assert!(drawn
                    .iter()
                    .skip(i + 1)
                    .all(|b| !overlaps(a.family, b.family)));
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn pool_search_scales_past_128_families_without_truncation() {
        let base = builtin().remove(0).families.remove(0);
        let families: Vec<Family> = (0..140usize)
            .map(|idx| {
                let mut fam = base.clone();
                fam.id = format!("f-{idx}");
                for (t_idx, tile) in fam.tiles.iter_mut().enumerate() {
                    tile.art = Art::Emoji(format!("E-{idx}-{t_idx}"));
                }
                fam
            })
            .collect();
        let set = TileSet {
            version: SCHEMA_VERSION,
            id: "many".into(),
            families,
        };
        assert_eq!(
            super::largest_board(std::slice::from_ref(&set), &["many"]),
            140
        );
        let drawn = draw_families(std::slice::from_ref(&set), &["many"], 140, 7).expect("140 fit");
        assert_eq!(drawn.len(), 140);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_largest_board_matches_trying_every_combination() {
        let sets = super::builtin_sets();
        let clashing = [
            "animals",
            "farm",
            "wildlife",
            "ungulates",
            "herbivores",
            "carnivores",
            "christmas",
            "winter",
            "birds",
            "breakfast",
            "fruit",
            "food",
        ];
        for key in 0..60u64 {
            let mut state = key;
            let on: Vec<&str> = clashing
                .into_iter()
                .filter(|_| splitmix(&mut state) & 1 == 1)
                .collect();
            let pool = super::enabled_families(sets, &on, 0);
            let rows = super::clash_rows(&pool);
            let brute = (0..1u128 << pool.len())
                .filter(|&pick| {
                    (0..pool.len()).all(|i| {
                        (pick >> i) & 1 == 0 || rows[i].ones().all(|j| (pick >> j) & 1 == 0)
                    })
                })
                .map(u128::count_ones)
                .max();
            let most = u32::try_from(super::largest_board(sets, &on)).ok();
            assert_eq!(most, brute, "{on:?}");
        }
    }
}
