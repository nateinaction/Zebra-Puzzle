//! The generator: a pure function of its parameters.
//!
//! Randomness is `ChaCha` seeded from the 32-byte seed, with our own shuffle
//! over raw integers, so the output is identical on every target. There are
//! no floats and no hash-map iteration.

use rand_chacha::rand_core::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::clue::Clue;
use crate::deduce::{
    both_branches_live, deduce_with_sink, filter_clue_dirty, narrow_dirty_in_place,
    narrow_from_dirty_tiles, shave_either_in_place, Candidates, DeduceSink, NoStats, SweepCounter,
};
use crate::grid::{Board, Grid, Tile};
use crate::params::Params;
use crate::puzzle::Puzzle;
use crate::tile_mask::TileMask;
use crate::verify::VerifyError;

/// Per-kind draw weights per round-robin cycle (`[Vertical, Either, Near,
/// Directional, Between]`): `Either` joins the initial pool alongside `Near`
/// and `Directional`, while `Vertical` and `Between` draw once per cycle so
/// neither strong binary/ternary clues nor `Vertical` dominate larger boards.
const KIND_WEIGHTS: [usize; 5] = [1, 2, 2, 2, 1];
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

/// Per-kind clue histogram for a puzzle or clue slice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClueCounts {
    /// Number of [`Clue::Open`] clues.
    pub open: u32,
    /// Number of [`Clue::Vertical`] clues.
    pub vertical: u32,
    /// Number of [`Clue::Either`] clues.
    pub either: u32,
    /// Number of [`Clue::Near`] clues.
    pub near: u32,
    /// Number of [`Clue::Directional`] clues.
    pub directional: u32,
    /// Number of [`Clue::Between`] clues.
    pub between: u32,
}

impl ClueCounts {
    /// Counts each clue kind present in `clues`.
    #[must_use]
    pub fn from_clues(clues: &[Clue]) -> Self {
        let mut counts = Self::default();
        for clue in clues {
            match clue {
                Clue::Open { .. } => counts.open = counts.open.saturating_add(1),
                Clue::Vertical(..) => counts.vertical = counts.vertical.saturating_add(1),
                Clue::Either { .. } => counts.either = counts.either.saturating_add(1),
                Clue::Near(..) => counts.near = counts.near.saturating_add(1),
                Clue::Directional { .. } => {
                    counts.directional = counts.directional.saturating_add(1);
                }
                Clue::Between { .. } => counts.between = counts.between.saturating_add(1),
            }
        }
        counts
    }

    /// Total number of clues across all six kinds.
    #[must_use]
    pub const fn total(self) -> u32 {
        self.open
            .saturating_add(self.vertical)
            .saturating_add(self.either)
            .saturating_add(self.near)
            .saturating_add(self.directional)
            .saturating_add(self.between)
    }

    /// Number of relational (non-`Open`) clues.
    #[must_use]
    pub const fn relational(self) -> u32 {
        self.vertical
            .saturating_add(self.either)
            .saturating_add(self.near)
            .saturating_add(self.directional)
            .saturating_add(self.between)
    }
}

/// Pure, deterministic counters collected during [`generate_with_stats`].
///
/// Work totals (`attempts`, `rounds`, `deduce_calls`, `deduce_sweeps`)
/// accumulate across all attempts in the call; shape metrics (`pool_len`,
/// `grown_len`, `final_len`, `clue_counts`) describe the winning attempt's
/// puzzle. Every counter uses saturating arithmetic so overflow cannot panic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GenerateStats {
    /// Random-solution attempts executed before returning a verified puzzle
    /// (`1..=branch_attempt_budget(board)`, up to 32 on small boards).
    pub attempts: u32,
    /// Total prune and open-clue top-up rounds executed across all attempts.
    pub rounds: u32,
    /// Number of candidate non-`Open` clues in the balanced pool on the
    /// winning attempt.
    pub pool_len: u32,
    /// Number of clues produced by the growth pass on the winning attempt,
    /// before pruning.
    pub grown_len: u32,
    /// Number of clues in the returned puzzle (`puzzle.clues().len()`).
    pub final_len: u32,
    /// Total `deduce` and `narrow` calls executed across growth, pruning, and
    /// final verification.
    pub deduce_calls: u32,
    /// Total propagation sweeps executed across all `deduce` and `narrow`
    /// calls during generation.
    pub deduce_sweeps: u32,
    /// Per-kind histogram of clues in the returned puzzle.
    pub clue_counts: ClueCounts,
}

/// Saturating `usize` to `u32` conversion without truncation or panics.
fn sat_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Internal hook for collecting [`GenerateStats`] with zero overhead on the
/// hot [`generate`] path when monomorphized over [`NoGenerateStats`].
trait GenerateSink {
    type Deduce: DeduceSink + Default;

    fn on_attempt(&mut self);
    fn on_pool(&mut self, len: usize);
    fn on_grown(&mut self, len: usize);
    fn on_round(&mut self);
    fn on_deduce(&mut self, stats: Self::Deduce);
    fn on_finish(&mut self, clues: &[Clue]);
}

struct NoGenerateStats;

impl GenerateSink for NoGenerateStats {
    type Deduce = NoStats;

    #[inline]
    fn on_attempt(&mut self) {}

    #[inline]
    fn on_pool(&mut self, _len: usize) {}

    #[inline]
    fn on_grown(&mut self, _len: usize) {}

    #[inline]
    fn on_round(&mut self) {}

    #[inline]
    fn on_deduce(&mut self, _stats: Self::Deduce) {}

    #[inline]
    fn on_finish(&mut self, _clues: &[Clue]) {}
}

impl GenerateSink for GenerateStats {
    type Deduce = SweepCounter;

    #[inline]
    fn on_attempt(&mut self) {
        self.attempts = self.attempts.saturating_add(1);
    }

    #[inline]
    fn on_pool(&mut self, len: usize) {
        self.pool_len = sat_u32(len);
    }

    #[inline]
    fn on_grown(&mut self, len: usize) {
        self.grown_len = sat_u32(len);
    }

    #[inline]
    fn on_round(&mut self) {
        self.rounds = self.rounds.saturating_add(1);
    }

    #[inline]
    fn on_deduce(&mut self, stats: Self::Deduce) {
        self.deduce_calls = self.deduce_calls.saturating_add(1);
        self.deduce_sweeps = self.deduce_sweeps.saturating_add(stats.sweeps());
    }

    #[inline]
    fn on_finish(&mut self, clues: &[Clue]) {
        self.final_len = sat_u32(clues.len());
        self.clue_counts = ClueCounts::from_clues(clues);
    }
}

/// Makes the puzzle for `params`: exactly one solution, solvable by the
/// deduction rules alone, with no clue that can be dropped.
///
/// # Errors
/// Returns [`GenerateError::NoPuzzleFound`] when no puzzle fits the settings.
/// An unverified puzzle is never returned.
pub fn generate(params: &Params) -> Result<Puzzle, GenerateError> {
    generate_with_sink(params, &mut NoGenerateStats)
}

