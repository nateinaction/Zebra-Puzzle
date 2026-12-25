//! A set of tiles, for tracking which ones a deduction step narrowed.

use std::ops::{BitOr, BitOrAssign};

use crate::clue::Clue;
use crate::grid::{Tile, MAX_CATEGORIES, MAX_POSITIONS};

/// Each word holds four categories of sixteen bits, one bit for each tile.
const CATEGORIES_PER_WORD: usize = 4;
const BITS_PER_CATEGORY: usize = 16;
const WORDS: usize = (MAX_CATEGORIES as usize).div_ceil(CATEGORIES_PER_WORD);

const _: () = {
    assert!(MAX_POSITIONS as usize <= BITS_PER_CATEGORY);
};

/// A set of tiles from a board of any supported size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TileMask([u64; WORDS]);

impl TileMask {
    /// No tiles.
    pub(crate) const EMPTY: Self = Self([0; WORDS]);
    /// Every tile.
    pub(crate) const FULL: Self = Self([u64::MAX; WORDS]);

    /// The tiles of one category, given as one bit for each index. Empty when
    /// no board has the category.
    #[inline]
    pub(crate) fn of_category(category: usize, bits: u16) -> Self {
        let mut mask = Self::EMPTY;
        if let Some(word) = mask.0.get_mut(category / CATEGORIES_PER_WORD) {
            *word = u64::from(bits) << (category % CATEGORIES_PER_WORD * BITS_PER_CATEGORY);
        }
        mask
    }

    /// One tile, or nothing if no board has it.
    #[inline]
    pub(crate) fn of_tile(tile: Tile) -> Self {
        if tile.category < MAX_CATEGORIES && tile.index < MAX_POSITIONS {
            Self::of_category(usize::from(tile.category), 1u16 << tile.index)
        } else {
            Self::EMPTY
        }
    }

    /// The tiles a clue names.
    #[inline]
    pub(crate) fn of_clue(clue: Clue) -> Self {
        match clue {
            Clue::Open { tile, .. } => Self::of_tile(tile),
            Clue::Vertical(a, b) | Clue::Near(a, b) | Clue::Directional { left: a, right: b } => {
                Self::of_tile(a) | Self::of_tile(b)
            }
            Clue::Between { middle, a, b } => {
                Self::of_tile(middle) | Self::of_tile(a) | Self::of_tile(b)
            }
        }
    }

    #[inline]
    pub(crate) fn is_empty(self) -> bool {
        self == Self::EMPTY
    }

    /// True if the two sets have a tile in common.
    #[inline]
    pub(crate) fn intersects(self, other: Self) -> bool {
        self.0.iter().zip(other.0).any(|(a, b)| a & b != 0)
    }

    /// True if the set has a tile of this category.
    #[inline]
    pub(crate) fn has_category(self, category: usize) -> bool {
        self.intersects(Self::of_category(category, u16::MAX))
    }

    /// How many tiles are in this set but not in `other`.
    #[cfg(test)]
    pub(crate) fn count_outside(self, other: Self) -> usize {
        self.0
            .iter()
            .zip(other.0)
            .map(|(a, b)| usize::try_from((a & !b).count_ones()).unwrap_or(0))
            .sum()
    }
}

impl BitOr for TileMask {
    type Output = Self;

    #[inline]
    fn bitor(mut self, other: Self) -> Self {
        self |= other;
        self
    }
}

impl BitOrAssign for TileMask {
    #[inline]
    fn bitor_assign(&mut self, other: Self) {
        for (word, more) in self.0.iter_mut().zip(other.0) {
            *word |= more;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TileMask;
    use crate::grid::{MAX_CATEGORIES, MAX_POSITIONS};
    use crate::testing::tile;

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_tile_of_the_largest_board_has_a_bit_of_its_own() {
        let mut seen = TileMask::EMPTY;
        for category in 0..MAX_CATEGORIES {
            for index in 0..MAX_POSITIONS {
                let one = TileMask::of_tile(tile(category, index));
                assert_eq!(one.count_outside(seen), 1, "{category}/{index}");
                assert!(one.has_category(usize::from(category)));
                seen |= one;
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_tile_off_the_largest_board_is_in_no_set() {
        assert!(TileMask::of_tile(tile(0, MAX_POSITIONS)).is_empty());
        assert!(TileMask::of_tile(tile(MAX_CATEGORIES, 0)).is_empty());
        assert!(TileMask::of_category(TileMask::FULL.0.len() * 4, u16::MAX).is_empty());
    }
}
