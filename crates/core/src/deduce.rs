//! Deduction rule set v1.
//!
//! Three rules, repeated until nothing changes, so the order of the clues
//! never matters:
//!
//! 1. **Clue consistency:** a tile keeps a position only if the clue can
//!    still be satisfied with it, given where the clue's other tiles may be.
//! 2. **Naked single:** a tile left with one position removes it from the
//!    other tiles of its category.
//! 3. **Hidden single:** a position only one tile of a category can take
//!    belongs to that tile.
//!
//! There is no guessing and no look-ahead.

use crate::clue::Clue;
use crate::grid::{Board, Grid, Tile, MAX_DIMENSION};

// Position masks are one bit per position in a `u8`.
const _: () = assert!(MAX_DIMENSION <= 8);

/// Upper bound on sweeps: every sweep that changes anything clears at least
/// one of at most `categories * positions * positions` candidate bits.
const MAX_SWEEPS: usize = 8 * 8 * 8 + 1;

/// For every tile, the set of positions it could still take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidates {
    board: Board,
    masks: Vec<Vec<u8>>,
}

impl Candidates {
    /// Every tile may take every position.
    #[must_use]
    pub fn new(board: Board) -> Self {
        let all = u8::MAX >> (MAX_DIMENSION - board.positions());
        let row = vec![all; usize::from(board.positions())];
        Self {
            board,
            masks: vec![row; usize::from(board.categories())],
        }
    }

    /// The positions a tile may still take, one bit each (bit 0 is the first
    /// position). A tile not on the board has none.
    #[must_use]
    pub fn mask(&self, tile: Tile) -> u8 {
        self.masks
            .get(usize::from(tile.category))
            .and_then(|row| row.get(usize::from(tile.index)))
            .copied()
            .unwrap_or(0)
    }

    /// True when some tile has no position left, so the clues contradict
    /// each other.
    #[must_use]
    pub fn is_contradiction(&self) -> bool {
        self.masks.iter().flatten().any(|&m| m == 0)
    }

    /// The solved grid, if every tile is down to one position.
    #[must_use]
    pub fn to_grid(&self) -> Option<Grid> {
        let cells = self
            .masks
            .iter()
            .map(|row| {
                (0..self.board.positions())
                    .map(|p| {
                        let at = row.iter().position(|&m| m == 1u8 << p)?;
                        u8::try_from(at).ok()
                    })
                    .collect::<Option<Vec<u8>>>()
            })
            .collect::<Option<Vec<_>>>()?;
        Grid::new(self.board, cells).ok()
    }

    /// Assumes `tile` sits at `position`.
    #[must_use]
    pub fn with_tile_at(mut self, tile: Tile, position: u8) -> Self {
        let bit = 1u8.checked_shl(u32::from(position)).unwrap_or(0);
        self.restrict(tile, bit);
        self
    }

    /// Assumes `tile` does not sit at `position`.
    #[must_use]
    pub fn without_tile_at(mut self, tile: Tile, position: u8) -> Self {
        let bit = 1u8.checked_shl(u32::from(position)).unwrap_or(0);
        self.restrict(tile, !bit);
        self
    }

    /// Removes positions outside `keep` from a tile. True if anything changed.
    fn restrict(&mut self, tile: Tile, keep: u8) -> bool {
        let slot = self
            .masks
            .get_mut(usize::from(tile.category))
            .and_then(|row| row.get_mut(usize::from(tile.index)));
        match slot {
            Some(mask) if *mask & !keep != 0 => {
                *mask &= keep;
                true
            }
            _ => false,
        }
    }
}

/// Applies the rules to a fresh board until nothing changes.
#[must_use]
pub fn deduce(board: Board, clues: &[Clue]) -> Candidates {
    narrow(Candidates::new(board), clues)
}

