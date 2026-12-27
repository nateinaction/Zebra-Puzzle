//! A set of tiles, for tracking which ones a deduction step narrowed or which
//! tiles a generator pass has already visited.
//!
//! Boards up to `8x8` fit in one `u64` with zero heap allocation; larger boards
//! store one `u16` bitmask per category, scaling to any [`Board`] size.

use crate::clue::Clue;
use crate::grid::{Board, Tile, MAX_POSITIONS};

const SMALL_CATS: u8 = 8;
const SMALL_POS: u8 = 8;

const _: () = {
    assert!(MAX_POSITIONS as usize <= u16::BITS as usize);
};

/// Up to three tiles narrowed by a single clue filter (no heap allocation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DirtyTiles {
    tiles: [Tile; 3],
    len: u8,
}

impl DirtyTiles {
    /// No tiles narrowed.
    pub(crate) const EMPTY: Self = Self {
        tiles: [
            Tile {
                category: 0,
                index: 0,
            },
            Tile {
                category: 0,
                index: 0,
            },
            Tile {
                category: 0,
                index: 0,
            },
        ],
        len: 0,
    };

    /// Records one narrowed tile.
    #[inline]
    pub(crate) fn push(&mut self, tile: Tile) {
        let idx = usize::from(self.len);
        if let Some(slot) = self.tiles.get_mut(idx) {
            *slot = tile;
            self.len = self.len.saturating_add(1);
        }
    }

    /// True if no tile was narrowed.
    #[inline]
    pub(crate) const fn is_empty(self) -> bool {
        self.len == 0
    }

    /// The narrowed tiles.
    #[inline]
    pub(crate) fn as_slice(&self) -> &[Tile] {
        self.tiles.get(..usize::from(self.len)).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MaskKind {
    /// Inline 8x8 bitmask: category `c`, index `i` sits at bit `c * 8 + i`.
    Small(u64),
    /// Dynamic bitmask for larger boards: one `u16` per category.
    Large(Vec<u16>),
}

/// A set of tiles from a board of any supported size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TileMask {
    all: bool,
    kind: MaskKind,
}

impl TileMask {
    /// No tiles on `board`.
    #[must_use]
    pub(crate) fn empty(board: Board) -> Self {
        let kind = if board.categories() <= SMALL_CATS && board.positions() <= SMALL_POS {
            MaskKind::Small(0)
        } else {
            MaskKind::Large(vec![0u16; usize::from(board.categories())])
        };
        Self { all: false, kind }
    }

    /// Every tile on `board`.
    #[must_use]
    pub(crate) fn full(board: Board) -> Self {
        let kind = if board.categories() <= SMALL_CATS && board.positions() <= SMALL_POS {
            MaskKind::Small(u64::MAX)
        } else {
            MaskKind::Large(vec![u16::MAX; usize::from(board.categories())])
        };
        Self { all: true, kind }
    }

    /// Resets the set to empty while keeping any allocated buffer.
    #[inline]
    pub(crate) fn clear(&mut self) {
        self.all = false;
        match &mut self.kind {
            MaskKind::Small(bits) => *bits = 0,
            MaskKind::Large(rows) => rows.fill(0),
        }
    }

    /// True if the set represents every tile.
    #[inline]
    pub(crate) const fn is_full(&self) -> bool {
        self.all
    }

    /// True if no tile is in the set.
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        if self.all {
            return false;
        }
        match &self.kind {
            MaskKind::Small(bits) => *bits == 0,
            MaskKind::Large(rows) => rows.iter().all(|&w| w == 0),
        }
    }

    /// Adds one tile to the set. Tiles outside the board are ignored.
    #[inline]
    pub(crate) fn insert(&mut self, tile: Tile) {
        if self.all {
            return;
        }
        match &mut self.kind {
            MaskKind::Small(bits) => {
                if tile.category < SMALL_CATS && tile.index < SMALL_POS {
                    *bits |= 1u64 << (usize::from(tile.category) * 8 + usize::from(tile.index));
                }
            }
            MaskKind::Large(rows) => {
                if let Some(row) = rows.get_mut(usize::from(tile.category)) {
                    if let Some(bit) = 1u16.checked_shl(u32::from(tile.index)) {
                        *row |= bit;
                    }
                }
            }
        }
    }

    /// Adds every tile in `dirty`.
    #[inline]
    pub(crate) fn insert_many(&mut self, dirty: DirtyTiles) {
        for &tile in dirty.as_slice() {
            self.insert(tile);
        }
    }

    /// Adds every tile named by `clue`.
    #[cfg(test)]
    #[inline]
    pub(crate) fn insert_clue(&mut self, clue: Clue) {
        match clue {
            Clue::Open { tile, .. } => self.insert(tile),
            Clue::Vertical(a, b) | Clue::Near(a, b) | Clue::Directional { left: a, right: b } => {
                self.insert(a);
                self.insert(b);
            }
            Clue::Between { middle, a, b }
            | Clue::Either {
                tile: middle,
                first: a,
                second: b,
            } => {
                self.insert(middle);
                self.insert(a);
                self.insert(b);
            }
        }
    }

    /// Adds every bit set in `bits` for `category`.
    #[inline]
    pub(crate) fn or_category(&mut self, category: usize, bits: u16) {
        if self.all || bits == 0 {
            return;
        }
        match &mut self.kind {
            MaskKind::Small(word) => {
                if category < usize::from(SMALL_CATS) {
                    *word |= u64::from(bits & 0xff) << (category * 8);
                }
            }
            MaskKind::Large(rows) => {
                if let Some(row) = rows.get_mut(category) {
                    *row |= bits;
                }
            }
        }
    }

