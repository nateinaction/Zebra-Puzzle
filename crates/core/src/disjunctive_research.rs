//! Reproducible 200-seed empirical prototype for GitHub issue #163:
//! Disjunctive clues (`MatchesEither`, `MatchedPair`) via post-prune clue
//! relaxation, evaluated under v1 deduction vs. v1 + Naked Pairs.
//!
//! All production code paths (`clue`, `deduce`, `generate`, `GENERATOR_VERSION = 2`,
//! and golden vectors) are completely untouched.
//!
//! Run the release-mode 200-seed report with:
//!
//! ```sh
//! cargo test --release -p zebra-core disjunctive_research::tests::report_ -- --ignored --nocapture --test-threads=1
//! ```

use rand_chacha::rand_core::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::clue::Clue;
use crate::generate::generate;
use crate::grid::{Board, Grid, Tile};
use crate::params::{recommended_open_cap, Params};
use crate::pareto_research::{generate_prune_bal_kind, log2_micro};

const MAX_DIM: usize = 8;
const MAX_SWEEPS: usize = MAX_DIM * MAX_DIM * MAX_DIM + 1;
const CORPUS_SEEDS: usize = 200;
const MAX_DRAWS: usize = 64;

/// Deterministic 32-byte seed for corpus index `0..CORPUS_SEEDS`, matching
/// `pareto_research.rs` and `benches/generate_spread.rs`.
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

/// Derives a deterministic relaxation RNG seed from a puzzle seed and salt.
fn derive_seed(base: [u8; 32], salt: u32) -> [u8; 32] {
    let salt_bytes = salt.to_le_bytes();
    std::array::from_fn(|i| {
        let s = salt_bytes.get(i % 4).copied().unwrap_or(0);
        let b = base.get(i).copied().unwrap_or(0);
        b ^ s.wrapping_mul(u8::try_from(i).unwrap_or(0).wrapping_add(41))
    })
}

struct ExpRng(ChaCha8Rng);

impl ExpRng {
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

/// Experimental clue enum extending the 5 shipped clue kinds with disjunctive
/// variants from issue #163.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExpClue {
    Base(Clue),
    /// `pos(tile) == pos(first) || pos(tile) == pos(second)` where `first` and
    /// `second` are distinct tiles in the same category, distinct from `tile`'s
    /// category.
    MatchesEither {
        tile: Tile,
        first: Tile,
        second: Tile,
    },
    /// `(pos(a1) == pos(b1) && pos(a2) == pos(b2)) || (pos(a1) == pos(b2) && pos(a2) == pos(b1))`
    /// where `a1 != a2` share one category and `b1 != b2` share another category.
    MatchedPair {
        a1: Tile,
        a2: Tile,
        b1: Tile,
        b2: Tile,
    },
}

impl ExpClue {
    fn is_open(self) -> bool {
        matches!(self, Self::Base(Clue::Open { .. }))
    }

    fn is_disjunctive(self) -> bool {
        matches!(self, Self::MatchesEither { .. } | Self::MatchedPair { .. })
    }

    fn eval(self, place: impl Fn(Tile) -> Option<u8>) -> Option<bool> {
        match self {
            Self::Base(c) => c.eval(place),
            Self::MatchesEither {
                tile,
                first,
                second,
            } => {
                let (pa, pb, pc) = (place(tile)?, place(first)?, place(second)?);
                Some((pa == pb || pa == pc) && pb != pc)
            }
            Self::MatchedPair { a1, a2, b1, b2 } => {
                let (top1, top2, bot1, bot2) = (place(a1)?, place(a2)?, place(b1)?, place(b2)?);
                Some(
                    top1 != top2
                        && bot1 != bot2
                        && ((top1 == bot1 && top2 == bot2) || (top1 == bot2 && top2 == bot1)),
                )
            }
        }
    }

    fn is_well_formed(self, board: Board) -> bool {
        let exists = |t: Tile| t.category < board.categories() && t.index < board.positions();
        match self {
            Self::Base(c) => c.is_well_formed(board),
            Self::MatchesEither {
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
            Self::MatchedPair { a1, a2, b1, b2 } => {
                exists(a1)
                    && exists(a2)
                    && exists(b1)
                    && exists(b2)
                    && a1.category == a2.category
                    && b1.category == b2.category
                    && a1.category != b1.category
                    && a1 != a2
                    && b1 != b2
            }
        }
    }
}

#[inline]
fn pos_bit(position: u8) -> u8 {
    1u8.checked_shl(u32::from(position)).unwrap_or(0)
}

/// Positions that leave at least one *different* position available in `m`.
#[inline]
const fn other(m: u8) -> u8 {
    if m == 0 {
        0
    } else if m.is_power_of_two() {
        !m
    } else {
        u8::MAX
    }
}

/// Local candidate bitmask table mirroring `deduce::Candidates`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ExpCandidates {
    board: Board,
    masks: [[u8; MAX_DIM]; MAX_DIM],
}

impl ExpCandidates {
    fn new(board: Board) -> Self {
        let all = u8::MAX >> (8u8.saturating_sub(board.positions()));
        let mut masks = [[0u8; MAX_DIM]; MAX_DIM];
        let cats = usize::from(board.categories());
        let pos = usize::from(board.positions());
        for row in masks.iter_mut().take(cats) {
            for slot in row.iter_mut().take(pos) {
                *slot = all;
            }
        }
        Self { board, masks }
    }

    #[inline]
    fn mask(&self, tile: Tile) -> u8 {
        self.masks
            .get(usize::from(tile.category))
            .and_then(|row| row.get(usize::from(tile.index)))
            .copied()
            .unwrap_or(0)
    }

    #[inline]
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

    fn matches_grid(&self, grid: &Grid) -> bool {
        grid.cells().iter().enumerate().all(|(c, row)| {
            u8::try_from(c).is_ok_and(|category| {
                row.iter().enumerate().all(|(p, &index)| {
                    u8::try_from(p).is_ok_and(|position| {
                        1u8.checked_shl(u32::from(position))
                            .is_some_and(|bit| self.mask(Tile { category, index }) == bit)
                    })
                })
            })
        })
    }
}

fn filter_matched_pair(state: &mut ExpCandidates, a1: Tile, a2: Tile, b1: Tile, b2: Tile) -> bool {
    let (top1, top2, bot1, bot2) = (
        state.mask(a1),
        state.mask(a2),
        state.mask(b1),
        state.mask(b2),
    );
    if a1 == a2
        || b1 == b2
        || a1.category != a2.category
        || b1.category != b2.category
        || a1.category == b1.category
    {
        return state.restrict(a1, 0)
            | state.restrict(a2, 0)
            | state.restrict(b1, 0)
            | state.restrict(b2, 0);
    }
    let same_1 = top1 & bot1;
    let same_2 = top2 & bot2;
    let s1 = same_1 & other(same_2);
    let s2 = same_2 & other(same_1);

    let cross_1 = top1 & bot2;
    let cross_2 = top2 & bot1;
    let x1 = cross_1 & other(cross_2);
    let x2 = cross_2 & other(cross_1);

    state.restrict(a1, s1 | x1)
        | state.restrict(a2, s2 | x2)
        | state.restrict(b1, s1 | x2)
        | state.restrict(b2, s2 | x1)
}

