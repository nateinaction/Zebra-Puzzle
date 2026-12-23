//! A puzzle: a board size, its clues and its solution.

use crate::clue::Clue;
use crate::grid::{Board, Grid};
use crate::verify::{verify, VerifyError};

/// A puzzle whose solution is known to satisfy every clue.
///
/// Nothing presentational is part of a puzzle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    board: Board,
    clues: Vec<Clue>,
    solution: Grid,
}

impl Puzzle {
    /// Builds a puzzle, refusing a solution that breaks a clue.
    ///
    /// # Errors
    /// Returns a [`VerifyError`] if the clues or the solution are invalid.
    pub fn new(board: Board, clues: Vec<Clue>, solution: &[Vec<u8>]) -> Result<Self, VerifyError> {
        let solution = verify(board, &clues, solution)?;
        Ok(Self {
            board,
            clues,
            solution,
        })
    }

    /// Builds a puzzle from already-verified parts for Kani harnesses, avoiding
    /// symbolic `Vec<Vec<u8>>` verification overhead when proving `Play`/`Session`.
    #[cfg(kani)]
    pub(crate) fn from_verified_for_kani(board: Board, clues: Vec<Clue>, solution: Grid) -> Self {
        Self {
            board,
            clues,
            solution,
        }
    }

    /// The board size.
    #[must_use]
    pub const fn board(&self) -> Board {
        self.board
    }

    /// The clues, in order.
    #[must_use]
    pub fn clues(&self) -> &[Clue] {
        &self.clues
    }

    /// The solution.
    #[must_use]
    pub const fn solution(&self) -> &Grid {
        &self.solution
    }

    /// Checks a player's filled board against this puzzle's clues.
    ///
    /// # Errors
    /// Returns a [`VerifyError`] if the cells are not a valid, satisfying board.
    pub fn check(&self, cells: &[Vec<u8>]) -> Result<Grid, VerifyError> {
        verify(self.board, &self.clues, cells)
    }
}

#[cfg(test)]
mod tests {
    use super::Puzzle;
    use crate::clue::Clue;
    use crate::testing::{board, tile};
    use crate::verify::VerifyError;

    fn solution() -> Vec<Vec<u8>> {
        vec![vec![0, 1, 2, 3], vec![3, 2, 1, 0], vec![1, 0, 3, 2]]
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_puzzle_checks_boards_against_its_clues() {
        let clues = vec![Clue::Open {
            tile: tile(0, 0),
            position: 0,
        }];
        let p = Puzzle::new(board(3, 4), clues, &solution()).expect("valid");
        assert!(p.check(&solution()).is_ok());
        let mut wrong = solution();
        wrong[0].swap(0, 1);
        assert_eq!(p.check(&wrong), Err(VerifyError::Violated(0)));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_solution_that_breaks_a_clue_is_refused() {
        let clues = vec![Clue::Open {
            tile: tile(0, 0),
            position: 1,
        }];
        assert_eq!(
            Puzzle::new(board(3, 4), clues, &solution()),
            Err(VerifyError::Violated(0))
        );
    }
}
