//! An independent brute-force solver that counts solutions.
//!
//! It shares no code with the deduction rules: it tries every arrangement,
//! assigning tiles in order with an in-place permutation stack, and drops a
//! branch as soon as a clue whose tiles are all placed fails.

use crate::clue::Clue;
use crate::grid::{Board, Tile};

const INLINE_CLUES: usize = 64;

/// Why the solver refused to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolveError {
    /// The clue at this index is not well formed for the board.
    IllFormedClue(usize),
}

/// Linear slot index (`category * pos + index`) of a tile.
#[inline]
fn tile_slot(tile: Tile, pos: usize) -> usize {
    usize::from(tile.category) * pos + usize::from(tile.index)
}

/// The latest tile slot mentioned by `clue`, i.e. the exact step at which
/// every tile of `clue` becomes placed.
fn trigger_slot(clue: Clue, pos: usize) -> usize {
    match clue {
        Clue::Open { tile, .. } => tile_slot(tile, pos),
        Clue::Near(a, b) | Clue::Vertical(a, b) | Clue::Directional { left: a, right: b } => {
            tile_slot(a, pos).max(tile_slot(b, pos))
        }
        Clue::Between { middle, a, b }
        | Clue::Either {
            tile: middle,
            first: a,
            second: b,
        } => tile_slot(middle, pos)
            .max(tile_slot(a, pos))
            .max(tile_slot(b, pos)),
    }
}

struct Search<'a> {
    cats: usize,
    pos: usize,
    clues: &'a [Clue],
    offsets: Vec<usize>,
}

impl<'a> Search<'a> {
    fn new(board: Board, clues: &[Clue], dest: &'a mut [Clue]) -> Self {
        let cats = usize::from(board.categories());
        let pos = usize::from(board.positions());
        let slots = cats * pos;
        let mut counts = vec![0usize; slots];
        for &clue in clues {
            let slot = trigger_slot(clue, pos);
            if let Some(count) = counts.get_mut(slot) {
                *count += 1;
            }
        }
        let mut offsets = vec![0usize; slots + 1];
        let mut running = 0usize;
        for (slot, &count) in counts.iter().enumerate() {
            if let Some(out) = offsets.get_mut(slot) {
                *out = running;
            }
            running += count;
        }
        if let Some(last) = offsets.get_mut(slots) {
            *last = running;
        }

        let mut write_pos = offsets.get(..slots).unwrap_or_default().to_vec();
        for &clue in clues {
            let slot = trigger_slot(clue, pos);
            if let Some(cursor) = write_pos.get_mut(slot) {
                if let Some(target) = dest.get_mut(*cursor) {
                    *target = clue;
                    *cursor += 1;
                }
            }
        }

        Self {
            cats,
            pos,
            clues: dest,
            offsets,
        }
    }

    #[inline]
    fn clues_at(&self, slot: usize) -> &[Clue] {
        let start = self.offsets.get(slot).copied().unwrap_or(0);
        let end = self.offsets.get(slot + 1).copied().unwrap_or(start);
        self.clues.get(start..end).unwrap_or_default()
    }
}

/// Counts the boards that satisfy every clue, stopping at `limit`.
///
/// # Errors
/// Returns [`SolveError::IllFormedClue`] if a clue does not fit the board.
pub fn count_solutions(board: Board, clues: &[Clue], limit: u64) -> Result<u64, SolveError> {
    if let Some(index) = clues.iter().position(|c| !c.is_well_formed(board)) {
        return Err(SolveError::IllFormedClue(index));
    }
    if limit == 0 {
        return Ok(0);
    }
    let placeholder = Clue::Open {
        tile: Tile {
            category: 0,
            index: 0,
        },
        position: 0,
    };
    let mut inline_buf = [placeholder; INLINE_CLUES];
    let mut heap_buf = Vec::new();
    let dest: &mut [Clue] = if clues.len() <= INLINE_CLUES {
        inline_buf.get_mut(..clues.len()).unwrap_or_default()
    } else {
        heap_buf.resize(clues.len(), placeholder);
        &mut heap_buf
    };
    let search = Search::new(board, clues, dest);
    // `pos_of[category * pos + tile_index]` holds the assigned position of that tile.
    // Initializing each row to `0..positions` and swapping in place visits
    // every permutation of `0..positions` (a bijection with cell permutations)
    // with O(1) tile position lookup.
    let mut pos_of = vec![0u8; search.cats * search.pos];
    for row in pos_of.chunks_exact_mut(search.pos) {
        for (i, slot) in row.iter_mut().enumerate() {
            *slot = u8::try_from(i).unwrap_or(0);
        }
    }
    Ok(extend(&search, &mut pos_of, 0, 0, limit))
}

