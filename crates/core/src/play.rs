//! Playing a puzzle: `Action` in, new state and `Outcome` out, plus a
//! semantic `View`.
//!
//! The state is a value. [`Play::step`] never changes it; it returns the
//! next one.

use crate::clue::Clue;
use crate::deduce::{filter_clue, narrow, Candidates};
use crate::grid::{Board, Tile};
use crate::puzzle::Puzzle;

/// How the game answers a wrong move. Fixed when the puzzle starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// A wrong move is refused with a warning and play continues.
    WarningOnly,
    /// A wrong move ends the puzzle in a loss.
    LossOnFail,
    /// Nothing is checked until the board is full.
    Quiet,
}

impl Failure {
    /// Every failure setting.
    pub const ALL: [Self; 3] = [Self::WarningOnly, Self::LossOnFail, Self::Quiet];

    /// A short stable name, used in addresses and stored data.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::WarningOnly => "warning",
            Self::LossOnFail => "loss",
            Self::Quiet => "quiet",
        }
    }

    /// The setting a token names.
    #[must_use]
    pub fn from_token(token: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.token() == token)
    }
}

/// Where a puzzle stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Still being played.
    InProgress,
    /// Finished with every cell correctly answered.
    Won,
    /// Finished unsolved.
    Lost,
}

/// One cell: a category and a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellId {
    /// The category (row).
    pub category: u8,
    /// The position (column).
    pub position: u8,
}

/// What the player can do. `tile` is an index within the cell's category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Answer the cell with this tile.
    Choose {
        /// The cell to answer.
        cell: CellId,
        /// The tile to place there.
        tile: u8,
    },
    /// Rule a tile out of a cell.
    Hide {
        /// The cell.
        cell: CellId,
        /// The tile to rule out.
        tile: u8,
    },
    /// Bring a hidden tile back as a candidate.
    Restore {
        /// The cell.
        cell: CellId,
        /// The tile to bring back.
        tile: u8,
    },
    /// Take back the cell's answer.
    Clear {
        /// The cell to clear.
        cell: CellId,
    },
}

/// Why an action did nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The puzzle is already won or lost.
    Finished,
    /// The cell or tile is not on the board.
    OutOfRange,
    /// The cell was given by an Open clue.
    Given,
    /// The tile is hidden in this cell or answered elsewhere in its category.
    NotACandidate,
    /// The cell already has an answer, so its candidates cannot change.
    Answered,
    /// The action would change nothing.
    NoChange,
}

/// What an action did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The action was applied and play goes on.
    Applied,
    /// A wrong move was refused. `broken` is the clue it contradicts.
    Warning {
        /// Index of the contradicted clue.
        broken: Option<usize>,
    },
    /// The action did nothing.
    Refused(Refusal),
    /// The action completed the puzzle correctly.
    Won,
    /// The puzzle ended unsolved. `broken` is a clue the play contradicts.
    Lost {
        /// Index of a contradicted clue.
        broken: Option<usize>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
struct CellState {
    hidden: u16,
    answer: Option<u8>,
    given: bool,
}

/// A puzzle in play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Play {
    puzzle: Puzzle,
    failure: Failure,
    /// Flat row-major board cells (`category * positions + position`).
    cells: Vec<CellState>,
    status: Status,
}

/// Bitmask of tiles already answered (or given) in a category row.
fn row_answered_mask(row: &[CellState]) -> u16 {
    row.iter()
        .filter_map(|cell| cell.answer)
        .fold(0u16, |mask, tile| mask | (1u16 << tile))
}

fn apply_action_to_candidates(state: &mut Candidates, action: Action) {
    match action {
        Action::Choose { cell, tile } => state.set_tile_at(
            Tile {
                category: cell.category,
                index: tile,
            },
            cell.position,
        ),
        Action::Hide { cell, tile } => state.clear_tile_at(
            Tile {
                category: cell.category,
                index: tile,
            },
            cell.position,
        ),
        Action::Restore { .. } | Action::Clear { .. } => {}
    }
}

/// Finds a non-Open clue that contradicts `base`, checking single clues first
/// to pinpoint an immediate violation before falling back to incremental
/// multi-clue narrowing.
fn find_relational_conflict(base: &Candidates, clues: &[Clue]) -> Option<usize> {
    if base.is_contradiction() {
        return None;
    }
    for (index, &clue) in clues.iter().enumerate() {
        if matches!(clue, Clue::Open { .. }) {
            continue;
        }
        let mut trial = base.clone();
        let changed = filter_clue(&mut trial, clue);
        if (changed || matches!(clue, Clue::Either { .. }))
            && (trial.is_contradiction() || narrow(trial, &[clue]).is_contradiction())
        {
            return Some(index);
        }
    }
    let mut prefix = Vec::with_capacity(clues.len());
    let mut state = base.clone();
    let mut has_either = false;
    for (index, &clue) in clues.iter().enumerate() {
        if matches!(clue, Clue::Open { .. }) {
            continue;
        }
        has_either |= matches!(clue, Clue::Either { .. });
        prefix.push(clue);
        let changed = filter_clue(&mut state, clue);
        if !changed && !has_either {
            continue;
        }
        if state.is_contradiction() {
            return Some(index);
        }
        state = narrow(state, &prefix);
        if state.is_contradiction() {
            return Some(index);
        }
    }
    None
}

/// Incremental prefix narrowing over every clue (including `Open`), used only
/// when `Open` clues alone contradict the move and no relational clue does.
fn find_any_conflict(base: &Candidates, clues: &[Clue]) -> Option<usize> {
    if base.is_contradiction() {
        return None;
    }
    let mut state = base.clone();
    let mut has_either = false;
    for (index, &clue) in clues.iter().enumerate() {
        has_either |= matches!(clue, Clue::Either { .. });
        let changed = filter_clue(&mut state, clue);
        if !changed && !has_either {
            continue;
        }
        if state.is_contradiction() {
            return Some(index);
        }
        if let Some(prefix) = clues.get(..=index) {
            state = narrow(state, prefix);
            if state.is_contradiction() {
                return Some(index);
            }
        }
    }
    None
}

impl Play {
    /// Starts a puzzle. Cells named by Open clues begin answered; if every
    /// cell is already given, the puzzle settles immediately.
    #[must_use]
    pub fn new(puzzle: Puzzle, failure: Failure) -> Self {
        let board = puzzle.board();
        let cats = usize::from(board.categories());
        let pos = usize::from(board.positions());
        let mut cells = vec![CellState::default(); cats * pos];
        let mut given_count = 0usize;
        for clue in puzzle.clues() {
            if let Clue::Open { tile, position } = *clue {
                if tile.category < board.categories() && position < board.positions() {
                    let slot =
                        cells.get_mut(usize::from(tile.category) * pos + usize::from(position));
                    if let Some(cell) = slot {
                        if !cell.given {
                            given_count += 1;
                        }
                        *cell = CellState {
                            hidden: 0,
                            answer: Some(tile.index),
                            given: true,
                        };
                    }
                }
            }
        }
        let mut play = Self {
            puzzle,
            failure,
            cells,
            status: Status::InProgress,
        };
        if given_count == cats * pos {
            let _ = play.settle(board);
        }
        play
    }

    /// Where the puzzle stands.
    #[must_use]
    pub const fn status(&self) -> Status {
        self.status
    }

    /// The board dimensions of this puzzle.
    #[must_use]
    pub const fn board(&self) -> Board {
        self.puzzle.board()
    }

    /// The failure setting in force for this puzzle.
    #[must_use]
    pub const fn failure(&self) -> Failure {
        self.failure
    }

    /// Applies an action, returning the next state and what happened.
    /// A refused action returns the state unchanged.
    #[must_use]
    pub fn step(&self, action: Action) -> (Self, Outcome) {
        if self.status != Status::InProgress {
            return self.refuse(Refusal::Finished);
        }
        match self.check(action) {
            Err(refusal) => self.refuse(refusal),
            Ok(()) => self.apply_checked(action),
        }
    }

    /// Applies `action` as a tentative scratchpad move without checking the
    /// solution or ending the puzzle.
    ///
    /// Structural legality is still enforced (`Finished`, `OutOfRange`, `Given`,
    /// `NotACandidate`, `Answered`, `NoChange`), while `status` remains
    /// [`Status::InProgress`] even if every cell is filled so trial mode can
    /// never act as a spoiler or oracle (ADR 0009).
    #[must_use]
    pub fn step_trial(&self, action: Action) -> (Self, Outcome) {
        if self.status != Status::InProgress {
            return self.refuse(Refusal::Finished);
        }
        match self.check(action) {
            Err(refusal) => self.refuse(refusal),
            Ok(()) => (self.with_action(action), Outcome::Applied),
        }
    }

    /// The tile currently answered (or given) in `id`, if any.
    #[must_use]
    pub fn cell_answer(&self, id: CellId) -> Option<u8> {
        self.state(id).and_then(|s| s.answer)
    }

