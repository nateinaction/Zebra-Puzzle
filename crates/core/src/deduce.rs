//! Deduction rule set v1.
//!
//! Three rules, repeated until nothing changes, so the order of the clues
//! never matters:
//!
//! 1. **Clue consistency:** a tile keeps a position only if the clue can
//!    still be satisfied with it, given where the clue's other tiles may be.
//! 2. **Naked single:** a tile left with one position removes it from the
//!    other tiles of its category.
//! 3. **Hidden single:** a position only one tile of a category can take
//!    belongs to that tile.
//!
//! There is no guessing and no look-ahead.

use crate::clue::Clue;
use crate::grid::{Board, Grid, Tile, MAX_DIMENSION};

// Position masks are one bit per position in a `u8`.
const MAX_DIM: usize = 8;
const _: () = {
    assert!(MAX_DIMENSION <= 8);
};

/// Upper bound on sweeps: every sweep that changes anything clears at least
/// one of at most `categories * positions * positions` candidate bits.
const MAX_SWEEPS: usize = 8 * 8 * 8 + 1;

/// Bitmask for a single position, or `0` if out of range.
#[inline]
fn pos_bit(position: u8) -> u8 {
    1u8.checked_shl(u32::from(position)).unwrap_or(0)
}

/// Bitmask for a single tile in a 64-bit board-wide dirty mask, or `0` if out
/// of the `8x8` representation.
#[inline]
fn tile_bit(tile: Tile) -> u64 {
    if tile.category < MAX_DIMENSION && tile.index < MAX_DIMENSION {
        1u64 << (u32::from(tile.category) * 8 + u32::from(tile.index))
    } else {
        0
    }
}

/// Bitmask of all tiles referenced by `clue` in a 64-bit dirty mask.
#[inline]
fn clue_tile_mask(clue: Clue) -> u64 {
    match clue {
        Clue::Open { tile, .. } => tile_bit(tile),
        Clue::Vertical(a, b) | Clue::Near(a, b) | Clue::Directional { left: a, right: b } => {
            tile_bit(a) | tile_bit(b)
        }
        Clue::Between { middle, a, b } => tile_bit(middle) | tile_bit(a) | tile_bit(b),
    }
}

/// For every tile, the set of positions it could still take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidates {
    board: Board,
    masks: [[u8; MAX_DIM]; MAX_DIM],
}

impl Candidates {
    /// Every tile may take every position.
    #[must_use]
    pub fn new(board: Board) -> Self {
        let all = u8::MAX >> (MAX_DIMENSION - board.positions());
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

    /// The positions a tile may still take, one bit each (bit 0 is the first
    /// position). A tile not on the board has none.
    #[must_use]
    #[inline]
    pub fn mask(&self, tile: Tile) -> u8 {
        self.masks
            .get(usize::from(tile.category))
            .and_then(|row| row.get(usize::from(tile.index)))
            .copied()
            .unwrap_or(0)
    }

    /// True when some tile has no position left, so the clues contradict
    /// each other.
    #[must_use]
    pub fn is_contradiction(&self) -> bool {
        let cats = usize::from(self.board.categories());
        let pos = usize::from(self.board.positions());
        self.masks
            .iter()
            .take(cats)
            .any(|row| row.iter().take(pos).any(|&m| m == 0))
    }

    /// True when every tile is down to one distinct position, so [`Self::to_grid`]
    /// would return `Some`.
    #[must_use]
    pub fn is_solved(&self) -> bool {
        let cats = usize::from(self.board.categories());
        let pos = usize::from(self.board.positions());
        let all = u8::MAX >> (MAX_DIMENSION - self.board.positions());
        self.masks.iter().take(cats).all(|row| {
            let mut seen = 0u8;
            for &m in row.iter().take(pos) {
                if !m.is_power_of_two() {
                    return false;
                }
                seen |= m;
            }
            seen == all
        })
    }

    /// The solved grid, if every tile is down to one position.
    #[must_use]
    pub fn to_grid(&self) -> Option<Grid> {
        let cats = usize::from(self.board.categories());
        let pos = usize::from(self.board.positions());
        let cells = self
            .masks
            .iter()
            .take(cats)
            .map(|row| {
                let active = row.get(..pos)?;
                (0..self.board.positions())
                    .map(|p| {
                        let at = active.iter().position(|&m| m == 1u8 << p)?;
                        u8::try_from(at).ok()
                    })
                    .collect::<Option<Vec<u8>>>()
            })
            .collect::<Option<Vec<_>>>()?;
        Grid::new(self.board, cells).ok()
    }

    /// Bit mask for `position`, or `0` when `position` is not on the board.
    fn position_bit(&self, position: u8) -> u8 {
        if position < self.board.positions() {
            1u8.checked_shl(u32::from(position)).unwrap_or(0)
        } else {
            0
        }
    }

    /// Assumes `tile` sits at `position`, updating in place.
    pub(crate) fn set_tile_at(&mut self, tile: Tile, position: u8) {
        let bit = self.position_bit(position);
        let _ = self.restrict(tile, bit);
    }

    /// Assumes `tile` does not sit at `position`, updating in place.
    pub(crate) fn clear_tile_at(&mut self, tile: Tile, position: u8) {
        let keep = !self.position_bit(position);
        let _ = self.restrict(tile, keep);
    }

    /// Assumes `tile` sits at `position`.
    #[must_use]
    pub fn with_tile_at(mut self, tile: Tile, position: u8) -> Self {
        self.set_tile_at(tile, position);
        self
    }

    /// Assumes `tile` does not sit at `position`.
    #[must_use]
    pub fn without_tile_at(mut self, tile: Tile, position: u8) -> Self {
        self.clear_tile_at(tile, position);
        self
    }

    /// Removes positions outside `keep` from a tile. True if anything changed.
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

    /// Removes positions outside `keep` from a tile, returning its 64-bit tile
    /// bit when any candidate bit was cleared.
    #[inline]
    fn restrict_dirty(&mut self, tile: Tile, keep: u8) -> u64 {
        if self.restrict(tile, keep) {
            tile_bit(tile)
        } else {
            0
        }
    }
}

/// Pure, deterministic counters collected during a [`deduce_with_stats`] or
/// [`narrow_with_stats`] run.
///
/// Every counter uses saturating arithmetic so overflow cannot panic. Together
/// with [`GenerateStats`](crate::generate::GenerateStats), these counters
/// support deterministic profiling and honest difficulty calibration
/// (ADR 0006) without any wall-clock measurement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeduceStats {
    /// Total propagation sweeps executed until reaching a fixed point,
    /// including the final confirmation sweep that clears no candidates.
    /// Always at least `1`.
    pub sweeps: u32,
    /// Total number of individual `filter_clue` evaluations across all sweeps.
    pub clue_applications: u32,
    /// Number of `filter_clue` evaluations that eliminated at least one
    /// candidate bit.
    pub clue_narrowings: u32,
    /// Number of naked-single eliminations applied across all sweeps (distinct
    /// category-position singletons that cleared at least one candidate bit
    /// from another tile in the same category).
    pub naked_singles: u32,
    /// Number of hidden-single placements applied across all sweeps (tiles
    /// pinned because only they could still occupy a position in their
    /// category).
    pub hidden_singles: u32,
    /// Number of sweeps in which at least one relational (non-`Open`) clue
    /// eliminated a candidate bit.
    ///
    /// Initial `Open` clues and the singles that follow directly from them do
    /// not increment this counter, so a board solved purely from initial
    /// singletons has depth `0`, while puzzles requiring multi-round chains of
    /// relational clues and singles produce higher depths. This makes it a
    /// pure, deterministic proxy for deduction chain depth when calibrating
    /// honest difficulty labels (ADR 0006).
    pub clue_interaction_depth: u32,
}