/// Applies the rules to `state` until nothing changes.
#[must_use]
pub fn narrow(state: Candidates, clues: &[Clue]) -> Candidates {
    let mut state = state;
    for _ in 0..MAX_SWEEPS {
        let mut changed = false;
        for clue in clues {
            changed |= filter_clue(&mut state, *clue);
        }
        changed |= apply_singles(&mut state);
        if !changed {
            break;
        }
    }
    state
}

/// The solved grid if the rules alone settle every tile.
#[must_use]
pub fn solves(board: Board, clues: &[Clue]) -> Option<Grid> {
    deduce(board, clues).to_grid()
}

fn positions_in(mask: u8) -> Vec<u8> {
    (0..MAX_DIMENSION)
        .filter(|p| (mask >> p) & 1 == 1)
        .collect()
}

/// Every choice of one position per domain.
fn product(domains: &[Vec<u8>]) -> Vec<Vec<u8>> {
    domains.iter().fold(vec![Vec::new()], |acc, domain| {
        acc.iter()
            .flat_map(|prefix| {
                domain.iter().map(move |&p| {
                    let mut next = prefix.clone();
                    next.push(p);
                    next
                })
            })
            .collect()
    })
}

/// No two tiles of one category share a position.
fn distinct_within_category(tiles: &[Tile], combo: &[u8]) -> bool {
    tiles.iter().zip(combo).enumerate().all(|(i, (a, pa))| {
        tiles
            .iter()
            .zip(combo)
            .skip(i + 1)
            .all(|(b, pb)| a.category != b.category || pa != pb)
    })
}

fn filter_clue(state: &mut Candidates, clue: Clue) -> bool {
    let tiles = clue.tiles();
    let domains: Vec<Vec<u8>> = tiles.iter().map(|&t| positions_in(state.mask(t))).collect();
    let mut support = vec![0u8; tiles.len()];
    for combo in product(&domains) {
        if !distinct_within_category(&tiles, &combo) {
            continue;
        }
        let place = |t: Tile| {
            let i = tiles.iter().position(|&x| x == t)?;
            combo.get(i).copied()
        };
        if clue.eval(place) == Some(true) {
            for (s, &p) in support.iter_mut().zip(&combo) {
                *s |= 1u8 << p;
            }
        }
    }
    let mut changed = false;
    for (&tile, &keep) in tiles.iter().zip(&support) {
        changed |= state.restrict(tile, keep);
    }
    changed
}

