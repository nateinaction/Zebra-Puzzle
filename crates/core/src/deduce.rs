//! Deduction rule set (shipped with `GENERATOR_VERSION = 3`).
//!
//! Three local constraint-propagation rules repeat to a fixed point:
//!
//! 1. **Clue consistency:** a tile keeps a position only if the clue can
//!    still be satisfied with it, given where the clue's other tiles may be.
//! 2. **Naked single:** a tile left with one position removes it from the
//!    other tiles of its category.
//! 3. **Hidden single:** a position only one tile of a category can take
//!    belongs to that tile.
//!
//! When local propagation stalls without solving or contradicting, one
//! bounded branching rule applies:
//!
//! 4. **1-ply `Either` branch refutation:** for each live `Either` clue, test
//!    each of its two branches under at most `EITHER_SHAVE_MAX_SWEEPS` (6)
//!    sweeps of local propagation; if one branch hits a contradiction, commit
//!    the other branch and resume local propagation.
//!
//! There is no guessing and no recursive backtracking.

use crate::clue::Clue;
use crate::grid::{Board, Grid, Tile, MAX_POSITIONS};
use crate::tile_mask::{DirtyTiles, TileMask};

/// Inline stack threshold: boards up to `8x8` fit in 64 bytes with zero heap
/// allocation, keeping small-board generation fast.
const SMALL_CATS: usize = 8;
const SMALL_POS: usize = 8;
// Position masks are one bit per position in a `u16`.
const _: () = {
    assert!(MAX_POSITIONS <= 16);
};

/// Bitmask for a single position, or `0` if out of range.
#[inline]
fn pos_bit(position: u8) -> u16 {
    1u16.checked_shl(u32::from(position)).unwrap_or(0)
}

/// Positions that leave at least one *different* position available in `m`.
#[inline]
pub(crate) const fn other_pos(m: u16) -> u16 {
    if m == 0 {
        0
    } else if m.is_power_of_two() {
        !m
    } else {
        u16::MAX
    }
}

/// True when both branches of a [`Clue::Either`] still have at least one valid
/// tuple under `state`, so neither branch is already ruled out.
#[inline]
pub(crate) fn both_branches_live(
    state: &Candidates,
    tile: Tile,
    first: Tile,
    second: Tile,
) -> bool {
    let (ma, mb, mc) = (state.mask(tile), state.mask(first), state.mask(second));
    let branch_first = (ma & mb) & other_pos(mc);
    let branch_second = (ma & mc) & other_pos(mb);
    branch_first != 0 && branch_second != 0
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MaskStore {
    /// Inline storage for boards up to `8x8`: 64 bytes, zero heap allocation.
    Small([[u8; SMALL_POS]; SMALL_CATS]),
    /// Dynamically sized flat storage (`categories * positions`) for larger boards.
    Large(Vec<u16>),
}

/// For every tile, the set of positions it could still take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidates {
    board: Board,
    masks: MaskStore,
}

impl Candidates {
    /// Every tile may take every position.
    #[must_use]
    pub fn new(board: Board) -> Self {
        let all = board.all_positions();
        let cats = usize::from(board.categories());
        let pos = usize::from(board.positions());
        let masks = if cats <= SMALL_CATS && pos <= SMALL_POS {
            let mut small = [[0u8; SMALL_POS]; SMALL_CATS];
            let all_u8 = u8::try_from(all & 0xff).unwrap_or(0);
            for row in small.iter_mut().take(cats) {
                for slot in row.iter_mut().take(pos) {
                    *slot = all_u8;
                }
            }
            MaskStore::Small(small)
        } else {
            MaskStore::Large(vec![all; cats * pos])
        };
        Self { board, masks }
    }

    /// Copies `other`'s masks into `self`, reusing heap storage when both
    /// have the same board size.
    pub(crate) fn copy_from(&mut self, other: &Self) {
        self.board = other.board;
        match (&mut self.masks, &other.masks) {
            (MaskStore::Small(dst), MaskStore::Small(src)) => *dst = *src,
            (MaskStore::Large(dst), MaskStore::Large(src)) => {
                dst.clear();
                dst.extend_from_slice(src);
            }
            _ => self.masks = other.masks.clone(),
        }
    }

    /// The positions a tile may still take, one bit each (bit 0 is the first
    /// position). A tile not on the board has none.
    #[must_use]
    #[inline]
    pub fn mask(&self, tile: Tile) -> u16 {
        let c = usize::from(tile.category);
        let i = usize::from(tile.index);
        match &self.masks {
            MaskStore::Small(rows) => rows
                .get(c)
                .and_then(|row| row.get(i))
                .map_or(0, |&m| u16::from(m)),
            MaskStore::Large(flat) => {
                let pos = usize::from(self.board.positions());
                if c < usize::from(self.board.categories()) && i < pos {
                    flat.get(c * pos + i).copied().unwrap_or(0)
                } else {
                    0
                }
            }
        }
    }