/// Makes the puzzle for `params` alongside deterministic [`GenerateStats`].
///
/// Produces the exact same [`Puzzle`] (or [`GenerateError`]) as [`generate`]
/// for every input.
///
/// # Errors
/// Returns [`GenerateError::NoPuzzleFound`] when no puzzle fits the settings.
/// An unverified puzzle is never returned.
pub fn generate_with_stats(params: &Params) -> Result<(Puzzle, GenerateStats), GenerateError> {
    let mut stats = GenerateStats::default();
    let puzzle = generate_with_sink(params, &mut stats)?;
    Ok((puzzle, stats))
}

/// True when pure local GAC (without `Either` branch refutation) alone reaches
/// `solution`.
fn is_solved_by_local_gac(board: Board, clues: &[Clue], solution: &Grid) -> bool {
    let mut state = Candidates::new(board);
    let full = TileMask::full(board);
    narrow_dirty_in_place(&mut state, clues, &full, true, &mut NoStats);
    candidates_match_grid(&state, solution)
}

/// Maximum total attempts to search for a puzzle that requires at least one
/// true `Either` branching deduction (pure local GAC stalls while `es_refute_h6`
/// solves). Scales down with board size and open-clue saturation so small and
/// low-open boards search deeper while large or heavily-opened boards stay
/// well within latency budgets.
fn branch_attempt_budget(board: Board, open: u8) -> usize {
    let cells = board.categories() as usize * board.positions() as usize;
    let cap = crate::params::recommended_open_cap(board.categories(), board.positions());
    let high_open = open > cap / 2;
    if cells <= 25 {
        if high_open {
            8
        } else {
            32
        }
    } else if cells <= 48 {
        if high_open {
            4
        } else {
            12
        }
    } else if cells <= 64 {
        if open > (cap * 3) / 4 {
            1
        } else if high_open {
            2
        } else {
            4
        }
    } else if open > 0 && open >= cap / 2 {
        1
    } else {
        3
    }
}

struct BuiltClues {
    clues: Vec<Clue>,
    pool_len: usize,
    grown_len: usize,
}

struct FallbackPuzzle {
    puzzle: Puzzle,
    has_either: bool,
    pool_len: usize,
    grown_len: usize,
}

fn generate_with_sink<S: GenerateSink>(
    params: &Params,
    sink: &mut S,
) -> Result<Puzzle, GenerateError> {
    let board = params.board();
    let mut rng = Rng::seeded(*params.seed());
    let max_attempts = branch_attempt_budget(board, params.open_clues());
    let mut fallback: Option<FallbackPuzzle> = None;
    let min_attempts = MAX_ATTEMPTS.max(max_attempts);
    for attempt in 0..min_attempts {
        if attempt >= MAX_ATTEMPTS && fallback.is_none() {
            break;
        }
        if attempt >= max_attempts && fallback.is_some() {
            break;
        }
        sink.on_attempt();
        let Some(solution) = random_solution(board, &mut rng) else {
            continue;
        };
        let Some(built) = build_clues_with_sink(
            board,
            &solution,
            usize::from(params.open_clues()),
            &mut rng,
            sink,
        ) else {
            continue;
        };
        let puzzle =
            Puzzle::new(board, built.clues, solution.cells()).map_err(GenerateError::Unverified)?;
        // The deduction rules alone must reach the solution.
        let mut deduce_sink = S::Deduce::default();
        let solved = deduce_with_sink(board, puzzle.clues(), &mut deduce_sink);
        sink.on_deduce(deduce_sink);
        if candidates_match_grid(&solved, puzzle.solution()) {
            if !is_solved_by_local_gac(board, puzzle.clues(), puzzle.solution()) {
                sink.on_pool(built.pool_len);
                sink.on_grown(built.grown_len);
                sink.on_finish(puzzle.clues());
                return Ok(puzzle);
            }
            let has_either = puzzle
                .clues()
                .iter()
                .any(|c| matches!(c, Clue::Either { .. }));
            let replace = match &fallback {
                None => true,
                Some(prev) => !prev.has_either && has_either,
            };
            if replace {
                fallback = Some(FallbackPuzzle {
                    puzzle,
                    has_either,
                    pool_len: built.pool_len,
                    grown_len: built.grown_len,
                });
            }
        }
    }
    if let Some(chosen) = fallback {
        sink.on_pool(chosen.pool_len);
        sink.on_grown(chosen.grown_len);
        sink.on_finish(chosen.puzzle.clues());
        return Ok(chosen.puzzle);
    }
    Err(GenerateError::NoPuzzleFound)
}

/// True when `candidates` has narrowed every tile to the exact single position
/// held in the validated `grid`, equivalent to `candidates.to_grid().as_ref() == Some(grid)`
/// without allocating a `Grid`.
fn candidates_match_grid(candidates: &Candidates, grid: &Grid) -> bool {
    grid.cells().iter().enumerate().all(|(c, row)| {
        u8::try_from(c).is_ok_and(|category| {
            row.iter().enumerate().all(|(p, &index)| {
                u8::try_from(p).is_ok_and(|position| {
                    1u16.checked_shl(u32::from(position))
                        .is_some_and(|bit| candidates.mask(Tile { category, index }) == bit)
                })
            })
        })
    })
}