    /// Adds every tile present in `other`.
    #[inline]
    pub(crate) fn or_assign(&mut self, other: &Self) {
        if self.all {
            return;
        }
        if other.all {
            self.all = true;
            return;
        }
        match (&mut self.kind, &other.kind) {
            (MaskKind::Small(dst), MaskKind::Small(src)) => *dst |= *src,
            (MaskKind::Large(dst), MaskKind::Large(src)) => {
                for (d, &s) in dst.iter_mut().zip(src) {
                    *d |= s;
                }
            }
            _ => {}
        }
    }

    /// Adds every tile in `before` that is not in `after` (`self |= before & !after`).
    pub(crate) fn or_diff(&mut self, before: &Self, after: &Self) {
        match (&mut self.kind, &before.kind, &after.kind) {
            (MaskKind::Small(dst), MaskKind::Small(b), MaskKind::Small(a)) => *dst |= *b & !*a,
            (MaskKind::Large(dst), MaskKind::Large(b), MaskKind::Large(a)) => {
                for (d, (&bv, &av)) in dst.iter_mut().zip(b.iter().zip(a)) {
                    *d |= bv & !av;
                }
            }
            _ => {}
        }
    }

    /// Copies the contents of `other` without reallocating when both share a
    /// representation.
    #[inline]
    pub(crate) fn copy_from(&mut self, other: &Self) {
        self.all = other.all;
        match (&mut self.kind, &other.kind) {
            (MaskKind::Small(dst), MaskKind::Small(src)) => *dst = *src,
            (MaskKind::Large(dst), MaskKind::Large(src)) => {
                dst.clear();
                dst.extend_from_slice(src);
            }
            _ => self.kind = other.kind.clone(),
        }
    }

    /// True if `tile` is in the set.
    #[inline]
    pub(crate) fn contains(&self, tile: Tile) -> bool {
        if self.all {
            return true;
        }
        match &self.kind {
            MaskKind::Small(bits) => {
                tile.category < SMALL_CATS
                    && tile.index < SMALL_POS
                    && (*bits
                        & (1u64 << (usize::from(tile.category) * 8 + usize::from(tile.index))))
                        != 0
            }
            MaskKind::Large(rows) => {
                let row = rows.get(usize::from(tile.category)).copied().unwrap_or(0);
                1u16.checked_shl(u32::from(tile.index))
                    .is_some_and(|bit| row & bit != 0)
            }
        }
    }

    /// True if any tile named by `clue` is in the set.
    #[inline]
    pub(crate) fn intersects_clue(&self, clue: Clue) -> bool {
        if self.all {
            return true;
        }
        match clue {
            Clue::Open { tile, .. } => self.contains(tile),
            Clue::Vertical(a, b) | Clue::Near(a, b) | Clue::Directional { left: a, right: b } => {
                self.contains(a) || self.contains(b)
            }
            Clue::Between { middle, a, b }
            | Clue::Either {
                tile: middle,
                first: a,
                second: b,
            } => self.contains(middle) || self.contains(a) || self.contains(b),
        }
    }

    /// True if the set has any tile of `category`.
    #[inline]
    pub(crate) fn has_category(&self, category: usize) -> bool {
        if self.all {
            return true;
        }
        match &self.kind {
            MaskKind::Small(bits) => {
                category < usize::from(SMALL_CATS) && ((*bits >> (category * 8)) & 0xff) != 0
            }
            MaskKind::Large(rows) => rows.get(category).copied().unwrap_or(0) != 0,
        }
    }

    /// How many distinct tiles named by `clue` are NOT already in `self`.
    #[cfg(test)]
    pub(crate) fn count_new_in_clue(&self, clue: Clue) -> usize {
        match clue {
            Clue::Open { tile, .. } => usize::from(!self.contains(tile)),
            Clue::Vertical(a, b) | Clue::Near(a, b) | Clue::Directional { left: a, right: b } => {
                let mut count = usize::from(!self.contains(a));
                if b != a && !self.contains(b) {
                    count += 1;
                }
                count
            }
            Clue::Between { middle, a, b }
            | Clue::Either {
                tile: middle,
                first: a,
                second: b,
            } => {
                let mut count = usize::from(!self.contains(middle));
                if a != middle && !self.contains(a) {
                    count += 1;
                }
                if b != middle && b != a && !self.contains(b) {
                    count += 1;
                }
                count
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TileMask;
    use crate::grid::{Board, MAX_POSITIONS};
    use crate::testing::tile;

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_tile_has_a_bit_of_its_own_on_small_and_large_boards() {
        for (cats, pos) in [(8u8, 8u8), (41, 9), (64, MAX_POSITIONS)] {
            let board = Board::new(cats, pos).expect("board");
            let mut seen = TileMask::empty(board);
            for category in 0..cats {
                for index in 0..pos {
                    let t = tile(category, index);
                    assert!(!seen.contains(t), "{cats}x{pos}: {category}/{index}");
                    seen.insert(t);
                    assert!(seen.contains(t), "{cats}x{pos}: {category}/{index}");
                    assert!(seen.has_category(usize::from(category)));
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_tile_off_the_board_is_ignored() {
        let board = Board::new(10, 9).expect("board");
        let mut mask = TileMask::empty(board);
        mask.insert(tile(10, 0));
        mask.insert(tile(0, MAX_POSITIONS));
        assert!(mask.is_empty());
    }
}
