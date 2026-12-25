//! Reproducible 200-seed research harness for GitHub issue #141:
//! 1. Multi-objective Pareto frontier across generator heuristics (clue count,
//!    clue-kind diversity, open-clue ceiling reliability, and generation latency).
//! 2. Honest difficulty calibration analysis over `DeduceStats` and `GenerateStats`.
//!
//! All production code paths (`generate`, `deduce`, v2 golden vectors) are
//! untouched. Run the full release-mode reports with:
//!
//! ```sh
//! cargo test --release -p zebra-core pareto_research::tests::report_ -- --ignored --nocapture --test-threads=1
//! ```

use rand_chacha::rand_core::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::clue::Clue;
use crate::deduce::{
    deduce_with_sink, filter_clue_dirty, narrow_dirty_with_sink, Candidates, DeduceStats,
    SweepCounter,
};
use crate::generate::{true_clues, ClueCounts, GenerateStats};
use crate::grid::{Board, Grid, Tile, MAX_CATEGORIES, MAX_POSITIONS};
use crate::params::Params;
use crate::puzzle::Puzzle;
use crate::tile_mask::TileMask;

/// The largest board, as array lengths.
const MAX_CATS: usize = MAX_CATEGORIES as usize;
const MAX_POS: usize = MAX_POSITIONS as usize;
/// Number of fixed corpus seeds evaluated in the #141 research reports.
const CORPUS_SEEDS: usize = 200;
/// Random-solution attempts per call, matching `generate.rs`.
const MAX_ATTEMPTS: usize = 4;
/// Top-up rounds per attempt, matching `generate.rs`.
const MAX_ROUNDS: usize = 32;
/// Rejection sampler draw limit, matching `generate.rs`.
const MAX_DRAWS: usize = 64;
/// Exact oracle node budget per `3x4` seed.
const ORACLE_3X4_NODE_BUDGET: u64 = 500_000;
/// Number of independent restarts for the same-solution lower-bound proxy.
const BEST_OF_RESTARTS_N: usize = 64;

/// Deterministic 32-byte seed for corpus index `0..CORPUS_SEEDS`, matching
/// `benches/generate_spread.rs`.
fn corpus_seed(index: usize) -> [u8; 32] {
    let tag = u8::try_from(index & 0xff).unwrap_or(0);
    let high = u8::try_from((index >> 8) & 0xff).unwrap_or(0);
    std::array::from_fn(|i| {
        u8::try_from(i)
            .unwrap_or(0)
            .wrapping_add(tag.wrapping_mul(53))
            .wrapping_add(high.wrapping_mul(17))
    })
}

/// Derives a deterministic child seed from a base seed and a salt tag.
fn derive_seed(base: [u8; 32], salt: u32) -> [u8; 32] {
    let salt_bytes = salt.to_le_bytes();
    std::array::from_fn(|i| {
        let s = salt_bytes.get(i % 4).copied().unwrap_or(0);
        let b = base.get(i).copied().unwrap_or(0);
        b ^ s.wrapping_mul(u8::try_from(i).unwrap_or(0).wrapping_add(37))
    })
}

/// Deterministic RNG matching `generate.rs` (`ChaCha8Rng` + unbiased Fisher-Yates).
struct ResearchRng(ChaCha8Rng);

impl ResearchRng {
    fn seeded(seed: [u8; 32]) -> Self {
        Self(ChaCha8Rng::from_seed(seed))
    }

    fn below(&mut self, n: usize) -> usize {
        if n <= 1 {
            return 0;
        }
        let bound = n as u64;
        let mut draw = self.0.next_u64();
        if draw <= u64::MAX - bound {
            return usize::try_from(draw % bound).unwrap_or(0);
        }
        let zone = u64::MAX - u64::MAX % bound;
        for _ in 0..MAX_DRAWS {
            if draw < zone {
                break;
            }
            draw = self.0.next_u64();
        }
        usize::try_from(draw % bound).unwrap_or(0)
    }

    fn coin(&mut self) -> bool {
        self.0.next_u64() & 1 == 1
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }
}

/// Compact per-category tile set mirroring `generate.rs`.
#[derive(Clone, Copy)]
struct TileSet([u16; MAX_CATS]);

impl Default for TileSet {
    fn default() -> Self {
        Self([0; MAX_CATS])
    }
}

impl TileSet {
    fn insert(&mut self, tile: Tile) {
        if let Some(mask) = self.0.get_mut(usize::from(tile.category)) {
            if let Some(bit) = 1u16.checked_shl(u32::from(tile.index)) {
                *mask |= bit;
            }
        }
    }

    fn contains(self, tile: Tile) -> bool {
        let mask = self.0.get(usize::from(tile.category)).copied().unwrap_or(0);
        1u16.checked_shl(u32::from(tile.index))
            .is_some_and(|bit| mask & bit != 0)
    }
}

/// Pool ordering strategy used during growth.
#[derive(Clone, Copy, Debug)]
enum PoolMode {
    /// Historical v1: single flat shuffled `true_clues` pool.
    FlatV1,
    /// Round-robin per-kind buckets with `[Vertical, Near, Directional, Between]` weights.
    WeightedBuckets([usize; 4]),
}

/// Order in which non-Open clues are visited during greedy pruning.
/// Clues visited earlier are more likely to be dropped; clues visited later
/// are more likely to be kept.
#[derive(Clone, Copy, Debug)]
enum PruneOrder {
    /// Random permutation of non-Open clues (v1 and v2 behavior).
    Random,
    /// Visit 2-tile clues before 3-tile `Between` clues (tends to keep `Between`).
    ArityAscending,
    /// Visit 3-tile `Between` clues before 2-tile clues (tends to keep 2-tile clues).
    ArityDescending,
    /// Visit relational clues in growth order (drop early weaker clues first).
    ForwardGrow,
    /// Visit over-represented relational kinds first to equalize kind balance.
    BalanceKindFirst,
}

/// How multiple same-solution restarts are ranked.
#[derive(Clone, Copy, Debug)]
enum RestartSelect {
    /// Single build pass (no extra restarts).
    Single,
    /// Minimize total clue count (tie-break by first).
    MinClues,
    /// Variety-guarded minimum clues: prefer candidates with `max_kind_share <= 450`
    /// permille (when `relational >= 4`), then minimize total clues, then maximize
    /// normalized kind entropy.
    ParetoGuarded,
}

/// Experimental generator configuration for the Pareto sweep.
#[derive(Clone, Copy, Debug)]
struct VariantSpec {
    name: &'static str,
    use_shipped_v2: bool,
    pool: PoolMode,
    prune: PruneOrder,
    restarts: usize,
    select: RestartSelect,
    orient: bool,
}

/// Per-seed run output for any variant.
#[derive(Clone, Copy, Debug, Default)]
struct RunOutcome {
    succeeded: bool,
    elapsed_us: u128,
    attempts: u32,
    rounds: u32,
    deduce_calls: u32,
    deduce_sweeps: u32,
    counts: ClueCounts,
    entropy_milli: u32,
    max_share_permille: u32,
    missing_any_kind: bool,
}

/// Reusable scratch buffers for experimental pruning.
#[derive(Default)]
struct ExpPruneScratch {
    opens: Vec<Clue>,
    order: Vec<Clue>,
    fixed: Vec<Clue>,
}

/// Work counters accumulated across experimental `build_clues`.
#[derive(Clone, Copy, Debug, Default)]
struct ExpWork {
    attempts: u32,
    rounds: u32,
    deduce_calls: u32,
    deduce_sweeps: u32,
}

impl ExpWork {
    fn on_deduce(&mut self, sweeps: u32) {
        self.deduce_calls = self.deduce_calls.saturating_add(1);
        self.deduce_sweeps = self.deduce_sweeps.saturating_add(sweeps);
    }
}

fn random_solution(board: Board, rng: &mut ResearchRng) -> Option<Grid> {
    let cells: Vec<Vec<u8>> = (0..board.categories())
        .map(|_| {
            let mut row: Vec<u8> = (0..board.positions()).collect();
            rng.shuffle(&mut row);
            row
        })
        .collect();
    Grid::new(board, cells).ok()
}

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

fn orient_clue(clue: Clue, rng: &mut ResearchRng) -> Clue {
    match clue {
        Clue::Near(a, b) if rng.coin() => Clue::Near(b, a),
        Clue::Vertical(a, b) if rng.coin() => Clue::Vertical(b, a),
        Clue::Between { middle, a, b } if rng.coin() => Clue::Between { middle, a: b, b: a },
        other => other,
    }
}

fn open_count(clues: &[Clue]) -> usize {
    clues
        .iter()
        .filter(|c| matches!(c, Clue::Open { .. }))
        .count()
}

fn pick_opens_into(
    board: Board,
    solution: &Grid,
    taken: &[Clue],
    excluded: TileSet,
    count: usize,
    rng: &mut ResearchRng,
    out: &mut Vec<Clue>,
) -> usize {
    let max_per_category = usize::from(board.positions()).saturating_sub(1);
    let mut cat_counts = [0usize; MAX_CATS];
    let mut open_tiles = TileSet::default();
    for clue in taken {
        if let Clue::Open { tile, .. } = *clue {
            open_tiles.insert(tile);
            if let Some(slot) = cat_counts.get_mut(usize::from(tile.category)) {
                *slot += 1;
            }
        }
    }
    let mut tile_buf = [Tile {
        category: 0,
        index: 0,
    }; MAX_CATS * MAX_POS];
    let mut tile_len = 0usize;
    for category in 0..board.categories() {
        for index in 0..board.positions() {
            let tile = Tile { category, index };
            if !open_tiles.contains(tile) && !excluded.contains(tile) {
                if let Some(slot) = tile_buf.get_mut(tile_len) {
                    *slot = tile;
                    tile_len += 1;
                }
            }
        }
    }
    let tiles = tile_buf.get_mut(..tile_len).unwrap_or_default();
    rng.shuffle(tiles);

    let mut added = 0usize;
    for &tile in tiles.iter() {
        if added == count {
            break;
        }
        let Some(slot) = cat_counts.get_mut(usize::from(tile.category)) else {
            continue;
        };
        if *slot >= max_per_category {
            continue;
        }
        if let Some(position) = solution.position_of(tile) {
            *slot += 1;
            out.push(Clue::Open { tile, position });
            added += 1;
        }
    }
    added
}