/// Internal hook for collecting deduction diagnostics with zero overhead when
/// monomorphized over [`NoStats`].
pub(crate) trait DeduceSink {
    /// Whether this sink tracks per-clue and per-single details beyond sweeps.
    const TRACK_DETAILS: bool;

    fn on_sweep(&mut self);
    fn on_clue_application(&mut self, narrowed: bool);
    fn on_naked_singles(&mut self, count: u32);
    fn on_hidden_single(&mut self);
    fn on_relational_sweep(&mut self);
}

/// Zero-sized sink used on the hot [`deduce`] and [`narrow`] path so all
/// counter updates compile away completely.
#[derive(Default)]
pub(crate) struct NoStats;

impl DeduceSink for NoStats {
    const TRACK_DETAILS: bool = false;

    #[inline]
    fn on_sweep(&mut self) {}

    #[inline]
    fn on_clue_application(&mut self, _narrowed: bool) {}

    #[inline]
    fn on_naked_singles(&mut self, _count: u32) {}

    #[inline]
    fn on_hidden_single(&mut self) {}

    #[inline]
    fn on_relational_sweep(&mut self) {}
}

/// Lightweight sink used inside `generate_with_stats` to count only sweeps.
#[derive(Default)]
pub(crate) struct SweepCounter(u32);

impl SweepCounter {
    /// Total sweeps observed.
    pub(crate) const fn sweeps(&self) -> u32 {
        self.0
    }
}

impl DeduceSink for SweepCounter {
    const TRACK_DETAILS: bool = false;

    #[inline]
    fn on_sweep(&mut self) {
        self.0 = self.0.saturating_add(1);
    }

    #[inline]
    fn on_clue_application(&mut self, _narrowed: bool) {}

    #[inline]
    fn on_naked_singles(&mut self, _count: u32) {}

    #[inline]
    fn on_hidden_single(&mut self) {}

    #[inline]
    fn on_relational_sweep(&mut self) {}
}

impl DeduceSink for DeduceStats {
    const TRACK_DETAILS: bool = true;

    #[inline]
    fn on_sweep(&mut self) {
        self.sweeps = self.sweeps.saturating_add(1);
    }

    #[inline]
    fn on_clue_application(&mut self, narrowed: bool) {
        self.clue_applications = self.clue_applications.saturating_add(1);
        if narrowed {
            self.clue_narrowings = self.clue_narrowings.saturating_add(1);
        }
    }

    #[inline]
    fn on_naked_singles(&mut self, count: u32) {
        self.naked_singles = self.naked_singles.saturating_add(count);
    }

    #[inline]
    fn on_hidden_single(&mut self) {
        self.hidden_singles = self.hidden_singles.saturating_add(1);
    }

    #[inline]
    fn on_relational_sweep(&mut self) {
        self.clue_interaction_depth = self.clue_interaction_depth.saturating_add(1);
    }
}

/// Applies the rules to a fresh board until nothing changes.
#[must_use]
pub fn deduce(board: Board, clues: &[Clue]) -> Candidates {
    deduce_with_sink(board, clues, &mut NoStats)
}

/// Applies the rules to a fresh board until nothing changes, returning both
/// the resulting [`Candidates`] and deterministic [`DeduceStats`].
#[must_use]
pub fn deduce_with_stats(board: Board, clues: &[Clue]) -> (Candidates, DeduceStats) {
    narrow_with_stats(Candidates::new(board), clues)
}

/// Applies the rules to `state` until nothing changes.
#[must_use]
pub fn narrow(state: Candidates, clues: &[Clue]) -> Candidates {
    narrow_with_sink(state, clues, &mut NoStats)
}

/// Applies the rules to `state` until nothing changes, returning both the
/// resulting [`Candidates`] and deterministic [`DeduceStats`].
#[must_use]
pub fn narrow_with_stats(state: Candidates, clues: &[Clue]) -> (Candidates, DeduceStats) {
    let mut metrics = DeduceStats::default();
    let out = narrow_with_sink(state, clues, &mut metrics);
    (out, metrics)
}

/// Applies the rules to a fresh board with an internal diagnostic `sink`.
pub(crate) fn deduce_with_sink<S: DeduceSink>(
    board: Board,
    clues: &[Clue],
    sink: &mut S,
) -> Candidates {
    narrow_with_sink(Candidates::new(board), clues, sink)
}

