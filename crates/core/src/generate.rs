//! The generator: a pure function of its parameters.
//!
//! Randomness is `ChaCha` seeded from the 32-byte seed, with our own shuffle
//! over raw integers, so the output is identical on every target. There are
//! no floats and no hash-map iteration.

use rand_chacha::rand_core::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::clue::Clue;
use crate::deduce::{deduce, narrow, solves};
use crate::grid::{Board, Grid, Tile};
use crate::params::Params;
use crate::puzzle::Puzzle;
use crate::verify::VerifyError;

/// How many random solutions to try before giving up.
const MAX_ATTEMPTS: usize = 4;
/// How many times to top up Open clues after pruning.
const MAX_ROUNDS: usize = 32;
/// Draws before the rejection sampler falls back to a plain remainder.
const MAX_DRAWS: usize = 64;

/// Why no puzzle came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerateError {
    /// No puzzle with these settings was found, for instance because the
    /// requested Open clues cannot all be necessary.
    NoPuzzleFound,
    /// The finished puzzle failed its own verification. This is a bug.
    Unverified(VerifyError),
}

/// Makes the puzzle for `params`: exactly one solution, solvable by the
/// deduction rules alone, with no clue that can be dropped.
///
/// # Errors
/// Returns [`GenerateError::NoPuzzleFound`] when no puzzle fits the settings.
/// An unverified puzzle is never returned.
pub fn generate(params: &Params) -> Result<Puzzle, GenerateError> {
    let board = params.board();
    let mut rng = Rng::seeded(*params.seed());
    for _ in 0..MAX_ATTEMPTS {
        let Some(solution) = random_solution(board, &mut rng) else {
            continue;
        };
        let Some(clues) = build_clues(board, &solution, usize::from(params.open_clues()), &mut rng)
        else {
            continue;
        };
        let puzzle =
            Puzzle::new(board, clues, solution.cells()).map_err(GenerateError::Unverified)?;
        // The deduction rules alone must reach the solution.
        if solves(board, puzzle.clues()).as_ref() == Some(puzzle.solution()) {
            return Ok(puzzle);
        }
    }
    Err(GenerateError::NoPuzzleFound)
}

/// Rejection-samples a number in `0..n` from `next_u64`, without modulo bias
/// in practice. Requires `n > 0`.
fn sample_below(n: usize, mut next_u64: impl FnMut() -> u64) -> usize {
    let bound = n as u64;
    let zone = u64::MAX - u64::MAX % bound;
    let mut draw = next_u64();
    for _ in 0..MAX_DRAWS {
        if draw < zone {
            break;
        }
        draw = next_u64();
    }
    // The remainder is below `n`, so it fits in `usize`.
    usize::try_from(draw % bound).unwrap_or_default()
}

pub(crate) struct Rng(ChaCha8Rng);

impl Rng {
    /// A generator for the given seed.
    pub(crate) fn seeded(seed: [u8; 32]) -> Self {
        Self(ChaCha8Rng::from_seed(seed))
    }

    /// A number in `0..n`, without modulo bias in practice.
    fn below(&mut self, n: usize) -> usize {
        sample_below(n, || self.0.next_u64())
    }

    /// Fisher-Yates.
    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }
}

/// A random filled board, or `None` if the shuffled rows were somehow not
/// valid (they always are).
fn random_solution(board: Board, rng: &mut Rng) -> Option<Grid> {
    let cells: Vec<Vec<u8>> = (0..board.categories())
        .map(|_| {
            let mut row: Vec<u8> = (0..board.positions()).collect();
            rng.shuffle(&mut row);
            row
        })
        .collect();
    Grid::new(board, cells).ok()
}

fn every_tile(board: Board) -> Vec<Tile> {
    (0..board.categories())
        .flat_map(|category| (0..board.positions()).map(move |index| Tile { category, index }))
        .collect()
}