    /// True when `tile` is manually hidden in `id`.
    #[must_use]
    pub fn is_hidden(&self, id: CellId, tile: u8) -> bool {
        if tile >= self.puzzle.board().positions() {
            return false;
        }
        self.state(id)
            .is_some_and(|s| s.hidden & (1u16 << tile) != 0)
    }

    /// A choice the board forces: the first open cell with exactly one
    /// candidate left, or a tile that fits in only one open cell of its
    /// category. Applying it may force another choice.
    ///
    /// Returns `None` once the puzzle has finished, or under [`Failure::Quiet`],
    /// where earlier moves are unchecked and auto-choosing could cascade a
    /// reversible mistake across the board.
    #[must_use]
    pub fn forced(&self) -> Option<Action> {
        if self.status != Status::InProgress || self.failure == Failure::Quiet {
            return None;
        }
        let board = self.puzzle.board();
        let cats = usize::from(board.categories());
        let pos = usize::from(board.positions());
        let all = board.all_positions();
        for (c, row) in self.cells.chunks_exact(pos).take(cats).enumerate() {
            let category = u8::try_from(c).unwrap_or(u8::MAX);
            let available = all & !row_answered_mask(row);
            for (p, cell) in row.iter().enumerate() {
                if cell.answer.is_some() {
                    continue;
                }
                let candidates = available & !cell.hidden;
                if candidates.is_power_of_two() {
                    let position = u8::try_from(p).unwrap_or(u8::MAX);
                    let tile = u8::try_from(candidates.trailing_zeros()).unwrap_or(0);
                    return Some(Action::Choose {
                        cell: CellId { category, position },
                        tile,
                    });
                }
            }
        }
        self.only_place(all)
    }

    /// A tile that every other cell of its category has hidden or lost to an
    /// answer, so the one cell still holding it must take it.
    fn only_place(&self, all: u16) -> Option<Action> {
        let board = self.puzzle.board();
        let cats = usize::from(board.categories());
        let pos = usize::from(board.positions());
        for (c, row) in self.cells.chunks_exact(pos).take(cats).enumerate() {
            let available = all & !row_answered_mask(row);
            let mut once = 0u16;
            let mut twice = 0u16;
            for cell in row {
                if cell.answer.is_none() {
                    let candidates = available & !cell.hidden;
                    twice |= once & candidates;
                    once |= candidates;
                }
            }
            let unique = once & !twice;
            if unique != 0 {
                let tile = u8::try_from(unique.trailing_zeros()).unwrap_or(0);
                let bit = 1u16 << tile;
                if let Some(p) = row
                    .iter()
                    .position(|cell| cell.answer.is_none() && cell.hidden & bit == 0)
                {
                    let category = u8::try_from(c).unwrap_or(u8::MAX);
                    let position = u8::try_from(p).unwrap_or(u8::MAX);
                    return Some(Action::Choose {
                        cell: CellId { category, position },
                        tile,
                    });
                }
            }
        }
        None
    }

    fn refuse(&self, refusal: Refusal) -> (Self, Outcome) {
        (self.clone(), Outcome::Refused(refusal))
    }

    fn row(&self, category: usize) -> Option<&[CellState]> {
        let board = self.puzzle.board();
        if category >= usize::from(board.categories()) {
            return None;
        }
        let pos = usize::from(board.positions());
        self.cells.get(category * pos..(category + 1) * pos)
    }

    fn state(&self, id: CellId) -> Option<&CellState> {
        let board = self.puzzle.board();
        if id.category >= board.categories() || id.position >= board.positions() {
            return None;
        }
        let pos = usize::from(board.positions());
        self.cells
            .get(usize::from(id.category) * pos + usize::from(id.position))
    }

    fn state_mut(&mut self, id: CellId) -> Option<&mut CellState> {
        let board = self.puzzle.board();
        if id.category >= board.categories() || id.position >= board.positions() {
            return None;
        }
        let pos = usize::from(board.positions());
        self.cells
            .get_mut(usize::from(id.category) * pos + usize::from(id.position))
    }

    fn in_range(&self, id: CellId, tile: Option<u8>) -> bool {
        let board = self.puzzle.board();
        id.category < board.categories()
            && id.position < board.positions()
            && tile.is_none_or(|t| t < board.positions())
    }

    /// True if the tile is answered in another cell of the same category.
    fn answered_elsewhere(&self, id: CellId, tile: u8) -> bool {
        self.row(usize::from(id.category)).is_some_and(|row| {
            row.iter()
                .enumerate()
                .any(|(p, c)| usize::from(id.position) != p && c.answer == Some(tile))
        })
    }

    pub(crate) fn check(&self, action: Action) -> Result<(), Refusal> {
        let (id, tile) = match action {
            Action::Choose { cell, tile }
            | Action::Hide { cell, tile }
            | Action::Restore { cell, tile } => (cell, Some(tile)),
            Action::Clear { cell } => (cell, None),
        };
        if !self.in_range(id, tile) {
            return Err(Refusal::OutOfRange);
        }
        let state = self.state(id).ok_or(Refusal::OutOfRange)?;
        if state.given {
            return Err(Refusal::Given);
        }
        let bit = tile.map_or(0, |t| 1u16 << t);
        match action {
            Action::Choose { cell, tile } => {
                if state.hidden & bit != 0 || self.answered_elsewhere(cell, tile) {
                    Err(Refusal::NotACandidate)
                } else if state.answer == Some(tile) {
                    Err(Refusal::NoChange)
                } else {
                    Ok(())
                }
            }
            Action::Hide { .. } | Action::Restore { .. } if state.answer.is_some() => {
                Err(Refusal::Answered)
            }
            Action::Hide { .. } if state.hidden & bit != 0 => Err(Refusal::NoChange),
            Action::Restore { .. } if state.hidden & bit == 0 => Err(Refusal::NoChange),
            Action::Clear { .. } if state.answer.is_none() => Err(Refusal::NoChange),
            _ => Ok(()),
        }
    }

    /// The tile the solution holds at `id`.
    fn truth(&self, id: CellId) -> Option<u8> {
        self.puzzle
            .solution()
            .cells()
            .get(usize::from(id.category))?
            .get(usize::from(id.position))
            .copied()
    }

    fn apply_checked(&self, action: Action) -> (Self, Outcome) {
        let wrong = match action {
            Action::Choose { cell, tile } => self.truth(cell) != Some(tile),
            Action::Hide { cell, tile } => self.truth(cell) == Some(tile),
            Action::Restore { .. } | Action::Clear { .. } => false,
        };
        if wrong && self.failure != Failure::Quiet {
            let broken = self.conflicting_clue(action);
            if self.failure == Failure::WarningOnly {
                return (self.clone(), Outcome::Warning { broken });
            }
            let mut next = self.with_action(action);
            next.status = Status::Lost;
            return (next, Outcome::Lost { broken });
        }
        let board = self.puzzle.board();
        let mut next = self.with_action(action);
        let outcome = next.settle(board);
        (next, outcome)
    }

    /// True if any open cell has no candidates left, or any unplaced tile has
    /// no open cell left in its category.
    ///
    /// Under [`Failure::Quiet`], a dead end does not end the puzzle because
    /// hides and answers remain reversible until the board is full.
    #[must_use]
    pub fn has_dead_end(&self) -> bool {
        let board = self.puzzle.board();
        let cats = usize::from(board.categories());
        let pos = usize::from(board.positions());
        let all = board.all_positions();
        self.cells.chunks_exact(pos).take(cats).any(|row| {
            let available = all & !row_answered_mask(row);
            let mut covered = 0u16;
            for cell in row {
                if cell.answer.is_none() {
                    let candidates = available & !cell.hidden;
                    if candidates == 0 {
                        return true;
                    }
                    covered |= candidates;
                }
            }
            covered != available
        })
    }

    fn with_action(&self, action: Action) -> Self {
        let mut next = self.clone();
        match action {
            Action::Choose { cell, tile } => {
                if let Some(state) = next.state_mut(cell) {
                    state.answer = Some(tile);
                }
            }
            Action::Hide { cell, tile } => {
                if let Some(state) = next.state_mut(cell) {
                    state.hidden |= 1u16 << tile;
                }
            }
            Action::Restore { cell, tile } => {
                if let Some(state) = next.state_mut(cell) {
                    state.hidden &= !(1u16 << tile);
                }
            }
            Action::Clear { cell } => {
                if let Some(state) = next.state_mut(cell) {
                    state.answer = None;
                }
            }
        }
        next
    }