/// Applies the rules to `state` with an internal diagnostic `sink`.
pub(crate) fn narrow_with_sink<S: DeduceSink>(
    state: Candidates,
    clues: &[Clue],
    sink: &mut S,
) -> Candidates {
    narrow_dirty_with_sink(state, clues, u64::MAX, true, sink)
}

/// Applies the rules to `state`, seeding propagation with the `initial_dirty`
/// tile bitmask.
///
/// When `check_opens` is `false`, `Clue::Open` entries in `clues` are assumed
/// already applied to `state` and skipped. When `S::TRACK_DETAILS` is `true`,
/// every clue is evaluated on every sweep to preserve exact [`DeduceStats`]
/// semantics.
pub(crate) fn narrow_dirty_with_sink<S: DeduceSink>(
    mut state: Candidates,
    clues: &[Clue],
    initial_dirty: u64,
    check_opens: bool,
    sink: &mut S,
) -> Candidates {
    let board = state.board;
    let max_sweeps = (usize::from(board.categories())
        * usize::from(board.positions())
        * usize::from(board.positions())
        + 1)
    .min(MAX_SWEEPS);
    if S::TRACK_DETAILS {
        let mut dirty_singles = u64::MAX;
        for _ in 0..max_sweeps {
            sink.on_sweep();
            let mut clue_dirty = 0u64;
            let mut relational_changed = false;
            for &clue in clues {
                let bits = filter_clue_dirty(&mut state, clue);
                let narrowed = bits != 0;
                sink.on_clue_application(narrowed);
                if narrowed {
                    clue_dirty |= bits;
                    if !matches!(clue, Clue::Open { .. }) {
                        relational_changed = true;
                    }
                }
            }
            let singles_dirty = apply_singles_pass(&mut state, dirty_singles | clue_dirty, sink);
            if relational_changed {
                sink.on_relational_sweep();
            }
            dirty_singles = singles_dirty;
            if clue_dirty == 0 && singles_dirty == 0 {
                break;
            }
        }
        return state;
    }

    let mut prev_dirty = initial_dirty;
    let mut singles_seed = initial_dirty;
    let mut run_opens = check_opens;
    for _ in 0..max_sweeps {
        sink.on_sweep();
        let mut sweep_dirty = 0u64;
        let mut active_dirty = prev_dirty;
        for &clue in clues {
            if !run_opens && matches!(clue, Clue::Open { .. }) {
                continue;
            }
            if active_dirty != u64::MAX && (clue_tile_mask(clue) & active_dirty) == 0 {
                continue;
            }
            let bits = filter_clue_dirty(&mut state, clue);
            if bits != 0 {
                sweep_dirty |= bits;
                active_dirty |= bits;
            }
        }
        run_opens = false;
        let singles_dirty = apply_singles_fixed_point(&mut state, singles_seed | sweep_dirty);
        singles_seed = 0;
        prev_dirty = sweep_dirty | singles_dirty;
        if prev_dirty == 0 {
            break;
        }
    }
    state
}

/// The solved grid if the rules alone settle every tile.
#[must_use]
pub fn solves(board: Board, clues: &[Clue]) -> Option<Grid> {
    deduce(board, clues).to_grid()
}

/// Restricts each tile named by `clue` to the positions that still participate
/// in at least one valid assignment for `clue`. Returns true if any candidate
/// bit was cleared.
#[inline]
pub(crate) fn filter_clue(state: &mut Candidates, clue: Clue) -> bool {
    filter_clue_dirty(state, clue) != 0
}

/// Restricts each tile named by `clue` and returns the 64-bit tile bitmask of
/// tiles whose candidate mask narrowed.
pub(crate) fn filter_clue_dirty(state: &mut Candidates, clue: Clue) -> u64 {
    match clue {
        Clue::Open { tile, position } => state.restrict_dirty(tile, pos_bit(position)),
        Clue::Vertical(a, b) => {
            let (ma, mb) = (state.mask(a), state.mask(b));
            if a.category == b.category {
                let keep = if a == b && ma.count_ones() >= 2 {
                    ma
                } else {
                    0
                };
                return state.restrict_dirty(a, keep) | state.restrict_dirty(b, keep);
            }
            let common = ma & mb;
            state.restrict_dirty(a, common) | state.restrict_dirty(b, common)
        }
        Clue::Near(a, b) => {
            let (ma, mb) = (state.mask(a), state.mask(b));
            if a == b {
                return state.restrict_dirty(a, 0);
            }
            let keep_a = (mb << 1) | (mb >> 1);
            let keep_b = (ma << 1) | (ma >> 1);
            state.restrict_dirty(a, keep_a) | state.restrict_dirty(b, keep_b)
        }
        Clue::Directional { left, right } => {
            let (ml, mr) = (state.mask(left), state.mask(right));
            if ml == 0 || mr == 0 || left == right {
                return state.restrict_dirty(left, 0) | state.restrict_dirty(right, 0);
            }
            let max_r = 7 - mr.leading_zeros();
            let keep_l = (1u8 << max_r) - 1;
            let keep_r = u8::MAX.checked_shl(ml.trailing_zeros() + 1).unwrap_or(0);
            state.restrict_dirty(left, keep_l) | state.restrict_dirty(right, keep_r)
        }
        Clue::Between { middle, a, b } => {
            let (mm, ma, mb) = (state.mask(middle), state.mask(a), state.mask(b));
            if middle == a || middle == b || a == b {
                return state.restrict_dirty(middle, 0)
                    | state.restrict_dirty(a, 0)
                    | state.restrict_dirty(b, 0);
            }
            let mid_fwd = mm & (ma << 1) & (mb >> 1);
            let mid_rev = mm & (mb << 1) & (ma >> 1);
            let keep_m = mid_fwd | mid_rev;
            let keep_a = (mid_fwd >> 1) | (mid_rev << 1);
            let keep_b = (mid_fwd << 1) | (mid_rev >> 1);
            state.restrict_dirty(middle, keep_m)
                | state.restrict_dirty(a, keep_a)
                | state.restrict_dirty(b, keep_b)
        }
    }
}