/// Applies exact Generalized Arc Consistency (GAC) for `clue`.
/// Returns `true` if any candidate bit was cleared.
fn filter_exp_clue(state: &mut ExpCandidates, clue: ExpClue) -> bool {
    match clue {
        ExpClue::Base(Clue::Open { tile, position }) => state.restrict(tile, pos_bit(position)),
        ExpClue::Base(Clue::Vertical(a, b)) => {
            let (ma, mb) = (state.mask(a), state.mask(b));
            if a.category == b.category {
                let keep = if a == b && ma.count_ones() >= 2 {
                    ma
                } else {
                    0
                };
                return state.restrict(a, keep) | state.restrict(b, keep);
            }
            let common = ma & mb;
            state.restrict(a, common) | state.restrict(b, common)
        }
        ExpClue::Base(Clue::Near(a, b)) => {
            let (ma, mb) = (state.mask(a), state.mask(b));
            if a == b {
                return state.restrict(a, 0);
            }
            let keep_a = (mb << 1) | (mb >> 1);
            let keep_b = (ma << 1) | (ma >> 1);
            state.restrict(a, keep_a) | state.restrict(b, keep_b)
        }
        ExpClue::Base(Clue::Directional { left, right }) => {
            let (ml, mr) = (state.mask(left), state.mask(right));
            if ml == 0 || mr == 0 || left == right {
                return state.restrict(left, 0) | state.restrict(right, 0);
            }
            let max_r = 7 - mr.leading_zeros();
            let keep_l = (1u8 << max_r) - 1;
            let keep_r = u8::MAX.checked_shl(ml.trailing_zeros() + 1).unwrap_or(0);
            state.restrict(left, keep_l) | state.restrict(right, keep_r)
        }
        ExpClue::Base(Clue::Between { middle, a, b }) => {
            let (mm, ma, mb) = (state.mask(middle), state.mask(a), state.mask(b));
            if middle == a || middle == b || a == b {
                return state.restrict(middle, 0) | state.restrict(a, 0) | state.restrict(b, 0);
            }
            let mid_fwd = mm & (ma << 1) & (mb >> 1);
            let mid_rev = mm & (mb << 1) & (ma >> 1);
            let keep_m = mid_fwd | mid_rev;
            let keep_a = (mid_fwd >> 1) | (mid_rev << 1);
            let keep_b = (mid_fwd << 1) | (mid_rev >> 1);
            state.restrict(middle, keep_m) | state.restrict(a, keep_a) | state.restrict(b, keep_b)
        }
        ExpClue::MatchesEither {
            tile,
            first,
            second,
        }
        | ExpClue::Base(Clue::Either {
            tile,
            first,
            second,
        }) => {
            let (ma, mb, mc) = (state.mask(tile), state.mask(first), state.mask(second));
            if first == second
                || first.category != second.category
                || tile.category == first.category
            {
                return state.restrict(tile, 0)
                    | state.restrict(first, 0)
                    | state.restrict(second, 0);
            }
            let keep_a = (mb & other(mc)) | (mc & other(mb));
            let keep_b = (ma & other(mc)) | other(ma & mc);
            let keep_c = (ma & other(mb)) | other(ma & mb);
            state.restrict(tile, keep_a)
                | state.restrict(first, keep_b)
                | state.restrict(second, keep_c)
        }
        ExpClue::MatchedPair { a1, a2, b1, b2 } => filter_matched_pair(state, a1, a2, b1, b2),
    }
}

/// True when *both* disjunctive branches still have at least one valid tuple
/// under `state`. Returns `false` for non-disjunctive clues or once one branch
/// has died.
fn both_branches_live(state: &ExpCandidates, clue: ExpClue) -> bool {
    match clue {
        ExpClue::MatchesEither {
            tile,
            first,
            second,
        }
        | ExpClue::Base(Clue::Either {
            tile,
            first,
            second,
        }) => {
            let (ma, mb, mc) = (state.mask(tile), state.mask(first), state.mask(second));
            let branch_first = (ma & mb) & other(mc);
            let branch_second = (ma & mc) & other(mb);
            branch_first != 0 && branch_second != 0
        }
        ExpClue::MatchedPair { a1, a2, b1, b2 } => {
            let (top1, top2, bot1, bot2) = (
                state.mask(a1),
                state.mask(a2),
                state.mask(b1),
                state.mask(b2),
            );
            let straight = (top1 & bot1) & other(top2 & bot2);
            let crossed = (top1 & bot2) & other(top2 & bot1);
            straight != 0 && crossed != 0
        }
        ExpClue::Base(_) => false,
    }
}

/// One pass of naked singles, hidden singles, and optionally naked pairs across
/// every category. Returns `(changed, naked_pair_hits)`.
fn apply_category_pass(state: &mut ExpCandidates, use_naked_pairs: bool) -> (bool, u32) {
    let cats = usize::from(state.board.categories());
    let positions = state.board.positions();
    let pos = usize::from(positions);
    let mut changed = false;
    let mut pair_hits = 0u32;

    for c in 0..cats {
        let Some(row) = state.masks.get_mut(c) else {
            break;
        };

        // Naked singles
        let mut single_once = 0u8;
        let mut single_twice = 0u8;
        let mut seen_once = 0u8;
        let mut seen_twice = 0u8;
        for &m in row.iter().take(pos) {
            seen_twice |= seen_once & m;
            seen_once |= m;
            if m.is_power_of_two() {
                single_twice |= single_once & m;
                single_once |= m;
            }
        }
        if single_once & seen_twice != 0 {
            seen_once = 0;
            seen_twice = 0;
            let mut after_singles = 0u8;
            for mask in row.iter_mut().take(pos) {
                let m = *mask;
                let clear = if m.is_power_of_two() && (m & single_twice == 0) {
                    single_once & !m
                } else {
                    single_once
                };
                if m & clear != 0 {
                    *mask = m & !clear;
                    changed = true;
                }
                let cur = *mask;
                seen_twice |= seen_once & cur;
                seen_once |= cur;
                if cur.is_power_of_two() {
                    after_singles |= cur;
                }
            }
            single_once = after_singles;
        }

        // Hidden singles
        let hidden = (seen_once & !seen_twice) & !single_once;
        if hidden != 0 {
            for p in 0..positions {
                let bit = 1u8 << p;
                if hidden & bit == 0 {
                    continue;
                }
                for mask in row.iter_mut().take(pos) {
                    if *mask & bit != 0 {
                        if *mask != bit {
                            *mask = bit;
                            changed = true;
                        }
                        break;
                    }
                }
            }
        }

        // Naked pairs: if two distinct tiles in this category share the exact
        // same 2-bit mask `pm`, clear `pm` from all other tiles in the category.
        if use_naked_pairs {
            for i in 0..pos {
                let mi = row.get(i).copied().unwrap_or(0);
                if mi.count_ones() != 2 {
                    continue;
                }
                let mut partner = None;
                for j in (i + 1)..pos {
                    if row.get(j).copied().unwrap_or(0) == mi {
                        partner = Some(j);
                        break;
                    }
                }
                if let Some(j) = partner {
                    let mut eliminated = false;
                    for (k, mask) in row.iter_mut().take(pos).enumerate() {
                        if k != i && k != j && (*mask & mi != 0) {
                            *mask &= !mi;
                            changed = true;
                            eliminated = true;
                        }
                    }
                    if eliminated {
                        pair_hits = pair_hits.saturating_add(1);
                    }
                }
            }
        }
    }

    (changed, pair_hits)
}

#[derive(Clone, Debug, Default)]
struct ExpDeduceStats {
    sweeps: u32,
    clue_interaction_depth: u32,
    naked_pair_hits: u32,
    /// For each disjunctive clue, the 1-based relational sweep on which one of
    /// its branches died (`0` = already dead before relational sweep 1,
    /// `u32::MAX` = still live at fixed point).
    collapse_sweeps: Vec<u32>,
    /// Number of times a disjunctive clue actively narrowed a tile *while both
    /// branches were still live* (union narrowing before resolution).
    forked_narrowings: u32,
}