    /// Ends the puzzle if the board is full.
    fn settle(&mut self, board: Board) -> Outcome {
        let cats = usize::from(board.categories());
        let pos = usize::from(board.positions());
        if self.cells.iter().any(|cell| cell.answer.is_none()) {
            return Outcome::Applied;
        }
        // Check that every row is a permutation of `0..positions` and record each
        // tile's position for O(1) clue evaluation.
        let mut pos_of = vec![u8::MAX; cats * pos];
        for (c, row) in self.cells.chunks_exact(pos).take(cats).enumerate() {
            let mut seen = 0u16;
            for (p, cell) in row.iter().enumerate() {
                let Some(tile) = cell.answer else {
                    return Outcome::Applied;
                };
                if tile >= board.positions() {
                    self.status = Status::Lost;
                    return Outcome::Lost { broken: None };
                }
                let bit = 1u16 << tile;
                if seen & bit != 0 {
                    self.status = Status::Lost;
                    return Outcome::Lost { broken: None };
                }
                seen |= bit;
                if let Some(slot) = pos_of.get_mut(c * pos + usize::from(tile)) {
                    *slot = u8::try_from(p).unwrap_or(u8::MAX);
                }
            }
        }
        let place = |tile: Tile| {
            let p = *pos_of.get(usize::from(tile.category) * pos + usize::from(tile.index))?;
            (p < board.positions()).then_some(p)
        };
        if let Some(index) = self
            .puzzle
            .clues()
            .iter()
            .position(|clue| clue.eval(place) != Some(true))
        {
            self.status = Status::Lost;
            return Outcome::Lost {
                broken: Some(index),
            };
        }
        self.status = Status::Won;
        Outcome::Won
    }

    /// Builds candidate masks from the current board answers and hides, with
    /// `action` applied in place of any prior answer in the target cell.
    fn candidates_with_action(&self, action: Action) -> Candidates {
        let board = self.puzzle.board();
        let positions = board.positions();
        let replaced_cell = match action {
            Action::Choose { cell, .. } => Some(cell),
            Action::Hide { .. } | Action::Restore { .. } | Action::Clear { .. } => None,
        };
        let cats = usize::from(board.categories());
        let pos = usize::from(positions);
        let mut state = Candidates::new(board);
        for (c, row) in self.cells.chunks_exact(pos).take(cats).enumerate() {
            let Ok(category) = u8::try_from(c) else {
                continue;
            };
            for (p, cell_state) in row.iter().enumerate() {
                let Ok(position) = u8::try_from(p) else {
                    continue;
                };
                if replaced_cell == Some(CellId { category, position }) {
                    continue;
                }
                if let Some(tile) = cell_state.answer {
                    state.set_tile_at(
                        Tile {
                            category,
                            index: tile,
                        },
                        position,
                    );
                } else if cell_state.hidden != 0 {
                    for index in 0..positions {
                        if cell_state.hidden & (1u16 << index) != 0 {
                            state.clear_tile_at(Tile { category, index }, position);
                        }
                    }
                }
            }
        }
        apply_action_to_candidates(&mut state, action);
        state
    }

    /// Builds candidate masks seeded only with Open clues plus `action`.
    fn open_candidates_with_action(&self, action: Action) -> Candidates {
        let mut state = Candidates::new(self.puzzle.board());
        for &clue in self.puzzle.clues() {
            if matches!(clue, Clue::Open { .. }) {
                let _ = filter_clue(&mut state, clue);
            }
        }
        apply_action_to_candidates(&mut state, action);
        state
    }

    /// A clue that contradicts `action`, preferring a relational clue over an
    /// `Open` clue (which is already shown on the board).
    fn conflicting_clue(&self, action: Action) -> Option<usize> {
        if !matches!(action, Action::Choose { .. } | Action::Hide { .. }) {
            return None;
        }
        let clues = self.puzzle.clues();
        let board_base = narrow(self.candidates_with_action(action), &[]);
        if let Some(index) = find_relational_conflict(&board_base, clues) {
            return Some(index);
        }
        let open_base = narrow(self.open_candidates_with_action(action), &[]);
        if open_base != board_base {
            if let Some(index) = find_relational_conflict(&open_base, clues) {
                return Some(index);
            }
        }
        if open_base.is_contradiction() {
            let mut fresh = Candidates::new(self.puzzle.board());
            apply_action_to_candidates(&mut fresh, action);
            let fresh_base = narrow(fresh, &[]);
            if let Some(index) = find_relational_conflict(&fresh_base, clues) {
                return Some(index);
            }
            return find_any_conflict(&fresh_base, clues);
        }
        None
    }
}

/// What a cell holds, in terms a screen reader or a terminal can say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CellContent {
    /// Revealed by an Open clue.
    Given(u8),
    /// Answered by the player.
    Answered(u8),
    /// Not answered yet; these tiles are still candidates.
    Open(Vec<u8>),
}

/// One cell as the player sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellView {
    /// Which cell.
    pub cell: CellId,
    /// What it holds.
    pub content: CellContent,
    /// Tiles the player has hidden in this cell, which can be restored.
    pub hidden: Vec<u8>,
    /// Indices of the clues that mention a tile this cell may hold.
    pub clues: Vec<usize>,
}

/// One clue as the player sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClueView {
    /// Its index in the puzzle's clue list.
    pub index: usize,
    /// The clue itself.
    pub clue: Clue,
    /// The tiles it mentions.
    pub tiles: Vec<Tile>,
}

/// Everything a front end needs, with no presentation in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    /// The board size.
    pub board: Board,
    /// The failure setting in force.
    pub failure: Failure,
    /// Where the puzzle stands.
    pub status: Status,
    /// The cells, one row per category.
    pub cells: Vec<Vec<CellView>>,
    /// Every clue.
    pub clues: Vec<ClueView>,
    /// The solution, once the puzzle is won or lost.
    pub solution: Option<Vec<Vec<u8>>>,
}

impl Play {
    /// The semantic view of the current state.
    #[must_use]
    pub fn view(&self) -> View {
        let clues: Vec<ClueView> = self
            .puzzle
            .clues()
            .iter()
            .enumerate()
            .map(|(index, &clue)| ClueView {
                index,
                clue,
                tiles: clue.tiles(),
            })
            .collect();
        let board = self.puzzle.board();
        let cats = usize::from(board.categories());
        let pos = usize::from(board.positions());
        let cells = self
            .cells
            .chunks_exact(pos)
            .take(cats)
            .enumerate()
            .map(|(c, row)| {
                let answered = row_answered_mask(row);
                row.iter()
                    .enumerate()
                    .map(|(p, state)| self.cell_view(&clues, c, p, *state, answered))
                    .collect()
            })
            .collect();
        let solution =
            (self.status != Status::InProgress).then(|| self.puzzle.solution().cells().to_vec());
        View {
            board: self.puzzle.board(),
            failure: self.failure,
            status: self.status,
            cells,
            clues,
            solution,
        }
    }

    fn cell_view(
        &self,
        clues: &[ClueView],
        c: usize,
        p: usize,
        state: CellState,
        answered: u16,
    ) -> CellView {
        let category = u8::try_from(c).unwrap_or(u8::MAX);
        let position = u8::try_from(p).unwrap_or(u8::MAX);
        let id = CellId { category, position };
        let positions = self.puzzle.board().positions();
        let (content, active_mask) = match (state.answer, state.given) {
            (Some(t), true) => (CellContent::Given(t), 1u16 << t),
            (Some(t), false) => (CellContent::Answered(t), 1u16 << t),
            (None, _) => {
                let mask = self.puzzle.board().all_positions() & !state.hidden & !answered;
                let open: Vec<u8> = (0..positions)
                    .filter(|&t| mask & (1u16 << t) != 0)
                    .collect();
                (CellContent::Open(open), mask)
            }
        };
        let applying = clues
            .iter()
            .filter(|cv| {
                cv.tiles
                    .iter()
                    .any(|t| t.category == category && active_mask & (1u16 << t.index) != 0)
            })
            .map(|cv| cv.index)
            .collect();
        let hidden = (0..positions)
            .filter(|&t| state.hidden & (1u16 << t) != 0)
            .collect();
        CellView {
            cell: id,
            content,
            hidden,
            clues: applying,
        }
    }
}

/// How far two tiles are from sharing a position, on the board as shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meeting {
    /// Neither is placed, and some position still has both as candidates.
    Unplaced,
    /// One is placed, and the other is still a candidate at its position.
    Open {
        /// The tile that is not placed.
        tile: Tile,
        /// The cell it would go in.
        cell: CellId,
    },
    /// Both are placed, in the same position.
    Together,
    /// They cannot share a position as the board stands.
    Failed,
}

impl View {
    /// How far `a` and `b` are from sharing a position. It uses only what the
    /// player can see, never the solution.
    #[must_use]
    pub fn meeting(&self, a: Tile, b: Tile) -> Meeting {
        let (position, tile) = match (self.placed_at(a), self.placed_at(b)) {
            (None, None) => {
                // Two tiles of one category never share a position.
                let compatible = a == b || a.category != b.category;
                return if compatible && self.share_an_open_position(a, b) {
                    Meeting::Unplaced
                } else {
                    Meeting::Failed
                };
            }
            (Some(at), Some(other)) if at == other => return Meeting::Together,
            (Some(_), Some(_)) => return Meeting::Failed,
            (Some(at), None) => (at, b),
            (None, Some(at)) => (at, a),
        };
        let cell = CellId {
            category: tile.category,
            position,
        };
        if self.is_open(tile, position) {
            Meeting::Open { tile, cell }
        } else {
            Meeting::Failed
        }
    }