/// Runs one naked-single and hidden-single pass over dirty categories,
/// reporting exact per-single counters to `sink`.
fn apply_singles_pass<S: DeduceSink>(
    state: &mut Candidates,
    dirty_tiles: u64,
    sink: &mut S,
) -> u64 {
    let board = state.board;
    let masks = &mut state.masks;
    let cats = usize::from(board.categories());
    let positions = board.positions();
    let pos = usize::from(positions);
    let dirty_bytes = dirty_tiles.to_le_bytes();
    let mut changed_tiles = 0u64;
    for c in 0..cats {
        if dirty_bytes.get(c).copied().unwrap_or(0) == 0 {
            continue;
        }
        let Some(row) = masks.get_mut(c) else {
            break;
        };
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
        let mut row_changed = 0u8;
        if single_once & seen_twice != 0 {
            let mut cleared_union = 0u8;
            seen_once = 0;
            seen_twice = 0;
            let mut after_singles = 0u8;
            for (i, mask) in row.iter_mut().take(pos).enumerate() {
                let m = *mask;
                let clear = if m.is_power_of_two() && (m & single_twice == 0) {
                    single_once & !m
                } else {
                    single_once
                };
                let removed = m & clear;
                if removed != 0 {
                    *mask = m & !clear;
                    cleared_union |= removed;
                    row_changed |= 1u8 << i;
                }
                let cur = *mask;
                seen_twice |= seen_once & cur;
                seen_once |= cur;
                if cur.is_power_of_two() {
                    after_singles |= cur;
                }
            }
            if cleared_union != 0 {
                sink.on_naked_singles(cleared_union.count_ones());
            }
            single_once = after_singles;
        }
        let hidden = (seen_once & !seen_twice) & !single_once;
        if hidden != 0 {
            for p in 0..positions {
                let bit = 1u8 << p;
                let mut only: Option<usize> = None;
                let mut multiple = false;
                for (i, &m) in row.iter().take(pos).enumerate() {
                    if m & bit != 0 {
                        if only.is_some() {
                            multiple = true;
                            break;
                        }
                        only = Some(i);
                    }
                }
                if !multiple {
                    if let Some(i) = only {
                        if let Some(mask) = row.get_mut(i) {
                            if *mask != bit {
                                *mask = bit;
                                sink.on_hidden_single();
                                row_changed |= 1u8 << i;
                            }
                        }
                    }
                }
            }
        }
        changed_tiles |= u64::from(row_changed) << (c * 8);
    }
    changed_tiles
}

