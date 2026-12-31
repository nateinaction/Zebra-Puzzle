//! The six clue kinds and their exact meaning.

use crate::grid::{Board, Tile};

/// A rule that limits where tiles can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clue {
    /// The two tiles are in adjacent positions.
    Near(Tile, Tile),
    /// `left` is somewhere to the left of `right`, at any distance.
    Directional {
        /// The tile that is further left.
        left: Tile,
        /// The tile that is further right.
        right: Tile,
    },
    /// The two tiles, of different categories, share a position.
    Vertical(Tile, Tile),
    /// `tile` shares a position with either `first` or `second`, which are
    /// distinct tiles of the same category (different from `tile`'s category).
    Either {
        /// The subject tile.
        tile: Tile,
        /// One candidate match.
        first: Tile,
        /// The other candidate match.
        second: Tile,
    },
    /// `middle` is exactly one position from each of `a` and `b`, which
    /// therefore sit on opposite sides of it.
    Between {
        /// The tile in the middle.
        middle: Tile,
        /// One neighbour.
        a: Tile,
        /// The other neighbour.
        b: Tile,
    },
    /// The tile is revealed at `position` from the start.
    Open {
        /// The revealed tile.
        tile: Tile,
        /// Where it sits.
        position: u8,
    },
}

/// One of an Either clue's two alternatives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    /// The clue's tile shares a position with `first`.
    First,
    /// The clue's tile shares a position with `second`.
    Second,
}

impl Clue {
    /// The tile an Either clue's `branch` names, or `None` for other clues.
    #[must_use]
    pub const fn branch(&self, branch: Branch) -> Option<Tile> {
        match (*self, branch) {
            (Self::Either { first, .. }, Branch::First) => Some(first),
            (Self::Either { second, .. }, Branch::Second) => Some(second),
            _ => None,
        }
    }

    /// The two tiles that share a position if an Either clue's `branch` holds,
    /// or `None` for other clues.
    #[must_use]
    pub const fn branch_pair(&self, branch: Branch) -> Option<(Tile, Tile)> {
        match (*self, branch) {
            (Self::Either { tile, first, .. }, Branch::First) => Some((tile, first)),
            (Self::Either { tile, second, .. }, Branch::Second) => Some((tile, second)),
            _ => None,
        }
    }

    /// What an Either clue still says once the branch `out` is ruled out: a
    /// Vertical clue with the tile that is left. `None` for other clues.
    #[must_use]
    pub const fn without(&self, out: Branch) -> Option<Self> {
        match (*self, out) {
            (Self::Either { tile, second, .. }, Branch::First) => {
                Some(Self::Vertical(tile, second))
            }
            (Self::Either { tile, first, .. }, Branch::Second) => Some(Self::Vertical(tile, first)),
            _ => None,
        }
    }

    /// Judges the clue given where tiles sit.
    ///
    /// `place` returns a tile's position, or `None` if it is not placed yet.
    /// The answer is `None` while any tile the clue mentions is unplaced.
    pub fn eval(&self, place: impl Fn(Tile) -> Option<u8>) -> Option<bool> {
        match *self {
            Self::Near(a, b) => Some(place(a)?.abs_diff(place(b)?) == 1),
            Self::Directional { left, right } => Some(place(left)? < place(right)?),
            Self::Vertical(a, b) => Some(place(a)? == place(b)?),
            Self::Either {
                tile,
                first,
                second,
            } => {
                let (pa, pb, pc) = (place(tile)?, place(first)?, place(second)?);
                Some(
                    first.category == second.category
                        && first != second
                        && tile.category != first.category
                        && (pa == pb || pa == pc)
                        && pb != pc,
                )
            }
            Self::Between { middle, a, b } => {
                let (m, pa, pb) = (place(middle)?, place(a)?, place(b)?);
                Some(m.abs_diff(pa) == 1 && m.abs_diff(pb) == 1 && pa != pb)
            }
            Self::Open { tile, position } => Some(place(tile)? == position),
        }
    }