    /// Whether both tiles are still candidates at some one position.
    fn share_an_open_position(&self, a: Tile, b: Tile) -> bool {
        self.cells.first().is_some_and(|cells| {
            cells
                .iter()
                .map(|cv| cv.cell.position)
                .any(|at| self.is_open(a, at) && self.is_open(b, at))
        })
    }

    /// Whether `tile` is still a candidate at `position`.
    fn is_open(&self, tile: Tile, position: u8) -> bool {
        self.cells
            .get(usize::from(tile.category))
            .and_then(|cells| cells.get(usize::from(position)))
            .is_some_and(|cv| match &cv.content {
                CellContent::Open(tiles) => tiles.contains(&tile.index),
                CellContent::Given(_) | CellContent::Answered(_) => false,
            })
    }

    /// The position `tile` is placed at, if it is.
    fn placed_at(&self, tile: Tile) -> Option<u8> {
        self.cells
            .get(usize::from(tile.category))?
            .iter()
            .find(|cv| match cv.content {
                CellContent::Given(t) | CellContent::Answered(t) => t == tile.index,
                CellContent::Open(_) => false,
            })
            .map(|cv| cv.cell.position)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        find_any_conflict, find_relational_conflict, Action, CellContent, CellId, Failure, Meeting,
        Outcome, Play, Refusal, Status,
    };
    use crate::clue::Clue;
    use crate::deduce::Candidates;
    use crate::generate::generate;
    use crate::grid::MAX_POSITIONS;
    use crate::params::Params;
    use crate::puzzle::Puzzle;
    use crate::testing::{board, tile};

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn two_tiles_meet_only_where_the_board_still_lets_them() {
        // No open clues, so every cell starts with every candidate.
        let params = Params::new(3, 4, 0, [3; 32]).expect("valid");
        let start = Play::new(generate(&params).expect("a puzzle"), Failure::Quiet);
        let at = |category, position| CellId { category, position };
        // Tried moves are not checked, so any tile will do.
        let after = |game: &Play, action| {
            let (next, outcome) = game.step_trial(action);
            assert_eq!(outcome, Outcome::Applied);
            next
        };
        let choose = |cell, tile| Action::Choose { cell, tile };
        let (a, b) = (tile(0, 1), tile(1, 2));
        assert_eq!(start.view().meeting(a, b), Meeting::Unplaced);

        let one = after(&start, choose(at(0, 3), 1));
        let open = Meeting::Open {
            tile: b,
            cell: at(1, 3),
        };
        assert_eq!(one.view().meeting(a, b), open);
        assert_eq!(one.view().meeting(b, a), open);

        let hide = Action::Hide {
            cell: at(1, 3),
            tile: 2,
        };
        assert_eq!(after(&one, hide).view().meeting(a, b), Meeting::Failed);
        let together = after(&one, choose(at(1, 3), 2));
        assert_eq!(together.view().meeting(a, b), Meeting::Together);
        let apart = after(&one, choose(at(1, 0), 2));
        assert_eq!(apart.view().meeting(a, b), Meeting::Failed);

        // Neither is placed, but one is hidden wherever the other is not.
        let split = (0..4).fold(start.clone(), |game, position| {
            let (category, tile) = if position < 2 { (0, 1) } else { (1, 2) };
            let cell = at(category, position);
            after(&game, Action::Hide { cell, tile })
        });
        assert_eq!(split.view().meeting(a, b), Meeting::Failed);
        assert_eq!(start.view().meeting(a, tile(0, 2)), Meeting::Failed);
        assert_eq!(start.view().meeting(a, a), Meeting::Unplaced);
    }

    fn play(failure: Failure) -> Play {
        let params = Params::new(3, 4, 2, [9; 32]).expect("valid");
        Play::new(generate(&params).expect("a puzzle"), failure)
    }

    fn truth(p: &Play, c: u8, pos: u8) -> u8 {
        p.truth(CellId {
            category: c,
            position: pos,
        })
        .expect("on board")
    }

    #[test]
    fn a_move_off_the_board_or_with_an_unknown_tile_is_refused() {
        // A 3x4 board, so each bad value is the first one past the end.
        let p = play(Failure::Quiet);
        let cell = open_cells(&p)[0];
        let off_board = [
            CellId {
                category: 3,
                position: 0,
            },
            CellId {
                category: 0,
                position: 4,
            },
        ];
        let bad = off_board
            .into_iter()
            .flat_map(|cell| {
                [
                    Action::Choose { cell, tile: 0 },
                    Action::Hide { cell, tile: 0 },
                    Action::Restore { cell, tile: 0 },
                    Action::Clear { cell },
                ]
            })
            .chain([
                Action::Choose { cell, tile: 4 },
                Action::Hide { cell, tile: 4 },
                Action::Restore { cell, tile: 4 },
            ]);
        for action in bad {
            assert_eq!(p.check(action), Err(Refusal::OutOfRange), "{action:?}");
            let (after, outcome) = p.step(action);
            assert_eq!(outcome, Outcome::Refused(Refusal::OutOfRange), "{action:?}");
            assert_eq!(after.view(), p.view(), "{action:?} changed the board");
        }
        // The last tile there is can still be hidden.
        assert_eq!(p.check(Action::Hide { cell, tile: 3 }), Ok(()));
    }

    #[test]
    fn a_cell_with_one_candidate_left_is_forced() {
        let mut p = play(Failure::WarningOnly);
        let cell = CellId {
            category: 0,
            position: 0,
        };
        let answer = truth(&p, 0, 0);
        assert_eq!(p.forced(), None);
        let positions = p.puzzle.board().positions();
        for tile in (0..positions).filter(|&t| t != answer) {
            let (next, outcome) = p.step(Action::Hide { cell, tile });
            assert_eq!(outcome, Outcome::Applied);
            p = next;
        }
        assert_eq!(p.forced(), Some(Action::Choose { cell, tile: answer }));
    }

    #[test]
    fn a_tile_hidden_in_every_other_cell_is_forced_into_the_last() {
        let mut p = play(Failure::WarningOnly);
        let positions = p.puzzle.board().positions();
        let target = CellId {
            category: 0,
            position: 0,
        };
        let tile = truth(&p, 0, 0);
        for position in (1..positions).map(|q| CellId {
            category: 0,
            position: q,
        }) {
            let (next, _) = p.step(Action::Hide {
                cell: position,
                tile,
            });
            p = next;
        }
        assert_eq!(p.forced(), Some(Action::Choose { cell: target, tile }));
    }

    /// Cells the player still has to answer.
    fn open_cells(p: &Play) -> Vec<CellId> {
        p.view()
            .cells
            .iter()
            .flatten()
            .filter(|c| matches!(c.content, CellContent::Open(_)))
            .map(|c| c.cell)
            .collect()
    }

    fn right(p: &Play, cell: CellId) -> Action {
        Action::Choose {
            cell,
            tile: truth(p, cell.category, cell.position),
        }
    }