fn grow_variant(
    board: Board,
    start: Vec<Clue>,
    all_true: &[Clue],
    pool_mode: PoolMode,
    rng: &mut ResearchRng,
    work: &mut ExpWork,
) -> Option<Vec<Clue>> {
    let mut clues = start;
    let mut init_sink = SweepCounter::default();
    let mut state = deduce_with_sink(board, &clues, &mut init_sink);
    work.on_deduce(init_sink.sweeps());
    if state.is_solved() {
        return Some(clues);
    }

    match pool_mode {
        PoolMode::FlatV1 => {
            let mut pool = all_true.to_vec();
            rng.shuffle(&mut pool);
            for clue in pool {
                let mut next = state;
                let dirty = filter_clue_dirty(&mut next, clue);
                if dirty.is_empty() {
                    continue;
                }
                clues.push(clue);
                let mut step_sink = SweepCounter::default();
                state = narrow_dirty_with_sink(next, &clues, dirty, false, &mut step_sink);
                work.on_deduce(step_sink.sweeps());
                if state.is_solved() {
                    return Some(clues);
                }
            }
        }
        PoolMode::WeightedBuckets(weights) => {
            let mut buckets: [Vec<Clue>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for &clue in all_true {
                let idx = match clue {
                    Clue::Vertical(..) => 0,
                    Clue::Near(..) => 1,
                    Clue::Directional { .. } => 2,
                    Clue::Between { .. } => 3,
                    Clue::Open { .. } => continue,
                };
                if let Some(bucket) = buckets.get_mut(idx) {
                    bucket.push(clue);
                }
            }
            for bucket in &mut buckets {
                rng.shuffle(bucket);
            }
            let mut order = [0usize, 1, 2, 3];
            rng.shuffle(&mut order);

            let rounds = buckets
                .iter()
                .zip(weights)
                .map(|(bucket, w)| bucket.len().div_ceil(w.max(1)))
                .max()
                .unwrap_or(0);
            let mut cursors = [0usize; 4];
            for _ in 0..rounds {
                for &kind in &order {
                    let Some(bucket) = buckets.get(kind) else {
                        continue;
                    };
                    let Some(cursor) = cursors.get_mut(kind) else {
                        continue;
                    };
                    let weight = weights.get(kind).copied().unwrap_or(1).max(1);
                    let end = (*cursor + weight).min(bucket.len());
                    let slice = bucket.get(*cursor..end).unwrap_or_default();
                    *cursor = end;
                    for &clue in slice {
                        let mut next = state;
                        let dirty = filter_clue_dirty(&mut next, clue);
                        if dirty.is_empty() {
                            continue;
                        }
                        clues.push(clue);
                        let mut step_sink = SweepCounter::default();
                        state = narrow_dirty_with_sink(next, &clues, dirty, false, &mut step_sink);
                        work.on_deduce(step_sink.sweeps());
                        if state.is_solved() {
                            return Some(clues);
                        }
                    }
                }
            }
        }
    }
    state.is_solved().then_some(clues)
}

fn advance_state(
    mut state: Candidates,
    fixed: &[Clue],
    base_len: usize,
    work: &mut ExpWork,
) -> Candidates {
    let added = fixed.get(base_len..).unwrap_or_default();
    let mut dirty = TileMask::EMPTY;
    for &clue in added {
        dirty |= filter_clue_dirty(&mut state, clue);
    }
    if dirty.is_empty() {
        return state;
    }
    let mut step_sink = SweepCounter::default();
    let next = narrow_dirty_with_sink(state, fixed, dirty, false, &mut step_sink);
    work.on_deduce(step_sink.sweeps());
    next
}

fn prune_range(
    state: &Candidates,
    rem: &[Clue],
    fixed: &mut Vec<Clue>,
    kept: &mut Vec<Clue>,
    work: &mut ExpWork,
) {
    if rem.is_empty() || state.is_solved() {
        return;
    }
    if let [only] = rem {
        kept.push(*only);
        return;
    }
    let mid = rem.len() / 2;
    let (left, right) = rem.split_at(mid);

    let base_len = fixed.len();
    fixed.extend_from_slice(right);
    let state_with_right = advance_state(*state, fixed, base_len, work);
    let kept_before_left = kept.len();
    prune_range(&state_with_right, left, fixed, kept, work);
    fixed.truncate(base_len);

    let state_with_left = if kept.len() == kept_before_left {
        *state
    } else {
        if let Some(kept_left) = kept.get(kept_before_left..) {
            fixed.extend_from_slice(kept_left);
        }
        advance_state(*state, fixed, base_len, work)
    };
    prune_range(&state_with_left, right, fixed, kept, work);
    fixed.truncate(base_len);
}

fn clue_kind_index(clue: Clue) -> Option<usize> {
    match clue {
        Clue::Vertical(..) => Some(0),
        Clue::Near(..) => Some(1),
        Clue::Directional { .. } => Some(2),
        Clue::Between { .. } => Some(3),
        Clue::Open { .. } => None,
    }
}

fn prune_variant(
    board: Board,
    clues: &mut Vec<Clue>,
    order_mode: PruneOrder,
    rng: &mut ResearchRng,
    work: &mut ExpWork,
    scratch: &mut ExpPruneScratch,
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

    match order_mode {
        PruneOrder::Random => {
            rng.shuffle(&mut scratch.order);
        }
        PruneOrder::ArityAscending => {
            rng.shuffle(&mut scratch.order);
            scratch
                .order
                .sort_by_key(|c| u8::from(matches!(c, Clue::Between { .. })));
        }
        PruneOrder::ArityDescending => {
            rng.shuffle(&mut scratch.order);
            scratch
                .order
                .sort_by_key(|c| u8::from(!matches!(c, Clue::Between { .. })));
        }
        PruneOrder::ForwardGrow => {
            // Keep insertion order so earlier-grown clues are tested for removal first.
        }
        PruneOrder::BalanceKindFirst => {
            rng.shuffle(&mut scratch.order);
            let mut kind_counts = [0usize; 4];
            for &c in &scratch.order {
                if let Some(idx) = clue_kind_index(c) {
                    if let Some(slot) = kind_counts.get_mut(idx) {
                        *slot += 1;
                    }
                }
            }
            // Interleave from most-overrepresented kind downward so excess kinds
            // are visited (and dropped) before scarcer kinds.
            let mut by_kind: [Vec<Clue>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for &c in &scratch.order {
                if let Some(idx) = clue_kind_index(c) {
                    if let Some(bucket) = by_kind.get_mut(idx) {
                        bucket.push(c);
                    }
                }
            }
            let mut ordered = Vec::with_capacity(scratch.order.len());
            let total = scratch.order.len();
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
                    ordered.push(clue);
                }
            }
            scratch.order = ordered;
        }
    }

    rng.shuffle(&mut scratch.opens);
    scratch.order.extend_from_slice(&scratch.opens);

    clues.clear();
    scratch.fixed.clear();
    let initial = Candidates::new(board);
    prune_range(&initial, &scratch.order, &mut scratch.fixed, clues, work);
}

