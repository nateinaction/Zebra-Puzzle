//! An independent brute-force solver that counts solutions.
//!
//! It shares no code with the deduction rules: it tries every arrangement,
//! one category at a time, and drops a branch as soon as a clue fails.

use crate::clue::Clue;
use crate::grid::{place, Board};

/// Why the solver refused to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolveError {
    /// The clue at this index is not well formed for the board.
    IllFormedClue(usize),
}

struct Search<'a> {
    board: Board,
    clues: &'a [Clue],
    perms: &'a [Vec<u8>],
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
    let perms = permutations(board.positions());
    let search = Search {
        board,
        clues,
        perms: &perms,
    };
    Ok(extend(&search, &[], limit))
}

fn extend(search: &Search, rows: &[Vec<u8>], limit: u64) -> u64 {
    if limit == 0 {
        return 0;
    }
    if rows.len() == usize::from(search.board.categories()) {
        return 1;
    }
    let mut found = 0;
    for perm in search.perms {
        if found >= limit {
            break;
        }
        let mut next = rows.to_vec();
        next.push(perm.clone());
        if consistent(search.clues, &next) {
            found += extend(search, &next, limit - found);
        }
    }
    found
}

/// No clue is already broken by the rows placed so far.
fn consistent(clues: &[Clue], rows: &[Vec<u8>]) -> bool {
    clues
        .iter()
        .all(|c| c.eval(|t| place(rows, t)) != Some(false))
}

/// Every ordering of `0..n`. The recursion depth is `n`, at most the
/// board's dimension limit.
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