/// Applies Open clues + singles/pairs to establish the starting board state
/// before any relational clue is consulted.
fn initial_open_state(board: Board, clues: &[ExpClue], use_naked_pairs: bool) -> ExpCandidates {
    let mut state = ExpCandidates::new(board);
    for &clue in clues {
        if clue.is_open() {
            let _ = filter_exp_clue(&mut state, clue);
        }
    }
    for _ in 0..=usize::from(board.positions()) {
        let (changed, _) = apply_category_pass(&mut state, use_naked_pairs);
        if !changed {
            break;
        }
    }
    state
}

/// Fast solver check (used inside relaxation search): returns `true` iff the
/// deduction engine reaches `solution`.
fn exp_deduce_solves(
    board: Board,
    clues: &[ExpClue],
    solution: &Grid,
    use_naked_pairs: bool,
) -> bool {
    let mut state = ExpCandidates::new(board);
    let max_sweeps = (usize::from(board.categories())
        * usize::from(board.positions())
        * usize::from(board.positions())
        + 1)
    .min(MAX_SWEEPS);
    for _ in 0..max_sweeps {
        let mut clue_changed = false;
        for &clue in clues {
            if filter_exp_clue(&mut state, clue) {
                clue_changed = true;
            }
        }
        let (cat_changed, _) = apply_category_pass(&mut state, use_naked_pairs);
        if !clue_changed && !cat_changed {
            break;
        }
    }
    state.matches_grid(solution)
}

/// Full sweep-by-sweep deduction with exact `clue_interaction_depth`,
/// `naked_pair_hits`, and per-disjunctive-clue `collapse_sweeps`.
fn exp_deduce_with_stats(
    board: Board,
    clues: &[ExpClue],
    use_naked_pairs: bool,
) -> (ExpCandidates, ExpDeduceStats) {
    let mut state = ExpCandidates::new(board);
    let mut metrics = ExpDeduceStats::default();

    // First evaluate which disjunctive clues start live after Open clues + singles.
    let open_state = initial_open_state(board, clues, use_naked_pairs);
    let disj_indices: Vec<usize> = clues
        .iter()
        .enumerate()
        .filter_map(|(idx, c)| c.is_disjunctive().then_some(idx))
        .collect();
    let mut collapse = vec![u32::MAX; disj_indices.len()];
    for (slot, &idx) in disj_indices.iter().enumerate() {
        if let (Some(&clue), Some(out)) = (clues.get(idx), collapse.get_mut(slot)) {
            if !both_branches_live(&open_state, clue) {
                *out = 0;
            }
        }
    }

    let max_sweeps = (usize::from(board.categories())
        * usize::from(board.positions())
        * usize::from(board.positions())
        + 1)
    .min(MAX_SWEEPS);

    let mut rel_sweep_num = 0u32;
    for _ in 0..max_sweeps {
        metrics.sweeps = metrics.sweeps.saturating_add(1);
        let mut clue_changed = false;
        let mut relational_changed = false;

        for &clue in clues {
            let was_forked = clue.is_disjunctive() && both_branches_live(&state, clue);
            let narrowed = filter_exp_clue(&mut state, clue);
            if narrowed {
                clue_changed = true;
                if !clue.is_open() {
                    relational_changed = true;
                }
                if was_forked && both_branches_live(&state, clue) {
                    metrics.forked_narrowings = metrics.forked_narrowings.saturating_add(1);
                }
            }
        }

        let (cat_changed, pair_hits) = apply_category_pass(&mut state, use_naked_pairs);
        metrics.naked_pair_hits = metrics.naked_pair_hits.saturating_add(pair_hits);

        if relational_changed {
            rel_sweep_num = rel_sweep_num.saturating_add(1);
            metrics.clue_interaction_depth = metrics.clue_interaction_depth.saturating_add(1);
            for (slot, &idx) in disj_indices.iter().enumerate() {
                if let (Some(&clue), Some(out)) = (clues.get(idx), collapse.get_mut(slot)) {
                    if *out == u32::MAX && !both_branches_live(&state, clue) {
                        *out = rel_sweep_num;
                    }
                }
            }
        }

        if !clue_changed && !cat_changed {
            break;
        }
    }

    metrics.collapse_sweeps = collapse;
    (state, metrics)
}

#[derive(Clone, Copy, Debug)]
struct RelaxConfig {
    name: &'static str,
    use_naked_pairs: bool,
    enable_matches_either: bool,
    enable_matched_pair: bool,
    /// Minimum collapse sweep required to accept a relaxed disjunctive clue
    /// (`1` = live after Open clues; `2` = survives at least 1 full relational sweep).
    min_collapse_sweep: u32,
    /// Maximum fraction (in permille) of `Vertical` clues to relax (`1000` = all possible).
    max_relax_permille: u32,
}

fn candidate_accepts(board: Board, clues: &[ExpClue], solution: &Grid, cfg: RelaxConfig) -> bool {
    if cfg.min_collapse_sweep <= 1 {
        exp_deduce_solves(board, clues, solution, cfg.use_naked_pairs)
    } else {
        let (st, ds) = exp_deduce_with_stats(board, clues, cfg.use_naked_pairs);
        st.matches_grid(solution)
            && ds
                .collapse_sweeps
                .iter()
                .all(|&s| s >= cfg.min_collapse_sweep && s != u32::MAX)
    }
}

fn relax_matched_pairs(
    board: Board,
    clues: &mut Vec<ExpClue>,
    solution: &Grid,
    open_state: &ExpCandidates,
    rng: &mut ExpRng,
    cfg: RelaxConfig,
    budget_left: &mut usize,
) {
    let mut v_indices: Vec<usize> = clues
        .iter()
        .enumerate()
        .filter_map(|(i, c)| matches!(c, ExpClue::Base(Clue::Vertical(..))).then_some(i))
        .collect();
    rng.shuffle(&mut v_indices);

    let mut merged_mask = vec![false; clues.len()];
    let mut pairs_to_try: Vec<(usize, usize, ExpClue)> = Vec::new();

    for (pos_i, &idx1) in v_indices.iter().enumerate() {
        if merged_mask.get(idx1).copied().unwrap_or(true) {
            continue;
        }
        let Some(ExpClue::Base(Clue::Vertical(a1_raw, b1_raw))) = clues.get(idx1).copied() else {
            continue;
        };
        let (a1, b1) = if a1_raw.category < b1_raw.category {
            (a1_raw, b1_raw)
        } else {
            (b1_raw, a1_raw)
        };
        for &idx2 in v_indices.iter().skip(pos_i + 1) {
            if merged_mask.get(idx2).copied().unwrap_or(true) {
                continue;
            }
            let Some(ExpClue::Base(Clue::Vertical(a2_raw, b2_raw))) = clues.get(idx2).copied()
            else {
                continue;
            };
            let (a2, b2) = if a2_raw.category < b2_raw.category {
                (a2_raw, b2_raw)
            } else {
                (b2_raw, a2_raw)
            };
            if a1.category == a2.category && b1.category == b2.category && a1 != a2 && b1 != b2 {
                let candidate = if rng.coin() {
                    ExpClue::MatchedPair {
                        a1,
                        a2,
                        b1: b2,
                        b2: b1,
                    }
                } else {
                    ExpClue::MatchedPair { a1, a2, b1, b2 }
                };
                if both_branches_live(open_state, candidate) {
                    pairs_to_try.push((idx1, idx2, candidate));
                    if let Some(m) = merged_mask.get_mut(idx1) {
                        *m = true;
                    }
                    if let Some(m) = merged_mask.get_mut(idx2) {
                        *m = true;
                    }
                    break;
                }
            }
        }
    }

    let mut removed_indices: Vec<usize> = Vec::new();
    for (idx1, idx2, candidate) in pairs_to_try {
        if *budget_left < 2 {
            break;
        }
        let mut trial: Vec<ExpClue> = Vec::with_capacity(clues.len());
        for (i, &c) in clues.iter().enumerate() {
            if i == idx1 {
                trial.push(candidate);
            } else if i != idx2 && !removed_indices.contains(&i) {
                trial.push(c);
            }
        }
        if candidate_accepts(board, &trial, solution, cfg) {
            if let Some(slot) = clues.get_mut(idx1) {
                *slot = candidate;
            }
            removed_indices.push(idx2);
            *budget_left -= 2;
        }
    }
    if !removed_indices.is_empty() {
        let mut kept = Vec::with_capacity(clues.len() - removed_indices.len());
        for (i, c) in clues.drain(..).enumerate() {
            if !removed_indices.contains(&i) {
                kept.push(c);
            }
        }
        *clues = kept;
    }
}