fn build_once_for_solution(
    board: Board,
    solution: &Grid,
    all_true: &[Clue],
    open: usize,
    spec: VariantSpec,
    rng: &mut ResearchRng,
    work: &mut ExpWork,
) -> Option<Vec<Clue>> {
    let max_open =
        usize::from(board.categories()) * usize::from(board.positions()).saturating_sub(1);
    if open > max_open {
        return None;
    }
    let mut clues = Vec::with_capacity(open);
    let picked = pick_opens_into(
        board,
        solution,
        &[],
        TileSet::default(),
        open,
        rng,
        &mut clues,
    );
    if picked < open {
        return None;
    }
    clues = grow_variant(board, clues, all_true, spec.pool, rng, work)?;

    let mut excluded = TileSet::default();
    let mut scratch = ExpPruneScratch::default();
    for _ in 0..MAX_ROUNDS {
        work.rounds = work.rounds.saturating_add(1);
        let mut before_opens = TileSet::default();
        for clue in &clues {
            if let Clue::Open { tile, .. } = *clue {
                before_opens.insert(tile);
            }
        }
        prune_variant(board, &mut clues, spec.prune, rng, work, &mut scratch);
        let have = open_count(&clues);
        if have == open {
            if spec.orient {
                for clue in &mut clues {
                    *clue = orient_clue(*clue, rng);
                }
            }
            return Some(clues);
        }
        let mut after_opens = TileSet::default();
        for clue in &clues {
            if let Clue::Open { tile, .. } = *clue {
                after_opens.insert(tile);
            }
        }
        for (ex, (before, after)) in excluded
            .0
            .iter_mut()
            .zip(before_opens.0.iter().zip(&after_opens.0))
        {
            *ex |= *before & !*after;
        }
        let needed = open - have;
        scratch.opens.clear();
        let added = pick_opens_into(
            board,
            solution,
            &clues,
            excluded,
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

/// Rank tuple where smaller is better for `RestartSelect`.
fn candidate_rank(clues: &[Clue], select: RestartSelect) -> (u8, usize, u32) {
    let counts = ClueCounts::from_clues(clues);
    let rel = counts.relational();
    let max_share = max_kind_share_permille(counts);
    let entropy = normalized_entropy_milli(counts);
    match select {
        RestartSelect::Single | RestartSelect::MinClues => (0, clues.len(), 0),
        RestartSelect::ParetoGuarded => {
            // Tier 0: balanced (max kind share <= 45% when rel >= 4); Tier 1: unbalanced.
            let penalty = u8::from(rel >= 4 && max_share > 450);
            // Minimize clues, then maximize entropy (minimize 1000 - entropy).
            (penalty, clues.len(), 1000u32.saturating_sub(entropy))
        }
    }
}

fn generate_experimental(params: &Params, spec: VariantSpec) -> Option<(Puzzle, ExpWork)> {
    let board = params.board();
    let open = usize::from(params.open_clues());
    let mut rng = ResearchRng::seeded(*params.seed());
    let mut work = ExpWork::default();

    for attempt in 0..MAX_ATTEMPTS {
        work.attempts = work.attempts.saturating_add(1);
        let Some(solution) = random_solution(board, &mut rng) else {
            continue;
        };
        let all_true = true_clues(board, &solution);
        let restarts = spec.restarts.max(1);
        let mut best: Option<(Vec<Clue>, (u8, usize, u32))> = None;

        for r in 0..restarts {
            let mut local_rng = if restarts == 1 {
                // Single-pass draws directly from the main RNG stream.
                ResearchRng::seeded(derive_seed(
                    *params.seed(),
                    u32::try_from(attempt * 1024 + r).unwrap_or(0),
                ))
            } else {
                ResearchRng::seeded(derive_seed(
                    *params.seed(),
                    u32::try_from(attempt * 1024 + r + 1).unwrap_or(0),
                ))
            };
            let rng_ref = if restarts == 1 {
                &mut rng
            } else {
                &mut local_rng
            };
            if let Some(clues) =
                build_once_for_solution(board, &solution, &all_true, open, spec, rng_ref, &mut work)
            {
                let rank = candidate_rank(&clues, spec.select);
                let replace = best.as_ref().is_none_or(|(_, best_rank)| rank < *best_rank);
                if replace {
                    best = Some((clues, rank));
                }
            }
        }

        let Some((clues, _)) = best else {
            continue;
        };
        let Ok(puzzle) = Puzzle::new(board, clues, solution.cells()) else {
            continue;
        };
        let mut deduce_sink = SweepCounter::default();
        let solved = deduce_with_sink(board, puzzle.clues(), &mut deduce_sink);
        work.on_deduce(deduce_sink.sweeps());
        if candidates_match_grid(&solved, puzzle.solution()) {
            return Some((puzzle, work));
        }
    }
    None
}

// ============================================================================
// Pure integer fixed-point statistics (zero float_arithmetic)
// ============================================================================

/// Integer square root of a `u128`.
fn isqrt_u128(n: u128) -> u128 {
    if n <= 1 {
        return n;
    }
    let mut x = 1u128 << (128 - n.leading_zeros()).div_ceil(2);
    for _ in 0..64 {
        let next = (x + n / x) >> 1;
        if next >= x {
            return x;
        }
        x = next;
    }
    x
}

/// Computes `floor(log2(n) * 1_000_000)` for `n >= 1` using exact fixed-point
/// binary squaring. Returns `0` for `n <= 1`.
fn log2_micro(n: u64) -> u64 {
    if n <= 1 {
        return 0;
    }
    let int_part = u64::from(63 - n.leading_zeros());
    // Normalize `val = n / 2^int_part` into `[1, 2)` scaled by `1 << 30`.
    let shift = 30u32;
    let scale = 1u128 << shift;
    let mut val = if int_part <= u64::from(shift) {
        u128::from(n) << (u64::from(shift) - int_part)
    } else {
        u128::from(n) >> (int_part - u64::from(shift))
    };

    let mut frac_bits = 0u64;
    for bit in (0..24u32).rev() {
        val = (val * val) >> shift;
        if val >= (scale << 1) {
            val >>= 1;
            frac_bits |= 1u64 << bit;
        }
    }
    let frac_micro = (u128::from(frac_bits) * 1_000_000u128 + (1u128 << 23)) >> 24;
    int_part
        .saturating_mul(1_000_000)
        .saturating_add(u64::try_from(frac_micro).unwrap_or(0))
}

/// Normalized Shannon entropy across the 4 relational clue kinds, in milli-units
/// (`0..=1000`, where `1000` means exact `25/25/25/25` balance and `0` means a
/// single kind accounts for 100%).
fn normalized_entropy_milli(counts: ClueCounts) -> u32 {
    let arr = [
        counts.vertical,
        counts.near,
        counts.directional,
        counts.between,
    ];
    let total = u64::from(counts.relational());
    if total == 0 {
        return 0;
    }
    let mut weighted_log_sum = 0u128;
    for c in arr {
        if c > 0 {
            weighted_log_sum += u128::from(c) * u128::from(log2_micro(u64::from(c)));
        }
    }
    let mean_log = weighted_log_sum / u128::from(total);
    let h_bits_micro = u128::from(log2_micro(total)).saturating_sub(mean_log);
    // Divide by log2(4) = 2 to normalize into [0, 1], then convert micro -> milli.
    let h_milli = (h_bits_micro / 2 + 500) / 1000;
    u32::try_from(h_milli).unwrap_or(1000).min(1000)
}

/// Largest single relational clue kind share in permille (`0..=1000`).
fn max_kind_share_permille(counts: ClueCounts) -> u32 {
    let total = counts.relational();
    if total == 0 {
        return 0;
    }
    let peak = counts
        .vertical
        .max(counts.near)
        .max(counts.directional)
        .max(counts.between);
    peak.saturating_mul(1000) / total
}

/// True when `relational >= 4` and at least one relational clue kind is absent.
fn is_missing_any_kind(counts: ClueCounts) -> bool {
    counts.relational() >= 4
        && (counts.vertical == 0
            || counts.near == 0
            || counts.directional == 0
            || counts.between == 0)
}

/// Nearest-rank percentile on a sorted `u128` slice.
fn percentile_u128(sorted: &[u128], pct: usize) -> u128 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (sorted.len() * pct).div_ceil(100);
    let idx = rank.saturating_sub(1).min(sorted.len() - 1);
    sorted.get(idx).copied().unwrap_or(0)
}

/// Nearest-rank percentile on a sorted `i64` slice.
fn percentile_i64(sorted: &[i64], pct: usize) -> i64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (sorted.len() * pct).div_ceil(100);
    let idx = rank.saturating_sub(1).min(sorted.len() - 1);
    sorted.get(idx).copied().unwrap_or(0)
}

/// Mean scaled by 100 (centi-units) for `i64` slice.
fn mean_centi(values: &[i64]) -> i64 {
    if values.is_empty() {
        return 0;
    }
    let sum: i128 = values.iter().map(|&v| i128::from(v)).sum();
    let n = i128::try_from(values.len()).unwrap_or(1);
    let scaled = if sum >= 0 {
        (sum * 100 + n / 2) / n
    } else {
        (sum * 100 - n / 2) / n
    };
    i64::try_from(scaled).unwrap_or(0)
}

/// Population standard deviation scaled by 100 (centi-units).
fn stddev_centi(values: &[i64]) -> u64 {
    if values.len() <= 1 {
        return 0;
    }
    let n = i128::try_from(values.len()).unwrap_or(1);
    let sum: i128 = values.iter().map(|&v| i128::from(v)).sum();
    let sum_sq: i128 = values.iter().map(|&v| i128::from(v) * i128::from(v)).sum();
    let num = (n * sum_sq - sum * sum).max(0);
    let var_10000 = u128::try_from(num).unwrap_or(0).saturating_mul(10_000)
        / u128::try_from(n * n).unwrap_or(1);
    u64::try_from(isqrt_u128(var_10000)).unwrap_or(0)
}

/// Exact integer Pearson correlation in milli-units (`-1000..=1000`).
fn pearson_milli(xs: &[i64], ys: &[i64]) -> i32 {
    if xs.len() != ys.len() || xs.len() < 2 {
        return 0;
    }
    let n = i128::try_from(xs.len()).unwrap_or(1);
    let sum_x: i128 = xs.iter().map(|&v| i128::from(v)).sum();
    let sum_y: i128 = ys.iter().map(|&v| i128::from(v)).sum();
    let mut sum_xx = 0i128;
    let mut sum_yy = 0i128;
    let mut sum_prod = 0i128;
    for (&x, &y) in xs.iter().zip(ys.iter()) {
        let xi = i128::from(x);
        let yi = i128::from(y);
        sum_xx += xi * xi;
        sum_yy += yi * yi;
        sum_prod += xi * yi;
    }
    let cov = n * sum_prod - sum_x * sum_y;
    let var_x = (n * sum_xx - sum_x * sum_x).max(0);
    let var_y = (n * sum_yy - sum_y * sum_y).max(0);
    if var_x == 0 || var_y == 0 {
        return 0;
    }
    // Scale both factors before taking `isqrt` so rounding error is < 0.001.
    let sx = isqrt_u128(u128::try_from(var_x).unwrap_or(0).saturating_mul(1_000_000));
    let sy = isqrt_u128(u128::try_from(var_y).unwrap_or(0).saturating_mul(1_000_000));
    let denom = sx.saturating_mul(sy) / 1_000_000;
    if denom == 0 {
        return 0;
    }
    let abs_cov = cov.unsigned_abs();
    let mag = (abs_cov.saturating_mul(1000) + denom / 2) / denom;
    let clamped = i32::try_from(mag.min(1000)).unwrap_or(1000);
    if cov < 0 {
        -clamped
    } else {
        clamped
    }
}

/// Computes `2 * midrank` for every element in `values` so ties produce exact
/// integer ranks (no floats).
fn midranks_x2(values: &[i64]) -> Vec<i64> {
    let n = values.len();
    let mut indexed: Vec<(i64, usize)> = values.iter().enumerate().map(|(i, &v)| (v, i)).collect();
    indexed.sort_unstable_by_key(|&(v, _)| v);
    let mut ranks = vec![0i64; n];
    let mut start = 0usize;
    while start < n {
        let val = indexed.get(start).map_or(0, |&(v, _)| v);
        let mut end = start + 1;
        while end < n && indexed.get(end).is_some_and(|&(v, _)| v == val) {
            end += 1;
        }
        // Average of 0-based indices `start..end` doubled is `start + end - 1`.
        let rank_x2 = i64::try_from(start + end - 1).unwrap_or(0);
        for item in indexed.get(start..end).unwrap_or_default() {
            if let Some(slot) = ranks.get_mut(item.1) {
                *slot = rank_x2;
            }
        }
        start = end;
    }
    ranks
}

/// Exact integer Spearman rank correlation (tie-corrected midranks) in
/// milli-units (`-1000..=1000`).
fn spearman_milli(xs: &[i64], ys: &[i64]) -> i32 {
    let rx = midranks_x2(xs);
    let ry = midranks_x2(ys);
    pearson_milli(&rx, &ry)
}

/// Fraction of total variance explained by grouping (`eta^2 = SS_between / SS_total`),
/// in permille (`0..=1000`). Requires non-empty equal-sized groups.
fn eta_squared_permille(groups: &[Vec<i64>]) -> u32 {
    let Some(group_size) = groups.first().map(Vec::len) else {
        return 0;
    };
    if group_size == 0 || groups.iter().any(|g| g.len() != group_size) {
        return 0;
    }
    let m = i128::try_from(group_size).unwrap_or(1);
    let mut total_n = 0i128;
    let mut total_sum = 0i128;
    let mut total_sq = 0i128;
    let mut within_scaled = 0i128; // sum_g (m * sum_g(x^2) - S_g^2)

    for g in groups {
        let mut g_sum = 0i128;
        let mut g_sq = 0i128;
        for &x in g {
            let xi = i128::from(x);
            g_sum += xi;
            g_sq += xi * xi;
        }
        total_n += m;
        total_sum += g_sum;
        total_sq += g_sq;
        within_scaled += m * g_sq - g_sum * g_sum;
    }
    let ss_tot_scaled = m * (total_n * total_sq - total_sum * total_sum);
    let ss_within_scaled = total_n * within_scaled;
    if ss_tot_scaled <= 0 {
        return 0;
    }
    let ss_between_scaled = ss_tot_scaled.saturating_sub(ss_within_scaled).max(0);
    let permille = (ss_between_scaled * 1000 + ss_tot_scaled / 2) / ss_tot_scaled;
    u32::try_from(permille.clamp(0, 1000)).unwrap_or(0)
}

fn fmt_centi(val: i64) -> String {
    let sign = if val < 0 { "-" } else { "" };
    let mag = val.unsigned_abs();
    format!("{sign}{}.{:02}", mag / 100, mag % 100)
}

fn fmt_milli_u32(val: u32) -> String {
    format!("{}.{:03}", val / 1000, val % 1000)
}

fn fmt_milli_i32(val: i32) -> String {
    let sign = if val < 0 { "-" } else { " " };
    let mag = val.unsigned_abs();
    format!("{sign}{}.{:03}", mag / 1000, mag % 1000)
}

fn fmt_ms_from_us(us: u128) -> String {
    let hundredths = (us + 5) / 10;
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

// ============================================================================
// Pareto frontier runner
// ============================================================================

const V1_FLAT: VariantSpec = VariantSpec {
    name: "v1_flat",
    use_shipped_v2: false,
    pool: PoolMode::FlatV1,
    prune: PruneOrder::Random,
    restarts: 1,
    select: RestartSelect::Single,
    orient: false,
};

const V2_SHIPPED: VariantSpec = VariantSpec {
    name: "v2_shipped",
    use_shipped_v2: true,
    pool: PoolMode::WeightedBuckets([2, 2, 2, 1]),
    prune: PruneOrder::Random,
    restarts: 1,
    select: RestartSelect::Single,
    orient: true,
};

const W_1_1_1_1: VariantSpec = VariantSpec {
    name: "w_1_1_1_1",
    use_shipped_v2: false,
    pool: PoolMode::WeightedBuckets([1, 1, 1, 1]),
    prune: PruneOrder::Random,
    restarts: 1,
    select: RestartSelect::Single,
    orient: true,
};

const PRUNE_BAL_KIND: VariantSpec = VariantSpec {
    name: "prune_bal_kind",
    use_shipped_v2: false,
    pool: PoolMode::WeightedBuckets([2, 2, 2, 1]),
    prune: PruneOrder::BalanceKindFirst,
    restarts: 1,
    select: RestartSelect::Single,
    orient: true,
};

const BEST4_PARETO: VariantSpec = VariantSpec {
    name: "best4_pareto",
    use_shipped_v2: false,
    pool: PoolMode::WeightedBuckets([2, 2, 2, 1]),
    prune: PruneOrder::Random,
    restarts: 4,
    select: RestartSelect::ParetoGuarded,
    orient: true,
};

const PARETO_VARIANTS: [VariantSpec; 12] = [
    V1_FLAT,
    V2_SHIPPED,
    W_1_1_1_1,
    VariantSpec {
        name: "w_1_1_1_2",
        use_shipped_v2: false,
        pool: PoolMode::WeightedBuckets([1, 1, 1, 2]),
        prune: PruneOrder::Random,
        restarts: 1,
        select: RestartSelect::Single,
        orient: true,
    },
    VariantSpec {
        name: "w_3_2_2_1",
        use_shipped_v2: false,
        pool: PoolMode::WeightedBuckets([3, 2, 2, 1]),
        prune: PruneOrder::Random,
        restarts: 1,
        select: RestartSelect::Single,
        orient: true,
    },
    VariantSpec {
        name: "w_2_3_2_1",
        use_shipped_v2: false,
        pool: PoolMode::WeightedBuckets([2, 3, 2, 1]),
        prune: PruneOrder::Random,
        restarts: 1,
        select: RestartSelect::Single,
        orient: true,
    },
    VariantSpec {
        name: "prune_arity_asc",
        use_shipped_v2: false,
        pool: PoolMode::WeightedBuckets([2, 2, 2, 1]),
        prune: PruneOrder::ArityAscending,
        restarts: 1,
        select: RestartSelect::Single,
        orient: true,
    },
    VariantSpec {
        name: "prune_arity_desc",
        use_shipped_v2: false,
        pool: PoolMode::WeightedBuckets([2, 2, 2, 1]),
        prune: PruneOrder::ArityDescending,
        restarts: 1,
        select: RestartSelect::Single,
        orient: true,
    },
    VariantSpec {
        name: "prune_fwd_grow",
        use_shipped_v2: false,
        pool: PoolMode::WeightedBuckets([2, 2, 2, 1]),
        prune: PruneOrder::ForwardGrow,
        restarts: 1,
        select: RestartSelect::Single,
        orient: true,
    },
    PRUNE_BAL_KIND,
    VariantSpec {
        name: "best4_min",
        use_shipped_v2: false,
        pool: PoolMode::WeightedBuckets([2, 2, 2, 1]),
        prune: PruneOrder::Random,
        restarts: 4,
        select: RestartSelect::MinClues,
        orient: true,
    },
    BEST4_PARETO,
];

/// Extra restart/combo variants evaluated on the primary Pareto slice to probe
/// diminishing returns (2, 4, 8 restarts and `[1,1,1,1]` + Pareto guard).
const EXTRA_RESTART_VARIANTS: [VariantSpec; 3] = [
    VariantSpec {
        name: "best2_pareto",
        use_shipped_v2: false,
        pool: PoolMode::WeightedBuckets([2, 2, 2, 1]),
        prune: PruneOrder::Random,
        restarts: 2,
        select: RestartSelect::ParetoGuarded,
        orient: true,
    },
    VariantSpec {
        name: "best8_min",
        use_shipped_v2: false,
        pool: PoolMode::WeightedBuckets([2, 2, 2, 1]),
        prune: PruneOrder::Random,
        restarts: 8,
        select: RestartSelect::MinClues,
        orient: true,
    },
    VariantSpec {
        name: "best4_w1111_par",
        use_shipped_v2: false,
        pool: PoolMode::WeightedBuckets([1, 1, 1, 1]),
        prune: PruneOrder::Random,
        restarts: 4,
        select: RestartSelect::ParetoGuarded,
        orient: true,
    },
];

// ============================================================================
// Difficulty calibration dataset row
// ============================================================================

#[derive(Clone, Copy, Debug)]
struct DifficultySample {
    categories: u8,
    positions: u8,
    open: u8,
    gstats: GenerateStats,
    dstats: DeduceStats,
}

impl DifficultySample {
    fn hidden_ratio_permille(self) -> i64 {
        let total_singles = u64::from(self.dstats.naked_singles)
            .saturating_add(u64::from(self.dstats.hidden_singles));
        if total_singles == 0 {
            0
        } else {
            let ratio = u64::from(self.dstats.hidden_singles)
                .saturating_mul(1000)
                .saturating_add(total_singles / 2)
                / total_singles;
            i64::try_from(ratio).unwrap_or(0)
        }
    }

    fn narrow_per_rel_centi(self) -> i64 {
        let rel = u64::from(self.gstats.clue_counts.relational());
        if rel == 0 {
            0
        } else {
            let ratio = u64::from(self.dstats.clue_narrowings)
                .saturating_mul(100)
                .saturating_add(rel / 2)
                / rel;
            i64::try_from(ratio).unwrap_or(0)
        }
    }

    fn metric_value(self, metric_idx: usize) -> i64 {
        match metric_idx {
            0 => i64::from(u16::from(self.categories) * u16::from(self.positions)),
            1 => i64::from(self.open),
            2 => i64::from(self.gstats.final_len),
            3 => i64::from(self.gstats.clue_counts.relational()),
            4 => i64::from(self.dstats.sweeps),
            5 => i64::from(self.dstats.clue_interaction_depth),
            6 => i64::from(self.dstats.clue_applications),
            7 => i64::from(self.dstats.clue_narrowings),
            8 => i64::from(self.dstats.naked_singles),
            9 => i64::from(self.dstats.hidden_singles),
            10 => self.hidden_ratio_permille(),
            11 => self.narrow_per_rel_centi(),
            _ => 0,
        }
    }
}

const METRIC_NAMES: [&str; 12] = [
    "cells",
    "open",
    "clues",
    "rel_clues",
    "sweeps",
    "depth",
    "apps",
    "narrow",
    "naked",
    "hidden",
    "hid_ratio",
    "nar_p_rel",
];

#[cfg(test)]
mod tests {
    use super::{
        build_once_for_solution, corpus_seed, derive_seed, eta_squared_permille, fmt_centi,
        fmt_milli_i32, fmt_milli_u32, fmt_ms_from_us, generate_experimental, is_missing_any_kind,
        log2_micro, max_kind_share_permille, mean_centi, normalized_entropy_milli, pearson_milli,
        percentile_i64, percentile_u128, spearman_milli, stddev_centi, DifficultySample, ExpWork,
        PoolMode, PruneOrder, ResearchRng, RestartSelect, RunOutcome, VariantSpec,
        BEST_OF_RESTARTS_N, CORPUS_SEEDS, EXTRA_RESTART_VARIANTS, METRIC_NAMES,
        ORACLE_3X4_NODE_BUDGET, PARETO_VARIANTS,
    };
    use crate::clue::Clue;
    use crate::deduce::{deduce_with_stats, solves};
    use crate::generate::{generate_with_stats, true_clues, ClueCounts};
    use crate::oracle::{min_clues, Minimum};
    use crate::params::{recommended_open_cap, Params};
    use std::hint::black_box;
    use std::time::Instant;

    fn run_single_seed(params: &Params, spec: VariantSpec) -> RunOutcome {
        let start = Instant::now();
        if spec.use_shipped_v2 {
            let res = black_box(generate_with_stats(black_box(params)));
            let elapsed_us = start.elapsed().as_micros();
            match res {
                Ok((_puz, stats)) => RunOutcome {
                    succeeded: true,
                    elapsed_us,
                    attempts: stats.attempts,
                    rounds: stats.rounds,
                    deduce_calls: stats.deduce_calls,
                    deduce_sweeps: stats.deduce_sweeps,
                    counts: stats.clue_counts,
                    entropy_milli: normalized_entropy_milli(stats.clue_counts),
                    max_share_permille: max_kind_share_permille(stats.clue_counts),
                    missing_any_kind: is_missing_any_kind(stats.clue_counts),
                },
                Err(_) => RunOutcome {
                    succeeded: false,
                    elapsed_us,
                    ..RunOutcome::default()
                },
            }
        } else {
            let res = black_box(generate_experimental(black_box(params), spec));
            let elapsed_us = start.elapsed().as_micros();
            match res {
                Some((puz, work)) => {
                    let counts = ClueCounts::from_clues(puz.clues());
                    RunOutcome {
                        succeeded: true,
                        elapsed_us,
                        attempts: work.attempts,
                        rounds: work.rounds,
                        deduce_calls: work.deduce_calls,
                        deduce_sweeps: work.deduce_sweeps,
                        counts,
                        entropy_milli: normalized_entropy_milli(counts),
                        max_share_permille: max_kind_share_permille(counts),
                        missing_any_kind: is_missing_any_kind(counts),
                    }
                }
                None => RunOutcome {
                    succeeded: false,
                    elapsed_us,
                    ..RunOutcome::default()
                },
            }
        }
    }

    fn summarize_variant(
        categories: u8,
        positions: u8,
        open: u8,
        spec: VariantSpec,
        seed_count: usize,
    ) {
        let mut ok = 0usize;
        let mut total_clues = Vec::with_capacity(seed_count);
        let mut rel_clues = Vec::with_capacity(seed_count);
        let mut times_us = Vec::with_capacity(seed_count);
        let mut entropies = Vec::with_capacity(seed_count);
        let mut max_shares = Vec::with_capacity(seed_count);
        let mut sum_v = 0u64;
        let mut sum_n = 0u64;
        let mut sum_d = 0u64;
        let mut sum_b = 0u64;
        let mut collapsed_50 = 0usize;
        let mut missing_kind = 0usize;
        let mut sum_attempts = 0u64;
        let mut sum_rounds = 0u64;
        let mut max_rounds = 0u32;
        let mut sum_calls = 0u64;
        let mut sum_sweeps = 0u64;

        for idx in 0..seed_count {
            let Ok(params) = Params::new(categories, positions, open, corpus_seed(idx)) else {
                continue;
            };
            let out = run_single_seed(&params, spec);
            if out.succeeded {
                ok += 1;
                total_clues.push(i64::from(out.counts.total()));
                rel_clues.push(i64::from(out.counts.relational()));
                times_us.push(out.elapsed_us);
                entropies.push(i64::from(out.entropy_milli));
                max_shares.push(i64::from(out.max_share_permille));
                sum_v += u64::from(out.counts.vertical);
                sum_n += u64::from(out.counts.near);
                sum_d += u64::from(out.counts.directional);
                sum_b += u64::from(out.counts.between);
                if out.max_share_permille > 500 {
                    collapsed_50 += 1;
                }
                if out.missing_any_kind {
                    missing_kind += 1;
                }
                sum_attempts += u64::from(out.attempts);
                sum_rounds += u64::from(out.rounds);
                max_rounds = max_rounds.max(out.rounds);
                sum_calls += u64::from(out.deduce_calls);
                sum_sweeps += u64::from(out.deduce_sweeps);
            }
        }

        times_us.sort_unstable();
        let p50_us = percentile_u128(&times_us, 50);
        let p95_us = percentile_u128(&times_us, 95);
        let max_us = times_us.last().copied().unwrap_or(0);
        let sum_rel = sum_v + sum_n + sum_d + sum_b;
        let share_pct = |x: u64| {
            if sum_rel == 0 {
                0
            } else {
                (x * 1000 + sum_rel / 2) / sum_rel
            }
        };
        let ok_u64 = u64::try_from(ok).unwrap_or(1).max(1);
        let mean_att_c = (sum_attempts * 100 + ok_u64 / 2) / ok_u64;
        let mean_rnd_c = (sum_rounds * 100 + ok_u64 / 2) / ok_u64;
        let mean_calls = sum_calls / ok_u64;
        let mean_sweeps = sum_sweeps / ok_u64;
        let mean_ent_milli = u32::try_from(mean_centi(&entropies) / 100).unwrap_or(0);
        let mean_max_share_permille = u32::try_from(mean_centi(&max_shares) / 100).unwrap_or(0);

        std::println!(
            "PARETO {categories}x{positions} open={open:2} {:<16} ok={ok:3}/{seed_count} clues={} rel={} V={:>4} N={:>4} D={:>4} B={:>4} H={} maxK={:>4} col50={collapsed_50:3} miss={missing_kind:3} att={} rnd={}(m{max_rounds:2}) calls={mean_calls:4} swp={mean_sweeps:5} p50={} p95={} max={}",
            spec.name,
            fmt_centi(mean_centi(&total_clues)),
            fmt_centi(mean_centi(&rel_clues)),
            share_pct(sum_v),
            share_pct(sum_n),
            share_pct(sum_d),
            share_pct(sum_b),
            fmt_milli_u32(mean_ent_milli),
            mean_max_share_permille,
            fmt_centi(i64::try_from(mean_att_c).unwrap_or(0)),
            fmt_centi(i64::try_from(mean_rnd_c).unwrap_or(0)),
            fmt_ms_from_us(p50_us),
            fmt_ms_from_us(p95_us),
            fmt_ms_from_us(max_us),
        );
    }

    fn print_distribution_row(label: &str, values: &[i64]) {
        let mut sorted = values.to_vec();
        sorted.sort_unstable();
        let min = sorted.first().copied().unwrap_or(0);
        let p10 = percentile_i64(&sorted, 10);
        let p25 = percentile_i64(&sorted, 25);
        let p50 = percentile_i64(&sorted, 50);
        let p75 = percentile_i64(&sorted, 75);
        let p90 = percentile_i64(&sorted, 90);
        let max = sorted.last().copied().unwrap_or(0);
        let mean = mean_centi(values);
        let sd = stddev_centi(values);
        let cv_pct = if mean > 0 {
            (u128::from(sd) * 100 + u128::try_from(mean / 2).unwrap_or(0))
                / u128::try_from(mean).unwrap_or(1)
        } else {
            0
        };
        std::println!(
            "DIST {label:<24} mean={} sd={} cv={cv_pct:2}% min={min:4} p10={p10:4} p25={p25:4} p50={p50:4} p75={p75:4} p90={p90:4} max={max:4} iqr={:3}",
            fmt_centi(mean),
            fmt_centi(i64::try_from(sd).unwrap_or(0)),
            p75 - p25,
        );
    }

    fn print_correlation_matrix(
        title: &str,
        samples: &[DifficultySample],
        metric_indices: &[usize],
    ) {
        std::println!("\n=== CORRELATION ({title}, n={}) ===", samples.len());
        let cols: Vec<Vec<i64>> = metric_indices
            .iter()
            .map(|&idx| samples.iter().map(|s| s.metric_value(idx)).collect())
            .collect();

        std::print!("{:<10}", "SPEARMAN");
        for &idx in metric_indices {
            std::print!(" {:>9}", METRIC_NAMES.get(idx).copied().unwrap_or("?"));
        }
        std::println!();
        for (row_pos, &row_idx) in metric_indices.iter().enumerate() {
            std::print!("{:<10}", METRIC_NAMES.get(row_idx).copied().unwrap_or("?"));
            let Some(xs) = cols.get(row_pos) else {
                continue;
            };
            for col_pos in 0..metric_indices.len() {
                let Some(ys) = cols.get(col_pos) else {
                    continue;
                };
                std::print!(" {:>9}", fmt_milli_i32(spearman_milli(xs, ys)));
            }
            std::println!();
        }

        std::print!("{:<10}", "PEARSON");
        for &idx in metric_indices {
            std::print!(" {:>9}", METRIC_NAMES.get(idx).copied().unwrap_or("?"));
        }
        std::println!();
        for (row_pos, &row_idx) in metric_indices.iter().enumerate() {
            std::print!("{:<10}", METRIC_NAMES.get(row_idx).copied().unwrap_or("?"));
            let Some(xs) = cols.get(row_pos) else {
                continue;
            };
            for col_pos in 0..metric_indices.len() {
                let Some(ys) = cols.get(col_pos) else {
                    continue;
                };
                std::print!(" {:>9}", fmt_milli_i32(pearson_milli(xs, ys)));
            }
            std::println!();
        }
    }

    #[test]
    fn integer_statistics_helpers_match_exact_identities() {
        // log2 fixed-point precision
        assert_eq!(log2_micro(1), 0);
        assert_eq!(log2_micro(2), 1_000_000);
        assert_eq!(log2_micro(4), 2_000_000);
        assert_eq!(log2_micro(8), 3_000_000);
        assert!((log2_micro(3).abs_diff(1_584_963)) <= 2);

        // Normalized Shannon entropy
        assert_eq!(
            normalized_entropy_milli(ClueCounts {
                open: 0,
                vertical: 5,
                near: 5,
                directional: 5,
                between: 5,
            }),
            1000
        );
        assert_eq!(
            normalized_entropy_milli(ClueCounts {
                open: 2,
                vertical: 0,
                near: 0,
                directional: 0,
                between: 10,
            }),
            0
        );
        assert_eq!(
            normalized_entropy_milli(ClueCounts {
                open: 0,
                vertical: 4,
                near: 4,
                directional: 0,
                between: 0,
            }),
            500
        );
        assert_eq!(
            max_kind_share_permille(ClueCounts {
                open: 0,
                vertical: 1,
                near: 1,
                directional: 2,
                between: 6,
            }),
            600
        );

        // Pearson and Spearman identities
        let xs = [1i64, 2, 3, 4, 5];
        let ys = [2i64, 4, 6, 8, 10];
        let rev = [10i64, 8, 6, 4, 2];
        assert_eq!(pearson_milli(&xs, &ys), 1000);
        assert_eq!(pearson_milli(&xs, &rev), -1000);
        assert_eq!(spearman_milli(&xs, &ys), 1000);
        assert_eq!(spearman_milli(&xs, &rev), -1000);

        // Eta-squared: identical within groups -> 1000; identical group means -> 0.
        assert_eq!(eta_squared_permille(&[vec![10, 10], vec![20, 20]]), 1000);
        assert_eq!(eta_squared_permille(&[vec![10, 20], vec![10, 20]]), 0);
    }

    #[test]
    fn experimental_variants_produce_valid_irredundant_puzzles_on_smoke_seed() {
        let Ok(params) = Params::new(3, 4, 1, corpus_seed(0)) else {
            return;
        };
        for spec in PARETO_VARIANTS.iter().chain(EXTRA_RESTART_VARIANTS.iter()) {
            if spec.use_shipped_v2 {
                continue;
            }
            let generated = generate_experimental(&params, *spec);
            assert!(generated.is_some(), "variant {} failed on 3x4", spec.name);
            if let Some((puz, _)) = generated {
                assert_eq!(
                    solves(puz.board(), puz.clues()).as_ref(),
                    Some(puz.solution()),
                    "variant {} not deducible",
                    spec.name
                );
                let open_n = puz
                    .clues()
                    .iter()
                    .filter(|c| matches!(c, crate::clue::Clue::Open { .. }))
                    .count();
                assert_eq!(open_n, 1, "variant {} wrong open count", spec.name);
                for skip in 0..puz.clues().len() {
                    let rest: Vec<_> = puz
                        .clues()
                        .iter()
                        .enumerate()
                        .filter_map(|(i, c)| (i != skip).then_some(*c))
                        .collect();
                    assert!(
                        solves(puz.board(), &rest).is_none(),
                        "variant {} had redundant clue {skip}",
                        spec.name
                    );
                }
            }
        }
    }

    /// Part 1A: Multi-objective Pareto sweep across 200 seeds on small-to-large boards.
    #[test]
    #[ignore = "research harness (#141): run in --release with --ignored --nocapture"]
    fn report_pareto_frontier_200_seeds() {
        std::println!("=== PART 1A: PARETO FRONTIER (200 SEEDS PER CONFIG) ===");
        let sizes: [(u8, u8); 6] = [(3, 4), (4, 5), (5, 6), (6, 6), (6, 8), (8, 8)];
        for (c, p) in sizes {
            let cap = recommended_open_cap(c, p);
            for open in [0, cap] {
                std::println!("\n--- Board {c}x{p} open={open} ---");
                for spec in PARETO_VARIANTS {
                    summarize_variant(c, p, open, spec, CORPUS_SEEDS);
                }
                if matches!((c, p), (5 | 6, 6) | (6, 8)) {
                    for spec in EXTRA_RESTART_VARIANTS {
                        summarize_variant(c, p, open, spec, CORPUS_SEEDS);
                    }
                }
            }
        }
    }

    fn run_oracle_3x4(v1_spec: VariantSpec, v2_single_spec: VariantSpec) {
        let mut exact_solved = 0usize;
        let mut exact_sum = 0i64;
        let mut v2_sum_3x4 = 0i64;
        let mut v1_sum_3x4 = 0i64;
        let mut gap_v2_exact = Vec::with_capacity(CORPUS_SEEDS);
        let mut exact_hit_v2 = 0usize;
        let mut exact_hit_v1 = 0usize;
        let mut best_v2_sum_3x4 = 0i64;
        let mut best_v1_sum_3x4 = 0i64;
        let oracle_start = Instant::now();

        for idx in 0..CORPUS_SEEDS {
            let seed = corpus_seed(idx);
            let Ok(params) = Params::new(3, 4, 0, seed) else {
                continue;
            };
            let Ok((puz, _)) = generate_with_stats(&params) else {
                continue;
            };
            let pool = true_clues(puz.board(), puz.solution());
            let v2_len = i64::try_from(puz.clues().len()).unwrap_or(0);
            let mut best_v2 = usize::MAX;
            let mut best_v1 = usize::MAX;
            let mut first_v1 = usize::MAX;
            for r in 0..BEST_OF_RESTARTS_N {
                let mut r_rng =
                    ResearchRng::seeded(derive_seed(seed, u32::try_from(10_000 + r).unwrap_or(0)));
                let mut w = ExpWork::default();
                if let Some(c) = build_once_for_solution(
                    puz.board(),
                    puz.solution(),
                    &pool,
                    0,
                    v2_single_spec,
                    &mut r_rng,
                    &mut w,
                ) {
                    best_v2 = best_v2.min(c.len());
                }
                let mut r_rng2 =
                    ResearchRng::seeded(derive_seed(seed, u32::try_from(20_000 + r).unwrap_or(0)));
                if let Some(c) = build_once_for_solution(
                    puz.board(),
                    puz.solution(),
                    &pool,
                    0,
                    v1_spec,
                    &mut r_rng2,
                    &mut w,
                ) {
                    if r == 0 {
                        first_v1 = c.len();
                    }
                    best_v1 = best_v1.min(c.len());
                }
            }
            let found = min_clues(
                puz.board(),
                &pool,
                best_v1.min(puz.clues().len()),
                ORACLE_3X4_NODE_BUDGET,
            );
            if let Minimum::Exact(k) = found {
                exact_solved += 1;
                let ki = i64::try_from(k).unwrap_or(0);
                exact_sum += ki;
                v2_sum_3x4 += v2_len;
                let v1_len = i64::try_from(first_v1).unwrap_or(0);
                v1_sum_3x4 += v1_len;
                best_v2_sum_3x4 += i64::try_from(best_v2).unwrap_or(0);
                best_v1_sum_3x4 += i64::try_from(best_v1).unwrap_or(0);
                gap_v2_exact.push(v2_len - ki);
                if v2_len == ki {
                    exact_hit_v2 += 1;
                }
                if v1_len == ki {
                    exact_hit_v1 += 1;
                }
            }
        }
        let n_ex = i64::try_from(exact_solved).unwrap_or(1).max(1);
        let mut g2 = gap_v2_exact.clone();
        g2.sort_unstable();
        std::println!(
            "ORACLE_3x4 solved={exact_solved}/{CORPUS_SEEDS} in {}ms | exact_mean={} v1_1pass={} best{BEST_OF_RESTARTS_N}_v1={} best{BEST_OF_RESTARTS_N}_v2={} v2_shipped={} | v2_gap_mean={} v2_gap_p50={} v2_gap_p95={} v2_exact_hits={exact_hit_v2}/{exact_solved} v1_exact_hits={exact_hit_v1}/{exact_solved}",
            fmt_ms_from_us(oracle_start.elapsed().as_micros()),
            fmt_centi(exact_sum * 100 / n_ex),
            fmt_centi(v1_sum_3x4 * 100 / n_ex),
            fmt_centi(best_v1_sum_3x4 * 100 / n_ex),
            fmt_centi(best_v2_sum_3x4 * 100 / n_ex),
            fmt_centi(v2_sum_3x4 * 100 / n_ex),
            fmt_centi(mean_centi(&gap_v2_exact)),
            percentile_i64(&g2, 50),
            percentile_i64(&g2, 95),
        );
    }

    fn run_restart_decomposition_size(
        c: u8,
        p: u8,
        v1_spec: VariantSpec,
        v2_single_spec: VariantSpec,
    ) {
        let mut v2_lens = Vec::with_capacity(CORPUS_SEEDS);
        let mut v1_lens = Vec::with_capacity(CORPUS_SEEDS);
        let mut best_v2_lens = Vec::with_capacity(CORPUS_SEEDS);
        let mut best_v1_lens = Vec::with_capacity(CORPUS_SEEDS);
        let mut best_v2_ent = Vec::with_capacity(CORPUS_SEEDS);
        let mut best_v1_ent = Vec::with_capacity(CORPUS_SEEDS);
        let t0 = Instant::now();

        for idx in 0..CORPUS_SEEDS {
            let seed = corpus_seed(idx);
            let Ok(params) = Params::new(c, p, 0, seed) else {
                continue;
            };
            let Ok((puz, _)) = generate_with_stats(&params) else {
                continue;
            };
            let pool = true_clues(puz.board(), puz.solution());
            v2_lens.push(i64::try_from(puz.clues().len()).unwrap_or(0));

            let mut bv2: Option<Vec<Clue>> = None;
            let mut bv1: Option<Vec<Clue>> = None;
            let mut first_v1 = 0i64;
            for r in 0..BEST_OF_RESTARTS_N {
                let mut w = ExpWork::default();
                let mut rng2 =
                    ResearchRng::seeded(derive_seed(seed, u32::try_from(30_000 + r).unwrap_or(0)));
                if let Some(cl) = build_once_for_solution(
                    puz.board(),
                    puz.solution(),
                    &pool,
                    0,
                    v2_single_spec,
                    &mut rng2,
                    &mut w,
                ) {
                    if bv2.as_ref().is_none_or(|b| cl.len() < b.len()) {
                        bv2 = Some(cl);
                    }
                }
                let mut rng1 =
                    ResearchRng::seeded(derive_seed(seed, u32::try_from(40_000 + r).unwrap_or(0)));
                if let Some(cl) = build_once_for_solution(
                    puz.board(),
                    puz.solution(),
                    &pool,
                    0,
                    v1_spec,
                    &mut rng1,
                    &mut w,
                ) {
                    if r == 0 {
                        first_v1 = i64::try_from(cl.len()).unwrap_or(0);
                    }
                    if bv1.as_ref().is_none_or(|b| cl.len() < b.len()) {
                        bv1 = Some(cl);
                    }
                }
            }
            v1_lens.push(first_v1);
            if let Some(cl) = bv2 {
                best_v2_lens.push(i64::try_from(cl.len()).unwrap_or(0));
                best_v2_ent.push(i64::from(normalized_entropy_milli(ClueCounts::from_clues(
                    &cl,
                ))));
            }
            if let Some(cl) = bv1 {
                best_v1_lens.push(i64::try_from(cl.len()).unwrap_or(0));
                best_v1_ent.push(i64::from(normalized_entropy_milli(ClueCounts::from_clues(
                    &cl,
                ))));
            }
        }
        let mean_v2 = mean_centi(&v2_lens);
        let mean_v1 = mean_centi(&v1_lens);
        let opt_v2 = mean_centi(&best_v2_lens);
        let opt_v1 = mean_centi(&best_v1_lens);
        std::println!(
            "DECOMP {c}x{p} open=0 ({}ms): v2_1pass={} best{BEST_OF_RESTARTS_N}_v2={}(H={}) v1_1pass={} best{BEST_OF_RESTARTS_N}_v1={}(H={}) | greedy_gap={} variety_tax={} total_gap={}",
            fmt_ms_from_us(t0.elapsed().as_micros()),
            fmt_centi(mean_v2),
            fmt_centi(opt_v2),
            fmt_milli_u32(u32::try_from(mean_centi(&best_v2_ent) / 100).unwrap_or(0)),
            fmt_centi(mean_v1),
            fmt_centi(opt_v1),
            fmt_milli_u32(u32::try_from(mean_centi(&best_v1_ent) / 100).unwrap_or(0)),
            fmt_centi(mean_v2 - opt_v2),
            fmt_centi(opt_v2 - opt_v1),
            fmt_centi(mean_v2 - opt_v1),
        );
    }

    /// Part 1B: Exact `min_clues` oracle on `3x4` (`open = 0`, 200 seeds) and
    /// same-solution `best_of_restarts` decomposition (`v2` vs `best_of_v2` vs
    /// `best_of_v1`) across `3x4`, `4x5`, `5x6`, `6x6`, `6x8` (`open = 0`, 200 seeds).
    #[test]
    #[ignore = "research harness (#141): run in --release with --ignored --nocapture"]
    fn report_oracle_and_restart_decomposition_200_seeds() {
        std::println!("=== PART 1B: EXACT 3x4 ORACLE & SAME-SOLUTION RESTART DECOMPOSITION ===");
        let v1_spec = super::V1_FLAT;
        let v2_single_spec = VariantSpec {
            name: "v2_restart",
            use_shipped_v2: false,
            pool: PoolMode::WeightedBuckets([2, 2, 2, 1]),
            prune: PruneOrder::Random,
            restarts: 1,
            select: RestartSelect::Single,
            orient: false,
        };
        run_oracle_3x4(v1_spec, v2_single_spec);
        for (c, p) in [(4u8, 5u8), (5, 6), (6, 6), (6, 8)] {
            run_restart_decomposition_size(c, p, v1_spec, v2_single_spec);
        }
    }

    /// Part 1C: Open-clue ceiling headroom probe beyond `recommended_open_cap`
    /// across 50 seeds to compare how key heuristics behave near the ceiling.
    #[test]
    #[ignore = "research harness (#141): run in --release with --ignored --nocapture"]
    fn report_open_ceiling_headroom() {
        std::println!("=== PART 1C: OPEN-CLUE CEILING HEADROOM (50 SEEDS) ===");
        let probe_variants = [
            super::V1_FLAT,
            super::V2_SHIPPED,
            super::W_1_1_1_1,
            super::PRUNE_BAL_KIND,
            super::BEST4_PARETO,
        ];
        let probe_seeds = 50usize;
        for (c, p) in [(4u8, 5u8), (5, 6), (6, 6), (6, 8)] {
            let cap = recommended_open_cap(c, p);
            for delta in [0u8, 1, 2, 3, 4] {
                let open = cap.saturating_add(delta);
                std::print!("CEIL {c}x{p} open={open:2} (cap+{delta}):");
                for spec in probe_variants {
                    let mut ok = 0usize;
                    for idx in 0..probe_seeds {
                        let Ok(params) = Params::new(c, p, open, corpus_seed(idx)) else {
                            continue;
                        };
                        let out = run_single_seed(&params, spec);
                        if out.succeeded {
                            ok += 1;
                        }
                    }
                    std::print!(" {}={ok:2}/{probe_seeds}", spec.name);
                }
                std::println!();
            }
        }
    }

    struct DifficultyCorpus {
        all_samples: Vec<DifficultySample>,
        groups_by_metric: [Vec<Vec<i64>>; 12],
        size_only_zero_groups: [Vec<Vec<i64>>; 12],
    }

    fn collect_difficulty_corpus(sizes: &[(u8, u8)]) -> DifficultyCorpus {
        let mut all_samples: Vec<DifficultySample> =
            Vec::with_capacity(sizes.len() * 3 * CORPUS_SEEDS);
        let mut groups_by_metric: [Vec<Vec<i64>>; 12] = std::array::from_fn(|_| Vec::new());
        let mut size_only_zero_groups: [Vec<Vec<i64>>; 12] = std::array::from_fn(|_| Vec::new());

        for &(c, p) in sizes {
            let cap = recommended_open_cap(c, p);
            let mid = cap / 2;
            for open in [0, mid, cap] {
                let mut config_samples = Vec::with_capacity(CORPUS_SEEDS);
                for idx in 0..CORPUS_SEEDS {
                    let Ok(params) = Params::new(c, p, open, corpus_seed(idx)) else {
                        continue;
                    };
                    let Ok((puz, gstats)) = generate_with_stats(&params) else {
                        continue;
                    };
                    let (_, dstats) = deduce_with_stats(puz.board(), puz.clues());
                    let sample = DifficultySample {
                        categories: c,
                        positions: p,
                        open,
                        gstats,
                        dstats,
                    };
                    config_samples.push(sample);
                    all_samples.push(sample);
                }

                for m in 0..12 {
                    let vals: Vec<i64> = config_samples.iter().map(|s| s.metric_value(m)).collect();
                    if let Some(g) = groups_by_metric.get_mut(m) {
                        g.push(vals.clone());
                    }
                    if open == 0 {
                        if let Some(g) = size_only_zero_groups.get_mut(m) {
                            g.push(vals);
                        }
                    }
                }
                print_config_summary(c, p, open, &config_samples);
            }
        }
        DifficultyCorpus {
            all_samples,
            groups_by_metric,
            size_only_zero_groups,
        }
    }

    fn print_config_summary(c: u8, p: u8, open: u8, samples: &[DifficultySample]) {
        let col = |m: usize| -> Vec<i64> { samples.iter().map(|s| s.metric_value(m)).collect() };
        let rels = col(3);
        let sweeps = col(4);
        let depths = col(5);
        let apps = col(6);
        let narrows = col(7);
        let nakeds = col(8);
        let hiddens = col(9);
        let hratios = col(10);
        let mut d_sort = depths.clone();
        d_sort.sort_unstable();
        let mut s_sort = sweeps.clone();
        s_sort.sort_unstable();
        std::println!(
            "DIFF {c}x{p} open={open:2} (n={:3}): rel={}({:>4}) swp={}({}-{}) dep={}({}-{}) app={} nar={} nak={} hid={} hrat={}%",
            samples.len(),
            fmt_centi(mean_centi(&rels)),
            fmt_centi(i64::try_from(stddev_centi(&rels)).unwrap_or(0)),
            fmt_centi(mean_centi(&sweeps)),
            percentile_i64(&s_sort, 10),
            percentile_i64(&s_sort, 90),
            fmt_centi(mean_centi(&depths)),
            percentile_i64(&d_sort, 10),
            percentile_i64(&d_sort, 90),
            fmt_centi(mean_centi(&apps)),
            fmt_centi(mean_centi(&narrows)),
            fmt_centi(mean_centi(&nakeds)),
            fmt_centi(mean_centi(&hiddens)),
            fmt_centi(mean_centi(&hratios) / 10),
        );
    }

    fn print_variance_and_overlaps(
        all_samples: &[DifficultySample],
        groups_by_metric: &[Vec<Vec<i64>>; 12],
        size_only_zero_groups: &[Vec<Vec<i64>>; 12],
    ) {
        std::println!("\n=== VARIANCE EXPLAINED (ETA^2, PERMILLE) ===");
        for m in 2..12 {
            let name = METRIC_NAMES.get(m).copied().unwrap_or("?");
            let eta_all = groups_by_metric
                .get(m)
                .map_or(0, |g| eta_squared_permille(g));
            let eta_size_zero = size_only_zero_groups
                .get(m)
                .map_or(0, |g| eta_squared_permille(g));
            std::println!(
                "ETA2 {name:<10}: all_24_configs={eta_all:4} ({:2}.{:1}%) | size_only_open0={eta_size_zero:4} ({:2}.{:1}%)",
                eta_all / 10,
                eta_all % 10,
                eta_size_zero / 10,
                eta_size_zero % 10,
            );
        }

        std::println!("\n=== DETAILED WITHIN-CONFIG DISTRIBUTIONS ===");
        for &(c, p, open) in &[
            (3u8, 4u8, 0u8),
            (4, 5, 0),
            (5, 6, 0),
            (5, 6, 11),
            (6, 6, 0),
            (6, 8, 0),
            (8, 8, 0),
        ] {
            let slice: Vec<DifficultySample> = all_samples
                .iter()
                .copied()
                .filter(|s| s.categories == c && s.positions == p && s.open == open)
                .collect();
            for m in [3usize, 4, 5, 6, 7, 10] {
                let vals: Vec<i64> = slice.iter().map(|s| s.metric_value(m)).collect();
                let label = format!(
                    "{c}x{p} o={open:2} {}",
                    METRIC_NAMES.get(m).copied().unwrap_or("?")
                );
                print_distribution_row(&label, &vals);
            }
        }

        std::println!("\n=== ADJACENT-SIZE OVERLAP (OPEN=0, 200 SEEDS EACH) ===");
        let zero_slice = |c: u8, p: u8, m: usize| -> Vec<i64> {
            all_samples
                .iter()
                .filter(|s| s.categories == c && s.positions == p && s.open == 0)
                .map(|s| s.metric_value(m))
                .collect()
        };
        for &(c1, p1, c2, p2) in &[
            (3u8, 4u8, 4u8, 5u8),
            (4, 5, 5, 6),
            (5, 6, 6, 6),
            (6, 6, 6, 8),
            (6, 8, 8, 8),
        ] {
            for m in [3usize, 4, 5, 6, 7, 10] {
                let a = zero_slice(c1, p1, m);
                let mut b = zero_slice(c2, p2, m);
                b.sort_unstable();
                let b_med = percentile_i64(&b, 50);
                let a_ge_bmed = a.iter().filter(|&&v| v >= b_med).count();
                let mut a_sort = a.clone();
                a_sort.sort_unstable();
                let a_med = percentile_i64(&a_sort, 50);
                let b_le_amed = b.iter().filter(|&&v| v <= a_med).count();
                std::println!(
                    "OVERLAP {c1}x{p1} vs {c2}x{p2} {:<10}: P(small>=big_p50)={a_ge_bmed:3}/200 P(big<=small_p50)={b_le_amed:3}/200 (small_p50={a_med}, big_p50={b_med})",
                    METRIC_NAMES.get(m).copied().unwrap_or("?"),
                );
            }
        }
    }

    fn print_within_size_correlations(all_samples: &[DifficultySample]) {
        let corr_metrics = [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        print_correlation_matrix("GLOBAL 24 CONFIGS", all_samples, &corr_metrics);

        let within_metrics = [3usize, 4, 5, 6, 7, 8, 9, 10, 11];
        for &(c, p, open) in &[(4u8, 5u8, 0u8), (5, 6, 0), (6, 6, 0), (6, 8, 0)] {
            let sub: Vec<DifficultySample> = all_samples
                .iter()
                .copied()
                .filter(|s| s.categories == c && s.positions == p && s.open == open)
                .collect();
            let title = format!("WITHIN {c}x{p} open={open}");
            print_correlation_matrix(&title, &sub, &within_metrics);

            let depths: Vec<i64> = sub.iter().map(|s| s.metric_value(5)).collect();
            let sweeps: Vec<i64> = sub.iter().map(|s| s.metric_value(4)).collect();
            let share_col = |pick: fn(ClueCounts) -> u32| -> Vec<i64> {
                sub.iter()
                    .map(|s| {
                        let r = i64::from(s.gstats.clue_counts.relational()).max(1);
                        i64::from(pick(s.gstats.clue_counts)) * 1000 / r
                    })
                    .collect()
            };
            let v_sh = share_col(|cc| cc.vertical);
            let n_sh = share_col(|cc| cc.near);
            let d_sh = share_col(|cc| cc.directional);
            let b_sh = share_col(|cc| cc.between);
            std::println!(
                "KIND_CORR {c}x{p} o={open} depth vs (V,N,D,B) spearman=({},{},{},{}) | sweeps vs (V,N,D,B)=({},{},{},{})",
                fmt_milli_i32(spearman_milli(&depths, &v_sh)),
                fmt_milli_i32(spearman_milli(&depths, &n_sh)),
                fmt_milli_i32(spearman_milli(&depths, &d_sh)),
                fmt_milli_i32(spearman_milli(&depths, &b_sh)),
                fmt_milli_i32(spearman_milli(&sweeps, &v_sh)),
                fmt_milli_i32(spearman_milli(&sweeps, &n_sh)),
                fmt_milli_i32(spearman_milli(&sweeps, &d_sh)),
                fmt_milli_i32(spearman_milli(&sweeps, &b_sh)),
            );
        }
    }

    fn print_5x6_open_sweep() {
        std::println!("\n=== 5x6 FINE-GRAINED OPEN SWEEP (0..=11, 200 SEEDS EACH) ===");
        let cap56 = recommended_open_cap(5, 6);
        for open in 0..=cap56 {
            let mut rels = Vec::with_capacity(CORPUS_SEEDS);
            let mut sweeps = Vec::with_capacity(CORPUS_SEEDS);
            let mut depths = Vec::with_capacity(CORPUS_SEEDS);
            let mut apps = Vec::with_capacity(CORPUS_SEEDS);
            let mut narrows = Vec::with_capacity(CORPUS_SEEDS);
            let mut hratios = Vec::with_capacity(CORPUS_SEEDS);
            for idx in 0..CORPUS_SEEDS {
                let Ok(params) = Params::new(5, 6, open, corpus_seed(idx)) else {
                    continue;
                };
                let Ok((puz, gstats)) = generate_with_stats(&params) else {
                    continue;
                };
                let (_, dstats) = deduce_with_stats(puz.board(), puz.clues());
                let sample = DifficultySample {
                    categories: 5,
                    positions: 6,
                    open,
                    gstats,
                    dstats,
                };
                rels.push(sample.metric_value(3));
                sweeps.push(sample.metric_value(4));
                depths.push(sample.metric_value(5));
                apps.push(sample.metric_value(6));
                narrows.push(sample.metric_value(7));
                hratios.push(sample.metric_value(10));
            }
            std::println!(
                "OPEN56 open={open:2}: rel={} swp={} dep={} app={} nar={} hrat={}%",
                fmt_centi(mean_centi(&rels)),
                fmt_centi(mean_centi(&sweeps)),
                fmt_centi(mean_centi(&depths)),
                fmt_centi(mean_centi(&apps)),
                fmt_centi(mean_centi(&narrows)),
                fmt_centi(mean_centi(&hratios) / 10),
            );
        }
    }

    /// Part 2: Honest difficulty metrics calibration across 200 seeds, 8 board
    /// sizes, 3 open-clue levels (4,800 puzzles), plus full `5x6` open sweep.
    #[test]
    #[ignore = "research harness (#141): run in --release with --ignored --nocapture"]
    fn report_difficulty_calibration_200_seeds() {
        std::println!("=== PART 2: HONEST DIFFICULTY CALIBRATION (200 SEEDS x 24 CONFIGS) ===");
        let sizes: [(u8, u8); 8] = [
            (3, 4),
            (4, 4),
            (4, 5),
            (5, 5),
            (5, 6),
            (6, 6),
            (6, 8),
            (8, 8),
        ];
        let corpus = collect_difficulty_corpus(&sizes);
        print_variance_and_overlaps(
            &corpus.all_samples,
            &corpus.groups_by_metric,
            &corpus.size_only_zero_groups,
        );
        print_within_size_correlations(&corpus.all_samples);
        print_5x6_open_sweep();
    }
}