    /// A wrong tile that is still a candidate in the cell.
    fn wrong(p: &Play, cell: CellId) -> u8 {
        let view = p.view();
        let CellContent::Open(open) =
            &view.cells[usize::from(cell.category)][usize::from(cell.position)].content
        else {
            panic!("cell is answered");
        };
        *open
            .iter()
            .find(|&&t| t != truth(p, cell.category, cell.position))
            .expect("a wrong candidate")
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn open_clues_start_as_given_answers() {
        let view = play(Failure::Quiet).view();
        let given = view
            .cells
            .iter()
            .flatten()
            .filter(|c| matches!(c.content, CellContent::Given(_)))
            .count();
        assert_eq!(given, 2);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn given_cells_cannot_be_changed() {
        let p = play(Failure::Quiet);
        let given = p
            .view()
            .cells
            .iter()
            .flatten()
            .find(|c| matches!(c.content, CellContent::Given(_)))
            .map(|c| c.cell)
            .expect("a given cell");
        let (after, outcome) = p.step(Action::Clear { cell: given });
        assert_eq!(outcome, Outcome::Refused(Refusal::Given));
        assert_eq!(after, p);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn hide_restore_choose_and_clear() {
        let p = play(Failure::Quiet);
        let cell = open_cells(&p)[0];
        let tile = wrong(&p, cell);
        let (p, o) = p.step(Action::Hide { cell, tile });
        assert_eq!(o, Outcome::Applied);
        assert_eq!(
            p.step(Action::Hide { cell, tile }).1,
            Outcome::Refused(Refusal::NoChange)
        );
        assert_eq!(
            p.step(Action::Choose { cell, tile }).1,
            Outcome::Refused(Refusal::NotACandidate)
        );
        let (p, _) = p.step(Action::Restore { cell, tile });
        let (p, o) = p.step(Action::Choose { cell, tile });
        assert_eq!(o, Outcome::Applied);
        let view = p.view();
        assert_eq!(
            view.cells[usize::from(cell.category)][usize::from(cell.position)].content,
            CellContent::Answered(tile)
        );
        let (p, o) = p.step(Action::Clear { cell });
        assert_eq!(o, Outcome::Applied);
        assert!(open_cells(&p).contains(&cell));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn an_answer_rules_its_tile_out_elsewhere_in_the_category() {
        let p = play(Failure::Quiet);
        let cell = open_cells(&p)[0];
        let tile = wrong(&p, cell);
        let (p, _) = p.step(Action::Choose { cell, tile });
        let elsewhere = open_cells(&p)
            .into_iter()
            .find(|c| c.category == cell.category)
            .expect("another open cell in the row");
        assert_eq!(
            p.step(Action::Choose {
                cell: elsewhere,
                tile
            })
            .1,
            Outcome::Refused(Refusal::NotACandidate)
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn warning_only_refuses_the_wrong_move_and_names_the_clue() {
        let p = play(Failure::WarningOnly);
        let cell = open_cells(&p)[0];
        let (after, outcome) = p.step(Action::Choose {
            cell,
            tile: wrong(&p, cell),
        });
        assert!(
            matches!(outcome, Outcome::Warning { broken: Some(i) } if i < p.view().clues.len())
        );
        assert_eq!(after, p);
        let correct = truth(&p, cell.category, cell.position);
        assert!(matches!(
            p.step(Action::Hide {
                cell,
                tile: correct
            })
            .1,
            Outcome::Warning { broken: Some(_) }
        ));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn loss_on_fail_ends_the_puzzle_and_allows_no_undo() {
        let p = play(Failure::LossOnFail);
        let cell = open_cells(&p)[0];
        let (lost, outcome) = p.step(Action::Choose {
            cell,
            tile: wrong(&p, cell),
        });
        assert!(matches!(outcome, Outcome::Lost { broken: Some(_) }));
        assert_eq!(lost.status(), Status::Lost);
        assert_eq!(
            lost.step(Action::Clear { cell }).1,
            Outcome::Refused(Refusal::Finished)
        );
        assert!(lost.view().solution.is_some());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn hiding_every_candidate_in_quiet_mode_does_not_lose_and_can_be_restored() {
        let mut p = play(Failure::Quiet);
        let cell = open_cells(&p)[0];
        let CellContent::Open(open) = p.view().cells[usize::from(cell.category)]
            [usize::from(cell.position)]
        .content
        .clone() else {
            panic!("cell is answered");
        };
        let (last, rest) = open.split_last().expect("candidates");
        for &tile in rest {
            let (next, outcome) = p.step(Action::Hide { cell, tile });
            assert_eq!(outcome, Outcome::Applied);
            p = next;
        }
        assert_eq!(p.status(), Status::InProgress);
        assert!(!p.has_dead_end());
        assert_eq!(p.forced(), None);
        let (p, outcome) = p.step(Action::Hide { cell, tile: *last });
        assert_eq!(outcome, Outcome::Applied);
        assert_eq!(p.status(), Status::InProgress);
        assert!(p.has_dead_end());
        assert_eq!(
            p.view().cells[usize::from(cell.category)][usize::from(cell.position)].content,
            CellContent::Open(vec![])
        );
        // Restoring a hidden candidate recovers from the dead end.
        let (p, outcome) = p.step(Action::Restore { cell, tile: *last });
        assert_eq!(outcome, Outcome::Applied);
        assert_eq!(p.status(), Status::InProgress);
        assert!(!p.has_dead_end());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_reset_cell_can_be_answered_again_and_restoring_never_loses() {
        let p = play(Failure::Quiet);
        let cell = open_cells(&p)[0];
        let tile = wrong(&p, cell);
        let (p, _) = p.step(Action::Choose { cell, tile });
        let (p, outcome) = p.step(Action::Clear { cell });
        assert_eq!(outcome, Outcome::Applied);
        assert!(matches!(
            p.view().cells[usize::from(cell.category)][usize::from(cell.position)].content,
            CellContent::Open(_)
        ));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn quiet_checks_only_when_the_board_is_full() {
        let p = play(Failure::Quiet);
        let cells = open_cells(&p);
        let (first, rest) = cells.split_first().expect("cells");
        let (mut p, o) = p.step(Action::Choose {
            cell: *first,
            tile: wrong(&p, *first),
        });
        assert_eq!(o, Outcome::Applied);
        for cell in rest {
            assert_eq!(p.status(), Status::InProgress);
            // The wrong first answer took a tile some other cell needs, so
            // fill with whatever is still a candidate.
            let view = p.view();
            let CellContent::Open(open) =
                &view.cells[usize::from(cell.category)][usize::from(cell.position)].content
            else {
                panic!("cell is answered");
            };
            p = p
                .step(Action::Choose {
                    cell: *cell,
                    tile: open[0],
                })
                .0;
        }
        assert_eq!(p.status(), Status::Lost);
        assert!(p.view().solution.is_some());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn correct_play_wins_under_every_setting() {
        for failure in [Failure::WarningOnly, Failure::LossOnFail, Failure::Quiet] {
            let mut p = play(failure);
            let mut last = Outcome::Applied;
            for cell in open_cells(&p) {
                assert_eq!(p.status(), Status::InProgress);
                let (next, o) = p.step(right(&p, cell));
                p = next;
                last = o;
            }
            assert_eq!(last, Outcome::Won);
            assert_eq!(p.view().solution.as_ref().map(Vec::len), Some(3));
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_view_hides_the_solution_until_the_end_and_links_clues_to_cells() {
        let p = play(Failure::Quiet);
        let view = p.view();
        assert_eq!(view.solution, None);
        assert!(!view.clues.is_empty());
        assert!(view
            .cells
            .iter()
            .flatten()
            .filter(|c| matches!(c.content, CellContent::Open(_)))
            .any(|c| !c.clues.is_empty()));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn failure_tokens_round_trip() {
        for f in Failure::ALL {
            assert_eq!(Failure::from_token(f.token()), Some(f));
        }
        assert_eq!(Failure::from_token("nope"), None);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn out_of_range_actions_are_refused() {
        let p = play(Failure::Quiet);
        let cell = CellId {
            category: 9,
            position: 0,
        };
        assert_eq!(
            p.step(Action::Clear { cell }).1,
            Outcome::Refused(Refusal::OutOfRange)
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn choosing_another_tile_overwrites_an_answered_cell() {
        let p = play(Failure::Quiet);
        let cell = open_cells(&p)[0];
        let first = wrong(&p, cell);
        let second = truth(&p, cell.category, cell.position);
        let (p, outcome) = p.step(Action::Choose { cell, tile: first });
        assert_eq!(outcome, Outcome::Applied);
        // Choosing the same tile again is a no-op.
        let (same, outcome) = p.step(Action::Choose { cell, tile: first });
        assert_eq!(outcome, Outcome::Refused(Refusal::NoChange));
        assert_eq!(same, p);
        // Choosing a different candidate overwrites the answer and frees `first`
        // for other cells in the same category.
        let (p, outcome) = p.step(Action::Choose { cell, tile: second });
        assert_eq!(outcome, Outcome::Applied);
        assert_eq!(
            p.view().cells[usize::from(cell.category)][usize::from(cell.position)].content,
            CellContent::Answered(second)
        );
        let elsewhere = open_cells(&p)
            .into_iter()
            .find(|c| c.category == cell.category)
            .expect("another open cell in the category");
        assert_eq!(
            p.step(Action::Choose {
                cell: elsewhere,
                tile: first
            })
            .1,
            Outcome::Applied
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn hide_and_restore_on_an_answered_cell_are_refused() {
        let p = play(Failure::Quiet);
        let cell = open_cells(&p)[0];
        let tile = wrong(&p, cell);
        let (p, outcome) = p.step(Action::Choose { cell, tile });
        assert_eq!(outcome, Outcome::Applied);
        for action in [Action::Hide { cell, tile }, Action::Restore { cell, tile }] {
            let (after, outcome) = p.step(action);
            assert_eq!(outcome, Outcome::Refused(Refusal::Answered));
            assert_eq!(after, p);
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn restore_and_clear_with_nothing_to_change_are_refused() {
        let p = play(Failure::Quiet);
        let cell = open_cells(&p)[0];
        let tile = wrong(&p, cell);
        let (after, outcome) = p.step(Action::Restore { cell, tile });
        assert_eq!(outcome, Outcome::Refused(Refusal::NoChange));
        assert_eq!(after, p);
        let (after, outcome) = p.step(Action::Clear { cell });
        assert_eq!(outcome, Outcome::Refused(Refusal::NoChange));
        assert_eq!(after, p);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn choosing_another_cells_last_candidate_in_quiet_mode_stays_in_progress_and_is_reversible() {
        let mut p = play(Failure::Quiet);
        let open = open_cells(&p);
        let cell_a = open[0];
        let cell_b = open
            .iter()
            .copied()
            .find(|c| c.category == cell_a.category && *c != cell_a)
            .expect("a second open cell in the same category");
        let CellContent::Open(candidates) = p.view().cells[usize::from(cell_a.category)]
            [usize::from(cell_a.position)]
        .content
        .clone() else {
            panic!("cell is answered");
        };
        let (last_tile, rest) = candidates.split_last().expect("candidates");
        for &tile in rest {
            let (next, outcome) = p.step(Action::Hide { cell: cell_a, tile });
            assert_eq!(outcome, Outcome::Applied);
            p = next;
        }
        assert_eq!(p.status(), Status::InProgress);
        assert!(!p.has_dead_end());
        // Choosing `last_tile` in `cell_b` leaves `cell_a` with no candidates,
        // yet Quiet play stays in progress so the player can clear or restore.
        let (stuck, outcome) = p.step(Action::Choose {
            cell: cell_b,
            tile: *last_tile,
        });
        assert_eq!(outcome, Outcome::Applied);
        assert_eq!(stuck.status(), Status::InProgress);
        assert!(stuck.has_dead_end());
        let (recovered, outcome) = stuck.step(Action::Clear { cell: cell_b });
        assert_eq!(outcome, Outcome::Applied);
        assert_eq!(recovered.status(), Status::InProgress);
        assert!(!recovered.has_dead_end());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn has_dead_end_is_symmetric_for_cells_and_tiles() {
        let mut p = play(Failure::Quiet);
        let open_in_row: Vec<CellId> = open_cells(&p)
            .into_iter()
            .filter(|c| c.category == 0)
            .collect();
        assert!(open_in_row.len() >= 2);
        let CellContent::Open(candidates) = p.view().cells[0][usize::from(open_in_row[0].position)]
            .content
            .clone()
        else {
            panic!("cell is open");
        };
        let tile = candidates[0];
        // Hide `tile` in every open cell of category 0: every open cell still
        // has other candidates, but `tile` has no open cell left.
        for &cell in &open_in_row {
            let (next, outcome) = p.step(Action::Hide { cell, tile });
            assert_eq!(outcome, Outcome::Applied);
            p = next;
        }
        assert_eq!(p.status(), Status::InProgress);
        assert!(open_in_row.iter().all(|c| matches!(
            &p.view().cells[0][usize::from(c.position)].content,
            CellContent::Open(cs) if !cs.is_empty()
        )));
        assert!(p.has_dead_end());
        // Restoring `tile` in one cell clears the dead end.
        let (p, outcome) = p.step(Action::Restore {
            cell: open_in_row[0],
            tile,
        });
        assert_eq!(outcome, Outcome::Applied);
        assert!(!p.has_dead_end());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn quiet_mode_never_reports_a_forced_move() {
        // Single candidate left in a cell.
        let mut p = play(Failure::Quiet);
        let cell = open_cells(&p)[0];
        let CellContent::Open(open) = p.view().cells[usize::from(cell.category)]
            [usize::from(cell.position)]
        .content
        .clone() else {
            panic!("cell is open");
        };
        for &tile in &open[..open.len() - 1] {
            p = p.step(Action::Hide { cell, tile }).0;
        }
        assert_eq!(p.forced(), None);

        // Only place left for a tile in its category.
        let mut p = play(Failure::Quiet);
        let open_in_row: Vec<CellId> = open_cells(&p)
            .into_iter()
            .filter(|c| c.category == 0)
            .collect();
        let CellContent::Open(candidates) = p.view().cells[0][usize::from(open_in_row[0].position)]
            .content
            .clone()
        else {
            panic!("cell is open");
        };
        let tile = candidates[0];
        for &other in &open_in_row[1..] {
            p = p.step(Action::Hide { cell: other, tile }).0;
        }
        assert_eq!(p.forced(), None);

        // LossOnFail still reports forced moves.
        let mut loss = play(Failure::LossOnFail);
        let target = open_cells(&loss)[0];
        let answer = truth(&loss, target.category, target.position);
        let CellContent::Open(loss_open) = loss.view().cells[usize::from(target.category)]
            [usize::from(target.position)]
        .content
        .clone() else {
            panic!("cell is open");
        };
        for tile in loss_open.into_iter().filter(|&t| t != answer) {
            loss = loss.step(Action::Hide { cell: target, tile }).0;
        }
        assert_eq!(
            loss.forced(),
            Some(Action::Choose {
                cell: target,
                tile: answer
            })
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn quiet_allows_fixing_a_wrong_answer_before_filling_the_board_to_win() {
        let p = play(Failure::Quiet);
        let cells = open_cells(&p);
        let first = cells[0];
        let (p, outcome) = p.step(Action::Choose {
            cell: first,
            tile: wrong(&p, first),
        });
        assert_eq!(outcome, Outcome::Applied);
        let (mut p, outcome) = p.step(Action::Clear { cell: first });
        assert_eq!(outcome, Outcome::Applied);
        let mut last = Outcome::Applied;
        for cell in cells {
            let (next, o) = p.step(right(&p, cell));
            p = next;
            last = o;
        }
        assert_eq!(last, Outcome::Won);
        assert_eq!(p.status(), Status::Won);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn all_open_puzzle_settles_immediately_as_won() {
        use crate::grid::{Board, Tile};
        let board = Board::new(2, 2).expect("valid board");
        let solution = vec![vec![0, 1], vec![1, 0]];
        let clues = vec![
            Clue::Open {
                tile: Tile {
                    category: 0,
                    index: 0,
                },
                position: 0,
            },
            Clue::Open {
                tile: Tile {
                    category: 0,
                    index: 1,
                },
                position: 1,
            },
            Clue::Open {
                tile: Tile {
                    category: 1,
                    index: 1,
                },
                position: 0,
            },
            Clue::Open {
                tile: Tile {
                    category: 1,
                    index: 0,
                },
                position: 1,
            },
        ];
        let puzzle = Puzzle::new(board, clues, &solution).expect("valid all-open puzzle");
        for failure in Failure::ALL {
            let p = Play::new(puzzle.clone(), failure);
            assert_eq!(p.status(), Status::Won);
            assert_eq!(p.forced(), None);
            assert!(!p.has_dead_end());
            assert_eq!(p.view().solution, Some(solution.clone()));
            assert_eq!(
                p.step(Action::Clear {
                    cell: CellId {
                        category: 0,
                        position: 0,
                    },
                })
                .1,
                Outcome::Refused(Refusal::Finished)
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn conflicting_clue_blames_relational_clue_before_trailing_open_clue() {
        // Exact layout produced by `generate::prune`: relational clues first,
        // Open clues at the end.
        let solution = vec![vec![0, 1, 2, 3], vec![0, 1, 2, 3], vec![0, 1, 2, 3]];
        let clues = vec![
            Clue::Near(tile(0, 0), tile(1, 1)),
            Clue::Vertical(tile(1, 2), tile(2, 2)),
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
        ];
        let puzzle = Puzzle::new(board(3, 4), clues, &solution).expect("valid");

        // Placing tile (1, 1) at position 2 contradicts Near((0, 0), (1, 1))
        // given Open((0, 0), 0); blame index 0 (Near), not index 2 (Open).
        for failure in [Failure::WarningOnly, Failure::LossOnFail] {
            let p = Play::new(puzzle.clone(), failure);
            let (_, outcome) = p.step(Action::Choose {
                cell: CellId {
                    category: 1,
                    position: 2,
                },
                tile: 1,
            });
            match failure {
                Failure::WarningOnly => assert_eq!(outcome, Outcome::Warning { broken: Some(0) }),
                Failure::LossOnFail => assert_eq!(outcome, Outcome::Lost { broken: Some(0) }),
                Failure::Quiet => unreachable!(),
            }
        }

        // Hiding tile (1, 1) at position 1 also contradicts Near((0, 0), (1, 1))
        // because (0, 0) is at position 0 so position 1 is the only neighbour.
        let p = Play::new(puzzle, Failure::WarningOnly);
        let (_, outcome) = p.step(Action::Hide {
            cell: CellId {
                category: 1,
                position: 1,
            },
            tile: 1,
        });
        assert_eq!(outcome, Outcome::Warning { broken: Some(0) });
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn conflicting_clue_pinpoints_direct_single_clue_against_board_state() {
        let solution = vec![vec![0, 1, 2, 3], vec![0, 1, 2, 3], vec![0, 1, 2, 3]];
        let clues = vec![
            Clue::Directional {
                left: tile(0, 0),
                right: tile(0, 3),
            },
            Clue::Near(tile(0, 1), tile(1, 2)),
            Clue::Vertical(tile(1, 2), tile(2, 2)),
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
        ];
        let puzzle = Puzzle::new(board(3, 4), clues, &solution).expect("valid");
        let p = Play::new(puzzle, Failure::WarningOnly);

        // Player correctly answers cell (1, 2) with tile 2.
        let (p, outcome) = p.step(Action::Choose {
            cell: CellId {
                category: 1,
                position: 2,
            },
            tile: 2,
        });
        assert_eq!(outcome, Outcome::Applied);

        // Wrongly placing tile (2, 2) at position 0 directly contradicts
        // Vertical((1, 2), (2, 2)) at index 2 against the current board.
        let (_, outcome) = p.step(Action::Choose {
            cell: CellId {
                category: 2,
                position: 0,
            },
            tile: 2,
        });
        assert_eq!(outcome, Outcome::Warning { broken: Some(2) });
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn conflicting_clue_handles_multi_clue_relational_contradiction_without_blaming_open() {
        // Open((0, 0), 0) + Near((0, 0), (1, 1)) forces (1, 1) to pos 1, and
        // Vertical((1, 1), (2, 1)) forces (2, 1) to pos 1. Neither relational
        // clue alone contradicts placing (2, 1) at pos 3 against the start board.
        let solution = vec![vec![0, 1, 2, 3], vec![0, 1, 2, 3], vec![0, 1, 2, 3]];
        let clues = vec![
            Clue::Near(tile(0, 0), tile(1, 1)),
            Clue::Vertical(tile(1, 1), tile(2, 1)),
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
        ];
        let puzzle = Puzzle::new(board(3, 4), clues, &solution).expect("valid");
        let p = Play::new(puzzle, Failure::WarningOnly);

        let (_, outcome) = p.step(Action::Choose {
            cell: CellId {
                category: 2,
                position: 3,
            },
            tile: 1,
        });
        assert_eq!(outcome, Outcome::Warning { broken: Some(1) });
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn conflicting_clue_ignores_self_contradicting_hides_and_overwritten_answers() {
        let solution = vec![vec![0, 1, 2, 3], vec![0, 1, 2, 3], vec![0, 1, 2, 3]];
        let clues = vec![
            // Unrelated clue at index 0: must not be falsely blamed.
            Clue::Directional {
                left: tile(2, 0),
                right: tile(2, 3),
            },
            Clue::Near(tile(0, 0), tile(1, 1)),
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
        ];
        let puzzle = Puzzle::new(board(3, 4), clues, &solution).expect("valid");
        let mut p = Play::new(puzzle, Failure::WarningOnly);

        // Hide tile (1, 1) in every non-solution position (0, 2, 3).
        for pos in [0, 2, 3] {
            let (next, outcome) = p.step(Action::Hide {
                cell: CellId {
                    category: 1,
                    position: pos,
                },
                tile: 1,
            });
            assert_eq!(outcome, Outcome::Applied);
            p = next;
        }
        // Now hiding tile (1, 1) at position 1 leaves it with no position on
        // the board; must still blame Near at index 1, not unrelated index 0
        // and not Open at index 2.
        let (_, outcome) = p.step(Action::Hide {
            cell: CellId {
                category: 1,
                position: 1,
            },
            tile: 1,
        });
        assert_eq!(outcome, Outcome::Warning { broken: Some(1) });

        // Correctly answer (1, 1) with tile 1, then try to overwrite it with
        // wrong tile 2: must not collide with the old answer (1) and blame 0.
        let (p, outcome) = p.step(Action::Choose {
            cell: CellId {
                category: 1,
                position: 1,
            },
            tile: 1,
        });
        assert_eq!(outcome, Outcome::Applied);
        let (_, outcome) = p.step(Action::Choose {
            cell: CellId {
                category: 1,
                position: 1,
            },
            tile: 2,
        });
        assert_eq!(outcome, Outcome::Warning { broken: Some(1) });
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn conflicting_clue_returns_none_when_no_clue_contradicts() {
        // Under-constrained puzzle: Near((0, 0), (1, 0)) is still satisfiable
        // when (0, 0) is placed at position 2 (with (1, 0) at 1 or 3).
        let solution = vec![vec![0, 1, 2, 3], vec![1, 0, 2, 3]];
        let clues = vec![Clue::Near(tile(0, 0), tile(1, 0))];
        let puzzle = Puzzle::new(board(2, 4), clues, &solution).expect("valid");
        let p = Play::new(puzzle, Failure::WarningOnly);

        let (_, outcome) = p.step(Action::Choose {
            cell: CellId {
                category: 0,
                position: 2,
            },
            tile: 0,
        });
        assert_eq!(outcome, Outcome::Warning { broken: None });
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn conflicting_clue_falls_back_to_open_clue_only_when_no_relational_clue_applies() {
        // Puzzle with only Open clues on a 2x2 board: hiding the last remaining
        // tile in the only open cell of category 0 contradicts Open((0, 0), 0).
        let solution = vec![vec![0, 1], vec![0, 1]];
        let clues = vec![Clue::Open {
            tile: tile(0, 0),
            position: 0,
        }];
        let puzzle = Puzzle::new(board(2, 2), clues, &solution).expect("valid");
        let p = Play::new(puzzle, Failure::WarningOnly);

        let (_, outcome) = p.step(Action::Hide {
            cell: CellId {
                category: 0,
                position: 1,
            },
            tile: 1,
        });
        assert_eq!(outcome, Outcome::Warning { broken: Some(0) });
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn generated_puzzles_blame_relational_clues_on_wrong_moves() {
        for (categories, positions, open, seed_byte) in [(3, 4, 2, 9), (4, 4, 2, 10), (4, 5, 3, 11)]
        {
            let params = Params::new(categories, positions, open, [seed_byte; 32]).expect("valid");
            let puzzle = generate(&params).expect("a puzzle");
            let p = Play::new(puzzle.clone(), Failure::WarningOnly);
            for cell in open_cells(&p) {
                let (_, choose_outcome) = p.step(Action::Choose {
                    cell,
                    tile: wrong(&p, cell),
                });
                let Outcome::Warning {
                    broken: Some(index),
                } = choose_outcome
                else {
                    panic!("expected warning with broken clue for {cell:?}");
                };
                assert!(
                    !matches!(puzzle.clues().get(index), Some(Clue::Open { .. })),
                    "Choose at {cell:?} blamed Open clue {index} on {categories}x{positions}"
                );

                let (_, hide_outcome) = p.step(Action::Hide {
                    cell,
                    tile: truth(&p, cell.category, cell.position),
                });
                let Outcome::Warning {
                    broken: Some(index),
                } = hide_outcome
                else {
                    panic!("expected warning with broken clue for hide at {cell:?}");
                };
                assert!(
                    !matches!(puzzle.clues().get(index), Some(Clue::Open { .. })),
                    "Hide at {cell:?} blamed Open clue {index} on {categories}x{positions}"
                );
            }
        }
    }

    /// A two-category puzzle where tile `n` of each category sits at position
    /// `n`, so every move's truth is easy to read.
    fn identity_play(positions: u8, clues: Vec<Clue>) -> Play {
        let solution = vec![(0..positions).collect::<Vec<u8>>(); 2];
        let puzzle = Puzzle::new(board(2, positions), clues, &solution).expect("valid");
        Play::new(puzzle, Failure::WarningOnly)
    }

    fn at(category: u8, position: u8) -> CellId {
        CellId { category, position }
    }

    /// Plays every action, each of which must be applied.
    fn after(p: &Play, actions: impl IntoIterator<Item = Action>) -> Play {
        actions.into_iter().fold(p.clone(), |p, action| {
            let (next, outcome) = p.step(action);
            assert_eq!(outcome, Outcome::Applied, "{action:?}");
            next
        })
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_tile_is_forced_into_the_one_cell_that_has_not_hidden_it() {
        let p = identity_play(4, vec![Clue::Vertical(tile(0, 0), tile(1, 0))]);
        let hides = [0, 1, 3].map(|position| Action::Hide {
            cell: at(0, position),
            tile: 2,
        });
        assert_eq!(
            after(&p, hides).forced(),
            Some(Action::Choose {
                cell: at(0, 2),
                tile: 2
            })
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn an_answered_tile_is_never_forced_into_another_cell() {
        let p = identity_play(4, vec![Clue::Vertical(tile(0, 0), tile(1, 0))]);
        // Cell 3 is the only open cell that has not hidden tile 0.
        let p = after(
            &p,
            [
                Action::Hide {
                    cell: at(0, 1),
                    tile: 0,
                },
                Action::Hide {
                    cell: at(0, 2),
                    tile: 0,
                },
                Action::Choose {
                    cell: at(0, 0),
                    tile: 0,
                },
            ],
        );
        assert_eq!(p.forced(), None);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn hidden_tiles_count_when_explaining_a_wrong_move() {
        let p = identity_play(4, vec![Clue::Vertical(tile(0, 0), tile(1, 0))]);
        let hide = |position, tile| Action::Hide {
            cell: at(0, position),
            tile,
        };
        let p = after(&p, [hide(1, 2), hide(3, 2), hide(3, 1)]);
        let c = p.candidates_with_action(Action::Hide {
            cell: at(1, 0),
            tile: 3,
        });
        let masks = |category| [0, 1, 2, 3].map(|index| c.mask(tile(category, index)));
        assert_eq!(masks(0), [0b1111, 0b0111, 0b0101, 0b1111]);
        assert_eq!(masks(1), [0b1111, 0b1111, 0b1111, 0b1110]);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_new_board_of_any_size_offers_every_tile() {
        for positions in 2..=MAX_POSITIONS {
            let p = identity_play(positions, vec![Clue::Vertical(tile(0, 0), tile(1, 0))]);
            for cell in p.view().cells.iter().flatten() {
                let every_tile = CellContent::Open((0..positions).collect());
                assert_eq!(cell.content, every_tile, "{positions} positions");
            }
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_cell_lists_its_hidden_tiles_and_the_clues_about_tiles_it_may_hold() {
        let clues = vec![
            Clue::Vertical(tile(0, 1), tile(1, 1)),
            Clue::Near(tile(0, 2), tile(1, 3)),
            Clue::Directional {
                left: tile(1, 0),
                right: tile(1, 2),
            },
            Clue::Open {
                tile: tile(0, 3),
                position: 3,
            },
        ];
        let p = after(
            &identity_play(4, clues),
            [
                Action::Choose {
                    cell: at(0, 1),
                    tile: 1,
                },
                Action::Hide {
                    cell: at(0, 0),
                    tile: 2,
                },
            ],
        );
        let view = p.view();
        let clues_at = |category: usize| -> Vec<Vec<usize>> {
            view.cells[category]
                .iter()
                .map(|c| c.clues.clone())
                .collect()
        };
        assert_eq!(clues_at(0), [vec![], vec![0], vec![1], vec![3]]);
        assert_eq!(clues_at(1), vec![vec![0, 1, 2]; 4]);
        let hidden: Vec<Vec<u8>> = view.cells[0].iter().map(|c| c.hidden.clone()).collect();
        assert_eq!(hidden, [vec![2], vec![], vec![], vec![]]);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_clue_that_fails_alone_is_blamed_before_clues_that_fail_together() {
        // Clues 0 and 1 put two tiles of category 2 at position 0. Clue 2 fails
        // on its own: with (1, 0) at position 2, tiles (1, 1) and (1, 2) are
        // both left with only position 3.
        let mut base = Candidates::new(board(3, 4))
            .with_tile_at(tile(0, 0), 2)
            .with_tile_at(tile(0, 1), 0);
        for index in [1, 2] {
            base = base
                .without_tile_at(tile(1, index), 0)
                .without_tile_at(tile(1, index), 1);
        }
        let clues = [
            Clue::Vertical(tile(0, 1), tile(2, 0)),
            Clue::Vertical(tile(0, 1), tile(2, 1)),
            Clue::Vertical(tile(0, 0), tile(1, 0)),
        ];
        assert_eq!(find_relational_conflict(&base, &clues), Some(2));
        assert_eq!(find_relational_conflict(&base, &clues[..2]), Some(1));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn the_open_clue_that_contradicts_is_the_one_named() {
        let base = Candidates::new(board(2, 4)).with_tile_at(tile(0, 0), 1);
        let open = |category, position| Clue::Open {
            tile: tile(category, 0),
            position,
        };
        assert_eq!(find_any_conflict(&base, &[open(1, 0), open(0, 0)]), Some(1));
        assert_eq!(find_any_conflict(&base, &[open(1, 0), open(0, 1)]), None);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn relational_conflict_finds_contradiction_requiring_either_branch_refutation() {
        // Every clue is locally GAC-consistent with `state` (`filter_clue` returns
        // false on each clue): `a` is in {1, 2}, `b0` is in {0, 1}, `b1` is in
        // {2, 3}. Testing `a == b0` pins both to 1 (violating `b0 < a`), and
        // committing `a == b1` pins both to 2 (violating `a < b1`). Both
        // conflict finders must name clue 2 instead of returning `None`.
        let state = Candidates::new(board(2, 4))
            .without_tile_at(tile(0, 0), 0)
            .without_tile_at(tile(0, 0), 3)
            .without_tile_at(tile(1, 0), 2)
            .without_tile_at(tile(1, 0), 3)
            .without_tile_at(tile(1, 1), 0)
            .without_tile_at(tile(1, 1), 1);
        let clues = [
            Clue::Directional {
                left: tile(1, 0),
                right: tile(0, 0),
            },
            Clue::Directional {
                left: tile(0, 0),
                right: tile(1, 1),
            },
            Clue::Either {
                tile: tile(0, 0),
                first: tile(1, 0),
                second: tile(1, 1),
            },
        ];
        assert_eq!(find_relational_conflict(&state, &clues), Some(2));
        assert_eq!(find_any_conflict(&state, &clues), Some(2));
    }
}

/// Bounded model checks, run by Kani in the nightly job and before release.
#[cfg(kani)]
mod proofs {
    use super::{Action, CellId, Failure, Outcome, Play, Refusal, Status};
    use crate::clue::Clue;
    use crate::grid::{Board, Tile};
    use crate::puzzle::Puzzle;

    fn tiny_play(failure: Failure) -> Play {
        let Ok(board) = Board::new(2, 2) else {
            unreachable!()
        };
        let clues = vec![
            Clue::Open {
                tile: Tile {
                    category: 0,
                    index: 0,
                },
                position: 0,
            },
            Clue::Vertical(
                Tile {
                    category: 0,
                    index: 0,
                },
                Tile {
                    category: 1,
                    index: 1,
                },
            ),
        ];
        let solution = crate::grid::Grid::from_rows_for_kani(vec![vec![0, 1], vec![1, 0]]);
        let puzzle = Puzzle::from_verified_for_kani(board, clues, solution);
        Play::new(puzzle, failure)
    }

    fn any_failure() -> Failure {
        match kani::any::<u8>() % 3 {
            0 => Failure::WarningOnly,
            1 => Failure::LossOnFail,
            _ => Failure::Quiet,
        }
    }

    fn any_action() -> Action {
        let cell = CellId {
            category: kani::any(),
            position: kani::any(),
        };
        let tile: u8 = kani::any();
        match kani::any::<u8>() % 4 {
            0 => Action::Choose { cell, tile },
            1 => Action::Hide { cell, tile },
            2 => Action::Restore { cell, tile },
            _ => Action::Clear { cell },
        }
    }

    /// `Play::check` never panics on any `Action` (in range or out of range),
    /// refuses out-of-range coordinates/tiles with `Refusal::OutOfRange`, and
    /// refuses every in-range action on a `Given` cell with `Refusal::Given`.
    #[kani::proof]
    #[kani::unwind(6)]
    fn check_enforces_bounds_and_given_refusals() {
        let play = tiny_play(any_failure());
        let action = any_action();
        let res = play.check(action);
        let (cell, tile) = match action {
            Action::Choose { cell, tile }
            | Action::Hide { cell, tile }
            | Action::Restore { cell, tile } => (cell, Some(tile)),
            Action::Clear { cell } => (cell, None),
        };
        let in_range = cell.category < 2 && cell.position < 2 && tile.is_none_or(|t| t < 2);
        if !in_range {
            assert_eq!(res, Err(Refusal::OutOfRange));
        } else if cell.category == 0 && cell.position == 0 {
            assert_eq!(res, Err(Refusal::Given));
        }
    }

    /// `Play::step` never panics on any `Action` (in range or out of range)
    /// under `Failure::Quiet`, preserves state on refusal, and keeps status
    /// consistent with the returned `Outcome`.
    #[kani::proof]
    #[kani::unwind(10)]
    fn step_never_panics_on_arbitrary_action() {
        let play = tiny_play(Failure::Quiet);
        let action = any_action();
        let (next, outcome) = play.step(action);
        match outcome {
            Outcome::Refused(_) | Outcome::Warning { .. } => assert_eq!(next, play),
            Outcome::Won => assert_eq!(next.status(), Status::Won),
            Outcome::Lost { .. } => assert_eq!(next.status(), Status::Lost),
            Outcome::Applied => assert_eq!(next.status(), Status::InProgress),
        }
    }

    /// Once a puzzle is Won or Lost, every action under any `Failure` setting
    /// is refused with `Refusal::Finished` and leaves state unchanged.
    #[kani::proof]
    #[kani::unwind(10)]
    fn finished_puzzles_refuse_without_mutating_state() {
        for status in [Status::Won, Status::Lost] {
            let mut play = tiny_play(any_failure());
            play.status = status;
            let action = any_action();
            let (next, outcome) = play.step(action);
            assert_eq!(outcome, Outcome::Refused(Refusal::Finished));
            assert_eq!(next, play);
        }
    }
}