fn relax_matches_either(
    board: Board,
    clues: &mut [ExpClue],
    solution: &Grid,
    open_state: &ExpCandidates,
    rng: &mut ExpRng,
    cfg: RelaxConfig,
    budget_left: &mut usize,
) {
    let mut v_indices: Vec<usize> = clues
        .iter()
        .enumerate()
        .filter_map(|(i, c)| matches!(c, ExpClue::Base(Clue::Vertical(..))).then_some(i))
        .collect();
    rng.shuffle(&mut v_indices);

    let positions = board.positions();
    let mut candidates: Vec<ExpClue> = Vec::with_capacity(usize::from(positions) * 2);

    for idx in v_indices {
        if *budget_left == 0 {
            break;
        }
        let Some(ExpClue::Base(Clue::Vertical(a, b))) = clues.get(idx).copied() else {
            continue;
        };
        candidates.clear();
        for decoy_idx in 0..positions {
            if decoy_idx != b.index {
                let decoy = Tile {
                    category: b.category,
                    index: decoy_idx,
                };
                let c = if rng.coin() {
                    ExpClue::MatchesEither {
                        tile: a,
                        first: decoy,
                        second: b,
                    }
                } else {
                    ExpClue::MatchesEither {
                        tile: a,
                        first: b,
                        second: decoy,
                    }
                };
                if both_branches_live(open_state, c) {
                    candidates.push(c);
                }
            }
            if decoy_idx != a.index {
                let decoy = Tile {
                    category: a.category,
                    index: decoy_idx,
                };
                let c = if rng.coin() {
                    ExpClue::MatchesEither {
                        tile: b,
                        first: decoy,
                        second: a,
                    }
                } else {
                    ExpClue::MatchesEither {
                        tile: b,
                        first: a,
                        second: decoy,
                    }
                };
                if both_branches_live(open_state, c) {
                    candidates.push(c);
                }
            }
        }
        rng.shuffle(&mut candidates);

        let orig = ExpClue::Base(Clue::Vertical(a, b));
        for &cand in &candidates {
            if let Some(slot) = clues.get_mut(idx) {
                *slot = cand;
            }
            if candidate_accepts(board, clues, solution, cfg) {
                *budget_left -= 1;
                break;
            }
            if let Some(slot) = clues.get_mut(idx) {
                *slot = orig;
            }
        }
    }
}

/// Runs post-prune relaxation on a shipped `v2` clue set.
fn relax_clues(
    board: Board,
    base_clues: &[Clue],
    solution: &Grid,
    seed: [u8; 32],
    cfg: RelaxConfig,
) -> Vec<ExpClue> {
    let mut clues: Vec<ExpClue> = base_clues.iter().copied().map(ExpClue::Base).collect();
    if !cfg.enable_matches_either && !cfg.enable_matched_pair {
        return clues;
    }

    let mut rng = ExpRng::seeded(derive_seed(seed, 0x163A_55F1));
    let open_state = initial_open_state(board, &clues, cfg.use_naked_pairs);

    let total_verticals = clues
        .iter()
        .filter(|c| matches!(c, ExpClue::Base(Clue::Vertical(..))))
        .count();
    let mut budget_left = if cfg.max_relax_permille >= 1000 {
        total_verticals
    } else {
        (total_verticals * usize::try_from(cfg.max_relax_permille).unwrap_or(0)).div_ceil(1000)
    };

    if cfg.enable_matched_pair {
        relax_matched_pairs(
            board,
            &mut clues,
            solution,
            &open_state,
            &mut rng,
            cfg,
            &mut budget_left,
        );
    }
    if cfg.enable_matches_either {
        relax_matches_either(
            board,
            &mut clues,
            solution,
            &open_state,
            &mut rng,
            cfg,
            &mut budget_left,
        );
    }
    clues
}

/// Independent brute-force solution counter for `ExpClue` (used on small boards
/// to verify uniqueness and soundness independently of `exp_deduce`).
fn count_exp_solutions(board: Board, clues: &[ExpClue], limit: u64) -> u64 {
    fn go(
        cats: usize,
        pos: usize,
        clues: &[ExpClue],
        pos_of: &mut [[u8; MAX_DIM]; MAX_DIM],
        cat: usize,
        tile_idx: usize,
        limit: u64,
    ) -> u64 {
        if limit == 0 {
            return 0;
        }
        if cat == cats {
            let place = |t: Tile| {
                pos_of
                    .get(usize::from(t.category))
                    .and_then(|r| r.get(usize::from(t.index)))
                    .copied()
            };
            return u64::from(clues.iter().all(|c| c.eval(place) == Some(true)));
        }
        let (next_cat, next_tile) = if tile_idx + 1 == pos {
            (cat + 1, 0)
        } else {
            (cat, tile_idx + 1)
        };
        let mut found = 0u64;
        for j in tile_idx..pos {
            if found >= limit {
                break;
            }
            if let Some(row) = pos_of.get_mut(cat) {
                row.swap(tile_idx, j);
            }
            found += go(cats, pos, clues, pos_of, next_cat, next_tile, limit - found);
            if let Some(row) = pos_of.get_mut(cat) {
                row.swap(tile_idx, j);
            }
        }
        found
    }

    let cats = usize::from(board.categories());
    let pos = usize::from(board.positions());
    let mut pos_of = [[0u8; MAX_DIM]; MAX_DIM];
    for row in pos_of.iter_mut().take(cats) {
        for (i, slot) in row.iter_mut().take(pos).enumerate() {
            *slot = u8::try_from(i).unwrap_or(0);
        }
    }
    go(cats, pos, clues, &mut pos_of, 0, 0, limit)
}

fn mean_centi(values: &[u64]) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let sum: u128 = values.iter().map(|&v| u128::from(v)).sum();
    let n = values.len() as u128;
    u64::try_from((sum * 100 + n / 2) / n).unwrap_or(u64::MAX)
}

fn fmt_centi(centi: u64) -> String {
    format!("{}.{:02}", centi / 100, centi % 100)
}

fn percentile_u128(sorted: &[u128], pct: usize) -> u128 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (sorted.len().saturating_sub(1) * pct) / 100;
    sorted.get(idx).copied().unwrap_or(0)
}

