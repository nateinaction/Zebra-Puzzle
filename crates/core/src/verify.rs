//! The pure clue-satisfaction verifier.

use crate::clue::Clue;
use crate::grid::{Board, Grid, GridError};

/// Why a filled board was not accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifyError {
    /// The clue at this index mentions tiles the board does not have, or
    /// relates a tile to itself.
    IllFormedClue(usize),
    /// The cells are not a valid filled board.
    Grid(GridError),
    /// The clue at this index is not satisfied.
    Violated(usize),
}

/// Accepts `cells` only if it is a valid filled board that satisfies every clue.
///
/// # Errors
/// Returns a [`VerifyError`] naming the first problem found. Anything not
/// positively accepted is refused.
pub fn verify(board: Board, clues: &[Clue], cells: &[Vec<u8>]) -> Result<Grid, VerifyError> {
    if let Some(index) = clues.iter().position(|c| !c.is_well_formed(board)) {
        return Err(VerifyError::IllFormedClue(index));
    }
    let grid = Grid::new(board, cells.to_vec()).map_err(VerifyError::Grid)?;
    let broken = clues
        .iter()
        .position(|c| c.eval(|t| grid.position_of(t)) != Some(true));
    match broken {
        Some(index) => Err(VerifyError::Violated(index)),
        None => Ok(grid),
    }
}

#[cfg(test)]
mod tests {
    use super::{verify, VerifyError};
    use crate::clue::Clue;
    use crate::grid::{Grid, GridError};
    use crate::testing::{all_clues, board, tile};

    fn solution() -> Vec<Vec<u8>> {
        vec![vec![0, 1, 2, 3], vec![3, 2, 1, 0], vec![1, 0, 3, 2]]
    }

    // Every clue the solution satisfies: only that one board passes them all.
    fn satisfied_clues() -> Vec<Clue> {
        let b = board(3, 4);
        let g = Grid::new(b, solution()).expect("valid");
        all_clues(b)
            .into_iter()
            .filter(|c| c.eval(|t| g.position_of(t)) == Some(true))
            .collect()
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn accepts_the_solution() {
        let clues = satisfied_clues();
        assert!(verify(board(3, 4), &clues, &solution()).is_ok());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn rejects_every_one_cell_mutation() {
        let clues = satisfied_clues();
        let b = board(3, 4);
        for category in 0..3 {
            for position in 0..4 {
                for value in 0..4u8 {
                    let mut cells = solution();
                    if cells[category][position] == value {
                        continue;
                    }
                    cells[category][position] = value;
                    assert!(
                        verify(b, &clues, &cells).is_err(),
                        "{category} {position} {value}"
                    );
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn rejects_every_swap_within_a_row() {
        let clues = satisfied_clues();
        for category in 0..3 {
            for a in 0..4 {
                for c in (a + 1)..4 {
                    let mut cells = solution();
                    cells[category].swap(a, c);
                    assert!(matches!(
                        verify(board(3, 4), &clues, &cells),
                        Err(VerifyError::Violated(_))
                    ));
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn names_the_failure() {
        let b = board(3, 4);
        assert_eq!(
            verify(b, &[], &solution()[..2]),
            Err(VerifyError::Grid(GridError::WrongCategoryCount))
        );
        assert_eq!(
            verify(b, &[Clue::Near(tile(0, 0), tile(0, 0))], &solution()),
            Err(VerifyError::IllFormedClue(0))
        );
        assert_eq!(
            verify(
                b,
                &[Clue::Open {
                    tile: tile(0, 0),
                    position: 3
                }],
                &solution()
            ),
            Err(VerifyError::Violated(0))
        );
    }
}