/// Rejection-samples a number in `0..n` from `next_u64`, without modulo bias
/// in practice. Requires `n > 0`.
fn sample_below(n: usize, mut next_u64: impl FnMut() -> u64) -> usize {
    let bound = n as u64;
    let mut draw = next_u64();
    // Since `u64::MAX % bound < bound`, any `draw <= u64::MAX - bound` is
    // strictly below `zone` without needing the first 64-bit remainder.
    if draw <= u64::MAX - bound {
        return usize::try_from(draw % bound).unwrap_or_default();
    }
    let zone = u64::MAX - u64::MAX % bound;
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

    /// A fair coin flip.
    fn coin(&mut self) -> bool {
        self.0.next_u64() & 1 == 1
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

#[cfg(test)]
fn every_tile(board: Board) -> Vec<Tile> {
    (0..board.categories())
        .flat_map(|category| (0..board.positions()).map(move |index| Tile { category, index }))
        .collect()
}

/// Groups the solution's tiles by position (`0..positions`), flat row-major
/// with `categories` tiles per position slot (`pos * categories + category`).
fn tiles_by_position(board: Board, solution: &Grid) -> Vec<Tile> {
    let cats = usize::from(board.categories());
    let pos = usize::from(board.positions());
    let mut by_pos = vec![
        Tile {
            category: 0,
            index: 0,
        };
        pos * cats
    ];
    for (category, row) in solution.cells().iter().enumerate() {
        let Ok(category) = u8::try_from(category) else {
            continue;
        };
        for (p, &index) in row.iter().enumerate() {
            if let Some(slot) = by_pos.get_mut(p * cats + usize::from(category)) {
                *slot = Tile { category, index };
            }
        }
    }
    by_pos
}

/// All non-Open clues satisfied by a solution, partitioned by kind.
struct ClueBuckets {
    vertical: Vec<Clue>,
    near: Vec<Clue>,
    directional: Vec<Clue>,
    between: Vec<Clue>,
}

/// Builds every non-Open clue satisfied by `solution` in `O(C^3 P)` time by
/// grouping tiles by position first.
fn true_clue_buckets(board: Board, solution: &Grid) -> ClueBuckets {
    let by_pos = tiles_by_position(board, solution);
    let c = usize::from(board.categories());
    let p = usize::from(board.positions());
    let col_at = |pos_idx: usize| {
        by_pos
            .get(pos_idx * c..(pos_idx + 1) * c)
            .unwrap_or_default()
    };

    let mut vertical = Vec::with_capacity(p * c * c.saturating_sub(1) / 2);
    for pos_idx in 0..p {
        let col = col_at(pos_idx);
        for (i, &a) in col.iter().enumerate() {
            for &b in col.iter().skip(i + 1) {
                vertical.push(Clue::Vertical(a, b));
            }
        }
    }

    let mut near = Vec::with_capacity(p.saturating_sub(1) * c * c);
    for pos_idx in 0..p.saturating_sub(1) {
        let left = col_at(pos_idx);
        let right = col_at(pos_idx + 1);
        for &a in left {
            for &b in right {
                near.push(Clue::Near(a, b));
            }
        }
    }

    let mut directional = Vec::with_capacity(p * p.saturating_sub(1) / 2 * c * c);
    for i in 0..p {
        let left_slice = col_at(i);
        for j in (i + 1)..p {
            let right_slice = col_at(j);
            for &left in left_slice {
                for &right in right_slice {
                    directional.push(Clue::Directional { left, right });
                }
            }
        }
    }

    let mut between = Vec::with_capacity(p.saturating_sub(2) * c * c * c);
    for pos_idx in 0..p.saturating_sub(2) {
        let left_slice = col_at(pos_idx);
        let mid_slice = col_at(pos_idx + 1);
        let right_slice = col_at(pos_idx + 2);
        for &middle in mid_slice {
            for &a in left_slice {
                for &b in right_slice {
                    between.push(Clue::Between { middle, a, b });
                }
            }
        }
    }

    ClueBuckets {
        vertical,
        near,
        directional,
        between,
    }
}

/// Every non-Open clue the solution satisfies, each stated once.
#[cfg(test)]
pub(crate) fn true_clues(board: Board, solution: &Grid) -> Vec<Clue> {
    let buckets = true_clue_buckets(board, solution);
    buckets
        .vertical
        .into_iter()
        .chain(buckets.near)
        .chain(buckets.directional)
        .chain(buckets.between)
        .collect()
}

/// Builds one deterministic `Clue::Either` per ordered same-position tile pair
/// `(a, b)` in `solution` by sampling a distinct decoy from `b`'s category.
fn true_either_clues(board: Board, solution: &Grid, rng: &mut Rng) -> Vec<Clue> {
    let by_pos = tiles_by_position(board, solution);
    let c = usize::from(board.categories());
    let p = usize::from(board.positions());
    let mut out = Vec::with_capacity(p * c * c.saturating_sub(1));
    for pos_idx in 0..p {
        let col = by_pos
            .get(pos_idx * c..(pos_idx + 1) * c)
            .unwrap_or_default();
        for &a in col {
            for &b in col {
                if a.category == b.category {
                    continue;
                }
                let mut decoy_idx = u8::try_from(rng.below(p.saturating_sub(1))).unwrap_or(0);
                if decoy_idx >= b.index {
                    decoy_idx = decoy_idx.saturating_add(1);
                }
                let decoy = Tile {
                    category: b.category,
                    index: decoy_idx,
                };
                out.push(Clue::Either {
                    tile: a,
                    first: b,
                    second: decoy,
                });
            }
        }
    }
    out
}

/// Shuffled per-kind clue buckets with their round-robin visit order, avoiding
/// materializing a full interleaved copy when `grow` only inspects a prefix.
struct BalancedPool {
    buckets: [Vec<Clue>; 5],
    order: [usize; 5],
    total: usize,
}

/// Shuffles each clue-kind bucket independently and picks a shuffled kind
/// order so all five relational kinds get fair representation on larger boards.
fn balanced_pool(board: Board, solution: &Grid, rng: &mut Rng) -> BalancedPool {
    let ClueBuckets {
        vertical,
        near,
        directional,
        between,
    } = true_clue_buckets(board, solution);
    let either = true_either_clues(board, solution, rng);
    let mut buckets = [vertical, either, near, directional, between];
    let total: usize = buckets.iter().map(Vec::len).sum();
    for bucket in &mut buckets {
        rng.shuffle(bucket);
    }
    let mut order = [0usize, 1, 2, 3, 4];
    rng.shuffle(&mut order);
    BalancedPool {
        buckets,
        order,
        total,
    }
}

/// Randomises the two interchangeable tiles of a symmetric clue so earlier
/// categories, further-left positions, or true matches are not always named first.
fn orient_clue(clue: Clue, rng: &mut Rng) -> Clue {
    match clue {
        Clue::Near(a, b) if rng.coin() => Clue::Near(b, a),
        Clue::Vertical(a, b) if rng.coin() => Clue::Vertical(b, a),
        Clue::Either {
            tile,
            first,
            second,
        } if rng.coin() => Clue::Either {
            tile,
            first: second,
            second: first,
        },
        Clue::Between { middle, a, b } if rng.coin() => Clue::Between { middle, a: b, b: a },
        other => other,
    }
}

/// Collects live `Clue::Either` candidates obtained by relaxing `Vertical(a, b)`
/// with any same-category decoy whose branch stays live under `open_state`.
fn collect_either_candidates(
    open_state: &Candidates,
    positions: u8,
    a: Tile,
    b: Tile,
    out: &mut Vec<Clue>,
) {
    out.clear();
    for decoy_idx in 0..positions {
        if decoy_idx != b.index {
            let decoy = Tile {
                category: b.category,
                index: decoy_idx,
            };
            if both_branches_live(open_state, a, b, decoy) {
                out.push(Clue::Either {
                    tile: a,
                    first: b,
                    second: decoy,
                });
            }
        }
        if decoy_idx != a.index {
            let decoy = Tile {
                category: a.category,
                index: decoy_idx,
            };
            if both_branches_live(open_state, b, a, decoy) {
                out.push(Clue::Either {
                    tile: b,
                    first: a,
                    second: decoy,
                });
            }
        }
    }
}

/// Weakens up to half (rounded up) of the pruned `Vertical` clues into
/// `Either` clues whose decoy branch stays live after `Open` clues and singles,
/// keeping the puzzle solvable by the deduction rules alone.
///
/// Because weakening a clue is monotone under local GAC, every remaining clue
/// (including every `Open` clue) remains strictly necessary.
fn relax_to_either<S: GenerateSink>(
    board: Board,
    clues: &mut [Clue],
    solution: &Grid,
    rng: &mut Rng,
    sink: &mut S,
) {
    let mut v_indices: Vec<usize> = clues
        .iter()
        .enumerate()
        .filter_map(|(i, c)| matches!(c, Clue::Vertical(..)).then_some(i))
        .collect();
    let mut budget = v_indices.len().div_ceil(2);
    if budget == 0 {
        return;
    }
    rng.shuffle(&mut v_indices);

    let opens: Vec<Clue> = clues
        .iter()
        .copied()
        .filter(|c| matches!(c, Clue::Open { .. }))
        .collect();
    let mut open_sink = S::Deduce::default();
    let open_state = deduce_with_sink(board, &opens, &mut open_sink);
    sink.on_deduce(open_sink);

    let positions = board.positions();
    let mut candidates: Vec<Clue> = Vec::with_capacity(usize::from(positions) * 2);
    let mut others: Vec<Clue> = Vec::with_capacity(clues.len());
    let full = TileMask::full(board);

    for idx in v_indices {
        if budget == 0 {
            break;
        }
        let Some(Clue::Vertical(a, b)) = clues.get(idx).copied() else {
            continue;
        };
        collect_either_candidates(&open_state, positions, a, b, &mut candidates);
        if candidates.is_empty() {
            continue;
        }
        rng.shuffle(&mut candidates);

        // Compute the local-GAC fixed point of all other clues once, then test
        // each candidate decoy incrementally from that base state.
        others.clear();
        for (i, &c) in clues.iter().enumerate() {
            if i != idx {
                others.push(c);
            }
        }
        let mut base_state = Candidates::new(board);
        let mut base_sink = S::Deduce::default();
        narrow_dirty_in_place(&mut base_state, &others, &full, true, &mut base_sink);
        sink.on_deduce(base_sink);

        let orig = Clue::Vertical(a, b);
        let mut fallback: Option<Clue> = None;
        let mut chosen: Option<Clue> = None;
        for &cand in &candidates {
            if let Some(slot) = clues.get_mut(idx) {
                *slot = cand;
            }
            let mut step_sink = S::Deduce::default();
            let mut solved = base_state.clone();
            let dirty = filter_clue_dirty(&mut solved, cand);
            if !dirty.is_empty() {
                narrow_from_dirty_tiles(&mut solved, clues, dirty, false, &mut step_sink);
            }
            let gac_only = candidates_match_grid(&solved, solution);
            if !gac_only {
                shave_either_in_place(&mut solved, clues, &mut step_sink);
            }
            sink.on_deduce(step_sink);
            if candidates_match_grid(&solved, solution) {
                if !gac_only {
                    // Prefer a decoy that genuinely requires an Either branch test.
                    chosen = Some(cand);
                    break;
                }
                if fallback.is_none() {
                    fallback = Some(cand);
                }
            }
        }
        if let Some(cand) = chosen.or(fallback) {
            if let Some(slot) = clues.get_mut(idx) {
                *slot = cand;
            }
            budget -= 1;
        } else if let Some(slot) = clues.get_mut(idx) {
            *slot = orig;
        }
    }
}

fn open_clue(solution: &Grid, tile: Tile) -> Option<Clue> {
    let position = solution.position_of(tile)?;
    Some(Clue::Open { tile, position })
}

/// Picks `count` Open clues from cells not already open and not in `excluded`,
/// keeping every category strictly below `positions` Open clues, appending the
/// picked clues to `out`. Returns the number of clues added.
fn pick_opens_into(
    board: Board,
    solution: &Grid,
    taken: &[Clue],
    excluded: &TileMask,
    count: usize,
    rng: &mut Rng,
    out: &mut Vec<Clue>,
) -> usize {
    let cats = usize::from(board.categories());
    let pos = usize::from(board.positions());
    let max_per_category = pos.saturating_sub(1);
    let mut cat_counts = vec![0usize; cats];
    let mut open_tiles = TileMask::empty(board);
    for clue in taken {
        if let Clue::Open { tile, .. } = *clue {
            open_tiles.insert(tile);
            if let Some(slot) = cat_counts.get_mut(usize::from(tile.category)) {
                *slot += 1;
            }
        }
    }
    let mut tiles = Vec::with_capacity(cats * pos);
    for category in 0..board.categories() {
        for index in 0..board.positions() {
            let tile = Tile { category, index };
            if !open_tiles.contains(tile) && !excluded.contains(tile) {
                tiles.push(tile);
            }
        }
    }
    rng.shuffle(&mut tiles);

    let mut added = 0usize;
    for tile in tiles {
        if added == count {
            break;
        }
        let Some(slot) = cat_counts.get_mut(usize::from(tile.category)) else {
            continue;
        };
        if *slot >= max_per_category {
            continue;
        }
        if let Some(clue) = open_clue(solution, tile) {
            *slot += 1;
            out.push(clue);
            added += 1;
        }
    }
    added
}

/// Reusable scratch buffers for `prune` across top-up rounds.
#[derive(Default)]
struct PruneScratch {
    opens: Vec<Clue>,
    order: Vec<Clue>,
    fixed: Vec<Clue>,
}

fn open_count(clues: &[Clue]) -> usize {
    clues
        .iter()
        .filter(|c| matches!(c, Clue::Open { .. }))
        .count()
}

/// A clue set that the deduction rules solve, has exactly `open` Open clues,
/// and cannot lose any clue.
#[cfg(test)]
pub(crate) fn build_clues(
    board: Board,
    solution: &Grid,
    open: usize,
    rng: &mut Rng,
) -> Option<Vec<Clue>> {
    build_clues_with_sink(board, solution, open, rng, &mut NoGenerateStats).map(|b| b.clues)
}

fn build_clues_with_sink<S: GenerateSink>(
    board: Board,
    solution: &Grid,
    open: usize,
    rng: &mut Rng,
    sink: &mut S,
) -> Option<BuiltClues> {
    // At most `positions - 1` Open clues can be necessary in any category.
    let max_open =
        usize::from(board.categories()) * usize::from(board.positions()).saturating_sub(1);
    if open > max_open {
        return None;
    }

    let mut clues = Vec::with_capacity(open);
    let mut excluded = TileMask::empty(board);
    let picked = pick_opens_into(board, solution, &[], &excluded, open, rng, &mut clues);
    if picked < open {
        return None;
    }
    let pool = balanced_pool(board, solution, rng);
    let pool_len = pool.total;
    clues = grow(board, clues, &pool, sink)?;
    let grown_len = clues.len();

    let mut before_opens = TileMask::empty(board);
    let mut after_opens = TileMask::empty(board);
    let mut scratch = PruneScratch::default();
    for _ in 0..MAX_ROUNDS {
        sink.on_round();
        before_opens.clear();
        for clue in &clues {
            if let Clue::Open { tile, .. } = *clue {
                before_opens.insert(tile);
            }
        }
        prune(board, &mut clues, solution, open, rng, sink, &mut scratch);
        let have = open_count(&clues);
        if have == open {
            relax_to_either(board, &mut clues, solution, rng, sink);
            for clue in &mut clues {
                *clue = orient_clue(*clue, rng);
            }
            return Some(BuiltClues {
                clues,
                pool_len,
                grown_len,
            });
        }
        after_opens.clear();
        for clue in &clues {
            if let Clue::Open { tile, .. } = *clue {
                after_opens.insert(tile);
            }
        }
        excluded.or_diff(&before_opens, &after_opens);
        let needed = open - have;
        scratch.opens.clear();
        let added = pick_opens_into(
            board,
            solution,
            &clues,
            &excluded,
            needed,
            rng,
            &mut scratch.opens,
        );
        if added < needed {
            return None;
        }
        clues.extend_from_slice(&scratch.opens);
    }
    None
}

/// Adds clues from `pool` that teach the rules something, until solved.
fn grow<S: GenerateSink>(
    board: Board,
    start: Vec<Clue>,
    pool: &BalancedPool,
    sink: &mut S,
) -> Option<Vec<Clue>> {
    let mut clues = start;
    let mut init_sink = S::Deduce::default();
    let mut state = deduce_with_sink(board, &clues, &mut init_sink);
    sink.on_deduce(init_sink);
    if state.is_solved() {
        return Some(clues);
    }

    let rounds = pool
        .buckets
        .iter()
        .zip(KIND_WEIGHTS)
        .map(|(bucket, weight)| bucket.len().div_ceil(weight))
        .max()
        .unwrap_or(0);
    let mut cursors = [0usize; 5];
    for _ in 0..rounds {
        for &kind in &pool.order {
            let Some(bucket) = pool.buckets.get(kind) else {
                continue;
            };
            let Some(cursor) = cursors.get_mut(kind) else {
                continue;
            };
            let weight = KIND_WEIGHTS.get(kind).copied().unwrap_or(1);
            let end = (*cursor + weight).min(bucket.len());
            let slice = bucket.get(*cursor..end).unwrap_or_default();
            *cursor = end;
            for &clue in slice {
                // `filter_clue_dirty` leaves `state` untouched when it returns
                // empty, so rejected clues need no clone.
                let dirty = filter_clue_dirty(&mut state, clue);
                if dirty.is_empty() {
                    continue;
                }
                clues.push(clue);
                let mut step_sink = S::Deduce::default();
                narrow_from_dirty_tiles(&mut state, &clues, dirty, false, &mut step_sink);
                sink.on_deduce(step_sink);
                if state.is_solved() {
                    return Some(clues);
                }
            }
        }
    }
    state.is_solved().then_some(clues)
}

/// Advances `state` (already a local-GAC fixed point of `fixed[..base_len]`)
/// after appending `fixed[base_len..]` to `fixed`.
fn advance_state<S: GenerateSink>(
    board: Board,
    mut state: Candidates,
    fixed: &[Clue],
    base_len: usize,
    sink: &mut S,
) -> Candidates {
    let added = fixed.get(base_len..).unwrap_or_default();
    let mut dirty = TileMask::empty(board);
    for &clue in added {
        dirty.insert_many(filter_clue_dirty(&mut state, clue));
    }
    if dirty.is_empty() {
        return state;
    }
    let mut step_sink = S::Deduce::default();
    narrow_dirty_in_place(&mut state, fixed, &dirty, false, &mut step_sink);
    sink.on_deduce(step_sink);
    state
}

/// Divide-and-conquer exact greedy removal pass over `rem`.
///
/// Invariant: `state` is the deduction fixed point of `fixed`, which holds all
/// already-kept prefix clues plus all not-yet-visited suffix clues. Appends the
/// exact greedy left-to-right kept subset of `rem` (in original order) to
/// `kept`, and restores `fixed` to its length on entry.
fn prune_range<S: GenerateSink>(
    board: Board,
    state: &Candidates,
    rem: &[Clue],
    fixed: &mut Vec<Clue>,
    kept: &mut Vec<Clue>,
    sink: &mut S,
) {
    if rem.is_empty() || state.is_solved() {
        return;
    }
    if let [only] = rem {
        // Every clue except `only` is in `fixed` and `state` is not solved,
        // so `only` is strictly necessary.
        kept.push(*only);
        return;
    }
    let mid = rem.len() / 2;
    let (left, right) = rem.split_at(mid);

    let base_len = fixed.len();
    fixed.extend_from_slice(right);
    let state_with_right = advance_state(board, state.clone(), fixed, base_len, sink);
    let kept_before_left = kept.len();
    prune_range(board, &state_with_right, left, fixed, kept, sink);
    fixed.truncate(base_len);

    if kept.len() == kept_before_left {
        prune_range(board, state, right, fixed, kept, sink);
    } else {
        if let Some(kept_left) = kept.get(kept_before_left..) {
            fixed.extend_from_slice(kept_left);
        }
        let state_with_left = advance_state(board, state.clone(), fixed, base_len, sink);
        prune_range(board, &state_with_left, right, fixed, kept, sink);
    }
    fixed.truncate(base_len);
}

/// Divide-and-conquer exact greedy removal pass over `rem` under full
/// deduction (local GAC + 6-sweep `Either` refutation).
///
/// Invariant: `state` is the pure local-GAC fixed point of `fixed`, which holds
/// all already-kept prefix clues plus all not-yet-visited suffix clues. At each
/// leaf `[only]`, `state` is already narrowed by every other clue, so only
/// `shave_either_in_place` runs when `state` is not solved and `fixed` holds an
/// `Either` clue.
fn prune_range_full<S: GenerateSink>(
    board: Board,
    state: &Candidates,
    rem: &[Clue],
    fixed: &mut Vec<Clue>,
    kept: &mut Vec<Clue>,
    sink: &mut S,
) {
    if rem.is_empty() || state.is_solved() {
        return;
    }
    if let [only] = rem {
        if fixed.iter().any(|c| matches!(c, Clue::Either { .. })) {
            let mut full = state.clone();
            let mut step_sink = S::Deduce::default();
            shave_either_in_place(&mut full, fixed, &mut step_sink);
            sink.on_deduce(step_sink);
            if full.is_solved() {
                return;
            }
        }
        kept.push(*only);
        return;
    }
    let mid = rem.len() / 2;
    let (left, right) = rem.split_at(mid);

    let base_len = fixed.len();
    fixed.extend_from_slice(right);
    let state_with_right = advance_state(board, state.clone(), fixed, base_len, sink);
    let kept_before_left = kept.len();
    prune_range_full(board, &state_with_right, left, fixed, kept, sink);
    fixed.truncate(base_len);

    if kept.len() == kept_before_left {
        prune_range_full(board, state, right, fixed, kept, sink);
    } else {
        if let Some(kept_left) = kept.get(kept_before_left..) {
            fixed.extend_from_slice(kept_left);
        }
        let state_with_left = advance_state(board, state.clone(), fixed, base_len, sink);
        prune_range_full(board, &state_with_left, right, fixed, kept, sink);
    }
    fixed.truncate(base_len);
}

/// Relational kind bucket index for balanced-kind pruning.
fn prune_kind_index(clue: Clue) -> Option<usize> {
    match clue {
        Clue::Vertical(..) => Some(0),
        Clue::Near(..) => Some(1),
        Clue::Directional { .. } => Some(2),
        Clue::Between { .. } => Some(3),
        Clue::Either { .. } => Some(4),
        Clue::Open { .. } => None,
    }
}

/// One greedy removal pass in kind-balanced seeded order: a clue goes if the
/// rest still solve. Over-represented relational kinds are visited earlier so
/// scarcer kinds survive more often, and Open clues are visited last. A clue
/// kept was needed when visited, and later removals only make that truer, so
/// the result is irredundant.
fn prune<S: GenerateSink>(
    board: Board,
    clues: &mut Vec<Clue>,
    solution: &Grid,
    target_open: usize,
    rng: &mut Rng,
    sink: &mut S,
    scratch: &mut PruneScratch,
) {
    scratch.opens.clear();
    scratch.order.clear();
    for &clue in clues.iter() {
        if matches!(clue, Clue::Open { .. }) {
            scratch.opens.push(clue);
        } else {
            scratch.order.push(clue);
        }
    }
    rng.shuffle(&mut scratch.order);
    let mut by_kind: [Vec<Clue>; 5] = [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for &c in &scratch.order {
        if let Some(idx) = prune_kind_index(c) {
            if let Some(bucket) = by_kind.get_mut(idx) {
                bucket.push(c);
            }
        }
    }
    let total = scratch.order.len();
    scratch.order.clear();
    for _ in 0..total {
        let mut best_k = None;
        let mut best_len = 0usize;
        for (k, bucket) in by_kind.iter().enumerate() {
            if bucket.len() > best_len {
                best_len = bucket.len();
                best_k = Some(k);
            }
        }
        let Some(k) = best_k else {
            break;
        };
        if let Some(clue) = by_kind.get_mut(k).and_then(Vec::pop) {
            scratch.order.push(clue);
        }
    }
    rng.shuffle(&mut scratch.opens);
    scratch.order.extend_from_slice(&scratch.opens);

    let initial = Candidates::new(board);
    let has_either = scratch
        .order
        .iter()
        .any(|c| matches!(c, Clue::Either { .. }));
    if !has_either || is_solved_by_local_gac(board, &scratch.order, solution) {
        clues.clear();
        scratch.fixed.clear();
        // Stage 1: fast O(M log M) divide-and-conquer prune under pure local GAC.
        prune_range(
            board,
            &initial,
            &scratch.order,
            &mut scratch.fixed,
            clues,
            sink,
        );
        // If Stage 1 already dropped Open clues, the caller will top up and
        // prune again, so skip Stage 2 on this intermediate round.
        if open_count(clues) < target_open
            || !clues.iter().any(|c| matches!(c, Clue::Either { .. }))
        {
            return;
        }
        scratch.order.clear();
        for &c in clues.iter() {
            if !matches!(c, Clue::Either { .. } | Clue::Open { .. }) {
                scratch.order.push(c);
            }
        }
        for &c in clues.iter() {
            if matches!(c, Clue::Either { .. }) {
                scratch.order.push(c);
            }
        }
        for &c in clues.iter() {
            if matches!(c, Clue::Open { .. }) {
                scratch.order.push(c);
            }
        }
    }
    // Stage 2: divide-and-conquer prune under full deduction (GAC + 6-sweep
    // Either refutation). Definite relational clues are visited before `Either`
    // clues (keeping forks alive so definite clues drop first and force true
    // branching), and `Open` clues are visited last.
    clues.clear();
    scratch.fixed.clear();
    prune_range_full(
        board,
        &initial,
        &scratch.order,
        &mut scratch.fixed,
        clues,
        sink,
    );
}

#[cfg(test)]
mod tests {
    use super::{generate, generate_with_stats, ClueCounts, GenerateError};
    use crate::clue::Clue;
    use crate::deduce::{deduce, deduce_with_stats, solves};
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
                Clue::Either {
                    tile: t,
                    first,
                    second,
                } => out.extend(
                    [6].into_iter()
                        .chain(tile(t))
                        .chain(tile(first))
                        .chain(tile(second)),
                ),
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
        let vectors: [(u8, u8, u8, u8, u64, usize); 7] = [
            (3, 4, 0, 1, 0x22bf_096a_6f4c_b9e0, 7),
            (3, 4, 2, 2, 0x12a6_55d8_8eec_f775, 7),
            (4, 4, 1, 3, 0x00d3_613c_bd0f_1a99, 9),
            (5, 5, 3, 4, 0x5f27_dbaa_0d01_72a4, 17),
            (6, 6, 4, 5, 0x1b05_f692_9a72_ea6f, 22),
            (16, 9, 6, 6, 0x4b33_8f2f_c355_0d6a, 95),
            (16, 8, 6, 6, 0x9af5_c143_16c6_3031, 81),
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
    fn true_clue_buckets_matches_exhaustive_enumeration() {
        use super::{every_tile, random_solution, true_clues, Rng};
        use crate::grid::Board;

        for (c, p, s) in [(3u8, 4u8, 1u8), (4, 4, 2), (4, 5, 3)] {
            let board = Board::new(c, p).expect("board");
            let mut rng = Rng::seeded(seed(s));
            let solution = random_solution(board, &mut rng).expect("solution");
            let fast = true_clues(board, &solution);

            let tiles = every_tile(board);
            let holds = |clue: &Clue| clue.eval(|t| solution.position_of(t)) == Some(true);
            let mut expected_count = 0usize;
            for (i, &a) in tiles.iter().enumerate() {
                for &b in tiles.iter().skip(i + 1) {
                    for cand in [
                        Clue::Near(a, b),
                        Clue::Vertical(a, b),
                        Clue::Directional { left: a, right: b },
                        Clue::Directional { left: b, right: a },
                    ] {
                        if cand.is_well_formed(board) && holds(&cand) {
                            expected_count += 1;
                        }
                    }
                    for &mid in tiles.iter().filter(|&&t| t != a && t != b) {
                        let cand = Clue::Between { middle: mid, a, b };
                        if cand.is_well_formed(board) && holds(&cand) {
                            expected_count += 1;
                        }
                    }
                }
            }
            assert_eq!(fast.len(), expected_count, "{c}x{p}");
            for clue in &fast {
                assert!(clue.is_well_formed(board), "{clue:?}");
                assert!(holds(clue), "{clue:?}");
            }
            // No duplicate clues.
            for (i, a) in fast.iter().enumerate() {
                for b in fast.iter().skip(i + 1) {
                    assert_ne!(a, b, "duplicate clue {a:?}");
                }
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn symmetric_clues_randomise_subject_order() {
        let mut vertical = (0usize, 0usize);
        let mut either = (0usize, 0usize);
        let mut near = (0usize, 0usize);
        let mut between = (0usize, 0usize);
        for s in 1..=12u8 {
            let puz = make(5, 5, 0, s);
            for clue in puz.clues() {
                match *clue {
                    Clue::Vertical(a, b) => {
                        if a.category < b.category {
                            vertical.0 += 1;
                        } else {
                            vertical.1 += 1;
                        }
                    }
                    Clue::Either { tile, first, .. } => {
                        if puz.solution().position_of(tile) == puz.solution().position_of(first) {
                            either.0 += 1;
                        } else {
                            either.1 += 1;
                        }
                    }
                    Clue::Near(a, b) => {
                        if puz.solution().position_of(a) < puz.solution().position_of(b) {
                            near.0 += 1;
                        } else {
                            near.1 += 1;
                        }
                    }
                    Clue::Between { a, b, .. } => {
                        if puz.solution().position_of(a) < puz.solution().position_of(b) {
                            between.0 += 1;
                        } else {
                            between.1 += 1;
                        }
                    }
                    Clue::Directional { .. } | Clue::Open { .. } => {}
                }
            }
        }
        assert!(
            vertical.0 > 0 && vertical.1 > 0,
            "Vertical order biased: {vertical:?}"
        );
        assert!(
            either.0 > 0 && either.1 > 0,
            "Either branch order biased: {either:?}"
        );
        assert!(near.0 > 0 && near.1 > 0, "Near order biased: {near:?}");
        assert!(
            between.0 > 0 && between.1 > 0,
            "Between order biased: {between:?}"
        );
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
    fn boards_past_the_built_in_tile_set_counts_generate_and_solve() {
        for (c, p, o, n) in [(45u8, 4u8, 0u8, 1u8), (4, 12, 2, 2)] {
            let puz = make(c, p, o, n);
            assert_eq!(
                solves(puz.board(), puz.clues()).as_ref(),
                Some(puz.solution()),
                "{c}x{p}"
            );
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
        assert_eq!(generate_with_stats(&all), Err(GenerateError::NoPuzzleFound));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn generate_with_stats_matches_generate_and_preserves_invariants() {
        let cases: [(u8, u8, u8, u8); 6] = [
            (3, 4, 0, 1),
            (3, 4, 2, 2),
            (4, 4, 1, 3),
            (5, 5, 3, 4),
            (6, 6, 4, 5),
            (4, 5, 0, 17),
        ];
        for (c, p, o, n) in cases {
            let p_in = params(c, p, o, n);
            let plain = generate(&p_in).expect("a puzzle");
            let (puz, stats) = generate_with_stats(&p_in).expect("a puzzle with stats");
            let (puz2, stats2) = generate_with_stats(&p_in).expect("deterministic repeat");

            assert_eq!(puz, plain, "{c}x{p} {o} {n}");
            assert_eq!((&puz2, stats2), (&puz, stats), "{c}x{p} {o} {n}");

            let clue_len = u32::try_from(puz.clues().len()).expect("small");
            assert!(stats.attempts >= 1, "{c}x{p} {o} {n}");
            assert!(stats.rounds >= 1, "{c}x{p} {o} {n}");
            assert!(stats.pool_len > 0, "{c}x{p} {o} {n}");
            assert!(stats.grown_len >= stats.final_len, "{c}x{p} {o} {n}");
            assert_eq!(stats.final_len, clue_len, "{c}x{p} {o} {n}");
            assert_eq!(stats.clue_counts, ClueCounts::from_clues(puz.clues()));
            assert_eq!(stats.clue_counts.total(), stats.final_len);
            assert_eq!(stats.clue_counts.open, u32::from(o));
            assert_eq!(
                stats.clue_counts.relational() + stats.clue_counts.open,
                stats.final_len
            );
            assert!(stats.deduce_calls >= 1, "{c}x{p} {o} {n}");
            assert!(stats.deduce_sweeps >= stats.deduce_calls, "{c}x{p} {o} {n}");

            // Deduce stats on the finished puzzle match `deduce` and obey invariants.
            let (cand, dstats) = deduce_with_stats(puz.board(), puz.clues());
            assert_eq!(cand, deduce(puz.board(), puz.clues()));
            assert_eq!(cand.to_grid().as_ref(), Some(puz.solution()));
            assert!(dstats.sweeps >= 1);
            assert_eq!(
                dstats.clue_applications,
                dstats.sweeps.saturating_mul(clue_len)
            );
            assert!(dstats.clue_narrowings <= dstats.clue_applications);
            assert!(dstats.clue_interaction_depth <= dstats.sweeps);
            if stats.clue_counts.relational() > 0 {
                assert!(dstats.clue_interaction_depth >= 1);
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod properties {
    use super::{generate, generate_with_stats};
    use crate::clue::Clue;
    use crate::deduce::{deduce_with_stats, solves};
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
    fn larger_boards_have_balanced_clue_variety() {
        for (categories, positions) in [(6u8, 6u8), (8, 8)] {
            let mut vertical = 0usize;
            let mut either = 0usize;
            let mut near = 0usize;
            let mut directional = 0usize;
            let mut between = 0usize;
            for seed_byte in 1..=10u8 {
                let params =
                    Params::new(categories, positions, 0, [seed_byte; 32]).expect("valid params");
                let puz = generate(&params).expect("a puzzle");
                for clue in puz.clues() {
                    match clue {
                        Clue::Vertical(..) => vertical += 1,
                        Clue::Either { .. } => either += 1,
                        Clue::Near(..) => near += 1,
                        Clue::Directional { .. } => directional += 1,
                        Clue::Between { .. } => between += 1,
                        Clue::Open { .. } => {}
                    }
                }
            }
            let total = vertical + either + near + directional + between;
            assert!(total > 0);
            // Every relational kind gets fair representation; Between does not
            // dominate and Vertical/Either/Near are all well represented.
            assert!(
                vertical * 100 >= total * 8,
                "{categories}x{positions}: Vertical too low ({vertical}/{total})"
            );
            assert!(
                either * 100 >= total * 8,
                "{categories}x{positions}: Either too low ({either}/{total})"
            );
            assert!(
                near * 100 >= total * 8,
                "{categories}x{positions}: Near too low ({near}/{total})"
            );
            assert!(
                directional * 100 >= total * 15,
                "{categories}x{positions}: Directional too low ({directional}/{total})"
            );
            assert!(
                between * 100 <= total * 45,
                "{categories}x{positions}: Between too dominant ({between}/{total})"
            );
        }
    }

    #[test]
    fn recommended_open_cap_succeeds_across_boards_and_seeds() {
        for (categories, positions) in [(3u8, 4u8), (4, 5), (5, 6), (6, 6), (8, 8)] {
            let cap = recommended_open_cap(categories, positions);
            for n in 1..=8u8 {
                let seed: [u8; 32] = std::array::from_fn(|i| {
                    n.wrapping_mul(41)
                        .wrapping_add(u8::try_from(i).expect("small"))
                });
                let params = Params::new(categories, positions, cap, seed).expect("valid params");
                let puz = generate(&params).expect("puzzle at recommended_open_cap");
                assert_eq!(
                    solves(puz.board(), puz.clues()).as_ref(),
                    Some(puz.solution()),
                    "{categories}x{positions} cap={cap} seed={n}"
                );
                assert_eq!(
                    open_count(puz.clues()),
                    usize::from(cap),
                    "{categories}x{positions} cap={cap} seed={n}"
                );
            }
        }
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

    #[test]
    fn difficulty_stats_scale_with_board_size_and_open_clues() {
        // Sample average deduction work across board sizes and open-clue levels
        // to confirm that `DeduceStats` and `GenerateStats` separate easier
        // configurations from harder ones (ADR 0006 calibration check).
        let sample = |categories: u8, positions: u8, open: u8| -> (u32, u32, u32, u32) {
            let mut total_sweeps = 0u32;
            let mut total_depth = 0u32;
            let mut total_apps = 0u32;
            let mut total_rel = 0u32;
            for n in 1..=8u8 {
                let seed: [u8; 32] = std::array::from_fn(|i| {
                    n.wrapping_mul(29)
                        .wrapping_add(u8::try_from(i).expect("small"))
                });
                let params = Params::new(categories, positions, open, seed).expect("valid params");
                let (puz, gstats) = generate_with_stats(&params).expect("valid puzzle");
                let (_, dstats) = deduce_with_stats(puz.board(), puz.clues());
                total_sweeps = total_sweeps.saturating_add(dstats.sweeps);
                total_depth = total_depth.saturating_add(dstats.clue_interaction_depth);
                total_apps = total_apps.saturating_add(dstats.clue_applications);
                total_rel = total_rel.saturating_add(gstats.clue_counts.relational());
            }
            (total_sweeps, total_depth, total_apps, total_rel)
        };

        let small_zero = sample(3, 4, 0);
        let medium_zero = sample(5, 5, 0);
        let medium_cap = sample(5, 5, recommended_open_cap(5, 5));
        let large_zero = sample(6, 6, 0);
        let large_cap = sample(6, 6, recommended_open_cap(6, 6));

        // Larger boards require strictly more clue applications and relational
        // clues than smaller boards at zero open clues.
        assert!(large_zero.2 > medium_zero.2 && medium_zero.2 > small_zero.2);
        assert!(large_zero.3 > medium_zero.3 && medium_zero.3 > small_zero.3);
        // Adding open clues reduces relational clues and deduction work on the
        // same board size.
        assert!(medium_cap.3 < medium_zero.3);
        assert!(large_cap.3 < large_zero.3);
        assert!(large_cap.2 < large_zero.2);
        // Multi-round relational chains occur on every zero-open configuration.
        assert!(small_zero.1 > 0 && medium_zero.1 > 0 && large_zero.1 > 0);
    }

    #[test]
    #[ignore = "calibration report: run with --ignored --nocapture"]
    fn report_difficulty_stats_calibration() {
        for (categories, positions) in [(3u8, 4u8), (4, 4), (4, 5), (5, 5), (6, 6), (6, 8)] {
            let cap = recommended_open_cap(categories, positions);
            let mid = cap / 2;
            for open in [0, mid, cap] {
                let mut sweeps = 0u32;
                let mut depth = 0u32;
                let mut apps = 0u32;
                let mut narrowings = 0u32;
                let mut naked = 0u32;
                let mut hidden = 0u32;
                let mut final_clues = 0u32;
                let mut rel_clues = 0u32;
                let mut gen_calls = 0u32;
                let mut gen_sweeps = 0u32;
                let mut gen_rounds = 0u32;
                let seeds = 10u32;
                for n in 1..=10u8 {
                    let seed: [u8; 32] = std::array::from_fn(|i| {
                        n.wrapping_mul(37)
                            .wrapping_add(u8::try_from(i).expect("small"))
                    });
                    let params =
                        Params::new(categories, positions, open, seed).expect("valid params");
                    let (puz, gstats) = generate_with_stats(&params).expect("puzzle");
                    let (_, dstats) = deduce_with_stats(puz.board(), puz.clues());
                    sweeps += dstats.sweeps;
                    depth += dstats.clue_interaction_depth;
                    apps += dstats.clue_applications;
                    narrowings += dstats.clue_narrowings;
                    naked += dstats.naked_singles;
                    hidden += dstats.hidden_singles;
                    final_clues += gstats.final_len;
                    rel_clues += gstats.clue_counts.relational();
                    gen_calls += gstats.deduce_calls;
                    gen_sweeps += gstats.deduce_sweeps;
                    gen_rounds += gstats.rounds;
                }
                std::println!(
                    "CAL {categories}x{positions} open={open:2}: clues={:2} rel={:2} sweeps={:2} depth={:2} apps={:3} nar={:2} naked={:2} hidden={:2} | gen_rounds={:2} gen_calls={:4} gen_sweeps={:5}",
                    final_clues / seeds,
                    rel_clues / seeds,
                    sweeps / seeds,
                    depth / seeds,
                    apps / seeds,
                    narrowings / seeds,
                    naked / seeds,
                    hidden / seeds,
                    gen_rounds / seeds,
                    gen_calls / seeds,
                    gen_sweeps / seeds,
                );
            }
        }
    }
}

/// Bounded model checks, run by Kani in the nightly job and before release.
#[cfg(kani)]
mod proofs {
    use super::{sample_below, MAX_DRAWS};

    /// For every non-zero bound and arbitrary `u64` draws (including draws
    /// that exhaust `MAX_DRAWS`), `sample_below` (the implementation of
    /// `Rng::below`) never panics, terminates within `MAX_DRAWS + 1` draws,
    /// and always returns a value strictly below `n`.
    #[kani::proof]
    #[kani::unwind(66)]
    fn sample_below_is_in_bounds_and_never_panics() {
        let n: usize = kani::any();
        kani::assume(n > 0);
        let mut draws = 0usize;
        let result = sample_below(n, || {
            draws += 1;
            kani::any()
        });
        assert!(result < n);
        assert!((1..=MAX_DRAWS + 1).contains(&draws));
    }

    /// Even under worst-case rejection (`u64::MAX` on every draw), `sample_below`
    /// terminates at `MAX_DRAWS + 1` draws and returns a valid index in `0..n`.
    #[kani::proof]
    #[kani::unwind(66)]
    fn sample_below_terminates_on_worst_case_rejections() {
        let n: usize = kani::any();
        kani::assume(n > 0);
        let mut draws = 0usize;
        let result = sample_below(n, || {
            draws += 1;
            u64::MAX
        });
        assert!(result < n);
        assert!(draws <= MAX_DRAWS + 1);
    }
}