fn extend(search: &Search, pos_of: &mut [u8], cat: usize, tile_idx: usize, limit: u64) -> u64 {
    if limit == 0 {
        return 0;
    }
    if cat == search.cats {
        return 1;
    }
    let (next_cat, next_tile) = if tile_idx + 1 == search.pos {
        (cat + 1, 0)
    } else {
        (cat, tile_idx + 1)
    };
    let row_start = cat * search.pos;
    let slot = row_start + tile_idx;
    let slot_clues = search.clues_at(slot);
    let mut found = 0u64;
    for j in tile_idx..search.pos {
        if found >= limit {
            break;
        }
        if let Some(row) = pos_of.get_mut(row_start..row_start + search.pos) {
            row.swap(tile_idx, j);
        }
        let ok = if slot_clues.is_empty() {
            true
        } else {
            let pos = search.pos;
            let place = |t: Tile| {
                pos_of
                    .get(usize::from(t.category) * pos + usize::from(t.index))
                    .copied()
            };
            slot_clues.iter().all(|c| c.eval(place) == Some(true))
        };
        if ok {
            found += extend(search, pos_of, next_cat, next_tile, limit - found);
        }
        if let Some(row) = pos_of.get_mut(row_start..row_start + search.pos) {
            row.swap(tile_idx, j);
        }
    }
    found
}

/// Every ordering of `0..n`. The recursion depth is `n`, at most the
/// board's dimension limit.
#[cfg(test)]
pub(crate) fn permutations(n: u8) -> Vec<Vec<u8>> {
    fn go(rest: &[u8]) -> Vec<Vec<u8>> {
        if rest.is_empty() {
            return vec![Vec::new()];
        }
        let mut out = Vec::new();
        for (i, &head) in rest.iter().enumerate() {
            let mut others = rest.to_vec();
            others.remove(i);
            for tail in go(&others) {
                out.push(std::iter::once(head).chain(tail).collect());
            }
        }
        out
    }
    go(&(0..n).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::{count_solutions, SolveError};
    use crate::clue::Clue;
    use crate::grid::Grid;
    use crate::testing::{all_clues, all_grids, board, tile};
    use crate::verify::verify;

    fn naive_count(b: crate::grid::Board, clues: &[Clue]) -> u64 {
        all_grids(b)
            .iter()
            .filter(|g| verify(b, clues, g).is_ok())
            .count() as u64
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn no_clues_means_every_arrangement() {
        // (3!)^2 and (4!)^3
        assert_eq!(count_solutions(board(2, 3), &[], u64::MAX), Ok(36));
        assert_eq!(count_solutions(board(3, 4), &[], u64::MAX), Ok(13_824));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_limit_stops_the_count() {
        assert_eq!(count_solutions(board(3, 4), &[], 2), Ok(2));
        assert_eq!(count_solutions(board(3, 4), &[], 0), Ok(0));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn ill_formed_clues_are_refused() {
        let bad = Clue::Near(tile(0, 0), tile(0, 0));
        assert_eq!(
            count_solutions(board(3, 4), &[bad], 1),
            Err(SolveError::IllFormedClue(0))
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn contradictory_clues_have_no_solution() {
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
        assert_eq!(count_solutions(board(3, 4), &clues, u64::MAX), Ok(0));
    }

    // The pruning solver must agree with plain enumeration on a whole board's
    // worth of clues: every single clue, and a spread of pairs.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn agrees_with_plain_enumeration_on_a_small_board() {
        let b = board(3, 3);
        let clues = all_clues(b);
        for c in &clues {
            assert_eq!(
                count_solutions(b, &[*c], u64::MAX),
                Ok(naive_count(b, &[*c])),
                "{c:?}"
            );
        }
        for (i, c) in clues.iter().enumerate() {
            let d = clues[(i * 7 + 3) % clues.len()];
            let pair = [*c, d];
            assert_eq!(
                count_solutions(b, &pair, u64::MAX),
                Ok(naive_count(b, &pair)),
                "{pair:?}"
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_open_clue_pins_a_single_solution() {
        let b = board(3, 4);
        let solution = Grid::new(
            b,
            vec![vec![0, 1, 2, 3], vec![3, 2, 1, 0], vec![1, 0, 3, 2]],
        )
        .expect("valid");
        let opens: Vec<Clue> = crate::testing::all_tiles(b)
            .into_iter()
            .filter_map(|t| {
                solution
                    .position_of(t)
                    .map(|position| Clue::Open { tile: t, position })
            })
            .collect();
        assert_eq!(count_solutions(b, &opens, u64::MAX), Ok(1));
    }
}