    /// The tiles the clue mentions, in a fixed order.
    #[must_use]
    pub fn tiles(&self) -> Vec<Tile> {
        match *self {
            Self::Near(a, b) | Self::Vertical(a, b) | Self::Directional { left: a, right: b } => {
                vec![a, b]
            }
            Self::Between { middle, a, b } => vec![middle, a, b],
            Self::Either {
                tile,
                first,
                second,
            } => vec![tile, first, second],
            Self::Open { tile, .. } => vec![tile],
        }
    }

    /// True when every tile exists on `board`, the tiles a clue relates are
    /// distinct, a Vertical clue spans two categories, and an Either clue pairs
    /// a tile with two distinct tiles of another category.
    #[must_use]
    pub fn is_well_formed(&self, board: Board) -> bool {
        let exists = |t: Tile| t.category < board.categories() && t.index < board.positions();
        match *self {
            Self::Near(a, b) | Self::Directional { left: a, right: b } => {
                exists(a) && exists(b) && a != b
            }
            Self::Vertical(a, b) => exists(a) && exists(b) && a.category != b.category,
            Self::Either {
                tile,
                first,
                second,
            } => {
                exists(tile)
                    && exists(first)
                    && exists(second)
                    && first.category == second.category
                    && first != second
                    && tile.category != first.category
            }
            Self::Between { middle, a, b } => {
                exists(middle) && exists(a) && exists(b) && middle != a && middle != b && a != b
            }
            Self::Open { tile, position } => exists(tile) && position < board.positions(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Branch, Clue};
    use crate::grid::Grid;
    use crate::testing::{board, tile};

    // Row 0: tiles 0,1,2,3 at positions 0..4. Row 1: positions of tiles are
    // 2,0,3,1 (cells hold the tile at each position).
    fn grid() -> Grid {
        Grid::new(board(2, 4), vec![vec![0, 1, 2, 3], vec![1, 3, 0, 2]]).expect("valid")
    }

    fn holds(c: Clue) -> Option<bool> {
        let g = grid();
        c.eval(|t| g.position_of(t))
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn near_means_adjacent_in_either_order() {
        assert_eq!(holds(Clue::Near(tile(0, 0), tile(0, 1))), Some(true));
        assert_eq!(holds(Clue::Near(tile(0, 1), tile(0, 0))), Some(true));
        assert_eq!(holds(Clue::Near(tile(0, 0), tile(0, 2))), Some(false));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn directional_means_strictly_left_at_any_distance() {
        let left = |a, b| Clue::Directional { left: a, right: b };
        assert_eq!(holds(left(tile(0, 0), tile(0, 3))), Some(true));
        assert_eq!(holds(left(tile(0, 3), tile(0, 0))), Some(false));
        assert_eq!(holds(left(tile(0, 1), tile(0, 1))), Some(false));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn vertical_means_same_position() {
        // Tile (1,1) is at position 0 and tile (0,0) is at position 0.
        assert_eq!(holds(Clue::Vertical(tile(0, 0), tile(1, 1))), Some(true));
        assert_eq!(holds(Clue::Vertical(tile(0, 0), tile(1, 0))), Some(false));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn either_means_same_position_as_first_or_second() {
        let either = |tile, first, second| Clue::Either {
            tile,
            first,
            second,
        };
        // Tile (0,0) is at position 0; tile (1,1) is at position 0 and (1,0) is at 2.
        assert_eq!(
            holds(either(tile(0, 0), tile(1, 1), tile(1, 0))),
            Some(true)
        );
        assert_eq!(
            holds(either(tile(0, 0), tile(1, 0), tile(1, 1))),
            Some(true)
        );
        assert_eq!(
            holds(either(tile(0, 0), tile(1, 0), tile(1, 2))),
            Some(false)
        );
        // Same tile repeated as both alternatives is never valid.
        assert_eq!(
            holds(either(tile(0, 0), tile(1, 1), tile(1, 1))),
            Some(false)
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn ruling_out_a_branch_leaves_a_vertical_clue_with_the_other() {
        let either = Clue::Either {
            tile: tile(0, 0),
            first: tile(1, 1),
            second: tile(1, 0),
        };
        assert_eq!(either.branch(Branch::First), Some(tile(1, 1)));
        assert_eq!(either.branch(Branch::Second), Some(tile(1, 0)));
        assert_eq!(
            either.without(Branch::First),
            Some(Clue::Vertical(tile(0, 0), tile(1, 0)))
        );
        assert_eq!(
            either.without(Branch::Second),
            Some(Clue::Vertical(tile(0, 0), tile(1, 1)))
        );
        assert_eq!(
            either.branch_pair(Branch::First),
            Some((tile(0, 0), tile(1, 1)))
        );
        assert_eq!(
            either.branch_pair(Branch::Second),
            Some((tile(0, 0), tile(1, 0)))
        );
        let near = Clue::Near(tile(0, 0), tile(1, 0));
        assert_eq!(near.branch_pair(Branch::First), None);
        assert_eq!(near.branch(Branch::First), None);
        assert_eq!(near.without(Branch::First), None);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn between_means_one_step_from_each_on_opposite_sides() {
        let between = |m, a, b| Clue::Between { middle: m, a, b };
        assert_eq!(
            holds(between(tile(0, 1), tile(0, 0), tile(0, 2))),
            Some(true)
        );
        assert_eq!(
            holds(between(tile(0, 1), tile(0, 2), tile(0, 0))),
            Some(true)
        );
        assert_eq!(
            holds(between(tile(0, 1), tile(0, 0), tile(0, 3))),
            Some(false)
        );
        // Two neighbours that coincide are not on opposite sides.
        assert_eq!(
            holds(between(tile(0, 1), tile(0, 0), tile(0, 0))),
            Some(false)
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn open_means_tile_at_position() {
        assert_eq!(
            holds(Clue::Open {
                tile: tile(0, 2),
                position: 2
            }),
            Some(true)
        );
        assert_eq!(
            holds(Clue::Open {
                tile: tile(0, 2),
                position: 1
            }),
            Some(false)
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn an_unplaced_tile_leaves_the_clue_undecided() {
        let only_row_zero = |t: crate::grid::Tile| (t.category == 0).then_some(t.index);
        let clue = Clue::Vertical(tile(0, 0), tile(1, 0));
        assert_eq!(clue.eval(only_row_zero), None);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn malformed_clues_are_recognised() {
        let b = board(3, 4);
        assert!(Clue::Near(tile(0, 0), tile(1, 0)).is_well_formed(b));
        assert!(!Clue::Near(tile(0, 0), tile(0, 0)).is_well_formed(b));
        assert!(!Clue::Near(tile(3, 0), tile(0, 0)).is_well_formed(b));
        assert!(!Clue::Vertical(tile(0, 0), tile(0, 1)).is_well_formed(b));
        assert!(Clue::Either {
            tile: tile(0, 0),
            first: tile(1, 0),
            second: tile(1, 1),
        }
        .is_well_formed(b));
        assert!(!Clue::Either {
            tile: tile(0, 0),
            first: tile(1, 0),
            second: tile(1, 0),
        }
        .is_well_formed(b));
        assert!(!Clue::Either {
            tile: tile(0, 0),
            first: tile(1, 0),
            second: tile(2, 0),
        }
        .is_well_formed(b));
        assert!(!Clue::Either {
            tile: tile(0, 0),
            first: tile(0, 1),
            second: tile(0, 2),
        }
        .is_well_formed(b));
        assert!(!Clue::Between {
            middle: tile(0, 0),
            a: tile(0, 1),
            b: tile(0, 1)
        }
        .is_well_formed(b));
        assert!(!Clue::Open {
            tile: tile(0, 0),
            position: 4
        }
        .is_well_formed(b));
    }
}