fn apply_singles(state: &mut Candidates) -> bool {
    let positions = state.board.positions();
    let mut changed = false;
    for row in &mut state.masks {
        // Naked single.
        let solved: Vec<(usize, u8)> = row
            .iter()
            .copied()
            .enumerate()
            .filter(|&(_, m)| m.is_power_of_two())
            .collect();
        for (at, bit) in solved {
            for (other, mask) in row.iter_mut().enumerate() {
                if other != at && *mask & bit != 0 {
                    *mask &= !bit;
                    changed = true;
                }
            }
        }
        // Hidden single.
        for p in 0..positions {
            let bit = 1u8 << p;
            let holders: Vec<usize> = row
                .iter()
                .enumerate()
                .filter(|&(_, &m)| m & bit != 0)
                .map(|(i, _)| i)
                .collect();
            if let [only] = holders[..] {
                if let Some(mask) = row.get_mut(only) {
                    if *mask != bit {
                        *mask = bit;
                        changed = true;
                    }
                }
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::{deduce, Candidates};
    use crate::clue::Clue;
    use crate::testing::{board, tile};

    fn mask(c: &Candidates, category: u8, index: u8) -> u8 {
        c.mask(tile(category, index))
    }

    // Worked example 1: an Open clue fixes a tile.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn open_fixes_the_tile() {
        let c = deduce(
            board(3, 4),
            &[Clue::Open {
                tile: tile(1, 2),
                position: 3,
            }],
        );
        assert_eq!(mask(&c, 1, 2), 0b1000);
    }

    // Worked example 2: Near with one end fixed at the edge.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn near_narrows_the_neighbour() {
        let clues = [
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
            Clue::Near(tile(0, 0), tile(1, 0)),
        ];
        assert_eq!(mask(&deduce(board(3, 4), &clues), 1, 0), 0b0010);
    }

    // Worked example 3: Directional rules out the ends.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn directional_rules_out_the_ends() {
        let c = deduce(
            board(3, 4),
            &[Clue::Directional {
                left: tile(0, 0),
                right: tile(1, 0),
            }],
        );
        assert_eq!(mask(&c, 0, 0), 0b0111);
        assert_eq!(mask(&c, 1, 0), 0b1110);
    }

    // Worked example 4: Vertical copies a position across categories.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn vertical_shares_the_position() {
        let clues = [
            Clue::Open {
                tile: tile(0, 0),
                position: 2,
            },
            Clue::Vertical(tile(0, 0), tile(1, 3)),
        ];
        assert_eq!(mask(&deduce(board(3, 4), &clues), 1, 3), 0b0100);
    }

    // Worked example 5: Between keeps the middle tile off the ends.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn between_keeps_the_middle_off_the_ends() {
        let c = deduce(
            board(3, 4),
            &[Clue::Between {
                middle: tile(0, 0),
                a: tile(1, 0),
                b: tile(2, 0),
            }],
        );
        assert_eq!(mask(&c, 0, 0), 0b0110);
    }

    // Worked example 6: naked single.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_naked_single_clears_its_position_from_the_category() {
        let c = deduce(
            board(3, 4),
            &[Clue::Open {
                tile: tile(0, 0),
                position: 1,
            }],
        );
        for index in 1..4 {
            assert_eq!(mask(&c, 0, index) & 0b0010, 0);
        }
    }

    // Worked example 7: hidden single.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_hidden_single_claims_the_only_place() {
        // Tiles 1, 2 and 3 of category 0 each sit right of some tile, so none
        // can take position 0. Only tile 0 can.
        let clues = [1, 2, 3].map(|i| Clue::Directional {
            left: tile(1, 0),
            right: tile(0, i),
        });
        assert_eq!(mask(&deduce(board(3, 4), &clues), 0, 0), 0b0001);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_order_of_clues_does_not_matter() {
        let clues = [
            Clue::Near(tile(0, 0), tile(1, 0)),
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
            Clue::Vertical(tile(1, 0), tile(2, 1)),
        ];
        let mut reversed = clues;
        reversed.reverse();
        assert_eq!(deduce(board(3, 4), &clues), deduce(board(3, 4), &reversed));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn contradictory_clues_are_detected() {
        let clues = [
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
            Clue::Open {
                tile: tile(0, 0),
                position: 1,
            },
        ];
        assert!(deduce(board(3, 4), &clues).is_contradiction());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn out_of_range_positions_do_not_panic_when_restricting() {
        let base = Candidates::new(board(3, 4));
        let t = tile(0, 0);
        assert_eq!(base.clone().with_tile_at(t, 8).mask(t), 0);
        assert_eq!(base.clone().with_tile_at(t, 255).mask(t), 0);
        assert_eq!(base.clone().without_tile_at(t, 8).mask(t), base.mask(t));
        assert_eq!(base.clone().without_tile_at(t, 255).mask(t), base.mask(t));
    }
}

/// Bounded model checks, run by Kani in the nightly job and before release.
#[cfg(kani)]
mod proofs {
    use super::{distinct_within_category, filter_clue, Candidates};
    use crate::clue::Clue;
    use crate::grid::{Board, Tile};

    fn any_tile() -> Tile {
        Tile {
            category: kani::any(),
            index: kani::any(),
        }
    }

    fn any_clue() -> Clue {
        let kind: u8 = kani::any();
        match kind % 5 {
            0 => Clue::Near(any_tile(), any_tile()),
            1 => Clue::Directional {
                left: any_tile(),
                right: any_tile(),
            },
            2 => Clue::Vertical(any_tile(), any_tile()),
            3 => Clue::Between {
                middle: any_tile(),
                a: any_tile(),
                b: any_tile(),
            },
            _ => Clue::Open {
                tile: any_tile(),
                position: kani::any(),
            },
        }
    }

    /// `with_tile_at` and `without_tile_at` never panic for any tile or
    /// position, even out of range, and update the tile's bit accurately.
    #[kani::proof]
    #[kani::unwind(10)]
    fn with_and_without_tile_at_never_panic() {
        let categories: u8 = kani::any();
        let positions: u8 = kani::any();
        kani::assume((1..=4).contains(&categories) && (1..=4).contains(&positions));
        let Ok(board) = Board::new(categories, positions) else {
            return;
        };
        let tile = any_tile();
        let position: u8 = kani::any();

        let base = Candidates::new(board);
        let with = base.clone().with_tile_at(tile, position);
        let without = base.without_tile_at(tile, position);

        if tile.category < categories && tile.index < positions && position < positions {
            let bit = 1u8 << position;
            assert_eq!(with.mask(tile), bit);
            assert_eq!(without.mask(tile) & bit, 0);
        }
    }

    /// Soundness of `filter_clue`: if a valid assignment for the clue's tiles
    /// satisfies `Clue::eval` and is present in the candidate masks, then
    /// `filter_clue` never clears any bit of that assignment.
    #[kani::proof]
    #[kani::unwind(32)]
    fn filter_clue_never_clears_a_valid_assignment() {
        let Ok(board) = Board::new(3, 3) else {
            return;
        };
        let clue = any_clue();
        kani::assume(clue.is_well_formed(board));

        let tiles = clue.tiles();
        let mut state = Candidates::new(board);
        let mut assigned = Vec::with_capacity(tiles.len());
        for &tile in &tiles {
            let keep = kani::any::<u8>() & 0b111;
            state.restrict(tile, keep);
            let pos: u8 = kani::any();
            kani::assume(pos < board.positions());
            kani::assume((state.mask(tile) >> pos) & 1 == 1);
            assigned.push(pos);
        }
        kani::assume(distinct_within_category(&tiles, &assigned));

        let place = |t: Tile| {
            let i = tiles.iter().position(|&x| x == t)?;
            assigned.get(i).copied()
        };
        kani::assume(clue.eval(place) == Some(true));

        let before: Vec<u8> = tiles.iter().map(|&t| state.mask(t)).collect();
        let _ = filter_clue(&mut state, clue);

        for ((&tile, &pos), &prev) in tiles.iter().zip(&assigned).zip(&before) {
            let after = state.mask(tile);
            assert!((after >> pos) & 1 == 1);
            assert_eq!(after & !prev, 0);
        }
    }

    /// Equivalence between `filter_clue` and `Clue::eval`: when every tile
    /// mentioned by a well-formed clue is pinned to a single valid position,
    /// `filter_clue` avoids contradiction if and only if `Clue::eval` holds.
    #[kani::proof]
    #[kani::unwind(16)]
    fn filter_clue_agrees_with_clue_eval() {
        let Ok(board) = Board::new(3, 4) else {
            return;
        };
        let clue = any_clue();
        kani::assume(clue.is_well_formed(board));

        let tiles = clue.tiles();
        let mut state = Candidates::new(board);
        let mut assigned = Vec::with_capacity(tiles.len());
        for &tile in &tiles {
            let pos: u8 = kani::any();
            kani::assume(pos < board.positions());
            state = state.with_tile_at(tile, pos);
            assigned.push(pos);
        }
        kani::assume(distinct_within_category(&tiles, &assigned));

        let place = |t: Tile| {
            let i = tiles.iter().position(|&x| x == t)?;
            assigned.get(i).copied()
        };
        let eval_holds = clue.eval(place);

        let _ = filter_clue(&mut state, clue);
        assert_eq!(eval_holds, Some(!state.is_contradiction()));
    }
}