fn fmt_ms_from_us(us: u128) -> String {
    let centi_ms = (us + 5) / 10;
    format!("{}.{:02}", centi_ms / 100, centi_ms % 100)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::testing::{board, tile};

    /// Exhaustively checks that `filter_exp_clue` for `MatchesEither` matches
    /// exact Generalized Arc Consistency (tuple enumeration) across every
    /// combination of 4-position masks `(ma, mb, mc) in (0..16)^3`.
    #[test]
    fn matches_either_gac_is_exact_on_all_4_pos_masks() {
        let b = board(3, 4);
        let a = tile(0, 0);
        let f = tile(1, 0);
        let s = tile(1, 1);
        let clue = ExpClue::MatchesEither {
            tile: a,
            first: f,
            second: s,
        };
        assert!(clue.is_well_formed(b));

        for ma in 0u8..16 {
            for mb in 0u8..16 {
                for mc in 0u8..16 {
                    let mut exp_a = 0u8;
                    let mut exp_b = 0u8;
                    let mut exp_c = 0u8;
                    for pa in 0u8..4 {
                        if ma & (1 << pa) == 0 {
                            continue;
                        }
                        for pb in 0u8..4 {
                            if mb & (1 << pb) == 0 {
                                continue;
                            }
                            for pc in 0u8..4 {
                                if mc & (1 << pc) == 0 {
                                    continue;
                                }
                                if pb != pc && (pa == pb || pa == pc) {
                                    exp_a |= 1 << pa;
                                    exp_b |= 1 << pb;
                                    exp_c |= 1 << pc;
                                }
                            }
                        }
                    }

                    let mut st = ExpCandidates::new(b);
                    st.restrict(a, ma);
                    st.restrict(f, mb);
                    st.restrict(s, mc);
                    let _ = filter_exp_clue(&mut st, clue);

                    assert_eq!(
                        (st.mask(a), st.mask(f), st.mask(s)),
                        (exp_a, exp_b, exp_c),
                        "mismatch for masks ({ma:#06b}, {mb:#06b}, {mc:#06b})"
                    );
                }
            }
        }
    }

    /// Exhaustively checks that `filter_exp_clue` for `MatchedPair` matches
    /// exact Generalized Arc Consistency across every combination of 4-position
    /// masks `(ma1, ma2, mb1, mb2) in (0..16)^4`.
    #[test]
    fn matched_pair_gac_is_exact_on_all_4_pos_masks() {
        let b = board(3, 4);
        let a1 = tile(0, 0);
        let a2 = tile(0, 1);
        let b1 = tile(1, 0);
        let b2 = tile(1, 1);
        let clue = ExpClue::MatchedPair { a1, a2, b1, b2 };
        assert!(clue.is_well_formed(b));

        for ma1 in 0u8..16 {
            for ma2 in 0u8..16 {
                for mb1 in 0u8..16 {
                    for mb2 in 0u8..16 {
                        let mut exp_top1 = 0u8;
                        let mut exp_top2 = 0u8;
                        let mut exp_bot1 = 0u8;
                        let mut exp_bot2 = 0u8;
                        for pa1 in 0u8..4 {
                            if ma1 & (1 << pa1) == 0 {
                                continue;
                            }
                            for pa2 in 0u8..4 {
                                if pa2 == pa1 || ma2 & (1 << pa2) == 0 {
                                    continue;
                                }
                                // Straight: pb1 = pa1, pb2 = pa2
                                if mb1 & (1 << pa1) != 0 && mb2 & (1 << pa2) != 0 {
                                    exp_top1 |= 1 << pa1;
                                    exp_top2 |= 1 << pa2;
                                    exp_bot1 |= 1 << pa1;
                                    exp_bot2 |= 1 << pa2;
                                }
                                // Crossed: pb1 = pa2, pb2 = pa1
                                if mb1 & (1 << pa2) != 0 && mb2 & (1 << pa1) != 0 {
                                    exp_top1 |= 1 << pa1;
                                    exp_top2 |= 1 << pa2;
                                    exp_bot1 |= 1 << pa2;
                                    exp_bot2 |= 1 << pa1;
                                }
                            }
                        }

                        let mut st = ExpCandidates::new(b);
                        st.restrict(a1, ma1);
                        st.restrict(a2, ma2);
                        st.restrict(b1, mb1);
                        st.restrict(b2, mb2);
                        let _ = filter_exp_clue(&mut st, clue);

                        assert_eq!(
                            (st.mask(a1), st.mask(a2), st.mask(b1), st.mask(b2)),
                            (exp_top1, exp_top2, exp_bot1, exp_bot2),
                            "mismatch for masks ({ma1:#06b}, {ma2:#06b}, {mb1:#06b}, {mb2:#06b})"
                        );
                    }
                }
            }
        }
    }

    /// Verifies that relaxed `3x4` puzzles remain uniquely solvable by the
    /// independent brute-force counter AND stay strictly minimal when evaluated
    /// under the same rule set that pruned them.
    #[test]
    fn relaxed_3x4_puzzles_are_unique_and_minimal() {
        let cfg_v1 = RelaxConfig {
            name: "check_v1",
            use_naked_pairs: false,
            enable_matches_either: true,
            enable_matched_pair: true,
            min_collapse_sweep: 1,
            max_relax_permille: 1000,
        };
        let cfg_pairs = RelaxConfig {
            name: "check_pairs",
            use_naked_pairs: true,
            enable_matches_either: true,
            enable_matched_pair: true,
            min_collapse_sweep: 1,
            max_relax_permille: 1000,
        };
        let mut saw_either = 0usize;
        let mut saw_pair = 0usize;

        for idx in 0..30 {
            let seed = corpus_seed(idx);
            let Ok(params) = Params::new(3, 4, 0, seed) else {
                continue;
            };
            let Ok(puzzle) = generate(&params) else {
                continue;
            };

            // Under v1 (same rule set that pruned `puzzle`), monotonicity guarantees
            // zero redundancy without re-pruning.
            let relaxed_v1 = relax_clues(
                puzzle.board(),
                puzzle.clues(),
                puzzle.solution(),
                seed,
                cfg_v1,
            );
            for &c in &relaxed_v1 {
                assert!(c.is_well_formed(puzzle.board()));
                assert_eq!(c.eval(|t| puzzle.solution().position_of(t)), Some(true));
            }
            assert!(exp_deduce_solves(
                puzzle.board(),
                &relaxed_v1,
                puzzle.solution(),
                false
            ));
            assert_eq!(count_exp_solutions(puzzle.board(), &relaxed_v1, 2), 1);
            for drop_i in 0..relaxed_v1.len() {
                let sub: Vec<ExpClue> = relaxed_v1
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &c)| (i != drop_i).then_some(c))
                    .collect();
                assert!(
                    !exp_deduce_solves(puzzle.board(), &sub, puzzle.solution(), false),
                    "v1 monotonicity violated: clue {drop_i} redundant on seed {idx}"
                );
            }

            // Under v1 + Naked Pairs, verify uniqueness and soundness as well.
            let relaxed_p = relax_clues(
                puzzle.board(),
                puzzle.clues(),
                puzzle.solution(),
                seed,
                cfg_pairs,
            );
            assert!(exp_deduce_solves(
                puzzle.board(),
                &relaxed_p,
                puzzle.solution(),
                true
            ));
            assert_eq!(count_exp_solutions(puzzle.board(), &relaxed_p, 2), 1);

            saw_either += relaxed_p
                .iter()
                .filter(|c| matches!(c, ExpClue::MatchesEither { .. }))
                .count();
            saw_pair += relaxed_p
                .iter()
                .filter(|c| matches!(c, ExpClue::MatchedPair { .. }))
                .count();
        }
        assert!(saw_either > 0, "expected at least one MatchesEither on 3x4");
        let _ = saw_pair;
    }

    struct VariantAgg {
        ok_count: usize,
        total_clues: Vec<u64>,
        base_verticals: Vec<u64>,
        either_counts: Vec<u64>,
        pair_counts: Vec<u64>,
        depths: Vec<u64>,
        total_us: Vec<u128>,
        has_any_disj: usize,
        pairs_required: usize,
        pairs_hit_puzzles: usize,
        forked_narrow_total: u64,
        total_disj_clues: u64,
        surv_ge2: u64,
        surv_ge3: u64,
        surv_ge5: u64,
        surv_sum: u64,
        surv_max: u32,
    }

    fn eval_variant_on_config(
        base_puzzles: &[([u8; 32], crate::puzzle::Puzzle)],
        base_gen_us: &[u128],
        v: RelaxConfig,
    ) -> VariantAgg {
        let mut agg = VariantAgg {
            ok_count: 0,
            total_clues: Vec::with_capacity(CORPUS_SEEDS),
            base_verticals: Vec::with_capacity(CORPUS_SEEDS),
            either_counts: Vec::with_capacity(CORPUS_SEEDS),
            pair_counts: Vec::with_capacity(CORPUS_SEEDS),
            depths: Vec::with_capacity(CORPUS_SEEDS),
            total_us: Vec::with_capacity(CORPUS_SEEDS),
            has_any_disj: 0,
            pairs_required: 0,
            pairs_hit_puzzles: 0,
            forked_narrow_total: 0,
            total_disj_clues: 0,
            surv_ge2: 0,
            surv_ge3: 0,
            surv_ge5: 0,
            surv_sum: 0,
            surv_max: 0,
        };

        for (i, (seed, puzzle)) in base_puzzles.iter().enumerate() {
            let base_v = puzzle
                .clues()
                .iter()
                .filter(|cl| matches!(cl, Clue::Vertical(..)))
                .count();

            let t0 = Instant::now();
            let relaxed = relax_clues(puzzle.board(), puzzle.clues(), puzzle.solution(), *seed, v);
            let relax_us = t0.elapsed().as_micros();
            let gen_us = base_gen_us.get(i).copied().unwrap_or(0);
            agg.total_us.push(gen_us + relax_us);

            let (final_state, dstats) =
                exp_deduce_with_stats(puzzle.board(), &relaxed, v.use_naked_pairs);
            if !final_state.matches_grid(puzzle.solution()) {
                continue;
            }
            agg.ok_count += 1;

            let either_n = relaxed
                .iter()
                .filter(|cl| matches!(cl, ExpClue::MatchesEither { .. }))
                .count();
            let pair_n = relaxed
                .iter()
                .filter(|cl| matches!(cl, ExpClue::MatchedPair { .. }))
                .count();

            agg.total_clues.push(relaxed.len() as u64);
            agg.base_verticals.push(base_v as u64);
            agg.either_counts.push(either_n as u64);
            agg.pair_counts.push(pair_n as u64);
            agg.depths.push(u64::from(dstats.clue_interaction_depth));
            agg.forked_narrow_total += u64::from(dstats.forked_narrowings);

            if either_n + pair_n > 0 {
                agg.has_any_disj += 1;
            }
            if dstats.naked_pair_hits > 0 {
                agg.pairs_hit_puzzles += 1;
            }
            if v.use_naked_pairs
                && (either_n + pair_n > 0)
                && !exp_deduce_solves(puzzle.board(), &relaxed, puzzle.solution(), false)
            {
                agg.pairs_required += 1;
            }

            for &cs in &dstats.collapse_sweeps {
                agg.total_disj_clues += 1;
                if cs != u32::MAX {
                    agg.surv_sum += u64::from(cs);
                    if cs >= 2 {
                        agg.surv_ge2 += 1;
                    }
                    if cs >= 3 {
                        agg.surv_ge3 += 1;
                    }
                    if cs >= 5 {
                        agg.surv_ge5 += 1;
                    }
                    if cs > agg.surv_max {
                        agg.surv_max = cs;
                    }
                }
            }
        }
        agg
    }

    fn print_variant_row(cfg_label: &str, v: RelaxConfig, agg: &mut VariantAgg) {
        let mut depth_sorted: Vec<u128> = agg.depths.iter().map(|&d| u128::from(d)).collect();
        depth_sorted.sort_unstable();
        let dep_p90 = percentile_u128(&depth_sorted, 90);

        agg.total_us.sort_unstable();
        let p50 = percentile_u128(&agg.total_us, 50);
        let p95 = percentile_u128(&agg.total_us, 95);

        let ge2_pct = if agg.total_disj_clues == 0 {
            0
        } else {
            (agg.surv_ge2 * 1000 + agg.total_disj_clues / 2) / agg.total_disj_clues
        };
        let ge3_pct = if agg.total_disj_clues == 0 {
            0
        } else {
            (agg.surv_ge3 * 1000 + agg.total_disj_clues / 2) / agg.total_disj_clues
        };
        let has1_pct = if agg.ok_count == 0 {
            0
        } else {
            (agg.has_any_disj * 1000 + agg.ok_count / 2) / agg.ok_count
        };

        std::println!(
            "{:<11} {:<15} {:>4} {:>5} {:>5} {:>5} {:>5} {:>4}.{:1}% {:>5} {:>5} {:>3}.{:1}% {:>3}.{:1}% {:>5} {:>5} {:>6} {:>6}",
            cfg_label,
            v.name,
            agg.ok_count,
            fmt_centi(mean_centi(&agg.total_clues)),
            fmt_centi(mean_centi(&agg.base_verticals)),
            fmt_centi(mean_centi(&agg.either_counts)),
            fmt_centi(mean_centi(&agg.pair_counts)),
            has1_pct / 10,
            has1_pct % 10,
            fmt_centi(mean_centi(&agg.depths)),
            dep_p90,
            ge2_pct / 10,
            ge2_pct % 10,
            ge3_pct / 10,
            ge3_pct % 10,
            agg.surv_max,
            agg.pairs_required,
            fmt_ms_from_us(p50),
            fmt_ms_from_us(p95),
        );

        if v.enable_matches_either || v.enable_matched_pair {
            let mean_surv_centi = if agg.total_disj_clues == 0 {
                0
            } else {
                (agg.surv_sum * 100 + agg.total_disj_clues / 2) / agg.total_disj_clues
            };
            let ge5_pct = if agg.total_disj_clues == 0 {
                0
            } else {
                (agg.surv_ge5 * 1000 + agg.total_disj_clues / 2) / agg.total_disj_clues
            };
            let fn_centi = if agg.ok_count == 0 {
                0
            } else {
                (agg.forked_narrow_total * 100 + (agg.ok_count as u64) / 2) / (agg.ok_count as u64)
            };
            std::println!(
                "    detail {:<15}: mean_collapse_swp={} | s>=5={}.{}% | forked_narrows/puz={} | pairs_hit_puz={}/200 | max_ms={}",
                v.name,
                fmt_centi(mean_surv_centi),
                ge5_pct / 10,
                ge5_pct % 10,
                fmt_centi(fn_centi),
                agg.pairs_hit_puzzles,
                fmt_ms_from_us(agg.total_us.last().copied().unwrap_or(0)),
            );
        }
    }

    const VARIANTS: [RelaxConfig; 7] = [
        RelaxConfig {
            name: "v2_base_v1",
            use_naked_pairs: false,
            enable_matches_either: false,
            enable_matched_pair: false,
            min_collapse_sweep: 1,
            max_relax_permille: 0,
        },
        RelaxConfig {
            name: "v2_base_pairs",
            use_naked_pairs: true,
            enable_matches_either: false,
            enable_matched_pair: false,
            min_collapse_sweep: 1,
            max_relax_permille: 0,
        },
        RelaxConfig {
            name: "either_v1",
            use_naked_pairs: false,
            enable_matches_either: true,
            enable_matched_pair: false,
            min_collapse_sweep: 1,
            max_relax_permille: 1000,
        },
        RelaxConfig {
            name: "either_pairs",
            use_naked_pairs: true,
            enable_matches_either: true,
            enable_matched_pair: false,
            min_collapse_sweep: 1,
            max_relax_permille: 1000,
        },
        RelaxConfig {
            name: "either_cap50_p",
            use_naked_pairs: true,
            enable_matches_either: true,
            enable_matched_pair: false,
            min_collapse_sweep: 1,
            max_relax_permille: 500,
        },
        RelaxConfig {
            name: "either_s2_pairs",
            use_naked_pairs: true,
            enable_matches_either: true,
            enable_matched_pair: false,
            min_collapse_sweep: 2,
            max_relax_permille: 1000,
        },
        RelaxConfig {
            name: "both_pairs",
            use_naked_pairs: true,
            enable_matches_either: true,
            enable_matched_pair: true,
            min_collapse_sweep: 1,
            max_relax_permille: 1000,
        },
    ];

    #[derive(Clone, Copy, Debug)]
    struct V3Spec {
        name: &'static str,
        use_bal_prune: bool,
        max_relax_permille: u32,
    }

    const V3_SPECS: [V3Spec; 6] = [
        V3Spec {
            name: "v2_shipped",
            use_bal_prune: false,
            max_relax_permille: 0,
        },
        V3Spec {
            name: "prune_bal_only",
            use_bal_prune: true,
            max_relax_permille: 0,
        },
        V3Spec {
            name: "v2_me_cap50",
            use_bal_prune: false,
            max_relax_permille: 500,
        },
        V3Spec {
            name: "v3_bal_me40",
            use_bal_prune: true,
            max_relax_permille: 400,
        },
        V3Spec {
            name: "v3_bal_me50",
            use_bal_prune: true,
            max_relax_permille: 500,
        },
        V3Spec {
            name: "v3_bal_me60",
            use_bal_prune: true,
            max_relax_permille: 600,
        },
    ];

    /// Normalized Shannon entropy across `k_kinds` relational buckets (4 for
    /// baseline, 5 when `MatchesEither` is active), in milli-units (`0..=1000`).
    fn normalized_entropy_k_milli(counts: &[u32]) -> u32 {
        let total: u64 = counts.iter().map(|&c| u64::from(c)).sum();
        if total == 0 || counts.len() < 2 {
            return 0;
        }
        let mut weighted_log_sum = 0u128;
        for &c in counts {
            if c > 0 {
                weighted_log_sum += u128::from(c) * u128::from(log2_micro(u64::from(c)));
            }
        }
        let mean_log = weighted_log_sum / u128::from(total);
        let h_bits_micro = u128::from(log2_micro(total)).saturating_sub(mean_log);
        let denom = u128::from(log2_micro(counts.len() as u64)).max(1);
        let h_milli = (h_bits_micro * 1000 + denom / 2) / denom;
        u32::try_from(h_milli).unwrap_or(1000).min(1000)
    }

    struct V3Agg {
        ok: usize,
        total_clues: Vec<u64>,
        rel_clues: Vec<u64>,
        depths: Vec<u64>,
        entropy_milli: Vec<u64>,
        max_share_permille: Vec<u64>,
        total_us: Vec<u128>,
        kind_totals: [u64; 5], // [V, ME, N, D, B]
        col50: usize,
        miss_any: usize,
        has_me: usize,
        surv_total: u64,
        surv_ge2: u64,
        surv_ge3: u64,
        surv_sum: u64,
        forked_narrows: u64,
    }

    impl V3Agg {
        fn new() -> Self {
            Self {
                ok: 0,
                total_clues: Vec::with_capacity(CORPUS_SEEDS),
                rel_clues: Vec::with_capacity(CORPUS_SEEDS),
                depths: Vec::with_capacity(CORPUS_SEEDS),
                entropy_milli: Vec::with_capacity(CORPUS_SEEDS),
                max_share_permille: Vec::with_capacity(CORPUS_SEEDS),
                total_us: Vec::with_capacity(CORPUS_SEEDS),
                kind_totals: [0u64; 5],
                col50: 0,
                miss_any: 0,
                has_me: 0,
                surv_total: 0,
                surv_ge2: 0,
                surv_ge3: 0,
                surv_sum: 0,
                forked_narrows: 0,
            }
        }

        fn record(&mut self, clues: &[ExpClue], dstats: &ExpDeduceStats, me_enabled: bool) {
            self.ok += 1;
            let mut kc = [0u32; 5]; // [V, ME, N, D, B]
            for &cl in clues {
                let slot = match cl {
                    ExpClue::Base(Clue::Vertical(..)) => Some(0usize),
                    ExpClue::MatchesEither { .. } | ExpClue::Base(Clue::Either { .. }) => Some(1),
                    ExpClue::Base(Clue::Near(..)) => Some(2),
                    ExpClue::Base(Clue::Directional { .. }) => Some(3),
                    ExpClue::Base(Clue::Between { .. }) => Some(4),
                    ExpClue::Base(Clue::Open { .. }) | ExpClue::MatchedPair { .. } => None,
                };
                if let Some(s) = slot {
                    if let Some(v) = kc.get_mut(s) {
                        *v += 1;
                    }
                    if let Some(tot) = self.kind_totals.get_mut(s) {
                        *tot += 1;
                    }
                }
            }
            let rel: u32 = kc.iter().sum();
            self.total_clues.push(clues.len() as u64);
            self.rel_clues.push(u64::from(rel));
            self.depths.push(u64::from(dstats.clue_interaction_depth));
            self.forked_narrows += u64::from(dstats.forked_narrowings);

            if kc.get(1).copied().unwrap_or(0) > 0 {
                self.has_me += 1;
            }
            let active_slice: &[u32] = if me_enabled {
                &kc[..]
            } else {
                &[kc[0], kc[2], kc[3], kc[4]]
            };
            let h = normalized_entropy_k_milli(active_slice);
            let peak = active_slice.iter().copied().max().unwrap_or(0);
            let max_sh = if rel == 0 {
                0
            } else {
                peak.saturating_mul(1000) / rel
            };
            self.entropy_milli.push(u64::from(h));
            self.max_share_permille.push(u64::from(max_sh));
            if rel >= 4 && max_sh > 500 {
                self.col50 += 1;
            }
            let min_rel_for_miss = u32::try_from(active_slice.len()).unwrap_or(4);
            if rel >= min_rel_for_miss && active_slice.contains(&0) {
                self.miss_any += 1;
            }

            for &cs in &dstats.collapse_sweeps {
                self.surv_total += 1;
                if cs != u32::MAX {
                    self.surv_sum += u64::from(cs);
                    if cs >= 2 {
                        self.surv_ge2 += 1;
                    }
                    if cs >= 3 {
                        self.surv_ge3 += 1;
                    }
                }
            }
        }
    }

    fn eval_v3_spec(c: u8, p: u8, open: u8, spec: V3Spec) -> V3Agg {
        let relax_cfg = RelaxConfig {
            name: spec.name,
            use_naked_pairs: false,
            enable_matches_either: spec.max_relax_permille > 0,
            enable_matched_pair: false,
            min_collapse_sweep: 1,
            max_relax_permille: spec.max_relax_permille,
        };
        let mut agg = V3Agg::new();

        for idx in 0..CORPUS_SEEDS {
            let seed = corpus_seed(idx);
            let Ok(params) = Params::new(c, p, open, seed) else {
                continue;
            };
            let t0 = Instant::now();
            let puzzle_opt = if spec.use_bal_prune {
                generate_prune_bal_kind(&params)
            } else {
                generate(&params).ok()
            };
            let Some(puzzle) = puzzle_opt else {
                continue;
            };
            let clues = relax_clues(
                puzzle.board(),
                puzzle.clues(),
                puzzle.solution(),
                seed,
                relax_cfg,
            );
            agg.total_us.push(t0.elapsed().as_micros());

            let (st, dstats) = exp_deduce_with_stats(puzzle.board(), &clues, false);
            if st.matches_grid(puzzle.solution()) {
                agg.record(&clues, &dstats, spec.max_relax_permille > 0);
            }
        }
        agg
    }

    fn print_v3_row(cfg_label: &str, spec: V3Spec, agg: &mut V3Agg) {
        agg.total_us.sort_unstable();
        let p50 = percentile_u128(&agg.total_us, 50);
        let p95 = percentile_u128(&agg.total_us, 95);
        let max_us = agg.total_us.last().copied().unwrap_or(0);

        let rel_tot: u64 = agg.kind_totals.iter().sum();
        let pct_tenths = |idx: usize| -> u64 {
            let val = agg.kind_totals.get(idx).copied().unwrap_or(0);
            if rel_tot == 0 {
                0
            } else {
                (val * 1000 + rel_tot / 2) / rel_tot
            }
        };
        let (v_t, me_t, n_t, d_t, b_t) = (
            pct_tenths(0),
            pct_tenths(1),
            pct_tenths(2),
            pct_tenths(3),
            pct_tenths(4),
        );
        let h_milli = mean_centi(&agg.entropy_milli) / 100;
        let max_k = mean_centi(&agg.max_share_permille) / 100;
        let ge2_t = if agg.surv_total == 0 {
            0
        } else {
            (agg.surv_ge2 * 1000 + agg.surv_total / 2) / agg.surv_total
        };
        let ge3_t = if agg.surv_total == 0 {
            0
        } else {
            (agg.surv_ge3 * 1000 + agg.surv_total / 2) / agg.surv_total
        };
        let mean_swp = if agg.surv_total == 0 {
            0
        } else {
            (agg.surv_sum * 100 + agg.surv_total / 2) / agg.surv_total
        };

        std::println!(
            "{:<10} {:<14} {:>3} {:>5} {:>4}.{:1}/{:>4}.{:1}/{:>4}.{:1}/{:>4}.{:1}/{:>4}.{:1} 0.{:03} {:>2}.{:1}% {:>3} {:>3} {:>3} {:>5} {:>3}.{:1}% {:>3}.{:1}% {:>5} {:>5} {:>5} {:>5}",
            cfg_label,
            spec.name,
            agg.ok,
            fmt_centi(mean_centi(&agg.total_clues)),
            v_t / 10,
            v_t % 10,
            me_t / 10,
            me_t % 10,
            n_t / 10,
            n_t % 10,
            d_t / 10,
            d_t % 10,
            b_t / 10,
            b_t % 10,
            h_milli,
            max_k / 10,
            max_k % 10,
            agg.col50,
            agg.miss_any,
            agg.has_me,
            fmt_centi(mean_centi(&agg.depths)),
            ge2_t / 10,
            ge2_t % 10,
            ge3_t / 10,
            ge3_t % 10,
            fmt_centi(mean_swp),
            fmt_ms_from_us(p50),
            fmt_ms_from_us(p95),
            fmt_ms_from_us(max_us),
        );
    }

    fn run_open_headroom_check() {
        std::println!("=== OPEN-CLUE HEADROOM (cap+0..cap+4, 50 SEEDS, v3_bal_me50) ===");
        let relax_cfg = RelaxConfig {
            name: "v3_bal_me50",
            use_naked_pairs: false,
            enable_matches_either: true,
            enable_matched_pair: false,
            min_collapse_sweep: 1,
            max_relax_permille: 500,
        };
        for &(c, p) in &[(4u8, 5u8), (5, 6), (6, 6), (6, 8), (8, 8)] {
            let cap = recommended_open_cap(c, p);
            for extra in [0u8, 2, 4] {
                let open = cap.saturating_add(extra);
                let mut ok = 0usize;
                for idx in 0..50 {
                    let seed = corpus_seed(idx);
                    let Ok(params) = Params::new(c, p, open, seed) else {
                        continue;
                    };
                    let Some(puzzle) = generate_prune_bal_kind(&params) else {
                        continue;
                    };
                    let clues = relax_clues(
                        puzzle.board(),
                        puzzle.clues(),
                        puzzle.solution(),
                        seed,
                        relax_cfg,
                    );
                    if exp_deduce_solves(puzzle.board(), &clues, puzzle.solution(), false) {
                        ok += 1;
                    }
                }
                std::println!("HEADROOM {c}x{p} open={open:2} (cap+{extra}): {ok}/50");
            }
        }
    }

    /// Combined `v3` candidate validation (`prune_bal_kind` + pure-v1
    /// `MatchesEither` at 40%/50%/60% cap) across all 12 configs x 200 seeds
    /// plus `open_cap` headroom.
    #[test]
    #[ignore = "research harness (#163 Option A): run in --release with --ignored --nocapture --test-threads=1"]
    fn report_v3_combined_200_seeds() {
        let configs: [(u8, u8, u8); 12] = [
            (3, 4, 0),
            (3, 4, recommended_open_cap(3, 4)),
            (4, 5, 0),
            (4, 5, recommended_open_cap(4, 5)),
            (5, 6, 0),
            (5, 6, recommended_open_cap(5, 6)),
            (6, 6, 0),
            (6, 6, recommended_open_cap(6, 6)),
            (6, 8, 0),
            (6, 8, recommended_open_cap(6, 8)),
            (8, 8, 0),
            (8, 8, recommended_open_cap(8, 8)),
        ];

        std::println!("=== ISSUE #163 OPTION A: COMBINED v3 CANDIDATE (prune_bal_kind + MatchesEither v1, 200 SEEDS) ===");
        std::println!(
            "{:<10} {:<14} {:>3} {:>5} {:<34} {:>5} {:>5} {:>3} {:>4} {:>3} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5}",
            "config", "variant", "ok", "clues", "V%   / ME%  / N%   / D%   / B%",
            "H", "maxK", "c50", "miss", "hME", "dep", "s>=2", "s>=3", "mswp", "p50", "p95", "max",
        );

        for &(c, p, open) in &configs {
            let cfg_label = format!("{c}x{p} o={open}");
            for spec in V3_SPECS {
                let mut agg = eval_v3_spec(c, p, open, spec);
                print_v3_row(&cfg_label, spec, &mut agg);
            }
            std::println!();
        }
        run_open_headroom_check();
    }

    #[test]
    #[ignore = "research harness (#163): run in --release with --ignored --nocapture --test-threads=1"]
    fn report_disjunctive_relaxation_200_seeds() {
        let configs: [(u8, u8, u8); 12] = [
            (3, 4, 0),
            (3, 4, recommended_open_cap(3, 4)),
            (4, 5, 0),
            (4, 5, recommended_open_cap(4, 5)),
            (5, 6, 0),
            (5, 6, recommended_open_cap(5, 6)),
            (6, 6, 0),
            (6, 6, recommended_open_cap(6, 6)),
            (6, 8, 0),
            (6, 8, recommended_open_cap(6, 8)),
            (8, 8, 0),
            (8, 8, recommended_open_cap(8, 8)),
        ];

        std::println!("=== ISSUE #163: DISJUNCTIVE CLUE RELAXATION & NAKED PAIRS (200 SEEDS) ===");
        std::println!(
            "{:<11} {:<15} {:>4} {:>5} {:>5} {:>5} {:>5} {:>6} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6} {:>6}",
            "config", "variant", "ok", "clues", "V_in", "ME", "MP", "has>=1",
            "dep", "d_p90", "s>=2%", "s>=3%", "s_max", "p_req", "p50ms", "p95ms",
        );

        for &(c, p, open) in &configs {
            let mut base_puzzles = Vec::with_capacity(CORPUS_SEEDS);
            let mut base_gen_us = Vec::with_capacity(CORPUS_SEEDS);
            for idx in 0..CORPUS_SEEDS {
                let seed = corpus_seed(idx);
                let Ok(params) = Params::new(c, p, open, seed) else {
                    continue;
                };
                let t0 = Instant::now();
                let Ok(puzzle) = generate(&params) else {
                    continue;
                };
                base_gen_us.push(t0.elapsed().as_micros());
                base_puzzles.push((seed, puzzle));
            }

            let cfg_label = format!("{c}x{p} o={open}");
            for v in VARIANTS {
                let mut agg = eval_variant_on_config(&base_puzzles, &base_gen_us, v);
                print_variant_row(&cfg_label, v, &mut agg);
            }
            std::println!();
        }
    }
}
