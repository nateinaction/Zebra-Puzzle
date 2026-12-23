//! The generator: a pure function of its parameters.
//!
//! Randomness is `ChaCha` seeded from the 32-byte seed, with our own shuffle
//! over raw integers, so the output is identical on every target. There are
//! no floats and no hash-map iteration.

use rand_chacha::rand_core::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::clue::Clue;
use crate::deduce::{
    deduce_with_sink, filter_clue, narrow_with_sink, DeduceSink, NoStats, SweepCounter,
};
use crate::grid::{Board, Grid, Tile, MAX_DIMENSION};
use crate::params::Params;
use crate::puzzle::Puzzle;
use crate::verify::VerifyError;

/// Largest board dimension as `usize`, matching [`MAX_DIMENSION`].
const MAX_DIM: usize = MAX_DIMENSION as usize;
/// Per-kind draw weights per round-robin cycle (`[Vertical, Near, Directional,
/// Between]`): 2-tile clues draw twice per 3-tile `Between` clue so higher-arity
/// `Between` clues do not dominate larger boards.
const KIND_WEIGHTS: [usize; 4] = [2, 2, 2, 1];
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
                Clue::Near(..) => counts.near = counts.near.saturating_add(1),
                Clue::Directional { .. } => {
                    counts.directional = counts.directional.saturating_add(1);
                }
                Clue::Between { .. } => counts.between = counts.between.saturating_add(1),
            }
        }
        counts
    }

    /// Total number of clues across all five kinds.
    #[must_use]
    pub const fn total(self) -> u32 {
        self.open
            .saturating_add(self.vertical)
            .saturating_add(self.near)
            .saturating_add(self.directional)
            .saturating_add(self.between)
    }

    /// Number of relational (non-`Open`) clues.
    #[must_use]
    pub const fn relational(self) -> u32 {
        self.vertical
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
    /// (`1..=4`).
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

fn generate_with_sink<S: GenerateSink>(
    params: &Params,
    sink: &mut S,
) -> Result<Puzzle, GenerateError> {
    let board = params.board();
    let mut rng = Rng::seeded(*params.seed());
    for _ in 0..MAX_ATTEMPTS {
        sink.on_attempt();
        let Some(solution) = random_solution(board, &mut rng) else {
            continue;
        };
        let Some(clues) = build_clues_with_sink(
            board,
            &solution,
            usize::from(params.open_clues()),
            &mut rng,
            sink,
        ) else {
            continue;
        };
        let puzzle =
            Puzzle::new(board, clues, solution.cells()).map_err(GenerateError::Unverified)?;
        // The deduction rules alone must reach the solution.
        let mut deduce_sink = S::Deduce::default();
        let solved = deduce_with_sink(board, puzzle.clues(), &mut deduce_sink).to_grid();
        sink.on_deduce(deduce_sink);
        if solved.as_ref() == Some(puzzle.solution()) {
            sink.on_finish(puzzle.clues());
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

fn every_tile(board: Board) -> Vec<Tile> {
    (0..board.categories())
        .flat_map(|category| (0..board.positions()).map(move |index| Tile { category, index }))
        .collect()
}

/// Groups the solution's tiles by position (`0..positions`), one tile per
/// category in each position slice.
fn tiles_by_position(board: Board, solution: &Grid) -> Vec<Vec<Tile>> {
    let cats = usize::from(board.categories());
    let pos = usize::from(board.positions());
    let mut by_pos = vec![Vec::with_capacity(cats); pos];
    for (category, row) in solution.cells().iter().enumerate() {
        let Ok(category) = u8::try_from(category) else {
            continue;
        };
        for (slot, &index) in by_pos.iter_mut().zip(row) {
            slot.push(Tile { category, index });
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

    let mut vertical = Vec::with_capacity(p * c * c.saturating_sub(1) / 2);
    for col in &by_pos {
        for (i, &a) in col.iter().enumerate() {
            for &b in col.iter().skip(i + 1) {
                vertical.push(Clue::Vertical(a, b));
            }
        }
    }

    let mut near = Vec::with_capacity(p.saturating_sub(1) * c * c);
    for pair in by_pos.windows(2) {
        if let [left, right] = pair {
            for &a in left {
                for &b in right {
                    near.push(Clue::Near(a, b));
                }
            }
        }
    }

    let mut directional = Vec::with_capacity(p * p.saturating_sub(1) / 2 * c * c);
    for (i, left_col) in by_pos.iter().enumerate() {
        for right_col in by_pos.iter().skip(i + 1) {
            for &left in left_col {
                for &right in right_col {
                    directional.push(Clue::Directional { left, right });
                }
            }
        }
    }

    let mut between = Vec::with_capacity(p.saturating_sub(2) * c * c * c);
    for triple in by_pos.windows(3) {
        if let [left_col, mid_col, right_col] = triple {
            for &middle in mid_col {
                for &a in left_col {
                    for &b in right_col {
                        between.push(Clue::Between { middle, a, b });
                    }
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

/// Shuffles each clue-kind bucket independently, then interleaves them
/// round-robin in a shuffled kind order so all four relational kinds get fair
/// representation on larger boards.
fn balanced_pool(board: Board, solution: &Grid, rng: &mut Rng) -> Vec<Clue> {
    let ClueBuckets {
        vertical,
        near,
        directional,
        between,
    } = true_clue_buckets(board, solution);
    let mut buckets = [vertical, near, directional, between];
    let total: usize = buckets.iter().map(Vec::len).sum();
    for bucket in &mut buckets {
        rng.shuffle(bucket);
    }
    let mut order = [0usize, 1, 2, 3];
    rng.shuffle(&mut order);

    let rounds = buckets
        .iter()
        .zip(KIND_WEIGHTS)
        .map(|(bucket, weight)| bucket.len().div_ceil(weight))
        .max()
        .unwrap_or(0);
    let mut cursors = [0usize; 4];
    let mut pool = Vec::with_capacity(total);
    for _ in 0..rounds {
        for &kind in &order {
            let Some(bucket) = buckets.get(kind) else {
                continue;
            };
            let Some(cursor) = cursors.get_mut(kind) else {
                continue;
            };
            let weight = KIND_WEIGHTS.get(kind).copied().unwrap_or(1);
            let end = (*cursor + weight).min(bucket.len());
            if let Some(slice) = bucket.get(*cursor..end) {
                pool.extend_from_slice(slice);
                *cursor = end;
            }
        }
    }
    pool
}

/// Randomises the two interchangeable tiles of a symmetric clue so earlier
/// categories or further-left positions are not always named first.
fn orient_clue(clue: Clue, rng: &mut Rng) -> Clue {
    match clue {
        Clue::Near(a, b) if rng.coin() => Clue::Near(b, a),
        Clue::Vertical(a, b) if rng.coin() => Clue::Vertical(b, a),
        Clue::Between { middle, a, b } if rng.coin() => Clue::Between { middle, a: b, b: a },
        other => other,
    }
}

/// Compact bitmask of tiles per category (`[category]` -> bit `index`).
#[derive(Clone, Copy, Default)]
struct TileSet([u8; MAX_DIM]);

impl TileSet {
    fn insert(&mut self, tile: Tile) {
        if let Some(mask) = self.0.get_mut(usize::from(tile.category)) {
            if let Some(bit) = 1u8.checked_shl(u32::from(tile.index)) {
                *mask |= bit;
            }
        }
    }

    fn contains(self, tile: Tile) -> bool {
        let mask = self.0.get(usize::from(tile.category)).copied().unwrap_or(0);
        1u8.checked_shl(u32::from(tile.index))
            .is_some_and(|bit| mask & bit != 0)
    }
}

fn open_clue(solution: &Grid, tile: Tile) -> Option<Clue> {
    let position = solution.position_of(tile)?;
    Some(Clue::Open { tile, position })
}

/// Picks `count` Open clues from cells not already open and not in `excluded`,
/// keeping every category strictly below `positions` Open clues.
fn pick_opens(
    board: Board,
    solution: &Grid,
    taken: &[Clue],
    excluded: TileSet,
    count: usize,
    rng: &mut Rng,
) -> Vec<Clue> {
    let max_per_category = usize::from(board.positions()).saturating_sub(1);
    let mut cat_counts = [0usize; MAX_DIM];
    let mut open_tiles = TileSet::default();
    for clue in taken {
        if let Clue::Open { tile, .. } = *clue {
            open_tiles.insert(tile);
            if let Some(slot) = cat_counts.get_mut(usize::from(tile.category)) {
                *slot += 1;
            }
        }
    }
    let mut tiles = every_tile(board);
    tiles.retain(|&t| !open_tiles.contains(t) && !excluded.contains(t));
    rng.shuffle(&mut tiles);

    let mut chosen = Vec::with_capacity(count);
    for tile in tiles {
        if chosen.len() == count {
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
            chosen.push(clue);
        }
    }
    chosen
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
    build_clues_with_sink(board, solution, open, rng, &mut NoGenerateStats)
}

fn build_clues_with_sink<S: GenerateSink>(
    board: Board,
    solution: &Grid,
    open: usize,
    rng: &mut Rng,
    sink: &mut S,
) -> Option<Vec<Clue>> {
    // At most `positions - 1` Open clues can be necessary in any category.
    let max_open =
        usize::from(board.categories()) * usize::from(board.positions()).saturating_sub(1);
    if open > max_open {
        return None;
    }

    let mut clues = pick_opens(board, solution, &[], TileSet::default(), open, rng);
    if clues.len() < open {
        return None;
    }
    let pool = balanced_pool(board, solution, rng);
    sink.on_pool(pool.len());
    clues = grow(board, clues, &pool, sink)?;
    sink.on_grown(clues.len());

    let mut excluded = TileSet::default();
    for _ in 0..MAX_ROUNDS {
        sink.on_round();
        let mut before_opens = Vec::with_capacity(open);
        for clue in &clues {
            if let Clue::Open { tile, .. } = *clue {
                before_opens.push(tile);
            }
        }
        clues = prune(board, clues, rng, sink);
        let have = open_count(&clues);
        if have == open {
            for clue in &mut clues {
                *clue = orient_clue(*clue, rng);
            }
            return Some(clues);
        }
        let mut after_opens = TileSet::default();
        for clue in &clues {
            if let Clue::Open { tile, .. } = *clue {
                after_opens.insert(tile);
            }
        }
        for tile in before_opens {
            if !after_opens.contains(tile) {
                excluded.insert(tile);
            }
        }
        let needed = open - have;
        let more = pick_opens(board, solution, &clues, excluded, needed, rng);
        if more.len() < needed {
            return None;
        }
        clues.extend(more);
    }
    None
}

/// Adds clues from `pool` that teach the rules something, until solved.
fn grow<S: GenerateSink>(
    board: Board,
    start: Vec<Clue>,
    pool: &[Clue],
    sink: &mut S,
) -> Option<Vec<Clue>> {
    let mut clues = start;
    let mut init_sink = S::Deduce::default();
    let mut state = deduce_with_sink(board, &clues, &mut init_sink);
    sink.on_deduce(init_sink);
    for clue in pool {
        if state.is_solved() {
            break;
        }
        let mut next = state;
        if !filter_clue(&mut next, *clue) {
            continue;
        }
        clues.push(*clue);
        let mut step_sink = S::Deduce::default();
        state = narrow_with_sink(next, &clues, &mut step_sink);
        sink.on_deduce(step_sink);
    }
    state.is_solved().then_some(clues)
}

/// One greedy removal pass in seeded order: a clue goes if the rest still
/// solve. Open clues are visited last. A clue kept was needed when visited,
/// and later removals only make that truer, so the result is irredundant.
fn prune<S: GenerateSink>(
    board: Board,
    clues: Vec<Clue>,
    rng: &mut Rng,
    sink: &mut S,
) -> Vec<Clue> {
    let (mut opens, mut others): (Vec<Clue>, Vec<Clue>) = clues
        .into_iter()
        .partition(|c| matches!(c, Clue::Open { .. }));
    rng.shuffle(&mut others);
    rng.shuffle(&mut opens);
    let order: Vec<Clue> = others.into_iter().chain(opens).collect();
    let mut kept = order.clone();
    for clue in &order {
        let without: Vec<Clue> = kept.iter().copied().filter(|c| c != clue).collect();
        let mut step_sink = S::Deduce::default();
        let solved = deduce_with_sink(board, &without, &mut step_sink).is_solved();
        sink.on_deduce(step_sink);
        if solved {
            kept = without;
        }
    }
    kept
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
        let vectors: [(u8, u8, u8, u8, u64, usize); 5] = [
            (3, 4, 0, 1, 0xacac_b35c_a07a_8ca7, 6),
            (3, 4, 2, 2, 0x4d7c_9526_6d6b_f145, 6),
            (4, 4, 1, 3, 0x3e4a_a7df_43ab_391a, 10),
            (5, 5, 3, 4, 0xf70f_15cf_887c_fb02, 14),
            (6, 6, 4, 5, 0x2fa4_443e_ba1d_9a93, 25),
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
                        Clue::Near(..) => near += 1,
                        Clue::Directional { .. } => directional += 1,
                        Clue::Between { .. } => between += 1,
                        Clue::Open { .. } => {}
                    }
                }
            }
            let total = vertical + near + directional + between;
            assert!(total > 0);
            // Every relational kind gets fair representation; Between no longer
            // dominates and Vertical/Near are well represented.
            assert!(
                vertical * 100 >= total * 15,
                "{categories}x{positions}: Vertical too low ({vertical}/{total})"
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
