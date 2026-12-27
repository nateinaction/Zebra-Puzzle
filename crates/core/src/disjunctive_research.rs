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
            let Some(puzzle) = generate_prune_bal_kind(&params) else {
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

    // -----------------------------------------------------------------------
    // Option 1 (1-step shaving / refutation) vs Option 2 (initial-pool Either)
    // Pareto experiment for issue #163.
    // -----------------------------------------------------------------------

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum ShaveMode {
        /// Pure local GAC (`deduce`).
        Gac,
        /// GAC + refutation testing on the 2 branches of live `Either` clues.
        EitherOnly { max_sweeps: u32 },
        /// GAC + `Either` branch refutation + any 2-candidate tile refutation.
        Bivalue { max_sweeps: u32 },
    }

    #[derive(Clone, Debug, Default)]
    struct ShaveSolveStats {
        solved: bool,
        gac_solved: bool,
        /// Unsolved non-given cells remaining when pure GAC first stalled.
        gac_remaining_cells: u32,
        total_cells: u32,
        either_shaves: u32,
        bival_shaves: u32,
        total_hop_sweeps: u32,
        max_hop_sweeps: u32,
    }

    /// Runs production GAC on `state` and returns `(contradiction, sweeps)`.
    fn gac_run(
        state: crate::deduce::Candidates,
        clues: &[Clue],
    ) -> (crate::deduce::Candidates, bool, u32) {
        let (next, metrics) = crate::deduce::narrow_with_stats(state, clues);
        let contra = next.is_contradiction();
        (next, contra, metrics.sweeps)
    }

    /// Enforces `pos(a) == pos(b)` on `state`.
    fn enforce_same_pos(state: &mut crate::deduce::Candidates, a: Tile, b: Tile) {
        let _ = crate::deduce::filter_clue(state, Clue::Vertical(a, b));
    }

    fn count_unsolved_cells(state: &crate::deduce::Candidates, board: Board) -> u32 {
        let mut rem = 0u32;
        for c in 0..board.categories() {
            for idx in 0..board.positions() {
                if state
                    .mask(Tile {
                        category: c,
                        index: idx,
                    })
                    .count_ones()
                    != 1
                {
                    rem += 1;
                }
            }
        }
        rem
    }

    #[allow(clippy::too_many_lines, reason = "research harness helper")]
    fn solve_with_shaving(
        board: Board,
        clues: &[Clue],
        mode: ShaveMode,
    ) -> (crate::deduce::Candidates, ShaveSolveStats) {
        let total_cells = u32::from(board.categories()) * u32::from(board.positions());
        let mut state = crate::deduce::deduce(board, clues);
        let mut out = ShaveSolveStats {
            total_cells,
            ..ShaveSolveStats::default()
        };
        if state.is_contradiction() {
            return (state, out);
        }
        let rem = count_unsolved_cells(&state, board);
        out.gac_remaining_cells = rem;
        if rem == 0 {
            out.solved = true;
            out.gac_solved = true;
            return (state, out);
        }
        let max_sweeps = match mode {
            ShaveMode::Gac => return (state, out),
            ShaveMode::EitherOnly { max_sweeps } | ShaveMode::Bivalue { max_sweeps } => max_sweeps,
        };

        for _ in 0..64 {
            if count_unsolved_cells(&state, board) == 0 {
                out.solved = true;
                return (state, out);
            }
            let mut progress = false;

            // Phase 1: test branches of every live `Clue::Either`.
            for &clue in clues {
                let Clue::Either {
                    tile,
                    first,
                    second,
                } = clue
                else {
                    continue;
                };
                let ma = state.mask(tile);
                let mb = state.mask(first);
                let mc = state.mask(second);
                let live1 = (ma & mb) != 0;
                let live2 = (ma & mc) != 0;
                if !live1 || !live2 {
                    continue;
                }

                // Test branch 1 (`tile == first`); if refuted within `max_sweeps`, enforce `tile == second`.
                let mut t1 = state.clone();
                enforce_same_pos(&mut t1, tile, first);
                let (contra1, hops1) = if t1.is_contradiction() {
                    (true, 1)
                } else {
                    let (_, c, s) = gac_run(t1, clues);
                    (c && s <= max_sweeps, s)
                };
                if contra1 {
                    enforce_same_pos(&mut state, tile, second);
                    let (next, c_after, _) = gac_run(state, clues);
                    state = next;
                    out.either_shaves += 1;
                    out.total_hop_sweeps += hops1;
                    out.max_hop_sweeps = out.max_hop_sweeps.max(hops1);
                    if c_after {
                        return (state, out);
                    }
                    progress = true;
                    break;
                }

                // Test branch 2 (`tile == second`); if refuted within `max_sweeps`, enforce `tile == first`.
                let mut t2 = state.clone();
                enforce_same_pos(&mut t2, tile, second);
                let (contra2, hops2) = if t2.is_contradiction() {
                    (true, 1)
                } else {
                    let (_, c, s) = gac_run(t2, clues);
                    (c && s <= max_sweeps, s)
                };
                if contra2 {
                    enforce_same_pos(&mut state, tile, first);
                    let (next, c_after, _) = gac_run(state, clues);
                    state = next;
                    out.either_shaves += 1;
                    out.total_hop_sweeps += hops2;
                    out.max_hop_sweeps = out.max_hop_sweeps.max(hops2);
                    if c_after {
                        return (state, out);
                    }
                    progress = true;
                    break;
                }
            }

            if progress {
                continue;
            }

            // Phase 2 (Bivalue mode only): test tiles with exactly 2 candidate positions.
            if matches!(mode, ShaveMode::Bivalue { .. }) {
                'bival: for c in 0..board.categories() {
                    for idx in 0..board.positions() {
                        let tile = Tile {
                            category: c,
                            index: idx,
                        };
                        let m = state.mask(tile);
                        if m.count_ones() != 2 {
                            continue;
                        }
                        let p1 = u8::try_from(m.trailing_zeros()).unwrap_or(0);
                        let p2 = u8::try_from((m & !(1u16 << p1)).trailing_zeros()).unwrap_or(0);
                        for (try_p, keep_p) in [(p1, p2), (p2, p1)] {
                            let mut trial = state.clone();
                            trial.set_tile_at(tile, try_p);
                            let (contra, hops) = if trial.is_contradiction() {
                                (true, 1)
                            } else {
                                let (_, c, s) = gac_run(trial, clues);
                                (c && s <= max_sweeps, s)
                            };
                            if contra {
                                state.set_tile_at(tile, keep_p);
                                let (next, c_after, _) = gac_run(state, clues);
                                state = next;
                                out.bival_shaves += 1;
                                out.total_hop_sweeps += hops;
                                out.max_hop_sweeps = out.max_hop_sweeps.max(hops);
                                if c_after {
                                    return (state, out);
                                }
                                progress = true;
                                break 'bival;
                            }
                        }
                    }
                }
            }

            if !progress {
                break;
            }
        }
        out.solved = !state.is_contradiction() && count_unsolved_cells(&state, board) == 0;
        (state, out)
    }

    fn matches_solution(state: &crate::deduce::Candidates, solution: &Grid) -> bool {
        solution.cells().iter().enumerate().all(|(c, row)| {
            row.iter().enumerate().all(|(p, &idx)| {
                let tile = Tile {
                    category: u8::try_from(c).unwrap_or(0),
                    index: idx,
                };
                state.mask(tile) == (1u16 << p)
            })
        })
    }

    fn clue_kind_slot(clue: Clue) -> Option<usize> {
        match clue {
            Clue::Vertical(..) => Some(0),
            Clue::Either { .. } => Some(1),
            Clue::Near(..) => Some(2),
            Clue::Directional { .. } => Some(3),
            Clue::Between { .. } => Some(4),
            Clue::Open { .. } => None,
        }
    }

    /// Generates a pool of true `Clue::Either` clues for `solution` (capped to
    /// keep pool size bounded on larger boards).
    fn sample_true_either_clues(board: Board, solution: &Grid, rng: &mut ExpRng) -> Vec<Clue> {
        let cats = usize::from(board.categories());
        let pos = usize::from(board.positions());
        let mut out = Vec::new();
        for p in 0..pos {
            for c1 in 0..cats {
                let Some(a_idx) = solution.cells().get(c1).and_then(|r| r.get(p)).copied() else {
                    continue;
                };
                let a = Tile {
                    category: u8::try_from(c1).unwrap_or(0),
                    index: a_idx,
                };
                for c2 in 0..cats {
                    if c2 == c1 {
                        continue;
                    }
                    let Some(b_idx) = solution.cells().get(c2).and_then(|r| r.get(p)).copied()
                    else {
                        continue;
                    };
                    let b = Tile {
                        category: u8::try_from(c2).unwrap_or(0),
                        index: b_idx,
                    };
                    // Pick 1 random decoy per ordered `(a, b)` pair so the Either
                    // bucket stays comparable in size to Vertical/Near/Directional.
                    let mut decoy_idx = u8::try_from(rng.below(pos - 1)).unwrap_or(0);
                    if decoy_idx >= b_idx {
                        decoy_idx += 1;
                    }
                    let decoy = Tile {
                        category: b.category,
                        index: decoy_idx,
                    };
                    let clue = if rng.coin() {
                        Clue::Either {
                            tile: a,
                            first: b,
                            second: decoy,
                        }
                    } else {
                        Clue::Either {
                            tile: a,
                            first: decoy,
                            second: b,
                        }
                    };
                    out.push(clue);
                }
            }
        }
        rng.shuffle(&mut out);
        out
    }

    /// Builds a 5-bucket round-robin pool containing `Either` alongside the
    /// 4 classic relational clue kinds.
    fn build_pool_with_either(board: Board, solution: &Grid, rng: &mut ExpRng) -> Vec<Clue> {
        let base = crate::generate::true_clues(board, solution);
        let mut buckets: [Vec<Clue>; 5] = Default::default();
        for c in base {
            if let Some(slot) = clue_kind_slot(c) {
                buckets[slot].push(c);
            }
        }
        for b in &mut buckets {
            rng.shuffle(b);
        }
        buckets[1] = sample_true_either_clues(board, solution, rng);

        // Balanced weights: [V=1, Either=2, Near=2, Dir=2, Between=1]
        let weights = [1usize, 2, 2, 2, 1];
        let mut cursors = [0usize; 5];
        let total: usize = buckets.iter().map(Vec::len).sum();
        let mut pool = Vec::with_capacity(total);
        while pool.len() < total {
            let mut progressed = false;
            for s in 0..5 {
                let take = weights[s];
                for _ in 0..take {
                    if let Some(&c) = buckets[s].get(cursors[s]) {
                        pool.push(c);
                        cursors[s] += 1;
                        progressed = true;
                    }
                }
            }
            if !progressed {
                break;
            }
        }
        pool
    }

    /// Kind-balanced prune under an arbitrary `ShaveMode` solver.
    fn prune_bal_kind_mode(
        board: Board,
        clues: &mut Vec<Clue>,
        solution: &Grid,
        rng: &mut ExpRng,
        mode: ShaveMode,
    ) {
        let mut counts = [0usize; 5];
        for &c in clues.iter() {
            if let Some(s) = clue_kind_slot(c) {
                counts[s] += 1;
            }
        }
        let mut remaining: Vec<usize> = clues
            .iter()
            .enumerate()
            .filter_map(|(i, c)| (!matches!(c, Clue::Open { .. })).then_some(i))
            .collect();
        rng.shuffle(&mut remaining);

        let mut kept = vec![true; clues.len()];
        let mut trial = Vec::with_capacity(clues.len());
        while !remaining.is_empty() {
            // Pick the clue whose kind currently has the largest count (ties broken by shuffled order).
            let mut best_pos = 0usize;
            let mut best_cnt = 0usize;
            for (pos_i, &idx) in remaining.iter().enumerate() {
                let cnt = clues
                    .get(idx)
                    .and_then(|&c| clue_kind_slot(c))
                    .map_or(0, |s| counts[s]);
                if cnt > best_cnt {
                    best_cnt = cnt;
                    best_pos = pos_i;
                }
            }
            let idx = remaining.swap_remove(best_pos);
            kept[idx] = false;
            trial.clear();
            for (i, &c) in clues.iter().enumerate() {
                if kept[i] {
                    trial.push(c);
                }
            }
            let (st, _) = solve_with_shaving(board, &trial, mode);
            if matches_solution(&st, solution) {
                if let Some(s) = clues.get(idx).and_then(|&c| clue_kind_slot(c)) {
                    counts[s] = counts[s].saturating_sub(1);
                }
            } else {
                kept[idx] = true;
            }
        }
        let mut out = Vec::with_capacity(clues.len());
        for (i, &c) in clues.iter().enumerate() {
            if kept[i] {
                out.push(c);
            }
        }
        *clues = out;
    }

    /// Relaxes `Vertical` clues to `Either` under `mode`. When `prefer_stuck`
    /// is true, tries decoys that make pure GAC stall FIRST (forcing real
    /// branching deduction!) before falling back to any valid relaxation.
    #[allow(clippy::too_many_lines, reason = "research harness helper")]
    fn relax_vertical_to_either_mode(
        board: Board,
        clues: &mut [Clue],
        solution: &Grid,
        rng: &mut ExpRng,
        mode: ShaveMode,
        max_relax_permille: u32,
        prefer_stuck: bool,
    ) {
        let mut v_indices: Vec<usize> = clues
            .iter()
            .enumerate()
            .filter_map(|(i, c)| matches!(c, Clue::Vertical(..)).then_some(i))
            .collect();
        if v_indices.is_empty() {
            return;
        }
        let mut budget = if max_relax_permille >= 1000 {
            v_indices.len()
        } else {
            (v_indices.len() * usize::try_from(max_relax_permille).unwrap_or(0)).div_ceil(1000)
        };
        rng.shuffle(&mut v_indices);

        let open_only: Vec<Clue> = clues
            .iter()
            .copied()
            .filter(|c| matches!(c, Clue::Open { .. }))
            .collect();
        let open_state = crate::deduce::deduce(board, &open_only);
        let pos = board.positions();
        let mut candidates = Vec::with_capacity(usize::from(pos) * 2);

        for idx in v_indices {
            if budget == 0 {
                break;
            }
            let Some(Clue::Vertical(a, b)) = clues.get(idx).copied() else {
                continue;
            };
            candidates.clear();
            for decoy_idx in 0..pos {
                if decoy_idx != b.index {
                    let decoy = Tile {
                        category: b.category,
                        index: decoy_idx,
                    };
                    let c = if rng.coin() {
                        Clue::Either {
                            tile: a,
                            first: b,
                            second: decoy,
                        }
                    } else {
                        Clue::Either {
                            tile: a,
                            first: decoy,
                            second: b,
                        }
                    };
                    if (open_state.mask(a) & open_state.mask(b)) != 0
                        && (open_state.mask(a) & open_state.mask(decoy)) != 0
                    {
                        candidates.push(c);
                    }
                }
                if decoy_idx != a.index {
                    let decoy = Tile {
                        category: a.category,
                        index: decoy_idx,
                    };
                    let c = if rng.coin() {
                        Clue::Either {
                            tile: b,
                            first: a,
                            second: decoy,
                        }
                    } else {
                        Clue::Either {
                            tile: b,
                            first: decoy,
                            second: a,
                        }
                    };
                    if (open_state.mask(b) & open_state.mask(a)) != 0
                        && (open_state.mask(b) & open_state.mask(decoy)) != 0
                    {
                        candidates.push(c);
                    }
                }
            }
            rng.shuffle(&mut candidates);

            let orig = Clue::Vertical(a, b);
            let mut fallback: Option<Clue> = None;
            let mut chosen: Option<Clue> = None;
            for &cand in &candidates {
                clues[idx] = cand;
                let (st, stats) = solve_with_shaving(board, clues, mode);
                if matches_solution(&st, solution) {
                    if prefer_stuck && !stats.gac_solved {
                        chosen = Some(cand);
                        break;
                    }
                    if fallback.is_none() {
                        fallback = Some(cand);
                        if !prefer_stuck {
                            chosen = fallback;
                            break;
                        }
                    }
                }
            }
            if let Some(c) = chosen.or(fallback) {
                clues[idx] = c;
                budget -= 1;
            } else {
                clues[idx] = orig;
            }
        }
    }

    #[derive(Clone, Copy, Debug)]
    struct OptSpec {
        name: &'static str,
        pool_has_either: bool,
        solver: ShaveMode,
        relax_permille: u32,
        prefer_stuck: bool,
        re_prune_after_relax: bool,
    }

    fn build_opt_puzzle(
        board: Board,
        solution: &Grid,
        base_clues: &[Clue],
        seed: [u8; 32],
        spec: OptSpec,
    ) -> Option<Vec<Clue>> {
        let mut rng = ExpRng::seeded(derive_seed(seed, 0x163B_0001));
        let mut clues: Vec<Clue> = if spec.pool_has_either {
            let open_clues: Vec<Clue> = base_clues
                .iter()
                .copied()
                .filter(|c| matches!(c, Clue::Open { .. }))
                .collect();
            let pool = build_pool_with_either(board, solution, &mut rng);
            let mut grown = open_clues;
            let mut state = crate::deduce::deduce(board, &grown);
            let mut cursor = 0usize;
            while count_unsolved_cells(&state, board) > 0 && cursor < pool.len() {
                // Grow in small batches under fast GAC until solvable.
                let batch = (usize::from(board.positions()) / 2).max(1);
                let mut added = 0;
                while added < batch && cursor < pool.len() {
                    let c = pool[cursor];
                    cursor += 1;
                    let mut next = state.clone();
                    if crate::deduce::filter_clue(&mut next, c) {
                        grown.push(c);
                        state = crate::deduce::narrow(next, &grown);
                        added += 1;
                    }
                }
                if added == 0 {
                    // Fallback: append remaining clues until GAC solves.
                    while cursor < pool.len() && count_unsolved_cells(&state, board) > 0 {
                        let c = pool[cursor];
                        cursor += 1;
                        grown.push(c);
                        state = crate::deduce::narrow(state, &grown);
                    }
                    break;
                }
            }
            if !matches_solution(&state, solution) {
                return None;
            }
            prune_bal_kind_mode(board, &mut grown, solution, &mut rng, spec.solver);
            grown
        } else {
            // Start from base v3 puzzle (which already ran prune_bal_kind + 50% Either under GAC);
            // rebuild cleanly from its base solution? Actually even simpler: run relax + re-prune
            // directly on a freshly grown base v3 puzzle!
            let mut c = base_clues.to_vec();
            if spec.solver != ShaveMode::Gac {
                prune_bal_kind_mode(board, &mut c, solution, &mut rng, spec.solver);
            }
            c
        };

        if spec.relax_permille > 0 {
            relax_vertical_to_either_mode(
                board,
                &mut clues,
                solution,
                &mut rng,
                spec.solver,
                spec.relax_permille,
                spec.prefer_stuck,
            );
            if spec.re_prune_after_relax {
                prune_bal_kind_mode(board, &mut clues, solution, &mut rng, spec.solver);
            }
        }
        let (st, _) = solve_with_shaving(board, &clues, spec.solver);
        matches_solution(&st, solution).then_some(clues)
    }

    /// Option 1 (shaving / 1-step contradiction) vs Option 2 (initial-pool
    /// `Either`) Pareto experiment across small and large boards (100 seeds).
    #[test]
    #[ignore = "research harness (#163 Option 1 vs Option 2): run in --release with --ignored --nocapture --test-threads=1"]
    #[allow(clippy::too_many_lines, reason = "research report formatting")]
    fn report_option1_option2_pareto() {
        const SEEDS: usize = 100;
        let configs: [(u8, u8, u8); 8] = [
            (3, 4, 0),
            (3, 4, recommended_open_cap(3, 4)),
            (4, 4, 0),
            (4, 4, recommended_open_cap(4, 4)),
            (4, 5, 0),
            (4, 5, recommended_open_cap(4, 5)),
            (6, 6, 0),
            (6, 6, recommended_open_cap(6, 6)),
        ];
        let specs: [OptSpec; 6] = [
            OptSpec {
                name: "v3_shipped",
                pool_has_either: false,
                solver: ShaveMode::Gac,
                relax_permille: 0,
                prefer_stuck: false,
                re_prune_after_relax: false,
            },
            OptSpec {
                name: "opt2_pool_gac",
                pool_has_either: true,
                solver: ShaveMode::Gac,
                relax_permille: 0,
                prefer_stuck: false,
                re_prune_after_relax: false,
            },
            OptSpec {
                name: "opt1_es_h2",
                pool_has_either: false,
                solver: ShaveMode::EitherOnly { max_sweeps: 2 },
                relax_permille: 1000,
                prefer_stuck: true,
                re_prune_after_relax: true,
            },
            OptSpec {
                name: "opt1_es_h3",
                pool_has_either: false,
                solver: ShaveMode::EitherOnly { max_sweeps: 3 },
                relax_permille: 1000,
                prefer_stuck: true,
                re_prune_after_relax: true,
            },
            OptSpec {
                name: "opt12_pool_es3",
                pool_has_either: true,
                solver: ShaveMode::EitherOnly { max_sweeps: 3 },
                relax_permille: 1000,
                prefer_stuck: true,
                re_prune_after_relax: true,
            },
            OptSpec {
                name: "opt12_bival_h2",
                pool_has_either: true,
                solver: ShaveMode::Bivalue { max_sweeps: 2 },
                relax_permille: 1000,
                prefer_stuck: true,
                re_prune_after_relax: true,
            },
        ];

        std::println!(
            "=== ISSUE #163: OPTION 1 (SHAVING) vs OPTION 2 (POOL EITHER) PARETO (100 SEEDS) ==="
        );
        std::println!(
            "{:<10} {:<15} {:>3} {:>5} {:>5} {:>5} {:>6} {:>6} {:>6} {:>6} {:>5} {:>6} {:>6}",
            "config",
            "variant",
            "ok",
            "clues",
            "E%",
            "H",
            "stuck%",
            "rem%",
            "eShv",
            "bShv",
            "hop",
            "p50ms",
            "p95ms",
        );

        let mut samples_3x4: Vec<(usize, &'static str, Vec<Clue>, ShaveSolveStats)> = Vec::new();

        for &(c, p, open) in &configs {
            let cfg_label = format!("{c}x{p} o={open}");
            let mut bases = Vec::with_capacity(SEEDS);
            let mut base_us = Vec::with_capacity(SEEDS);
            for idx in 0..SEEDS {
                let seed = corpus_seed(idx);
                let Ok(params) = Params::new(c, p, open, seed) else {
                    continue;
                };
                let t0 = Instant::now();
                let Ok(puzzle) = generate(&params) else {
                    continue;
                };
                base_us.push(t0.elapsed().as_micros());
                bases.push((idx, seed, puzzle));
            }

            for spec in specs {
                let mut ok = 0u64;
                let mut clue_sum = 0u64;
                let mut rel_sum = 0u64;
                let mut either_sum = 0u64;
                let mut h_sum = 0u64;
                let mut stuck_cnt = 0u64;
                let mut rem_permille_sum = 0u64;
                let mut eshv_sum = 0u64;
                let mut bshv_sum = 0u64;
                let mut hop_sum = 0u64;
                let mut total_shaves = 0u64;
                let mut times = Vec::with_capacity(SEEDS);

                for ((idx, seed, puzzle), &b_us) in bases.iter().zip(&base_us) {
                    let t0 = Instant::now();
                    let clues_opt = if spec.name == "v3_shipped" {
                        Some(puzzle.clues().to_vec())
                    } else {
                        build_opt_puzzle(
                            puzzle.board(),
                            puzzle.solution(),
                            puzzle.clues(),
                            *seed,
                            spec,
                        )
                    };
                    let elapsed = if spec.name == "v3_shipped" {
                        b_us
                    } else if spec.pool_has_either {
                        t0.elapsed().as_micros()
                    } else {
                        b_us.saturating_add(t0.elapsed().as_micros())
                    };
                    let Some(clues) = clues_opt else { continue };
                    let (st, stats) = solve_with_shaving(puzzle.board(), &clues, spec.solver);
                    if !matches_solution(&st, puzzle.solution()) {
                        continue;
                    }
                    ok += 1;
                    times.push(elapsed);
                    clue_sum += u64::try_from(clues.len()).unwrap_or(0);
                    let mut kc = [0u64; 5];
                    let mut rel = 0u64;
                    for &cl in &clues {
                        if let Some(s) = clue_kind_slot(cl) {
                            kc[s] += 1;
                            rel += 1;
                        }
                    }
                    rel_sum += rel;
                    either_sum += kc[1];
                    if rel > 0 {
                        let log_rel = log2_micro(rel);
                        let mut h_micro = 0u64;
                        for &k in &kc {
                            if k > 0 {
                                h_micro += k * (log_rel.saturating_sub(log2_micro(k)));
                            }
                        }
                        // Normalize against log2(5) ~= 2.321928
                        let norm = (h_micro / rel) * 1000 / 2_321_928;
                        h_sum += norm;
                    }
                    if !stats.gac_solved {
                        stuck_cnt += 1;
                        let rem_pm = u64::from(stats.gac_remaining_cells) * 1000
                            / u64::from(stats.total_cells.max(1));
                        rem_permille_sum += rem_pm;
                        if c == 3
                            && p == 4
                            && open == recommended_open_cap(3, 4)
                            && spec.name == "opt12_pool_es3"
                            && samples_3x4.len() < 3
                        {
                            samples_3x4.push((*idx, spec.name, clues, stats.clone()));
                        }
                    }
                    eshv_sum += u64::from(stats.either_shaves);
                    bshv_sum += u64::from(stats.bival_shaves);
                    hop_sum += u64::from(stats.total_hop_sweeps);
                    total_shaves += u64::from(stats.either_shaves + stats.bival_shaves);
                }

                times.sort_unstable();
                let denom = ok.max(1);
                let clues_c = clue_sum * 100 / denom;
                let e_t = either_sum * 1000 / rel_sum.max(1);
                let h_milli = h_sum / denom;
                let stuck_t = stuck_cnt * 1000 / denom;
                let rem_t = if stuck_cnt > 0 {
                    rem_permille_sum / stuck_cnt
                } else {
                    0
                };
                let eshv_c = eshv_sum * 100 / denom;
                let bshv_c = bshv_sum * 100 / denom;
                let hop_c = if total_shaves > 0 {
                    hop_sum * 100 / total_shaves
                } else {
                    0
                };
                std::println!(
                    "{:<10} {:<15} {:>3} {:>5} {:>3}.{} {:>5} {:>4}.{} {:>4}.{} {:>6} {:>6} {:>5} {:>6} {:>6}",
                    cfg_label,
                    spec.name,
                    ok,
                    fmt_centi(clues_c),
                    e_t / 10,
                    e_t % 10,
                    h_milli,
                    stuck_t / 10,
                    stuck_t % 10,
                    rem_t / 10,
                    rem_t % 10,
                    fmt_centi(eshv_c),
                    fmt_centi(bshv_c),
                    fmt_centi(hop_c),
                    fmt_ms_from_us(percentile_u128(&times, 50)),
                    fmt_ms_from_us(percentile_u128(&times, 95)),
                );
            }
            std::println!();
        }

        std::println!("=== SAMPLE 3x4 o=1 PUZZLES WHERE PURE GAC STALLS (opt12_pool_es3) ===");
        for (idx, name, clues, stats) in samples_3x4 {
            std::println!(
                "seed #{idx} ({name}): {} clues, gac_rem={}/{} cells, either_shaves={}, max_hop={}",
                clues.len(),
                stats.gac_remaining_cells,
                stats.total_cells,
                stats.either_shaves,
                stats.max_hop_sweeps,
            );
            for cl in clues {
                std::println!("  {cl:?}");
            }
        }
    }

    #[test]
    #[ignore = "inspect shipped v3 es_refute_h6 metrics and sample seeds"]
    #[allow(clippy::too_many_lines, reason = "research report formatting")]
    fn report_shipped_v3_metrics() {
        let configs: [(u8, u8, u8, usize); 7] = [
            (3, 4, 0, 100),
            (3, 4, 1, 100),
            (4, 5, 0, 100),
            (6, 6, 0, 100),
            (6, 6, 4, 100),
            (8, 8, 0, 30),
            (9, 16, 0, 10),
        ];
        std::println!(
            "{:<10} {:>4} {:>5} {:>5} {:>5} {:>5} {:>6} {:>6} {:>7} {:>7}",
            "config",
            "n",
            "clues",
            "V%",
            "E%",
            "H",
            "stuck%",
            "rem%",
            "p50ms",
            "p95ms"
        );
        for (c, p, open, n) in configs {
            let mut times = Vec::with_capacity(n);
            let mut clue_sum = 0u64;
            let mut v_sum = 0u64;
            let mut e_sum = 0u64;
            let mut rel_sum = 0u64;
            let mut h_sum = 0u64;
            let mut stuck = 0u64;
            let mut rem_pm_sum = 0u64;
            for idx in 0..n {
                let seed = corpus_seed(idx);
                let params = Params::new(c, p, open, seed).expect("valid");
                let t0 = Instant::now();
                let puz = generate(&params).expect("puzzle");
                times.push(t0.elapsed().as_micros());
                clue_sum += u64::try_from(puz.clues().len()).unwrap_or(0);
                let mut kc = [0u64; 5];
                let mut rel = 0u64;
                for &cl in puz.clues() {
                    if let Some(s) = clue_kind_slot(cl) {
                        kc[s] += 1;
                        rel += 1;
                    }
                }
                v_sum += kc[0];
                e_sum += kc[1];
                rel_sum += rel;
                if rel > 0 {
                    let log_rel = log2_micro(rel);
                    let mut hm = 0u64;
                    for &k in &kc {
                        if k > 0 {
                            hm += k * (log_rel.saturating_sub(log2_micro(k)));
                        }
                    }
                    h_sum += (hm / rel) * 1000 / 2_321_928;
                }
                let mut gac_only = crate::deduce::Candidates::new(puz.board());
                let full = crate::tile_mask::TileMask::full(puz.board());
                crate::deduce::narrow_dirty_in_place(
                    &mut gac_only,
                    puz.clues(),
                    &full,
                    true,
                    &mut crate::deduce::NoStats,
                );
                if !gac_only.is_solved() {
                    stuck += 1;
                    let unsolved = count_unsolved_cells(&gac_only, puz.board());
                    let tot = u32::from(c) * u32::from(p);
                    rem_pm_sum += u64::from(unsolved) * 1000 / u64::from(tot);
                }
            }
            times.sort_unstable();
            let nu = u64::try_from(n).unwrap_or(1);
            let vt = v_sum * 1000 / rel_sum.max(1);
            let et = e_sum * 1000 / rel_sum.max(1);
            let st = stuck * 1000 / nu;
            let rt = if stuck > 0 { rem_pm_sum / stuck } else { 0 };
            std::println!(
                "{:<10} {:>4} {:>5} {:>3}.{} {:>3}.{} {:>5} {:>4}.{} {:>4}.{} {:>7} {:>7}",
                format!("{c}x{p} o={open}"),
                n,
                fmt_centi(clue_sum * 100 / nu),
                vt / 10,
                vt % 10,
                et / 10,
                et % 10,
                h_sum / nu,
                st / 10,
                st % 10,
                rt / 10,
                rt % 10,
                fmt_ms_from_us(percentile_u128(&times, 50)),
                fmt_ms_from_us(percentile_u128(&times, 95)),
            );
        }

        // Find small integer URL seeds (`?c=3&p=4&o=1&seed=N` and `?c=6&p=6&o=4&seed=N`)
        // where pure local GAC stalls so Nate can playtest them directly!
        for &(c, p, open) in &[(3u8, 4u8, 1u8), (3, 4, 0), (6, 6, 4)] {
            let mut found = Vec::new();
            for s in 1u8..=40 {
                let mut seed = [0u8; 32];
                seed[0] = s;
                let params = Params::new(c, p, open, seed).expect("valid");
                let puz = generate(&params).expect("puzzle");
                let mut gac_only = crate::deduce::Candidates::new(puz.board());
                let full = crate::tile_mask::TileMask::full(puz.board());
                crate::deduce::narrow_dirty_in_place(
                    &mut gac_only,
                    puz.clues(),
                    &full,
                    true,
                    &mut crate::deduce::NoStats,
                );
                if !gac_only.is_solved() {
                    let rem = count_unsolved_cells(&gac_only, puz.board());
                    found.push((s, rem, puz.clues().len()));
                    if found.len() >= 4 {
                        break;
                    }
                }
            }
            std::println!("URL_STUCK {c}x{p} o={open}: {found:?}");
        }
    }

    /// Runs full 1-ply `Either` branch refutation + optional branch intersection
    /// (`S1 | S2`), or general bivalue refutation, with realistic sweep caps
    /// (since `narrow_with_stats` uses ~3-6 sweeps even for a 2-clue contradiction).
    #[allow(clippy::too_many_lines, reason = "research harness helper")]
    fn solve_shave_v2(
        board: Board,
        clues: &[Clue],
        max_sweeps: u32,
        use_join: bool,
        use_bivalue: bool,
    ) -> (crate::deduce::Candidates, ShaveSolveStats) {
        let total_cells = u32::from(board.categories()) * u32::from(board.positions());
        let mut state = crate::deduce::deduce(board, clues);
        let mut out = ShaveSolveStats {
            total_cells,
            ..ShaveSolveStats::default()
        };
        if state.is_contradiction() {
            return (state, out);
        }
        let rem = count_unsolved_cells(&state, board);
        out.gac_remaining_cells = rem;
        if rem == 0 {
            out.solved = true;
            out.gac_solved = true;
            return (state, out);
        }

        for _ in 0..64 {
            if count_unsolved_cells(&state, board) == 0 {
                out.solved = true;
                return (state, out);
            }
            let mut progress = false;

            for &clue in clues {
                let Clue::Either {
                    tile,
                    first,
                    second,
                } = clue
                else {
                    continue;
                };
                let ma = state.mask(tile);
                let mb = state.mask(first);
                let mc = state.mask(second);
                if (ma & mb) == 0 || (ma & mc) == 0 {
                    continue;
                }

                let mut t1 = state.clone();
                enforce_same_pos(&mut t1, tile, first);
                let (s1, c1, h1) = if t1.is_contradiction() {
                    (t1, true, 1)
                } else {
                    gac_run(t1, clues)
                };
                if c1 && h1 <= max_sweeps {
                    enforce_same_pos(&mut state, tile, second);
                    let (next, ca, _) = gac_run(state, clues);
                    state = next;
                    out.either_shaves += 1;
                    out.total_hop_sweeps += h1;
                    out.max_hop_sweeps = out.max_hop_sweeps.max(h1);
                    if ca {
                        return (state, out);
                    }
                    progress = true;
                    break;
                }

                let mut t2 = state.clone();
                enforce_same_pos(&mut t2, tile, second);
                let (s2, c2, h2) = if t2.is_contradiction() {
                    (t2, true, 1)
                } else {
                    gac_run(t2, clues)
                };
                if c2 && h2 <= max_sweeps {
                    enforce_same_pos(&mut state, tile, first);
                    let (next, ca, _) = gac_run(state, clues);
                    state = next;
                    out.either_shaves += 1;
                    out.total_hop_sweeps += h2;
                    out.max_hop_sweeps = out.max_hop_sweeps.max(h2);
                    if ca {
                        return (state, out);
                    }
                    progress = true;
                    break;
                }

                // Constructive dilemma: any candidate eliminated in BOTH branches is false.
                if use_join && !c1 && !c2 {
                    let mut narrowed = false;
                    for c in 0..board.categories() {
                        for idx in 0..board.positions() {
                            let t = Tile {
                                category: c,
                                index: idx,
                            };
                            let union = s1.mask(t) | s2.mask(t);
                            let cur = state.mask(t);
                            let drop = cur & !union;
                            if drop != 0 {
                                for p in 0..board.positions() {
                                    if (drop & (1u16 << p)) != 0 {
                                        state.clear_tile_at(t, p);
                                    }
                                }
                                narrowed = true;
                            }
                        }
                    }
                    if narrowed {
                        let (next, ca, _) = gac_run(state, clues);
                        state = next;
                        out.either_shaves += 1;
                        let h = h1.max(h2);
                        out.total_hop_sweeps += h;
                        out.max_hop_sweeps = out.max_hop_sweeps.max(h);
                        if ca {
                            return (state, out);
                        }
                        progress = true;
                        break;
                    }
                }
            }

            if progress {
                continue;
            }

            if use_bivalue {
                'bival: for c in 0..board.categories() {
                    for idx in 0..board.positions() {
                        let tile = Tile {
                            category: c,
                            index: idx,
                        };
                        let m = state.mask(tile);
                        if m.count_ones() != 2 {
                            continue;
                        }
                        let p1 = u8::try_from(m.trailing_zeros()).unwrap_or(0);
                        let p2 = u8::try_from((m & !(1u16 << p1)).trailing_zeros()).unwrap_or(0);
                        for (try_p, keep_p) in [(p1, p2), (p2, p1)] {
                            let mut trial = state.clone();
                            trial.set_tile_at(tile, try_p);
                            let (contra, hops) = if trial.is_contradiction() {
                                (true, 1)
                            } else {
                                let (_, c, s) = gac_run(trial, clues);
                                (c && s <= max_sweeps, s)
                            };
                            if contra {
                                state.set_tile_at(tile, keep_p);
                                let (next, ca, _) = gac_run(state, clues);
                                state = next;
                                out.bival_shaves += 1;
                                out.total_hop_sweeps += hops;
                                out.max_hop_sweeps = out.max_hop_sweeps.max(hops);
                                if ca {
                                    return (state, out);
                                }
                                progress = true;
                                break 'bival;
                            }
                        }
                    }
                }
            }

            if !progress {
                break;
            }
        }

        out.solved = !state.is_contradiction() && count_unsolved_cells(&state, board) == 0;
        (state, out)
    }

    #[derive(Clone, Copy)]
    struct ShaveFrontierSpec {
        name: &'static str,
        max_sweeps: u32,
        use_join: bool,
        use_bivalue: bool,
        /// When pruning, prefer dropping clues whose removal STILL solves under
        /// the shaving solver AND makes pure GAC stall (forces branching!).
        prefer_gac_stall_prune: bool,
    }

    fn prune_frontier(
        board: Board,
        clues: &mut Vec<Clue>,
        solution: &Grid,
        rng: &mut ExpRng,
        spec: ShaveFrontierSpec,
    ) {
        let mut counts = [0usize; 5];
        for &c in clues.iter() {
            if let Some(s) = clue_kind_slot(c) {
                counts[s] += 1;
            }
        }
        let mut remaining: Vec<usize> = clues
            .iter()
            .enumerate()
            .filter_map(|(i, c)| (!matches!(c, Clue::Open { .. })).then_some(i))
            .collect();
        rng.shuffle(&mut remaining);

        let mut kept = vec![true; clues.len()];
        let mut trial = Vec::with_capacity(clues.len());

        // Optional pass 0: if `prefer_gac_stall_prune`, first look for ONE clue
        // whose removal immediately makes pure GAC stall while shaving still solves.
        if spec.prefer_gac_stall_prune {
            for pos_i in 0..remaining.len() {
                let idx = remaining[pos_i];
                kept[idx] = false;
                trial.clear();
                for (i, &c) in clues.iter().enumerate() {
                    if kept[i] {
                        trial.push(c);
                    }
                }
                let (st, stats) = solve_shave_v2(
                    board,
                    &trial,
                    spec.max_sweeps,
                    spec.use_join,
                    spec.use_bivalue,
                );
                if matches_solution(&st, solution) && !stats.gac_solved {
                    if let Some(s) = clues.get(idx).and_then(|&c| clue_kind_slot(c)) {
                        counts[s] = counts[s].saturating_sub(1);
                    }
                    remaining.swap_remove(pos_i);
                    break;
                }
                kept[idx] = true;
            }
        }

        while !remaining.is_empty() {
            let mut best_pos = 0usize;
            let mut best_cnt = 0usize;
            for (pos_i, &idx) in remaining.iter().enumerate() {
                let cnt = clues
                    .get(idx)
                    .and_then(|&c| clue_kind_slot(c))
                    .map_or(0, |s| counts[s]);
                if cnt > best_cnt {
                    best_cnt = cnt;
                    best_pos = pos_i;
                }
            }
            let idx = remaining.swap_remove(best_pos);
            kept[idx] = false;
            trial.clear();
            for (i, &c) in clues.iter().enumerate() {
                if kept[i] {
                    trial.push(c);
                }
            }
            let (st, _) = solve_shave_v2(
                board,
                &trial,
                spec.max_sweeps,
                spec.use_join,
                spec.use_bivalue,
            );
            if matches_solution(&st, solution) {
                if let Some(s) = clues.get(idx).and_then(|&c| clue_kind_slot(c)) {
                    counts[s] = counts[s].saturating_sub(1);
                }
            } else {
                kept[idx] = true;
            }
        }

        let mut out = Vec::with_capacity(clues.len());
        for (i, &c) in clues.iter().enumerate() {
            if kept[i] {
                out.push(c);
            }
        }
        *clues = out;
    }

    fn relax_frontier(
        board: Board,
        clues: &mut [Clue],
        solution: &Grid,
        rng: &mut ExpRng,
        spec: ShaveFrontierSpec,
    ) {
        let mut v_indices: Vec<usize> = clues
            .iter()
            .enumerate()
            .filter_map(|(i, c)| matches!(c, Clue::Vertical(..)).then_some(i))
            .collect();
        rng.shuffle(&mut v_indices);
        let open_only: Vec<Clue> = clues
            .iter()
            .copied()
            .filter(|c| matches!(c, Clue::Open { .. }))
            .collect();
        let open_state = crate::deduce::deduce(board, &open_only);
        let pos = board.positions();
        let mut candidates = Vec::with_capacity(usize::from(pos) * 2);

        for idx in v_indices {
            let Some(Clue::Vertical(a, b)) = clues.get(idx).copied() else {
                continue;
            };
            candidates.clear();
            for decoy_idx in 0..pos {
                if decoy_idx != b.index {
                    let decoy = Tile {
                        category: b.category,
                        index: decoy_idx,
                    };
                    if (open_state.mask(a) & open_state.mask(b)) != 0
                        && (open_state.mask(a) & open_state.mask(decoy)) != 0
                    {
                        candidates.push(Clue::Either {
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
                    if (open_state.mask(b) & open_state.mask(a)) != 0
                        && (open_state.mask(b) & open_state.mask(decoy)) != 0
                    {
                        candidates.push(Clue::Either {
                            tile: b,
                            first: a,
                            second: decoy,
                        });
                    }
                }
            }
            rng.shuffle(&mut candidates);
            let orig = Clue::Vertical(a, b);
            let mut fallback = None;
            let mut chosen = None;
            for &cand in &candidates {
                clues[idx] = cand;
                let (st, stats) = solve_shave_v2(
                    board,
                    clues,
                    spec.max_sweeps,
                    spec.use_join,
                    spec.use_bivalue,
                );
                if matches_solution(&st, solution) {
                    if !stats.gac_solved {
                        chosen = Some(cand);
                        break;
                    }
                    if fallback.is_none() {
                        fallback = Some(cand);
                    }
                }
            }
            clues[idx] = chosen.or(fallback).unwrap_or(orig);
        }
    }

    #[test]
    #[ignore = "research harness (#163 Shaving Frontier): run in --release with --ignored --nocapture --test-threads=1"]
    #[allow(clippy::too_many_lines, reason = "research report formatting")]
    fn report_option1_shave_frontier() {
        const SEEDS: usize = 100;
        let configs: [(u8, u8, u8); 6] = [
            (3, 4, 0),
            (3, 4, 1),
            (4, 4, 0),
            (4, 5, 0),
            (6, 6, 0),
            (6, 6, 4),
        ];
        let specs: [ShaveFrontierSpec; 6] = [
            ShaveFrontierSpec {
                name: "v3_gac",
                max_sweeps: 0,
                use_join: false,
                use_bivalue: false,
                prefer_gac_stall_prune: false,
            },
            ShaveFrontierSpec {
                name: "es_refute_h6",
                max_sweeps: 6,
                use_join: false,
                use_bivalue: false,
                prefer_gac_stall_prune: false,
            },
            ShaveFrontierSpec {
                name: "es_refute_inf",
                max_sweeps: u32::MAX,
                use_join: false,
                use_bivalue: false,
                prefer_gac_stall_prune: false,
            },
            ShaveFrontierSpec {
                name: "es_join_inf",
                max_sweeps: u32::MAX,
                use_join: true,
                use_bivalue: false,
                prefer_gac_stall_prune: false,
            },
            ShaveFrontierSpec {
                name: "es_join_stall",
                max_sweeps: u32::MAX,
                use_join: true,
                use_bivalue: false,
                prefer_gac_stall_prune: true,
            },
            ShaveFrontierSpec {
                name: "bival_h6_stall",
                max_sweeps: 6,
                use_join: true,
                use_bivalue: true,
                prefer_gac_stall_prune: true,
            },
        ];

        std::println!(
            "=== ISSUE #163: SHAVING FRONTIER (REFUTE vs JOIN vs BIVALUE, 100 SEEDS) ==="
        );
        std::println!(
            "{:<10} {:<15} {:>3} {:>5} {:>5} {:>5} {:>6} {:>6} {:>6} {:>6} {:>5} {:>6} {:>6}",
            "config",
            "variant",
            "ok",
            "clues",
            "E%",
            "H",
            "stuck%",
            "rem%",
            "eShv",
            "bShv",
            "hop",
            "p50ms",
            "p95ms",
        );

        for &(c, p, open) in &configs {
            let cfg_label = format!("{c}x{p} o={open}");
            let mut bases = Vec::with_capacity(SEEDS);
            let mut base_us = Vec::with_capacity(SEEDS);
            for idx in 0..SEEDS {
                let seed = corpus_seed(idx);
                let Ok(params) = Params::new(c, p, open, seed) else {
                    continue;
                };
                let t0 = Instant::now();
                let Ok(puzzle) = generate(&params) else {
                    continue;
                };
                base_us.push(t0.elapsed().as_micros());
                bases.push((seed, puzzle));
            }

            for spec in specs {
                let mut ok = 0u64;
                let mut clue_sum = 0u64;
                let mut rel_sum = 0u64;
                let mut either_sum = 0u64;
                let mut h_sum = 0u64;
                let mut stuck_cnt = 0u64;
                let mut rem_pm_sum = 0u64;
                let mut eshv_sum = 0u64;
                let mut bshv_sum = 0u64;
                let mut hop_sum = 0u64;
                let mut total_shaves = 0u64;
                let mut times = Vec::with_capacity(SEEDS);

                for ((seed, puzzle), &b_us) in bases.iter().zip(&base_us) {
                    let t0 = Instant::now();
                    let clues = if spec.name == "v3_gac" {
                        puzzle.clues().to_vec()
                    } else {
                        let board = puzzle.board();
                        let solution = puzzle.solution();
                        let mut rng = ExpRng::seeded(derive_seed(*seed, 0x163C_0001));
                        let open_clues: Vec<Clue> = puzzle
                            .clues()
                            .iter()
                            .copied()
                            .filter(|cl| matches!(cl, Clue::Open { .. }))
                            .collect();
                        let pool = build_pool_with_either(board, solution, &mut rng);
                        let mut grown = open_clues;
                        let mut state = crate::deduce::deduce(board, &grown);
                        let mut cursor = 0usize;
                        while count_unsolved_cells(&state, board) > 0 && cursor < pool.len() {
                            let cl = pool[cursor];
                            cursor += 1;
                            let mut next = state.clone();
                            if crate::deduce::filter_clue(&mut next, cl) {
                                grown.push(cl);
                                state = crate::deduce::narrow(next, &grown);
                            }
                        }
                        if !matches_solution(&state, solution) {
                            while cursor < pool.len() && count_unsolved_cells(&state, board) > 0 {
                                let cl = pool[cursor];
                                cursor += 1;
                                grown.push(cl);
                                state = crate::deduce::narrow(state, &grown);
                            }
                        }
                        if !matches_solution(&state, solution) {
                            continue;
                        }
                        prune_frontier(board, &mut grown, solution, &mut rng, spec);
                        relax_frontier(board, &mut grown, solution, &mut rng, spec);
                        prune_frontier(board, &mut grown, solution, &mut rng, spec);
                        grown
                    };
                    let elapsed = if spec.name == "v3_gac" {
                        b_us
                    } else {
                        t0.elapsed().as_micros()
                    };
                    let (st, stats) = if spec.name == "v3_gac" {
                        solve_with_shaving(puzzle.board(), &clues, ShaveMode::Gac)
                    } else {
                        solve_shave_v2(
                            puzzle.board(),
                            &clues,
                            spec.max_sweeps,
                            spec.use_join,
                            spec.use_bivalue,
                        )
                    };
                    if !matches_solution(&st, puzzle.solution()) {
                        continue;
                    }
                    ok += 1;
                    times.push(elapsed);
                    clue_sum += u64::try_from(clues.len()).unwrap_or(0);
                    let mut kc = [0u64; 5];
                    let mut rel = 0u64;
                    for &cl in &clues {
                        if let Some(s) = clue_kind_slot(cl) {
                            kc[s] += 1;
                            rel += 1;
                        }
                    }
                    rel_sum += rel;
                    either_sum += kc[1];
                    if rel > 0 {
                        let log_rel = log2_micro(rel);
                        let mut h_micro = 0u64;
                        for &k in &kc {
                            if k > 0 {
                                h_micro += k * (log_rel.saturating_sub(log2_micro(k)));
                            }
                        }
                        h_sum += (h_micro / rel) * 1000 / 2_321_928;
                    }
                    if !stats.gac_solved {
                        stuck_cnt += 1;
                        rem_pm_sum += u64::from(stats.gac_remaining_cells) * 1000
                            / u64::from(stats.total_cells.max(1));
                    }
                    eshv_sum += u64::from(stats.either_shaves);
                    bshv_sum += u64::from(stats.bival_shaves);
                    hop_sum += u64::from(stats.total_hop_sweeps);
                    total_shaves += u64::from(stats.either_shaves + stats.bival_shaves);
                }

                times.sort_unstable();
                let denom = ok.max(1);
                let clues_c = clue_sum * 100 / denom;
                let e_t = either_sum * 1000 / rel_sum.max(1);
                let h_milli = h_sum / denom;
                let stuck_t = stuck_cnt * 1000 / denom;
                let rem_t = if stuck_cnt > 0 {
                    rem_pm_sum / stuck_cnt
                } else {
                    0
                };
                let eshv_c = eshv_sum * 100 / denom;
                let bshv_c = bshv_sum * 100 / denom;
                let hop_c = if total_shaves > 0 {
                    hop_sum * 100 / total_shaves
                } else {
                    0
                };
                std::println!(
                    "{:<10} {:<15} {:>3} {:>5} {:>3}.{} {:>5} {:>4}.{} {:>4}.{} {:>6} {:>6} {:>5} {:>6} {:>6}",
                    cfg_label,
                    spec.name,
                    ok,
                    fmt_centi(clues_c),
                    e_t / 10,
                    e_t % 10,
                    h_milli,
                    stuck_t / 10,
                    stuck_t % 10,
                    rem_t / 10,
                    rem_t % 10,
                    fmt_centi(eshv_c),
                    fmt_centi(bshv_c),
                    fmt_centi(hop_c),
                    fmt_ms_from_us(percentile_u128(&times, 50)),
                    fmt_ms_from_us(percentile_u128(&times, 95)),
                );
            }
            std::println!();
        }
    }
}