    /// True when some tile has no position left, or some position in a
    /// category has no tile left, so the clues contradict each other.
    #[must_use]
    pub fn is_contradiction(&self) -> bool {
        let cats = usize::from(self.board.categories());
        let pos = usize::from(self.board.positions());
        let all = self.board.all_positions();
        match &self.masks {
            MaskStore::Small(rows) => {
                let all_u8 = u8::try_from(all & 0xff).unwrap_or(0);
                rows.iter().take(cats).any(|row| {
                    let mut seen = 0u8;
                    for &m in row.iter().take(pos) {
                        if m == 0 {
                            return true;
                        }
                        seen |= m;
                    }
                    seen != all_u8
                })
            }
            MaskStore::Large(flat) => flat.chunks_exact(pos).take(cats).any(|row| {
                let mut seen = 0u16;
                for &m in row {
                    if m == 0 {
                        return true;
                    }
                    seen |= m;
                }
                seen != all
            }),
        }
    }

    /// True when every tile is down to one distinct position, so [`Self::to_grid`]
    /// would return `Some`.
    #[must_use]
    pub fn is_solved(&self) -> bool {
        let cats = usize::from(self.board.categories());
        let pos = usize::from(self.board.positions());
        let all = self.board.all_positions();
        match &self.masks {
            MaskStore::Small(rows) => {
                let all_u8 = u8::try_from(all & 0xff).unwrap_or(0);
                rows.iter().take(cats).all(|row| {
                    let mut seen = 0u8;
                    for &m in row.iter().take(pos) {
                        if !m.is_power_of_two() {
                            return false;
                        }
                        seen |= m;
                    }
                    seen == all_u8
                })
            }
            MaskStore::Large(flat) => flat.chunks_exact(pos).take(cats).all(|row| {
                let mut seen = 0u16;
                for &m in row {
                    if !m.is_power_of_two() {
                        return false;
                    }
                    seen |= m;
                }
                seen == all
            }),
        }
    }

    /// The solved grid, if every tile is down to one position.
    #[must_use]
    pub fn to_grid(&self) -> Option<Grid> {
        let cats = usize::from(self.board.categories());
        let pos = usize::from(self.board.positions());
        let cells: Vec<Vec<u8>> = (0..cats)
            .map(|c| {
                let category = u8::try_from(c).ok()?;
                (0..self.board.positions())
                    .map(|p| {
                        let bit = 1u16 << p;
                        let at = (0..pos).find(|&i| {
                            u8::try_from(i)
                                .ok()
                                .is_some_and(|index| self.mask(Tile { category, index }) == bit)
                        })?;
                        u8::try_from(at).ok()
                    })
                    .collect::<Option<Vec<u8>>>()
            })
            .collect::<Option<Vec<_>>>()?;
        Grid::new(self.board, cells).ok()
    }