/// Every non-Open clue the solution satisfies, each stated once.
pub(crate) fn true_clues(board: Board, solution: &Grid) -> Vec<Clue> {
    let tiles = every_tile(board);
    let holds = |c: &Clue| c.eval(|t| solution.position_of(t)) == Some(true);
    let mut out = Vec::new();
    for (i, &a) in tiles.iter().enumerate() {
        for &b in tiles.iter().skip(i + 1) {
            let candidates = [
                Clue::Near(a, b),
                Clue::Vertical(a, b),
                Clue::Directional { left: a, right: b },
                Clue::Directional { left: b, right: a },
            ];
            out.extend(
                candidates
                    .into_iter()
                    .filter(|c| c.is_well_formed(board) && holds(c)),
            );
            for &c in tiles.iter().filter(|&&c| c != a && c != b) {
                let between = Clue::Between { middle: c, a, b };
                if between.is_well_formed(board) && holds(&between) {
                    out.push(between);
                }
            }
        }
    }
    out
}

fn open_clue(solution: &Grid, tile: Tile) -> Option<Clue> {
    let position = solution.position_of(tile)?;
    Some(Clue::Open { tile, position })
}

/// Picks `count` Open clues from cells not already open.
fn pick_opens(
    board: Board,
    solution: &Grid,
    taken: &[Clue],
    count: usize,
    rng: &mut Rng,
) -> Vec<Clue> {
    let mut tiles = every_tile(board);
    tiles.retain(|&t| {
        !taken
            .iter()
            .any(|c| matches!(c, Clue::Open { tile, .. } if *tile == t))
    });
    rng.shuffle(&mut tiles);
    tiles
        .into_iter()
        .filter_map(|t| open_clue(solution, t))
        .take(count)
        .collect()
}

fn open_count(clues: &[Clue]) -> usize {
    clues
        .iter()
        .filter(|c| matches!(c, Clue::Open { .. }))
        .count()
}

/// A clue set that the deduction rules solve, has exactly `open` Open clues,
/// and cannot lose any clue.
pub(crate) fn build_clues(
    board: Board,
    solution: &Grid,
    open: usize,
    rng: &mut Rng,
) -> Option<Vec<Clue>> {
    let mut clues = pick_opens(board, solution, &[], open, rng);
    let mut pool = true_clues(board, solution);
    rng.shuffle(&mut pool);
    clues = grow(board, clues, &pool)?;
    for _ in 0..MAX_ROUNDS {
        clues = prune(board, clues, rng);
        let have = open_count(&clues);
        if have == open {
            return Some(clues);
        }
        let more = pick_opens(board, solution, &clues, open - have, rng);
        clues.extend(more);
    }
    None
}

/// Adds clues from `pool` that teach the rules something, until solved.
fn grow(board: Board, start: Vec<Clue>, pool: &[Clue]) -> Option<Vec<Clue>> {
    let mut clues = start;
    let mut state = deduce(board, &clues);
    for clue in pool {
        if state.to_grid().is_some() {
            break;
        }
        clues.push(*clue);
        let next = narrow(state.clone(), &clues);
        if next == state {
            clues.pop();
        } else {
            state = next;
        }
    }
    state.to_grid().is_some().then_some(clues)
}