/// Runs naked and hidden singles to a per-category fixed point for every
/// category with at least one bit set in `dirty_tiles`, returning the 64-bit
/// mask of all tiles whose candidate mask narrowed.
fn apply_singles_fixed_point(state: &mut Candidates, dirty_tiles: u64) -> u64 {
    if dirty_tiles == 0 {
        return 0;
    }
    let board = state.board;
    let masks = &mut state.masks;
    let cats = usize::from(board.categories());
    let pos = usize::from(board.positions());
    let dirty_bytes = dirty_tiles.to_le_bytes();
    let mut changed_tiles = 0u64;
    for c in 0..cats {
        if dirty_bytes.get(c).copied().unwrap_or(0) == 0 {
            continue;
        }
        let Some(row) = masks.get_mut(c) else {
            break;
        };
        let mut cat_changed = 0u8;
        for _ in 0..=pos {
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
            let mut step_changed = 0u8;
            if single_once & seen_twice != 0 {
                seen_once = 0;
                seen_twice = 0;
                let mut after_singles = 0u8;
                for (i, mask) in row.iter_mut().take(pos).enumerate() {
                    let m = *mask;
                    let clear = if m.is_power_of_two() && (m & single_twice == 0) {
                        single_once & !m
                    } else {
                        single_once
                    };
                    if m & clear != 0 {
                        *mask = m & !clear;
                        step_changed |= 1u8 << i;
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
            let mut hidden = (seen_once & !seen_twice) & !single_once;
            while hidden != 0 {
                let bit = 1u8 << hidden.trailing_zeros();
                hidden &= hidden - 1;
                for (i, mask) in row.iter_mut().take(pos).enumerate() {
                    if *mask & bit != 0 {
                        if *mask != bit {
                            *mask = bit;
                            step_changed |= 1u8 << i;
                        }
                        break;
                    }
                }
            }
            cat_changed |= step_changed;
            if step_changed == 0 {
                break;
            }
        }
        changed_tiles |= u64::from(cat_changed) << (c * 8);
    }
    changed_tiles
}

#[cfg(test)]
mod tests {
    use super::{deduce, deduce_with_stats, narrow, narrow_with_stats, Candidates, DeduceStats};
    use crate::clue::Clue;
    use crate::testing::{board, tile};

    fn mask(c: &Candidates, category: u8, index: u8) -> u8 {
        c.mask(tile(category, index))
    }

    // Worked example 1: an Open clue fixes a tile.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn open_fixes_the_tile() {
        let c = deduce(
            board(3, 4),
            &[Clue::Open {
                tile: tile(1, 2),
                position: 3,
            }],
        );
        assert_eq!(mask(&c, 1, 2), 0b1000);
    }

    // Worked example 2: Near with one end fixed at the edge.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn near_narrows_the_neighbour() {
        let clues = [
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
            Clue::Near(tile(0, 0), tile(1, 0)),
        ];
        assert_eq!(mask(&deduce(board(3, 4), &clues), 1, 0), 0b0010);
    }

    // Worked example 3: Directional rules out the ends.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn directional_rules_out_the_ends() {
        let c = deduce(
            board(3, 4),
            &[Clue::Directional {
                left: tile(0, 0),
                right: tile(1, 0),
            }],
        );
        assert_eq!(mask(&c, 0, 0), 0b0111);
        assert_eq!(mask(&c, 1, 0), 0b1110);
    }

    // Worked example 4: Vertical copies a position across categories.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn vertical_shares_the_position() {
        let clues = [
            Clue::Open {
                tile: tile(0, 0),
                position: 2,
            },
            Clue::Vertical(tile(0, 0), tile(1, 3)),
        ];
        assert_eq!(mask(&deduce(board(3, 4), &clues), 1, 3), 0b0100);
    }

    // Worked example 5: Between keeps the middle tile off the ends.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn between_keeps_the_middle_off_the_ends() {
        let c = deduce(
            board(3, 4),
            &[Clue::Between {
                middle: tile(0, 0),
                a: tile(1, 0),
                b: tile(2, 0),
            }],
        );
        assert_eq!(mask(&c, 0, 0), 0b0110);
    }

    // Worked example 6: naked single.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_naked_single_clears_its_position_from_the_category() {
        let c = deduce(
            board(3, 4),
            &[Clue::Open {
                tile: tile(0, 0),
                position: 1,
            }],
        );
        for index in 1..4 {
            assert_eq!(mask(&c, 0, index) & 0b0010, 0);
        }
    }

    // Worked example 7: hidden single.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_hidden_single_claims_the_only_place() {
        // Tiles 1, 2 and 3 of category 0 each sit right of some tile, so none
        // can take position 0. Only tile 0 can.
        let clues = [1, 2, 3].map(|i| Clue::Directional {
            left: tile(1, 0),
            right: tile(0, i),
        });
        assert_eq!(mask(&deduce(board(3, 4), &clues), 0, 0), 0b0001);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_order_of_clues_does_not_matter() {
        let clues = [
            Clue::Near(tile(0, 0), tile(1, 0)),
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
            Clue::Vertical(tile(1, 0), tile(2, 1)),
        ];
        let mut reversed = clues;
        reversed.reverse();
        assert_eq!(deduce(board(3, 4), &clues), deduce(board(3, 4), &reversed));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn contradictory_clues_are_detected() {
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
        assert!(deduce(board(3, 4), &clues).is_contradiction());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn out_of_range_positions_never_panic_or_wrap() {
        let start = Candidates::new(board(3, 4));
        for position in [4u8, 7, 8, 9, 255] {
            let placed = start.with_tile_at(tile(0, 0), position);
            assert_eq!(mask(&placed, 0, 0), 0, "with_tile_at({position})");
            assert!(placed.is_contradiction(), "with_tile_at({position})");
            assert_eq!(mask(&placed, 0, 1), 0b1111);

            let ruled_out = start.without_tile_at(tile(0, 0), position);
            assert_eq!(ruled_out, start, "without_tile_at({position})");
        }

        // Valid positions still narrow as expected.
        let fixed = start.with_tile_at(tile(1, 2), 3);
        assert_eq!(mask(&fixed, 1, 2), 0b1000);
        let removed = start.without_tile_at(tile(1, 2), 0);
        assert_eq!(mask(&removed, 1, 2), 0b1110);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn out_of_range_positions_do_not_overflow_shifts() {
        let b = board(3, 4);
        let c = Candidates::new(b);
        let with_far = c.with_tile_at(tile(0, 0), 8);
        assert_eq!(with_far.mask(tile(0, 0)), 0);
        assert!(with_far.is_contradiction());
        let without_far = c.without_tile_at(tile(0, 0), 8);
        assert_eq!(without_far, c);
        let with_max = c.with_tile_at(tile(0, 0), u8::MAX);
        assert_eq!(with_max.mask(tile(0, 0)), 0);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn deduce_with_stats_empty_clues_runs_one_confirmation_sweep() {
        let b = board(3, 4);
        let (c, stats) = deduce_with_stats(b, &[]);
        assert_eq!(c, deduce(b, &[]));
        assert_eq!(
            stats,
            DeduceStats {
                sweeps: 1,
                clue_applications: 0,
                clue_narrowings: 0,
                naked_singles: 0,
                hidden_singles: 0,
                clue_interaction_depth: 0,
            }
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn deduce_with_stats_counts_open_and_naked_singles_with_zero_relational_depth() {
        let b = board(3, 4);
        let clues = [Clue::Open {
            tile: tile(0, 0),
            position: 1,
        }];
        let (c, stats) = deduce_with_stats(b, &clues);
        assert_eq!(c, deduce(b, &clues));
        assert_eq!(
            stats,
            DeduceStats {
                sweeps: 2,
                clue_applications: 2,
                clue_narrowings: 1,
                naked_singles: 1,
                hidden_singles: 0,
                clue_interaction_depth: 0,
            }
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn deduce_with_stats_counts_hidden_singles() {
        let b = board(3, 4);
        let clues = [1, 2, 3].map(|i| Clue::Directional {
            left: tile(1, 0),
            right: tile(0, i),
        });
        let (c, stats) = deduce_with_stats(b, &clues);
        assert_eq!(c, deduce(b, &clues));
        assert_eq!(
            stats,
            DeduceStats {
                sweeps: 2,
                clue_applications: 6,
                clue_narrowings: 3,
                naked_singles: 0,
                hidden_singles: 1,
                clue_interaction_depth: 1,
            }
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn deduce_with_stats_measures_multi_round_clue_interaction_depth() {
        let b = board(3, 4);
        // Ordered reverse of causal dependency so each relational clue fires
        // on a subsequent sweep after the previous step narrows its neighbour.
        let clues = [
            Clue::Vertical(tile(1, 0), tile(2, 1)),
            Clue::Near(tile(0, 0), tile(1, 0)),
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
        ];
        let (c, stats) = deduce_with_stats(b, &clues);
        assert_eq!(c, deduce(b, &clues));
        assert_eq!(
            stats,
            DeduceStats {
                sweeps: 4,
                clue_applications: 12,
                clue_narrowings: 3,
                naked_singles: 3,
                hidden_singles: 0,
                clue_interaction_depth: 2,
            }
        );
        // Deterministic across repeated calls and matches `narrow_with_stats`.
        let (c2, stats2) = narrow_with_stats(Candidates::new(b), &clues);
        assert_eq!(c2, narrow(Candidates::new(b), &clues));
        assert_eq!((c2, stats2), (c, stats));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_tile_off_the_largest_board_has_no_dirty_bit() {
        assert_eq!(super::tile_bit(tile(7, 7)), 1 << 63);
        // One past the end would otherwise alias another category's tile.
        assert_eq!(super::tile_bit(tile(0, 8)), 0);
        assert_eq!(super::tile_bit(tile(8, 0)), 0);
    }

    /// A 3x`N` board where only `category` is narrowed, to `masks`.
    fn with_row<const N: usize>(category: u8, masks: [u8; N]) -> Candidates {
        let positions = u8::try_from(N).expect("a small board");
        let mut state = Candidates::new(board(3, positions));
        for (index, keep) in (0..positions).zip(masks) {
            state.restrict(tile(category, index), keep);
        }
        state
    }

    /// Runs only the singles rules, checking that the counting path settles on
    /// the same candidates as the path used in play.
    fn singles(start: Candidates) -> (Candidates, DeduceStats) {
        let (settled, stats) = narrow_with_stats(start, &[]);
        assert_eq!(settled, narrow(start, &[]));
        (settled, stats)
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_chain_of_naked_singles_runs_to_the_end_in_every_category() {
        for category in 0..3 {
            let start = with_row(category, [0b0001, 0b0011, 0b1110, 0b1110]);
            let settled = with_row(category, [0b0001, 0b0010, 0b1100, 0b1100]);
            assert_eq!(singles(start).0, settled, "category {category}");
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_chain_of_hidden_singles_runs_to_the_end_in_every_category() {
        // Only tile 2 can take position 3. That leaves position 0 to tile 1.
        for category in 0..3 {
            let start = with_row(category, [0b0110, 0b0111, 0b1001, 0b0110]);
            let settled = with_row(category, [0b0110, 0b0001, 0b1000, 0b0110]);
            assert_eq!(singles(start).0, settled, "category {category}");
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_hidden_single_exposed_by_a_naked_one_is_found_in_the_same_sweep() {
        let (c, stats) = singles(with_row(1, [0b0001, 0b0111, 0b1101, 0b1101]));
        assert_eq!(c, with_row(1, [0b0001, 0b0010, 0b1100, 0b1100]));
        assert_eq!((stats.naked_singles, stats.hidden_singles), (1, 1));
        assert_eq!(stats.sweeps, 2);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_last_tile_of_a_pair_counts_as_a_naked_single() {
        let (c, stats) = singles(with_row(0, [0b01, 0b11]));
        assert_eq!(c, with_row(0, [0b01, 0b10]));
        assert_eq!((stats.naked_singles, stats.hidden_singles), (1, 0));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn two_tiles_fixed_at_one_position_contradict() {
        let clues = [0, 1].map(|index| Clue::Open {
            tile: tile(0, index),
            position: 2,
        });
        assert!(deduce(board(3, 4), &clues).is_contradiction());
        assert!(deduce_with_stats(board(3, 4), &clues).0.is_contradiction());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn singles_still_run_when_the_clues_narrow_a_whole_category() {
        // Every tile of category 0 loses an end, which leaves position 0 to
        // tile 0 alone.
        let b = board(2, 8);
        let clues: Vec<Clue> = (1..8)
            .map(|i| Clue::Directional {
                left: tile(1, 0),
                right: tile(0, i),
            })
            .chain([Clue::Directional {
                left: tile(0, 0),
                right: tile(1, 1),
            }])
            .collect();
        assert_eq!(mask(&deduce(b, &clues), 0, 0), 1);
        assert_eq!(mask(&deduce_with_stats(b, &clues).0, 0, 0), 1);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_clue_is_tried_again_when_exactly_its_own_tiles_narrowed() {
        // The later clues narrow both tiles of the Vertical and nothing else,
        // since the tiles they are measured against are already off the ends.
        let (a, b) = (tile(0, 0), tile(1, 0));
        let (last, first) = (tile(2, 0), tile(2, 1));
        let start = Candidates::new(board(3, 4))
            .without_tile_at(last, 0)
            .without_tile_at(first, 3);
        let clues = [
            Clue::Vertical(a, b),
            Clue::Directional {
                left: a,
                right: last,
            },
            Clue::Directional {
                left: first,
                right: b,
            },
        ];
        let c = narrow(start, &clues);
        assert_eq!((c.mask(a), c.mask(b)), (0b0110, 0b0110));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_sweep_counter_counts_every_sweep() {
        // Each clue waits on the one after it, then one sweep confirms.
        let clues = [
            Clue::Vertical(tile(1, 0), tile(2, 1)),
            Clue::Near(tile(0, 0), tile(1, 0)),
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
        ];
        let mut counter = super::SweepCounter::default();
        let _ = super::deduce_with_sink(board(3, 4), &clues, &mut counter);
        assert_eq!(counter.sweeps(), 4);
    }

    /// Reference implementation of `filter_clue` via `Clue::eval` over the
    /// Cartesian product of candidate domains.
    pub(super) fn ref_filter_clue(state: &mut Candidates, clue: Clue) -> bool {
        let tiles = clue.tiles();
        let domains: Vec<Vec<u8>> = tiles
            .iter()
            .map(|&t| {
                let m = state.mask(t);
                (0..crate::grid::MAX_DIMENSION)
                    .filter(|p| (m >> p) & 1 == 1)
                    .collect()
            })
            .collect();
        let combos = domains.iter().fold(vec![Vec::new()], |acc, domain| {
            acc.iter()
                .flat_map(|prefix| {
                    domain.iter().map(move |&p| {
                        let mut next = prefix.clone();
                        next.push(p);
                        next
                    })
                })
                .collect()
        });
        let mut support = vec![0u8; tiles.len()];
        for combo in combos {
            let distinct = tiles.iter().zip(&combo).enumerate().all(|(i, (a, pa))| {
                tiles
                    .iter()
                    .zip(&combo)
                    .skip(i + 1)
                    .all(|(b, pb)| a.category != b.category || pa != pb)
            });
            if !distinct {
                continue;
            }
            let place = |t: crate::grid::Tile| {
                let i = tiles.iter().position(|&x| x == t)?;
                combo.get(i).copied()
            };
            if clue.eval(place) == Some(true) {
                for (s, &p) in support.iter_mut().zip(&combo) {
                    *s |= 1u8 << p;
                }
            }
        }
        let mut changed = false;
        for (&t, &keep) in tiles.iter().zip(&support) {
            changed |= state.restrict(t, keep);
        }
        changed
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn bitmask_filter_matches_reference_exhaustively_on_small_board() {
        let b = board(3, 4);
        let sample_masks = [0u8, 0b0001, 0b0010, 0b0100, 0b1000, 0b0101, 0b1010, 0b1111];
        let t0 = tile(0, 0);
        let t1 = tile(1, 0);
        let t2 = tile(2, 0);
        let same_cat = tile(0, 1);
        for &m0 in &sample_masks {
            for &m1 in &sample_masks {
                let mut base = Candidates::new(b);
                base.restrict(t0, m0);
                base.restrict(t1, m1);
                base.restrict(same_cat, m1);
                let clues = [
                    Clue::Open {
                        tile: t0,
                        position: 0,
                    },
                    Clue::Open {
                        tile: t0,
                        position: 3,
                    },
                    Clue::Open {
                        tile: t0,
                        position: 9,
                    },
                    Clue::Vertical(t0, t1),
                    Clue::Vertical(t0, same_cat),
                    Clue::Vertical(t0, t0),
                    Clue::Near(t0, t1),
                    Clue::Near(t0, same_cat),
                    Clue::Near(t0, t0),
                    Clue::Directional {
                        left: t0,
                        right: t1,
                    },
                    Clue::Directional {
                        left: t0,
                        right: same_cat,
                    },
                    Clue::Directional {
                        left: t0,
                        right: t0,
                    },
                ];
                for clue in clues {
                    let mut fast = base;
                    let mut reference = base;
                    let fast_changed = super::filter_clue(&mut fast, clue);
                    let ref_changed = ref_filter_clue(&mut reference, clue);
                    assert_eq!((fast_changed, fast), (ref_changed, reference), "{clue:?}");
                }
                for &m2 in &sample_masks {
                    let mut base3 = base;
                    base3.restrict(t2, m2);
                    for clue in [
                        Clue::Between {
                            middle: t0,
                            a: t1,
                            b: t2,
                        },
                        Clue::Between {
                            middle: t0,
                            a: same_cat,
                            b: t2,
                        },
                        Clue::Between {
                            middle: t0,
                            a: t0,
                            b: t2,
                        },
                    ] {
                        let mut fast = base3;
                        let mut reference = base3;
                        let fast_changed = super::filter_clue(&mut fast, clue);
                        let ref_changed = ref_filter_clue(&mut reference, clue);
                        assert_eq!((fast_changed, fast), (ref_changed, reference), "{clue:?}");
                    }
                }
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod properties {
    use super::tests::ref_filter_clue;
    use super::{deduce, deduce_with_stats, filter_clue, Candidates};
    use crate::clue::Clue;
    use crate::grid::{Board, Tile, MAX_DIMENSION};
    use crate::testing::{all_clues, all_tiles};
    use proptest::prelude::*;
    use proptest::sample::Index;

    /// A category's tiles in some order: entry `i` is where tile `i` sits.
    fn places() -> impl Strategy<Value = Vec<u8>> {
        Just((0..5).collect::<Vec<u8>>()).prop_shuffle()
    }

    proptest! {
        #[test]
        fn true_clues_never_rule_out_the_solution_and_both_paths_agree(
            solution in [places(), places(), places()],
            picks in prop::collection::vec(any::<Index>(), 1..16),
        ) {
            let board = Board::new(3, 5).unwrap();
            let place = |t: Tile| {
                solution
                    .get(usize::from(t.category))?
                    .get(usize::from(t.index))
                    .copied()
            };
            let mut truths = all_clues(board);
            truths.retain(|clue| clue.eval(place) == Some(true));
            let clues: Vec<Clue> = picks.iter().map(|pick| *pick.get(&truths)).collect();

            let fast = deduce(board, &clues);
            prop_assert_eq!(fast, deduce_with_stats(board, &clues).0);
            for tile in all_tiles(board) {
                let bit = 1u8 << place(tile).unwrap();
                prop_assert!(fast.mask(tile) & bit != 0, "{:?} lost its place", tile);
            }
        }

        #[test]
        fn bitmask_filter_matches_reference_for_all_boards_and_masks(
            cats in 2u8..=MAX_DIMENSION,
            pos in 2u8..=MAX_DIMENSION,
            m0 in any::<u8>(),
            m1 in any::<u8>(),
            m2 in any::<u8>(),
            c0 in 0u8..MAX_DIMENSION,
            c1 in 0u8..MAX_DIMENSION,
            c2 in 0u8..MAX_DIMENSION,
            i0 in 0u8..MAX_DIMENSION,
            i1 in 0u8..MAX_DIMENSION,
            i2 in 0u8..MAX_DIMENSION,
            open_pos in 0u8..12,
        ) {
            let board = Board::new(cats, pos).unwrap();
            let t0 = Tile { category: c0 % cats, index: i0 % pos };
            let t1 = Tile { category: c1 % cats, index: i1 % pos };
            let t2 = Tile { category: c2 % cats, index: i2 % pos };
            let all = u8::MAX >> (MAX_DIMENSION - pos);
            let mut state = Candidates::new(board);
            for (t, m) in [(t0, m0 & all), (t1, m1 & all), (t2, m2 & all)] {
                for p in 0..pos {
                    if m & (1u8 << p) == 0 {
                        state = state.without_tile_at(t, p);
                    }
                }
            }
            let clues = [
                Clue::Open { tile: t0, position: open_pos },
                Clue::Vertical(t0, t1),
                Clue::Near(t0, t1),
                Clue::Directional { left: t0, right: t1 },
                Clue::Between { middle: t0, a: t1, b: t2 },
            ];
            for clue in clues {
                let mut fast = state;
                let mut reference = state;
                let fc = filter_clue(&mut fast, clue);
                let rc = ref_filter_clue(&mut reference, clue);
                prop_assert_eq!(fc, rc);
                prop_assert_eq!(fast, reference);
                prop_assert_eq!(fast.is_solved(), fast.to_grid().is_some());
            }
        }
    }
}

/// Bounded model checks, run by Kani in the nightly job and before release.
#[cfg(kani)]
mod proofs {
    use super::{filter_clue, Candidates};
    use crate::clue::Clue;
    use crate::grid::{Board, Tile};

    fn clue_tiles(clue: Clue) -> ([Tile; 3], usize) {
        let zero = Tile {
            category: 0,
            index: 0,
        };
        match clue {
            Clue::Open { tile, .. } => ([tile, zero, zero], 1),
            Clue::Near(a, b) | Clue::Vertical(a, b) | Clue::Directional { left: a, right: b } => {
                ([a, b, zero], 2)
            }
            Clue::Between { middle, a, b } => ([middle, a, b], 3),
        }
    }

    fn distinct_within_category(
        [t0, t1, t2]: [Tile; 3],
        [p0, p1, p2]: [u8; 3],
        len: usize,
    ) -> bool {
        let same_cat_clash = |a: Tile, pa: u8, b: Tile, pb: u8| {
            a.category == b.category && a.index != b.index && pa == pb
        };
        if len >= 2 && same_cat_clash(t0, p0, t1, p1) {
            return false;
        }
        if len >= 3 && (same_cat_clash(t0, p0, t2, p2) || same_cat_clash(t1, p1, t2, p2)) {
            return false;
        }
        true
    }

    fn any_tile() -> Tile {
        Tile {
            category: kani::any(),
            index: kani::any(),
        }
    }

    fn any_clue() -> Clue {
        let kind: u8 = kani::any();
        match kind % 5 {
            0 => Clue::Near(any_tile(), any_tile()),
            1 => Clue::Directional {
                left: any_tile(),
                right: any_tile(),
            },
            2 => Clue::Vertical(any_tile(), any_tile()),
            3 => Clue::Between {
                middle: any_tile(),
                a: any_tile(),
                b: any_tile(),
            },
            _ => Clue::Open {
                tile: any_tile(),
                position: kani::any(),
            },
        }
    }

    /// `with_tile_at` and `without_tile_at` never panic for any tile or
    /// position, even out of range, and update the tile's bit accurately.
    #[kani::proof]
    #[kani::unwind(10)]
    fn with_and_without_tile_at_never_panic() {
        let categories: u8 = kani::any();
        let positions: u8 = kani::any();
        kani::assume((1..=4).contains(&categories) && (1..=4).contains(&positions));
        let Ok(board) = Board::new(categories, positions) else {
            return;
        };
        let tile = any_tile();
        let position: u8 = kani::any();

        let base = Candidates::new(board);
        let with = base.with_tile_at(tile, position);
        let without = base.without_tile_at(tile, position);

        if tile.category < categories && tile.index < positions && position < positions {
            let bit = 1u8 << position;
            assert_eq!(with.mask(tile), bit);
            assert_eq!(without.mask(tile) & bit, 0);
        }
    }

    /// Soundness of `filter_clue`: if a valid assignment for the clue's tiles
    /// satisfies `Clue::eval` and is present in the candidate masks, then
    /// `filter_clue` never clears any bit of that assignment.
    #[kani::proof]
    #[kani::unwind(6)]
    fn filter_clue_never_clears_a_valid_assignment() {
        let Ok(board) = Board::new(3, 3) else {
            return;
        };
        let clue = any_clue();
        kani::assume(clue.is_well_formed(board));

        let ([t0, t1, t2], len) = clue_tiles(clue);
        let mut state = Candidates::new(board);

        let mut pick_pos = |tile: Tile| -> u8 {
            let keep = kani::any::<u8>() & 0b111;
            state.restrict(tile, keep);
            let pos: u8 = kani::any();
            kani::assume(pos < board.positions());
            kani::assume((state.mask(tile) >> pos) & 1 == 1);
            pos
        };
        let p0 = pick_pos(t0);
        let p1 = if len >= 2 { pick_pos(t1) } else { 0 };
        let p2 = if len >= 3 { pick_pos(t2) } else { 0 };

        kani::assume(distinct_within_category([t0, t1, t2], [p0, p1, p2], len));

        let place = |t: Tile| {
            if t == t0 {
                Some(p0)
            } else if len >= 2 && t == t1 {
                Some(p1)
            } else if len >= 3 && t == t2 {
                Some(p2)
            } else {
                None
            }
        };
        kani::assume(clue.eval(place) == Some(true));

        let b0 = state.mask(t0);
        let b1 = if len >= 2 { state.mask(t1) } else { 0 };
        let b2 = if len >= 3 { state.mask(t2) } else { 0 };

        let _ = filter_clue(&mut state, clue);

        let check = |tile: Tile, pos: u8, prev: u8| {
            let after = state.mask(tile);
            assert!((after >> pos) & 1 == 1);
            assert_eq!(after & !prev, 0);
        };
        check(t0, p0, b0);
        if len >= 2 {
            check(t1, p1, b1);
        }
        if len >= 3 {
            check(t2, p2, b2);
        }
    }

    /// Equivalence between `filter_clue` and `Clue::eval`: when every tile
    /// mentioned by a well-formed clue is pinned to a single valid position,
    /// `filter_clue` avoids contradiction if and only if `Clue::eval` holds.
    #[kani::proof]
    #[kani::unwind(6)]
    fn filter_clue_agrees_with_clue_eval() {
        let Ok(board) = Board::new(3, 4) else {
            return;
        };
        let clue = any_clue();
        kani::assume(clue.is_well_formed(board));

        let ([t0, t1, t2], len) = clue_tiles(clue);
        let mut state = Candidates::new(board);

        let mut pin = |tile: Tile| -> u8 {
            let pos: u8 = kani::any();
            kani::assume(pos < board.positions());
            state = state.with_tile_at(tile, pos);
            pos
        };
        let p0 = pin(t0);
        let p1 = if len >= 2 { pin(t1) } else { 0 };
        let p2 = if len >= 3 { pin(t2) } else { 0 };

        kani::assume(distinct_within_category([t0, t1, t2], [p0, p1, p2], len));

        let place = |t: Tile| {
            if t == t0 {
                Some(p0)
            } else if len >= 2 && t == t1 {
                Some(p1)
            } else if len >= 3 && t == t2 {
                Some(p2)
            } else {
                None
            }
        };
        let eval_holds = clue.eval(place);

        let _ = filter_clue(&mut state, clue);
        assert_eq!(eval_holds, Some(!state.is_contradiction()));
    }
}