    /// Bit mask for `position`, or `0` when `position` is not on the board.
    fn position_bit(&self, position: u8) -> u16 {
        if position < self.board.positions() {
            1u16.checked_shl(u32::from(position)).unwrap_or(0)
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
    fn restrict(&mut self, tile: Tile, keep: u16) -> bool {
        let c = usize::from(tile.category);
        let i = usize::from(tile.index);
        match &mut self.masks {
            MaskStore::Small(rows) => {
                let keep_u8 = u8::try_from(keep & 0xff).unwrap_or(0);
                let slot = rows.get_mut(c).and_then(|row| row.get_mut(i));
                match slot {
                    Some(mask) if *mask & !keep_u8 != 0 => {
                        *mask &= keep_u8;
                        true
                    }
                    _ => false,
                }
            }
            MaskStore::Large(flat) => {
                let pos = usize::from(self.board.positions());
                if c >= usize::from(self.board.categories()) || i >= pos {
                    return false;
                }
                match flat.get_mut(c * pos + i) {
                    Some(mask) if *mask & !keep != 0 => {
                        *mask &= keep;
                        true
                    }
                    _ => false,
                }
            }
        }
    }

    /// Removes positions outside `keep` from a tile, recording it in `dirty`
    /// when any candidate bit was cleared.
    #[inline]
    fn restrict_into(&mut self, tile: Tile, keep: u16, dirty: &mut DirtyTiles) {
        if self.restrict(tile, keep) {
            dirty.push(tile);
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

/// Maximum GAC sweeps allowed when testing one branch of a [`Clue::Either`]
/// for contradiction (1-ply Either-guided refutation, issue #163).
const EITHER_SHAVE_MAX_SWEEPS: u32 = 6;
/// Hard bound on Either-refutation rounds per deduction call.
const MAX_SHAVE_ROUNDS: usize = 64;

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
pub fn narrow(mut state: Candidates, clues: &[Clue]) -> Candidates {
    let full = TileMask::full(state.board);
    narrow_dirty_in_place(&mut state, clues, &full, true, &mut NoStats);
    shave_either_in_place(&mut state, clues, &mut NoStats);
    state
}

/// Applies the rules to `state` until nothing changes, returning both the
/// resulting [`Candidates`] and deterministic [`DeduceStats`].
#[must_use]
pub fn narrow_with_stats(mut state: Candidates, clues: &[Clue]) -> (Candidates, DeduceStats) {
    let mut metrics = DeduceStats::default();
    let full = TileMask::full(state.board);
    narrow_dirty_in_place(&mut state, clues, &full, true, &mut metrics);
    shave_either_in_place(&mut state, clues, &mut metrics);
    (state, metrics)
}

/// Applies the rules to a fresh board with an internal diagnostic `sink`.
pub(crate) fn deduce_with_sink<S: DeduceSink>(
    board: Board,
    clues: &[Clue],
    sink: &mut S,
) -> Candidates {
    let mut state = Candidates::new(board);
    let full = TileMask::full(board);
    narrow_dirty_in_place(&mut state, clues, &full, true, sink);
    shave_either_in_place(&mut state, clues, sink);
    state
}

struct RefuteScratch {
    prev_dirty: TileMask,
    active_dirty: TileMask,
    sweep_dirty: TileMask,
    singles_seed: TileMask,
    singles_out: TileMask,
}

impl RefuteScratch {
    fn new(board: Board) -> Self {
        Self {
            prev_dirty: TileMask::empty(board),
            active_dirty: TileMask::empty(board),
            sweep_dirty: TileMask::empty(board),
            singles_seed: TileMask::empty(board),
            singles_out: TileMask::empty(board),
        }
    }
}

/// Runs at most `max_sweeps` of local GAC from `initial_dirty` and returns
/// `true` iff `state` reaches a contradiction within that bound.
fn gac_bounded_refutes(
    state: &mut Candidates,
    clues: &[Clue],
    initial_dirty: DirtyTiles,
    max_sweeps: u32,
    scratch: &mut RefuteScratch,
) -> bool {
    if state.is_contradiction() {
        return true;
    }
    scratch.prev_dirty.clear();
    scratch.prev_dirty.insert_many(initial_dirty);
    if scratch.prev_dirty.is_empty() {
        return false;
    }
    scratch.singles_seed.copy_from(&scratch.prev_dirty);

    for _ in 0..max_sweeps {
        scratch.sweep_dirty.clear();
        scratch.active_dirty.copy_from(&scratch.prev_dirty);
        for &clue in clues {
            if matches!(clue, Clue::Open { .. }) {
                continue;
            }
            if !scratch.active_dirty.is_full() && !scratch.active_dirty.intersects_clue(clue) {
                continue;
            }
            let bits = filter_clue_dirty(state, clue);
            if !bits.is_empty() {
                scratch.sweep_dirty.insert_many(bits);
                scratch.active_dirty.insert_many(bits);
            }
        }
        scratch.singles_seed.or_assign(&scratch.sweep_dirty);
        scratch.singles_out.clear();
        apply_singles_fixed_point(state, &scratch.singles_seed, &mut scratch.singles_out);
        scratch.singles_seed.clear();
        if state.is_contradiction() {
            return true;
        }
        scratch.prev_dirty.copy_from(&scratch.sweep_dirty);
        scratch.prev_dirty.or_assign(&scratch.singles_out);
        if scratch.prev_dirty.is_empty() {
            return false;
        }
    }
    state.is_contradiction()
}

/// 1-ply refutation over live [`Clue::Either`] branches: when local GAC stalls
/// without solving or contradicting, tests each live branch (`tile == first`
/// and `tile == second`) under bounded local GAC (`EITHER_SHAVE_MAX_SWEEPS`).
/// If one branch hits a contradiction, commits the opposite branch and resumes
/// local GAC. Never recurses and never guesses.
pub(crate) fn shave_either_in_place<S: DeduceSink>(
    state: &mut Candidates,
    clues: &[Clue],
    sink: &mut S,
) {
    if state.is_solved()
        || state.is_contradiction()
        || !clues.iter().any(|c| matches!(c, Clue::Either { .. }))
    {
        return;
    }
    let mut trial = state.clone();
    let mut scratch = RefuteScratch::new(state.board);
    for _ in 0..MAX_SHAVE_ROUNDS {
        if state.is_solved() || state.is_contradiction() {
            break;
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
            if !both_branches_live(state, tile, first, second) {
                continue;
            }

            trial.copy_from(state);
            let d1 = filter_clue_dirty(&mut trial, Clue::Vertical(tile, first));
            if gac_bounded_refutes(&mut trial, clues, d1, EITHER_SHAVE_MAX_SWEEPS, &mut scratch) {
                let committed = filter_clue_dirty(state, Clue::Vertical(tile, second));
                if !committed.is_empty() {
                    propagate_after_shave(state, clues, committed, sink);
                    progress = true;
                    break;
                }
            }

            trial.copy_from(state);
            let d2 = filter_clue_dirty(&mut trial, Clue::Vertical(tile, second));
            if gac_bounded_refutes(&mut trial, clues, d2, EITHER_SHAVE_MAX_SWEEPS, &mut scratch) {
                let committed = filter_clue_dirty(state, Clue::Vertical(tile, first));
                if !committed.is_empty() {
                    propagate_after_shave(state, clues, committed, sink);
                    progress = true;
                    break;
                }
            }
        }
        if !progress {
            break;
        }
    }
}

fn propagate_after_shave<S: DeduceSink>(
    state: &mut Candidates,
    clues: &[Clue],
    committed: DirtyTiles,
    sink: &mut S,
) {
    if S::TRACK_DETAILS {
        let full = TileMask::full(state.board);
        narrow_dirty_in_place(state, clues, &full, true, sink);
    } else {
        narrow_from_dirty_tiles(state, clues, committed, false, sink);
    }
}

/// Applies the rules to `state` in place, seeding propagation with the
/// `initial_dirty` tile set.
///
/// When `check_opens` is `false`, `Clue::Open` entries in `clues` are assumed
/// already applied to `state` and skipped. When `S::TRACK_DETAILS` is `true`,
/// every clue is evaluated on every sweep to preserve exact [`DeduceStats`]
/// semantics.
pub(crate) fn narrow_dirty_in_place<S: DeduceSink>(
    state: &mut Candidates,
    clues: &[Clue],
    initial_dirty: &TileMask,
    check_opens: bool,
    sink: &mut S,
) {
    let board = state.board;
    let max_sweeps = usize::from(board.categories())
        * usize::from(board.positions())
        * usize::from(board.positions())
        + 1;
    if S::TRACK_DETAILS {
        let mut dirty_singles = TileMask::full(board);
        let mut clue_dirty = TileMask::empty(board);
        let mut singles_input = TileMask::empty(board);
        for _ in 0..max_sweeps {
            sink.on_sweep();
            clue_dirty.clear();
            let mut relational_changed = false;
            for &clue in clues {
                let bits = filter_clue_dirty(state, clue);
                let narrowed = !bits.is_empty();
                sink.on_clue_application(narrowed);
                if narrowed {
                    clue_dirty.insert_many(bits);
                    if !matches!(clue, Clue::Open { .. }) {
                        relational_changed = true;
                    }
                }
            }
            singles_input.copy_from(&dirty_singles);
            singles_input.or_assign(&clue_dirty);
            dirty_singles.clear();
            apply_singles_pass(state, &singles_input, &mut dirty_singles, sink);
            if relational_changed {
                sink.on_relational_sweep();
            }
            if clue_dirty.is_empty() && dirty_singles.is_empty() {
                break;
            }
        }
        return;
    }

    let mut prev_dirty = initial_dirty.clone();
    let mut active_dirty = TileMask::empty(board);
    let mut sweep_dirty = TileMask::empty(board);
    let mut singles_seed = initial_dirty.clone();
    let mut singles_out = TileMask::empty(board);
    let mut run_opens = check_opens;
    for _ in 0..max_sweeps {
        sink.on_sweep();
        sweep_dirty.clear();
        active_dirty.copy_from(&prev_dirty);
        for &clue in clues {
            if !run_opens && matches!(clue, Clue::Open { .. }) {
                continue;
            }
            if !active_dirty.is_full() && !active_dirty.intersects_clue(clue) {
                continue;
            }
            let bits = filter_clue_dirty(state, clue);
            if !bits.is_empty() {
                sweep_dirty.insert_many(bits);
                active_dirty.insert_many(bits);
            }
        }
        run_opens = false;
        singles_seed.or_assign(&sweep_dirty);
        singles_out.clear();
        apply_singles_fixed_point(state, &singles_seed, &mut singles_out);
        singles_seed.clear();
        prev_dirty.copy_from(&sweep_dirty);
        prev_dirty.or_assign(&singles_out);
        if prev_dirty.is_empty() {
            break;
        }
    }
}

/// Applies the rules to `state` from a single clue's [`DirtyTiles`] in place.
pub(crate) fn narrow_from_dirty_tiles<S: DeduceSink>(
    state: &mut Candidates,
    clues: &[Clue],
    dirty: DirtyTiles,
    check_opens: bool,
    sink: &mut S,
) {
    let mut mask = TileMask::empty(state.board);
    mask.insert_many(dirty);
    narrow_dirty_in_place(state, clues, &mask, check_opens, sink);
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
    !filter_clue_dirty(state, clue).is_empty()
}

/// Restricts each tile named by `clue` and returns the tiles whose candidate mask narrowed.
pub(crate) fn filter_clue_dirty(state: &mut Candidates, clue: Clue) -> DirtyTiles {
    let mut dirty = DirtyTiles::EMPTY;
    match clue {
        Clue::Open { tile, position } => state.restrict_into(tile, pos_bit(position), &mut dirty),
        Clue::Vertical(a, b) => {
            let (ma, mb) = (state.mask(a), state.mask(b));
            if a.category == b.category {
                let keep = if a == b && ma.count_ones() >= 2 {
                    ma
                } else {
                    0
                };
                state.restrict_into(a, keep, &mut dirty);
                state.restrict_into(b, keep, &mut dirty);
                return dirty;
            }
            let common = ma & mb;
            state.restrict_into(a, common, &mut dirty);
            state.restrict_into(b, common, &mut dirty);
        }
        Clue::Near(a, b) => {
            let (ma, mb) = (state.mask(a), state.mask(b));
            if a == b {
                state.restrict_into(a, 0, &mut dirty);
                return dirty;
            }
            let keep_a = (mb << 1) | (mb >> 1);
            let keep_b = (ma << 1) | (ma >> 1);
            state.restrict_into(a, keep_a, &mut dirty);
            state.restrict_into(b, keep_b, &mut dirty);
        }
        Clue::Directional { left, right } => {
            let (ml, mr) = (state.mask(left), state.mask(right));
            if ml == 0 || mr == 0 || left == right {
                state.restrict_into(left, 0, &mut dirty);
                state.restrict_into(right, 0, &mut dirty);
                return dirty;
            }
            let max_r = u16::BITS - 1 - mr.leading_zeros();
            let keep_l = (1u16 << max_r) - 1;
            let keep_r = u16::MAX.checked_shl(ml.trailing_zeros() + 1).unwrap_or(0);
            state.restrict_into(left, keep_l, &mut dirty);
            state.restrict_into(right, keep_r, &mut dirty);
        }
        Clue::Between { middle, a, b } => {
            let (mm, ma, mb) = (state.mask(middle), state.mask(a), state.mask(b));
            if middle == a || middle == b || a == b {
                state.restrict_into(middle, 0, &mut dirty);
                state.restrict_into(a, 0, &mut dirty);
                state.restrict_into(b, 0, &mut dirty);
                return dirty;
            }
            let mid_fwd = mm & (ma << 1) & (mb >> 1);
            let mid_rev = mm & (mb << 1) & (ma >> 1);
            let keep_m = mid_fwd | mid_rev;
            let keep_a = (mid_fwd >> 1) | (mid_rev << 1);
            let keep_b = (mid_fwd << 1) | (mid_rev >> 1);
            state.restrict_into(middle, keep_m, &mut dirty);
            state.restrict_into(a, keep_a, &mut dirty);
            state.restrict_into(b, keep_b, &mut dirty);
        }
        Clue::Either {
            tile,
            first,
            second,
        } => {
            let (ma, mb, mc) = (state.mask(tile), state.mask(first), state.mask(second));
            if first == second
                || first.category != second.category
                || tile.category == first.category
            {
                state.restrict_into(tile, 0, &mut dirty);
                state.restrict_into(first, 0, &mut dirty);
                state.restrict_into(second, 0, &mut dirty);
                return dirty;
            }
            let keep_a = (mb & other_pos(mc)) | (mc & other_pos(mb));
            let keep_b = (ma & other_pos(mc)) | other_pos(ma & mc);
            let keep_c = (ma & other_pos(mb)) | other_pos(ma & mb);
            state.restrict_into(tile, keep_a, &mut dirty);
            state.restrict_into(first, keep_b, &mut dirty);
            state.restrict_into(second, keep_c, &mut dirty);
        }
    }
    dirty
}

/// Element of a category's candidate row (`u8` for small boards, `u16` for large).
trait MaskWord: Copy {
    fn to_u16(self) -> u16;
    fn from_u16(v: u16) -> Self;
}

impl MaskWord for u8 {
    #[inline]
    fn to_u16(self) -> u16 {
        u16::from(self)
    }

    #[inline]
    fn from_u16(v: u16) -> Self {
        u8::try_from(v & 0xff).unwrap_or(0)
    }
}

impl MaskWord for u16 {
    #[inline]
    fn to_u16(self) -> u16 {
        self
    }

    #[inline]
    fn from_u16(v: u16) -> Self {
        v
    }
}

fn apply_singles_pass_row<W: MaskWord, S: DeduceSink>(
    row: &mut [W],
    positions: u8,
    sink: &mut S,
) -> u16 {
    let pos = usize::from(positions);
    let mut single_once = 0u16;
    let mut single_twice = 0u16;
    let mut seen_once = 0u16;
    let mut seen_twice = 0u16;
    for &raw in row.iter().take(pos) {
        let m = raw.to_u16();
        seen_twice |= seen_once & m;
        seen_once |= m;
        if m.is_power_of_two() {
            single_twice |= single_once & m;
            single_once |= m;
        }
    }
    let mut row_changed = 0u16;
    if single_once & seen_twice != 0 {
        let mut cleared_union = 0u16;
        seen_once = 0;
        seen_twice = 0;
        let mut after_singles = 0u16;
        for (i, mask) in row.iter_mut().take(pos).enumerate() {
            let m = mask.to_u16();
            let clear = if m.is_power_of_two() && (m & single_twice == 0) {
                single_once & !m
            } else {
                single_once
            };
            let removed = m & clear;
            if removed != 0 {
                *mask = W::from_u16(m & !clear);
                cleared_union |= removed;
                row_changed |= 1u16 << i;
            }
            let cur = mask.to_u16();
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
            let bit = 1u16 << p;
            let mut only: Option<usize> = None;
            let mut multiple = false;
            for (i, &raw) in row.iter().take(pos).enumerate() {
                if raw.to_u16() & bit != 0 {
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
                        if mask.to_u16() != bit {
                            *mask = W::from_u16(bit);
                            sink.on_hidden_single();
                            row_changed |= 1u16 << i;
                        }
                    }
                }
            }
        }
    }
    row_changed
}

/// Runs one naked-single and hidden-single pass over dirty categories,
/// reporting exact per-single counters to `sink` and recording changed tiles
/// into `changed_tiles`.
fn apply_singles_pass<S: DeduceSink>(
    state: &mut Candidates,
    dirty_tiles: &TileMask,
    changed_tiles: &mut TileMask,
    sink: &mut S,
) {
    let board = state.board;
    let cats = usize::from(board.categories());
    let positions = board.positions();
    let pos = usize::from(positions);
    match &mut state.masks {
        MaskStore::Small(rows) => {
            for c in 0..cats {
                if !dirty_tiles.has_category(c) {
                    continue;
                }
                let Some(row) = rows.get_mut(c) else {
                    break;
                };
                let changed = apply_singles_pass_row(row, positions, sink);
                changed_tiles.or_category(c, changed);
            }
        }
        MaskStore::Large(flat) => {
            for c in 0..cats {
                if !dirty_tiles.has_category(c) {
                    continue;
                }
                let Some(row) = flat.get_mut(c * pos..(c + 1) * pos) else {
                    break;
                };
                let changed = apply_singles_pass_row(row, positions, sink);
                changed_tiles.or_category(c, changed);
            }
        }
    }
}

fn apply_singles_fixed_point_row<W: MaskWord>(row: &mut [W], pos: usize) -> u16 {
    let mut cat_changed = 0u16;
    for _ in 0..=pos {
        let mut single_once = 0u16;
        let mut single_twice = 0u16;
        let mut seen_once = 0u16;
        let mut seen_twice = 0u16;
        for &raw in row.iter().take(pos) {
            let m = raw.to_u16();
            seen_twice |= seen_once & m;
            seen_once |= m;
            if m.is_power_of_two() {
                single_twice |= single_once & m;
                single_once |= m;
            }
        }
        let mut step_changed = 0u16;
        if single_once & seen_twice != 0 {
            seen_once = 0;
            seen_twice = 0;
            let mut after_singles = 0u16;
            for (i, mask) in row.iter_mut().take(pos).enumerate() {
                let m = mask.to_u16();
                let clear = if m.is_power_of_two() && (m & single_twice == 0) {
                    single_once & !m
                } else {
                    single_once
                };
                if m & clear != 0 {
                    *mask = W::from_u16(m & !clear);
                    step_changed |= 1u16 << i;
                }
                let cur = mask.to_u16();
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
            let bit = 1u16 << hidden.trailing_zeros();
            hidden &= hidden - 1;
            for (i, mask) in row.iter_mut().take(pos).enumerate() {
                let cur = mask.to_u16();
                if cur & bit != 0 {
                    if cur != bit {
                        *mask = W::from_u16(bit);
                        step_changed |= 1u16 << i;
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
    cat_changed
}

/// Runs naked and hidden singles to a per-category fixed point for every
/// category with at least one bit set in `dirty_tiles`, recording all tiles
/// whose candidate mask narrowed into `changed_tiles`.
fn apply_singles_fixed_point(
    state: &mut Candidates,
    dirty_tiles: &TileMask,
    changed_tiles: &mut TileMask,
) {
    if dirty_tiles.is_empty() {
        return;
    }
    let board = state.board;
    let cats = usize::from(board.categories());
    let pos = usize::from(board.positions());
    match &mut state.masks {
        MaskStore::Small(rows) => {
            for c in 0..cats {
                if !dirty_tiles.has_category(c) {
                    continue;
                }
                let Some(row) = rows.get_mut(c) else {
                    break;
                };
                let changed = apply_singles_fixed_point_row(row, pos);
                changed_tiles.or_category(c, changed);
            }
        }
        MaskStore::Large(flat) => {
            for c in 0..cats {
                if !dirty_tiles.has_category(c) {
                    continue;
                }
                let Some(row) = flat.get_mut(c * pos..(c + 1) * pos) else {
                    break;
                };
                let changed = apply_singles_fixed_point_row(row, pos);
                changed_tiles.or_category(c, changed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{deduce, deduce_with_stats, narrow, narrow_with_stats, Candidates, DeduceStats};
    use crate::clue::Clue;
    use crate::testing::{board, tile};

    fn mask(c: &Candidates, category: u8, index: u8) -> u16 {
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

    // Worked example 5b: Either narrows to the union of its branches and
    // collapses once one branch is ruled out.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn either_narrows_to_branch_union_and_collapses() {
        let clues = [
            Clue::Open {
                tile: tile(1, 0),
                position: 0,
            },
            Clue::Open {
                tile: tile(1, 1),
                position: 2,
            },
            Clue::Either {
                tile: tile(0, 0),
                first: tile(1, 0),
                second: tile(1, 1),
            },
        ];
        let c = deduce(board(3, 4), &clues);
        assert_eq!(mask(&c, 0, 0), 0b0101);
        // Ruling out position 0 forces tile (0,0) onto position 2.
        let narrowed = narrow(c.without_tile_at(tile(0, 0), 0), &clues);
        assert_eq!(mask(&narrowed, 0, 0), 0b0100);
    }

    // Worked example 5b: when local GAC stalls with both Either branches live,
    // 1-ply branch refutation tests each branch under bounded GAC and commits
    // the surviving branch when the other leads to a contradiction.
    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn either_branch_refutation_solves_when_local_gac_stalls() {
        let b = board(3, 4);
        let clues = [
            Clue::Open {
                tile: tile(2, 2),
                position: 2,
            },
            Clue::Open {
                tile: tile(2, 1),
                position: 1,
            },
            Clue::Open {
                tile: tile(1, 0),
                position: 0,
            },
            Clue::Open {
                tile: tile(2, 0),
                position: 0,
            },
            Clue::Either {
                tile: tile(0, 1),
                first: tile(1, 2),
                second: tile(1, 3),
            },
            Clue::Between {
                middle: tile(2, 2),
                a: tile(1, 1),
                b: tile(0, 0),
            },
            Clue::Either {
                tile: tile(2, 1),
                first: tile(0, 1),
                second: tile(0, 3),
            },
            Clue::Near(tile(2, 1), tile(1, 3)),
        ];
        let mut gac_only = Candidates::new(b);
        let full = crate::tile_mask::TileMask::full(b);
        super::narrow_dirty_in_place(&mut gac_only, &clues, &full, true, &mut super::NoStats);
        assert!(!gac_only.is_solved(), "local GAC alone should stall");

        let solved = deduce(b, &clues);
        assert!(solved.is_solved(), "Either refutation should solve");
        let (with_stats, _) = deduce_with_stats(b, &clues);
        assert_eq!(solved, with_stats);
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
        // Ruling every tile of a category out of one position is also a contradiction.
        let no_first = (0..4).fold(Candidates::new(board(3, 4)), |c, i| {
            c.without_tile_at(tile(0, i), 0)
        });
        assert!(no_first.is_contradiction());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn out_of_range_positions_never_panic_or_wrap() {
        let start = Candidates::new(board(3, 4));
        for position in [4u8, 7, 8, 9, 255] {
            let placed = start.clone().with_tile_at(tile(0, 0), position);
            assert_eq!(mask(&placed, 0, 0), 0, "with_tile_at({position})");
            assert!(placed.is_contradiction(), "with_tile_at({position})");
            assert_eq!(mask(&placed, 0, 1), 0b1111);

            let ruled_out = start.clone().without_tile_at(tile(0, 0), position);
            assert_eq!(ruled_out, start, "without_tile_at({position})");
        }

        // Valid positions still narrow as expected.
        let fixed = start.clone().with_tile_at(tile(1, 2), 3);
        assert_eq!(mask(&fixed, 1, 2), 0b1000);
        let removed = start.without_tile_at(tile(1, 2), 0);
        assert_eq!(mask(&removed, 1, 2), 0b1110);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn out_of_range_positions_do_not_overflow_shifts() {
        let b = board(3, 4);
        let c = Candidates::new(b);
        let with_far = c.clone().with_tile_at(tile(0, 0), 8);
        assert_eq!(with_far.mask(tile(0, 0)), 0);
        assert!(with_far.is_contradiction());
        let without_far = c.clone().without_tile_at(tile(0, 0), 8);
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

    /// A 3x`N` board where only `category` is narrowed, to `masks`.
    fn with_row<const N: usize>(category: u8, masks: [u16; N]) -> Candidates {
        let positions = u8::try_from(N).expect("a small board");
        let mut state = Candidates::new(board(3, positions));
        for (index, keep) in (0..positions).zip(masks) {
            state.restrict(tile(category, index), keep);
        }
        state
    }

    /// Runs only the singles rules, checking that the counting path settles on
    /// the same candidates as the path used in play.
    fn singles(start: &Candidates) -> (Candidates, DeduceStats) {
        let (settled, stats) = narrow_with_stats(start.clone(), &[]);
        assert_eq!(settled, narrow(start.clone(), &[]));
        (settled, stats)
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_chain_of_naked_singles_runs_to_the_end_in_every_category() {
        for category in 0..3 {
            let start = with_row(category, [0b0001, 0b0011, 0b1110, 0b1110]);
            let settled = with_row(category, [0b0001, 0b0010, 0b1100, 0b1100]);
            assert_eq!(singles(&start).0, settled, "category {category}");
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_chain_of_hidden_singles_runs_to_the_end_in_every_category() {
        // Only tile 2 can take position 3. That leaves position 0 to tile 1.
        for category in 0..3 {
            let start = with_row(category, [0b0110, 0b0111, 0b1001, 0b0110]);
            let settled = with_row(category, [0b0110, 0b0001, 0b1000, 0b0110]);
            assert_eq!(singles(&start).0, settled, "category {category}");
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_hidden_single_exposed_by_a_naked_one_is_found_in_the_same_sweep() {
        let (c, stats) = singles(&with_row(1, [0b0001, 0b0111, 0b1101, 0b1101]));
        assert_eq!(c, with_row(1, [0b0001, 0b0010, 0b1100, 0b1100]));
        assert_eq!((stats.naked_singles, stats.hidden_singles), (1, 1));
        assert_eq!(stats.sweeps, 2);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_last_tile_of_a_pair_counts_as_a_naked_single() {
        let (c, stats) = singles(&with_row(0, [0b01, 0b11]));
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
                (0..crate::grid::MAX_POSITIONS)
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
        let mut support = vec![0u16; tiles.len()];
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
                    *s |= 1u16 << p;
                }
            }
        }
        let mut changed = false;
        for (&t, &keep) in tiles.iter().zip(&support) {
            changed |= state.restrict(t, keep);
        }
        changed
    }

    fn assert_filter_matches_ref(base: &Candidates, clue: Clue) {
        let mut fast = base.clone();
        let mut reference = base.clone();
        let fast_changed = super::filter_clue(&mut fast, clue);
        let ref_changed = ref_filter_clue(&mut reference, clue);
        assert_eq!((fast_changed, fast), (ref_changed, reference), "{clue:?}");
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn bitmask_filter_matches_reference_exhaustively_on_small_board() {
        let b = board(3, 4);
        let sample_masks = [0u16, 0b0001, 0b0010, 0b0100, 0b1000, 0b0101, 0b1010, 0b1111];
        let (t0, t1, t2, same_cat, same_cat_1) =
            (tile(0, 0), tile(1, 0), tile(2, 0), tile(0, 1), tile(1, 1));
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
                    assert_filter_matches_ref(&base, clue);
                }
                for &m2 in &sample_masks {
                    let mut base3 = base.clone();
                    base3.restrict(t2, m2);
                    base3.restrict(same_cat_1, m2);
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
                        Clue::Either {
                            tile: t0,
                            first: t1,
                            second: same_cat_1,
                        },
                        Clue::Either {
                            tile: t0,
                            first: t1,
                            second: t2,
                        },
                        Clue::Either {
                            tile: t0,
                            first: t1,
                            second: t1,
                        },
                        Clue::Either {
                            tile: t0,
                            first: same_cat,
                            second: tile(0, 2),
                        },
                    ] {
                        assert_filter_matches_ref(&base3, clue);
                    }
                }
            }
        }
    }
    #[test]
    fn shave_either_continues_past_noop_commit_to_later_either_clues() {
        // Construct a board where the first `Either` clue refutes branch 1
        // (emptying position 2 in category 1), yet committing branch 2 narrows
        // zero mask bits (`committed.is_empty()`). `shave_either_in_place`
        // must continue to the second `Either` clue instead of spinning
        // `MAX_SHAVE_ROUNDS` times on the first clue.
        let board = board(3, 4);
        let a0 = tile(0, 0);
        let a1 = tile(0, 1);
        let b0 = tile(1, 0);
        let b1 = tile(1, 1);
        let b2 = tile(1, 2);
        let b3 = tile(1, 3);
        let c0 = tile(2, 0);
        let c1 = tile(2, 1);
        let c2 = tile(2, 2);

        let mut state = Candidates::new(board)
            .without_tile_at(a0, 2)
            .without_tile_at(a0, 3)
            .without_tile_at(a1, 0)
            .without_tile_at(a1, 1)
            .without_tile_at(b0, 3)
            .without_tile_at(b1, 2)
            .without_tile_at(b1, 3)
            .without_tile_at(b2, 2)
            .without_tile_at(b3, 2)
            .without_tile_at(c0, 2)
            .without_tile_at(c0, 3)
            .with_tile_at(c1, 2)
            .with_tile_at(c2, 3);

        let clues = [
            Clue::Either {
                tile: a0,
                first: b0,
                second: b1,
            },
            Clue::Either {
                tile: a1,
                first: c1,
                second: c2,
            },
            Clue::Near(a1, c0),
        ];
        let mut metrics = super::DeduceStats::default();
        super::shave_either_in_place(&mut state, &clues, &mut metrics);
        assert_eq!(state.mask(a1), 1u16 << 2);
        assert!(
            metrics.sweeps < 10,
            "unexpected spin: {} sweeps",
            metrics.sweeps
        );
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod properties {
    use super::tests::ref_filter_clue;
    use super::{deduce, deduce_with_stats, filter_clue, Candidates};
    use crate::clue::Clue;
    use crate::grid::{Board, Tile, MAX_POSITIONS};
    use crate::testing::{all_clues, all_tiles};
    use proptest::prelude::*;
    use proptest::sample::Index;

    const SAMPLE_MAX_CATS: u8 = 50;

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
            prop_assert_eq!(&fast, &deduce_with_stats(board, &clues).0);
            for tile in all_tiles(board) {
                let bit = 1u16 << place(tile).unwrap();
                prop_assert!(fast.mask(tile) & bit != 0, "{:?} lost its place", tile);
            }
        }

        #[test]
        fn bitmask_filter_matches_reference_for_all_boards_and_masks(
            cats in 2u8..=SAMPLE_MAX_CATS,
            pos in 2u8..=MAX_POSITIONS,
            m0 in any::<u16>(),
            m1 in any::<u16>(),
            m2 in any::<u16>(),
            c0 in 0u8..SAMPLE_MAX_CATS,
            c1 in 0u8..SAMPLE_MAX_CATS,
            c2 in 0u8..SAMPLE_MAX_CATS,
            i0 in 0u8..MAX_POSITIONS,
            i1 in 0u8..MAX_POSITIONS,
            i2 in 0u8..MAX_POSITIONS,
            open_pos in 0u8..18,
        ) {
            let board = Board::new(cats, pos).unwrap();
            let t0 = Tile { category: c0 % cats, index: i0 % pos };
            let t1 = Tile { category: c1 % cats, index: i1 % pos };
            let t2 = Tile { category: c2 % cats, index: i2 % pos };
            let all = board.all_positions();
            let mut state = Candidates::new(board);
            for (t, m) in [(t0, m0 & all), (t1, m1 & all), (t2, m2 & all)] {
                for p in 0..pos {
                    if m & (1u16 << p) == 0 {
                        state = state.without_tile_at(t, p);
                    }
                }
            }
            let t1_alt = Tile {
                category: t1.category,
                index: (t1.index + 1) % pos,
            };
            let clues = [
                Clue::Open { tile: t0, position: open_pos },
                Clue::Vertical(t0, t1),
                Clue::Near(t0, t1),
                Clue::Directional { left: t0, right: t1 },
                Clue::Between { middle: t0, a: t1, b: t2 },
                Clue::Either { tile: t0, first: t1, second: t2 },
                Clue::Either { tile: t0, first: t1, second: t1_alt },
            ];
            for clue in clues {
                let mut fast = state.clone();
                let mut reference = state.clone();
                let fc = filter_clue(&mut fast, clue);
                let rc = ref_filter_clue(&mut reference, clue);
                prop_assert_eq!(fc, rc);
                prop_assert_eq!(&fast, &reference);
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
            Clue::Between { middle, a, b }
            | Clue::Either {
                tile: middle,
                first: a,
                second: b,
            } => ([middle, a, b], 3),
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
        match kind % 6 {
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
            4 => Clue::Either {
                tile: any_tile(),
                first: any_tile(),
                second: any_tile(),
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
        let with = base.clone().with_tile_at(tile, position);
        let without = base.without_tile_at(tile, position);

        if tile.category < categories && tile.index < positions && position < positions {
            let bit = 1u16 << position;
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
            let keep = kani::any::<u16>() & 0b111;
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

        let check = |tile: Tile, pos: u8, prev: u16| {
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
            state.set_tile_at(tile, pos);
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