/// One greedy removal pass in seeded order: a clue goes if the rest still
/// solve. Open clues are visited last. A clue kept was needed when visited,
/// and later removals only make that truer, so the result is irredundant.
fn prune(board: Board, clues: Vec<Clue>, rng: &mut Rng) -> Vec<Clue> {
    let (mut opens, mut others): (Vec<Clue>, Vec<Clue>) = clues
        .into_iter()
        .partition(|c| matches!(c, Clue::Open { .. }));
    rng.shuffle(&mut others);
    rng.shuffle(&mut opens);
    let order: Vec<Clue> = others.into_iter().chain(opens).collect();
    let mut kept = order.clone();
    for clue in &order {
        let without: Vec<Clue> = kept.iter().copied().filter(|c| c != clue).collect();
        if solves(board, &without).is_some() {
            kept = without;
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::{generate, GenerateError};
    use crate::clue::Clue;
    use crate::deduce::solves;
    use crate::params::Params;
    use crate::puzzle::Puzzle;
    use crate::solver::count_solutions;

    fn seed(n: u8) -> [u8; 32] {
        std::array::from_fn(|i| {
            n.wrapping_mul(31)
                .wrapping_add(u8::try_from(i).expect("small"))
        })
    }

    fn params(categories: u8, positions: u8, open: u8, n: u8) -> Params {
        Params::new(categories, positions, open, seed(n)).expect("valid params")
    }

    fn make(categories: u8, positions: u8, open: u8, n: u8) -> Puzzle {
        generate(&params(categories, positions, open, n)).expect("a puzzle")
    }

    /// A stable byte form of a puzzle, independent of `Debug` output.
    fn bytes(p: &Puzzle) -> Vec<u8> {
        let tile = |t: crate::grid::Tile| [t.category, t.index];
        let mut out = vec![p.board().categories(), p.board().positions()];
        for c in p.clues() {
            match *c {
                Clue::Near(a, b) => out.extend([1].into_iter().chain(tile(a)).chain(tile(b))),
                Clue::Directional { left, right } => {
                    out.extend([2].into_iter().chain(tile(left)).chain(tile(right)));
                }
                Clue::Vertical(a, b) => out.extend([3].into_iter().chain(tile(a)).chain(tile(b))),
                Clue::Between { middle, a, b } => out.extend(
                    [4].into_iter()
                        .chain(tile(middle))
                        .chain(tile(a))
                        .chain(tile(b)),
                ),
                Clue::Open { tile: t, position } => {
                    out.extend([5].into_iter().chain(tile(t)).chain([position]));
                }
            }
        }
        out
    }

    /// FNV-1a, 64 bit.
    fn fingerprint(p: &Puzzle) -> u64 {
        bytes(p).iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    fn open_count(p: &Puzzle) -> usize {
        p.clues()
            .iter()
            .filter(|c| matches!(c, Clue::Open { .. }))
            .count()
    }

    // Golden vectors: the same on native and wasm32, run in CI on both.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn golden_vectors() {
        let vectors: [(u8, u8, u8, u8, u64, usize); 4] = [
            (3, 4, 0, 1, 0x4ce3_59a1_7710_3c4a, 6),
            (3, 4, 2, 2, 0xe510_f250_80e8_b6b5, 7),
            (4, 4, 1, 3, 0xfc0b_b4e3_9ee7_3664, 7),
            (5, 5, 3, 4, 0x2833_ef1d_c8ba_f55d, 14),
        ];
        for (c, p, o, n, hash, clues) in vectors {
            let puz = make(c, p, o, n);
            assert_eq!(
                (fingerprint(&puz), puz.clues().len()),
                (hash, clues),
                "{c}x{p} {o} {n}"
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn generated_puzzles_have_one_solution_found_by_the_independent_solver() {
        for (c, p, o, n) in [(3, 4, 0, 1), (3, 4, 2, 2), (4, 4, 1, 3), (3, 5, 3, 4)] {
            let puz = make(c, p, o, n);
            assert_eq!(
                count_solutions(puz.board(), puz.clues(), 2),
                Ok(1),
                "{c}x{p} {o} {n}"
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_rules_alone_solve_every_puzzle() {
        for (c, p, o, n) in [(3, 4, 0, 5), (4, 5, 2, 6), (5, 5, 0, 7), (6, 6, 4, 8)] {
            let puz = make(c, p, o, n);
            assert_eq!(
                solves(puz.board(), puz.clues()).as_ref(),
                Some(puz.solution())
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn no_clue_can_be_removed() {
        for (c, p, o, n) in [(3, 4, 0, 9), (4, 4, 2, 10), (5, 5, 3, 11)] {
            let puz = make(c, p, o, n);
            for skip in 0..puz.clues().len() {
                let rest: Vec<Clue> = puz
                    .clues()
                    .iter()
                    .enumerate()
                    .filter_map(|(i, c)| (i != skip).then_some(*c))
                    .collect();
                assert!(
                    solves(puz.board(), &rest).is_none(),
                    "{c}x{p} {o} {n} clue {skip}"
                );
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_requested_open_clues_are_present() {
        for o in 0..=4 {
            assert_eq!(open_count(&make(4, 4, o, 12)), usize::from(o));
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn generation_is_a_pure_function_of_the_params() {
        assert_eq!(make(4, 5, 2, 13), make(4, 5, 2, 13));
        assert_ne!(make(4, 5, 2, 13), make(4, 5, 2, 14));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn an_unattainable_open_count_is_a_typed_error() {
        // Every cell open leaves nothing to deduce, so no Open clue is needed.
        let all = params(3, 4, 12, 1);
        assert_eq!(generate(&all), Err(GenerateError::NoPuzzleFound));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod properties {
    use super::generate;
    use crate::clue::Clue;
    use crate::deduce::solves;
    use crate::params::{recommended_open_cap, Params};
    use crate::solver::count_solutions;
    use proptest::prelude::*;

    fn open_count(clues: &[Clue]) -> usize {
        clues
            .iter()
            .filter(|c| matches!(c, Clue::Open { .. }))
            .count()
    }

    #[test]
    fn larger_boards_and_recommended_open_cap_generate_valid_puzzles() {
        for (categories, positions, seed_byte) in [(6, 6, 21), (6, 8, 22), (8, 8, 23)] {
            let cap = recommended_open_cap(categories, positions);
            for open in [0, cap] {
                let params = Params::new(categories, positions, open, [seed_byte; 32])
                    .expect("valid params");
                let puz = generate(&params).expect("a puzzle at recommended_open_cap");
                assert_eq!(
                    solves(puz.board(), puz.clues()).as_ref(),
                    Some(puz.solution()),
                    "{categories}x{positions} open={open}"
                );
                assert_eq!(
                    open_count(puz.clues()),
                    usize::from(open),
                    "{categories}x{positions} open={open}"
                );
                // Spot-check irredundancy on the first, middle and last clue so
                // debug CI stays fast on 8x8 boards.
                let len = puz.clues().len();
                for skip in [0, len / 2, len.saturating_sub(1)] {
                    let rest: Vec<_> = puz
                        .clues()
                        .iter()
                        .enumerate()
                        .filter_map(|(i, c)| (i != skip).then_some(*c))
                        .collect();
                    assert!(
                        solves(puz.board(), &rest).is_none(),
                        "{categories}x{positions} open={open} clue {skip}"
                    );
                }
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(16))]

        #[test]
        fn every_generated_puzzle_is_unique_solvable_and_irredundant(
            categories in 3u8..=5,
            positions in 4u8..=6,
            open_raw in 0u8..=24,
            seed in any::<[u8; 32]>(),
        ) {
            let cap = recommended_open_cap(categories, positions);
            let open = open_raw % (cap + 1);
            let params = Params::new(categories, positions, open, seed).unwrap();
            if let Ok(puz) = generate(&params) {
                let solved = solves(puz.board(), puz.clues());
                prop_assert_eq!(solved.as_ref(), Some(puz.solution()));
                prop_assert_eq!(open_count(puz.clues()), usize::from(open));
                // Brute force is only affordable on small boards.
                if u16::from(categories) * u16::from(positions) <= 16 {
                    prop_assert_eq!(count_solutions(puz.board(), puz.clues(), 2), Ok(1));
                }
                for skip in 0..puz.clues().len() {
                    let rest: Vec<_> = puz.clues().iter().enumerate()
                        .filter_map(|(i, c)| (i != skip).then_some(*c)).collect();
                    prop_assert!(solves(puz.board(), &rest).is_none());
                }
            }
        }
    }
}

/// Bounded model checks, run by Kani in the nightly job and before release.
#[cfg(kani)]
mod proofs {
    use super::{sample_below, Rng};

    /// For every non-zero bound and arbitrary `u64` draws (including draws
    /// that exhaust `MAX_DRAWS`), `sample_below` never panics and always
    /// returns a value strictly below `n`.
    #[kani::proof]
    #[kani::unwind(66)]
    fn sample_below_is_in_bounds_and_never_panics() {
        let n: usize = kani::any();
        kani::assume(n > 0);
        let result = sample_below(n, || kani::any());
        assert!(result < n);
    }

    /// `Rng::below` returns a value strictly below `n` without panicking for
    /// every board-shuffle bound (`1..=64`).
    #[kani::proof]
    #[kani::unwind(70)]
    fn rng_below_is_in_bounds_for_board_sizes() {
        let n: usize = kani::any();
        kani::assume((1..=64).contains(&n));
        let mut rng = Rng::seeded([7; 32]);
        let result = rng.below(n);
        assert!(result < n);
    }
}
