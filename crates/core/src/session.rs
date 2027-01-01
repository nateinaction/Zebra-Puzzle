//! A puzzle session: wraps [`Play`] with forced-move cascading and bounded
//! undo/redo history so every front end shares the same turn semantics.

use std::collections::VecDeque;

use crate::play::{Action, CellId, Failure, Outcome, Play, Refusal, Status, View};
use crate::puzzle::Puzzle;

/// Maximum number of player turns kept in either the undo or redo stack.
/// On the largest board (41x9 = 369 cells, 9 tiles each), 4096 covers every
/// possible hide and answer while keeping memory bounded.
pub const MAX_HISTORY: usize = 4096;

/// A choice automatically applied because the player's move left it forced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForcedMove {
    /// The forced choice that was applied.
    pub action: Action,
    /// What happened when it was applied.
    pub outcome: Outcome,
}

/// Everything that happened in response to one player [`Action`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepOutcome {
    /// The player's own action.
    pub action: Action,
    /// What happened when the player's action was applied.
    pub outcome: Outcome,
    /// Any forced moves cascaded immediately after the player's action, in the
    /// order they were applied.
    pub forced: Vec<ForcedMove>,
}

impl StepOutcome {
    /// Whether the player's action changed the board state.
    #[must_use]
    pub const fn applied(&self) -> bool {
        is_taken(self.outcome)
    }

    /// The outcome after the player's action and any forced cascade finished.
    #[must_use]
    pub fn final_outcome(&self) -> Outcome {
        self.forced.last().map_or(self.outcome, |f| f.outcome)
    }

    /// The final action applied during this turn (the last forced move, or the
    /// player's own action if nothing cascaded).
    #[must_use]
    pub fn final_action(&self) -> Action {
        self.forced.last().map_or(self.action, |f| f.action)
    }

    /// Every action applied during this turn: the player's action followed by
    /// each cascaded forced move.
    #[must_use]
    pub fn all_actions(&self) -> Vec<Action> {
        let mut actions = Vec::with_capacity(1 + self.forced.len());
        actions.push(self.action);
        actions.extend(self.forced.iter().map(|f| f.action));
        actions
    }
}

/// Whether an [`Outcome`] changed the board and belongs in history.
const fn is_taken(outcome: Outcome) -> bool {
    matches!(
        outcome,
        Outcome::Applied | Outcome::Won | Outcome::Lost { .. }
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct UndoEntry {
    before: Play,
    step: StepOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RedoEntry {
    after: Play,
    step: StepOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TrialState {
    base: Play,
    undo_stack: VecDeque<UndoEntry>,
    redo_stack: VecDeque<RedoEntry>,
    moves: Vec<Action>,
}

/// A puzzle in play with exact step history, forced-move cascading, bounded
/// undo/redo stacks, and an optional scratchpad ("Try a path") checkpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    play: Play,
    undo_stack: VecDeque<UndoEntry>,
    redo_stack: VecDeque<RedoEntry>,
    moves: Vec<Action>,
    trial: Option<TrialState>,
}

impl Session {
    /// Starts a session from an initial [`Play`] state.
    #[must_use]
    pub const fn new(play: Play) -> Self {
        Self {
            play,
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            moves: Vec::new(),
            trial: None,
        }
    }

    /// Starts a session from a generated [`Puzzle`] and [`Failure`] setting.
    #[must_use]
    pub fn from_puzzle(puzzle: Puzzle, failure: Failure) -> Self {
        Self::new(Play::new(puzzle, failure))
    }

    /// The underlying [`Play`] state.
    #[must_use]
    pub const fn play(&self) -> &Play {
        &self.play
    }

    /// Where the puzzle stands.
    #[must_use]
    pub const fn status(&self) -> Status {
        self.play.status()
    }

    /// The semantic view of the current state.
    #[must_use]
    pub fn view(&self) -> View {
        self.play.view()
    }

    /// The player's own moves currently on the undo stack, in order.
    #[must_use]
    pub fn player_moves(&self) -> &[Action] {
        &self.moves
    }

    /// The player's own moves currently on the trial undo stack, in order
    /// (empty when not in Try mode).
    #[must_use]
    pub fn trial_moves(&self) -> &[Action] {
        self.trial.as_ref().map_or(&[], |t| &t.moves)
    }

    /// The final outcome of the most recent recorded turn, if any.
    #[must_use]
    pub fn last_outcome(&self) -> Option<Outcome> {
        self.undo_stack.back().map(|e| e.step.final_outcome())
    }

    /// The final action of the most recent recorded turn, if any.
    #[must_use]
    pub fn last_action(&self) -> Option<Action> {
        self.undo_stack.back().map(|e| e.step.final_action())
    }

    /// Whether a turn can be taken back. Finished puzzles cannot be undone.
    /// While trying a path, reflects only moves taken inside the trial.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        if self.play.status() != Status::InProgress {
            return false;
        }
        self.trial
            .as_ref()
            .map_or(!self.undo_stack.is_empty(), |t| !t.undo_stack.is_empty())
    }

    /// Whether an undone turn can be re-applied.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        if self.play.status() != Status::InProgress {
            return false;
        }
        self.trial
            .as_ref()
            .map_or(!self.redo_stack.is_empty(), |t| !t.redo_stack.is_empty())
    }

    /// Whether the session is currently in scratchpad ("Try a path") mode.
    #[must_use]
    pub const fn is_trying(&self) -> bool {
        self.trial.is_some()
    }

    /// The committed [`Play`] snapshot saved when Try mode began, if active.
    #[must_use]
    pub fn trial_base(&self) -> Option<&Play> {
        self.trial.as_ref().map(|t| &t.base)
    }

    /// Semantic [`View`] of the committed checkpoint saved when Try mode began,
    /// if active. Lets front ends distinguish tentative state using only `View`
    /// (ADR 0007).
    #[must_use]
    pub fn trial_base_view(&self) -> Option<View> {
        self.trial.as_ref().map(|t| t.base.view())
    }

    /// True when `cell` holds a tentative answer placed during Try mode.
    #[must_use]
    pub fn is_trial_answer(&self, cell: CellId) -> bool {
        self.trial.as_ref().is_some_and(|t| {
            t.base.cell_answer(cell).is_none() && self.play.cell_answer(cell).is_some()
        })
    }

    /// True when `tile` in `cell` was tentatively hidden during Try mode.
    #[must_use]
    pub fn is_trial_hidden(&self, cell: CellId, tile: u8) -> bool {
        self.trial
            .as_ref()
            .is_some_and(|t| !t.base.is_hidden(cell, tile) && self.play.is_hidden(cell, tile))
    }

    /// Net tentative moves currently differing from the checkpoint (surviving
    /// trial hides on still-open cells followed by surviving trial answers, in
    /// the order the player placed them, plus any surviving cascaded answers).
    #[must_use]
    pub fn trial_net_moves(&self) -> Vec<Action> {
        let Some(trial) = self.trial.as_ref() else {
            return Vec::new();
        };
        let mut hides = Vec::new();
        let mut answers = Vec::new();
        for &action in &trial.moves {
            match action {
                Action::Hide { cell, tile }
                    if self.play.cell_answer(cell).is_none()
                        && !trial.base.is_hidden(cell, tile)
                        && self.play.is_hidden(cell, tile)
                        && !hides.contains(&action) =>
                {
                    hides.push(action);
                }
                Action::Choose { cell, tile }
                    if trial.base.cell_answer(cell).is_none()
                        && self.play.cell_answer(cell) == Some(tile)
                        && !answers.contains(&action) =>
                {
                    answers.push(action);
                }
                _ => {}
            }
        }
        // Include any surviving trial answers filled by forced cascading (or
        // surviving hides/answers evicted past `MAX_HISTORY`) that are no
        // longer listed in `trial.moves`.
        let board = self.play.board();
        for c in 0..board.categories() {
            for p in 0..board.positions() {
                let cell = CellId {
                    category: c,
                    position: p,
                };
                if trial.base.cell_answer(cell).is_none() {
                    if let Some(tile) = self.play.cell_answer(cell) {
                        let act = Action::Choose { cell, tile };
                        if !answers.contains(&act) {
                            answers.push(act);
                        }
                    } else {
                        for tile in 0..board.positions() {
                            if !trial.base.is_hidden(cell, tile) && self.play.is_hidden(cell, tile)
                            {
                                let act = Action::Hide { cell, tile };
                                if !hides.contains(&act) {
                                    hides.push(act);
                                }
                            }
                        }
                    }
                }
            }
        }
        hides.extend(answers);
        hides
    }

    /// Number of surviving tentative changes currently on the board in Try mode.
    #[must_use]
    pub fn trial_change_count(&self) -> usize {
        self.trial_net_moves().len()
    }

    /// Drops a checkpoint on the current board and enters Try mode.
    ///
    /// Returns `false` if the puzzle is already finished or already in Try mode.
    pub fn start_trial(&mut self) -> bool {
        if self.play.status() != Status::InProgress || self.trial.is_some() {
            return false;
        }
        self.trial = Some(TrialState {
            base: self.play.clone(),
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            moves: Vec::new(),
        });
        true
    }

    /// Leaves Try mode and restores the exact committed board checkpoint,
    /// leaving committed history, warnings, and stats untouched.
    pub fn discard_trial(&mut self) -> bool {
        let Some(trial) = self.trial.take() else {
            return false;
        };
        self.play = trial.base;
        true
    }

    /// Leaves Try mode and commits all surviving tentative moves onto the real
    /// board through normal [`Self::apply`] rules (including checking and
    /// cascades). Stops at the first warning or terminal outcome (`Won`/`Lost`).
    pub fn keep_trial(&mut self) -> Vec<StepOutcome> {
        let net = self.trial_net_moves();
        let Some(trial) = self.trial.take() else {
            return Vec::new();
        };
        self.play = trial.base;
        let mut outcomes = Vec::with_capacity(net.len());
        for action in net {
            if self.play.status() != Status::InProgress {
                break;
            }
            // Skip actions already satisfied by an earlier forced cascade.
            let redundant = match action {
                Action::Choose { cell, tile } => self.play.cell_answer(cell) == Some(tile),
                Action::Hide { cell, tile } => {
                    self.play.cell_answer(cell).is_some() || self.play.is_hidden(cell, tile)
                }
                Action::Restore { .. } | Action::Clear { .. } => true,
            };
            if redundant {
                continue;
            }
            let step = self.apply(action);
            let halt = matches!(
                step.final_outcome(),
                Outcome::Warning { .. } | Outcome::Won | Outcome::Lost { .. }
            );
            outcomes.push(step);
            if halt {
                break;
            }
        }
        outcomes
    }

    /// Applies a player action and runs any bounded forced-move cascade it
    /// triggers.
    ///
    /// While in Try mode (`is_trying()`), applies the action as an unchecked
    /// scratchpad move with forced-move cascading (except under
    /// [`Failure::Quiet`]) without checking the solution or ending the puzzle,
    /// and locks pre-checkpoint answers and hides against overwriting,
    /// clearing, or restoring.
    pub fn apply(&mut self, action: Action) -> StepOutcome {
        if self.trial.is_some() {
            return self.apply_trial(action);
        }
        let (mut next, outcome) = self.play.step(action);
        if !is_taken(outcome) {
            return StepOutcome {
                action,
                outcome,
                forced: Vec::new(),
            };
        }

        let before = self.play.clone();
        let mut forced = Vec::new();
        if outcome == Outcome::Applied
            && self.play.failure() != Failure::Quiet
            && !matches!(action, Action::Clear { .. } | Action::Restore { .. })
        {
            let board = next.board();
            let max_cells = usize::from(board.categories()) * usize::from(board.positions());
            let mut last_outcome = outcome;
            for _ in 0..max_cells {
                if last_outcome != Outcome::Applied {
                    break;
                }
                let Some(next_action) = next.forced() else {
                    break;
                };
                let (after, next_outcome) = next.step(next_action);
                next = after;
                last_outcome = next_outcome;
                forced.push(ForcedMove {
                    action: next_action,
                    outcome: next_outcome,
                });
            }
        }

        let step = StepOutcome {
            action,
            outcome,
            forced,
        };
        self.play = next;
        self.push_undo(UndoEntry {
            before,
            step: step.clone(),
        });
        self.redo_stack.clear();
        step
    }

    fn apply_trial(&mut self, action: Action) -> StepOutcome {
        let locked = self.trial.as_ref().is_some_and(|t| match action {
            Action::Choose { cell, .. } | Action::Clear { cell } => {
                t.base.cell_answer(cell).is_some()
            }
            Action::Restore { cell, tile } => t.base.is_hidden(cell, tile),
            Action::Hide { .. } => false,
        });
        if locked {
            return StepOutcome {
                action,
                outcome: Outcome::Refused(Refusal::Given),
                forced: Vec::new(),
            };
        }
        let (mut next, outcome) = self.play.step_trial(action);
        if !is_taken(outcome) {
            return StepOutcome {
                action,
                outcome,
                forced: Vec::new(),
            };
        }
        let mut forced = Vec::new();
        if outcome == Outcome::Applied
            && self.play.failure() != Failure::Quiet
            && !matches!(action, Action::Clear { .. } | Action::Restore { .. })
        {
            let board = next.board();
            let max_cells = usize::from(board.categories()) * usize::from(board.positions());
            for _ in 0..max_cells {
                if next.has_dead_end() {
                    break;
                }
                let Some(next_action) = next.forced() else {
                    break;
                };
                let (after, next_outcome) = next.step_trial(next_action);
                if next_outcome != Outcome::Applied {
                    break;
                }
                next = after;
                forced.push(ForcedMove {
                    action: next_action,
                    outcome: next_outcome,
                });
            }
        }
        let before = std::mem::replace(&mut self.play, next);
        let step = StepOutcome {
            action,
            outcome,
            forced,
        };
        if let Some(trial) = self.trial.as_mut() {
            if trial.undo_stack.len() == MAX_HISTORY {
                let _ = trial.undo_stack.pop_front();
                if !trial.moves.is_empty() {
                    let _ = trial.moves.remove(0);
                }
            }
            trial.moves.push(action);
            trial.undo_stack.push_back(UndoEntry {
                before,
                step: step.clone(),
            });
            trial.redo_stack.clear();
        }
        step
    }

    /// Takes back the most recent player turn together with every forced move
    /// it cascaded, returning the undone turn. Returns `None` if there is
    /// nothing to undo or the puzzle has finished.
    pub fn undo(&mut self) -> Option<StepOutcome> {
        if !self.can_undo() {
            return None;
        }
        if let Some(trial) = self.trial.as_mut() {
            let entry = trial.undo_stack.pop_back()?;
            let _ = trial.moves.pop();
            let after = std::mem::replace(&mut self.play, entry.before);
            if trial.redo_stack.len() == MAX_HISTORY {
                let _ = trial.redo_stack.pop_front();
            }
            trial.redo_stack.push_back(RedoEntry {
                after,
                step: entry.step.clone(),
            });
            return Some(entry.step);
        }
        let entry = self.undo_stack.pop_back()?;
        let _ = self.moves.pop();
        let after = std::mem::replace(&mut self.play, entry.before);
        self.push_redo(RedoEntry {
            after,
            step: entry.step.clone(),
        });
        Some(entry.step)
    }

    /// Re-applies the most recently undone turn together with its forced moves,
    /// returning the redone turn. Returns `None` if there is nothing to redo or
    /// the puzzle has finished.
    pub fn redo(&mut self) -> Option<StepOutcome> {
        if !self.can_redo() {
            return None;
        }
        if let Some(trial) = self.trial.as_mut() {
            let entry = trial.redo_stack.pop_back()?;
            let before = std::mem::replace(&mut self.play, entry.after);
            if trial.undo_stack.len() == MAX_HISTORY {
                let _ = trial.undo_stack.pop_front();
                if !trial.moves.is_empty() {
                    let _ = trial.moves.remove(0);
                }
            }
            trial.moves.push(entry.step.action);
            trial.undo_stack.push_back(UndoEntry {
                before,
                step: entry.step.clone(),
            });
            return Some(entry.step);
        }
        let entry = self.redo_stack.pop_back()?;
        let before = std::mem::replace(&mut self.play, entry.after);
        self.push_undo(UndoEntry {
            before,
            step: entry.step.clone(),
        });
        Some(entry.step)
    }

    /// Rebuilds a session by replaying saved actions from `start`.
    ///
    /// Accepts both player-only action logs and legacy logs that interleaved
    /// cascaded forced moves immediately after the player move that triggered
    /// them. Returns `None` if any action is refused or triggers a warning.
    #[must_use]
    pub fn replay(start: Play, actions: &[Action]) -> Option<Self> {
        let mut session = Self::new(start);
        let mut pending_forced: VecDeque<Action> = VecDeque::new();
        for &action in actions {
            if pending_forced.front() == Some(&action) {
                let _ = pending_forced.pop_front();
                continue;
            }
            pending_forced.clear();
            let result = session.apply(action);
            if !result.applied() {
                return None;
            }
            pending_forced.extend(result.forced.iter().map(|f| f.action));
        }
        Some(session)
    }

    fn push_undo(&mut self, entry: UndoEntry) {
        if self.undo_stack.len() == MAX_HISTORY {
            let _ = self.undo_stack.pop_front();
            if !self.moves.is_empty() {
                let _ = self.moves.remove(0);
            }
        }
        self.moves.push(entry.step.action);
        self.undo_stack.push_back(entry);
    }

    fn push_redo(&mut self, entry: RedoEntry) {
        if self.redo_stack.len() == MAX_HISTORY {
            let _ = self.redo_stack.pop_front();
        }
        self.redo_stack.push_back(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::{Session, MAX_HISTORY};
    use crate::generate::generate;
    use crate::params::Params;
    use crate::play::{Action, CellContent, CellId, Failure, Outcome, Play, Status};
    use crate::puzzle::Puzzle;

    fn sample_puzzle() -> Puzzle {
        let params = Params::new(3, 4, 2, [9; 32]).expect("valid params");
        generate(&params).expect("a puzzle")
    }

    fn truth(puzzle: &Puzzle, cell: CellId) -> u8 {
        puzzle.solution().cells()[usize::from(cell.category)][usize::from(cell.position)]
    }

    fn first_open_cell(session: &Session) -> (CellId, Vec<u8>) {
        session
            .view()
            .cells
            .into_iter()
            .flatten()
            .find_map(|c| match c.content {
                CellContent::Open(open) if open.len() >= 2 => Some((c.cell, open)),
                _ => None,
            })
            .expect("an open cell with at least two candidates")
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn apply_cascades_forced_moves_and_undo_reverts_atomically() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::WarningOnly);
        let (cell, candidates) = first_open_cell(&session);
        let answer = truth(&puzzle, cell);
        let wrong: Vec<u8> = candidates.into_iter().filter(|&t| t != answer).collect();

        // Hide all wrong candidates except the last one.
        for &tile in &wrong[..wrong.len() - 1] {
            let step = session.apply(Action::Hide { cell, tile });
            assert_eq!(step.outcome, Outcome::Applied);
            assert!(step.forced.is_empty());
        }
        let before_cascade = session.view();

        // Hiding the final wrong candidate forces the answer (and possibly more).
        let last_wrong = *wrong.last().expect("at least one wrong tile");
        let step = session.apply(Action::Hide {
            cell,
            tile: last_wrong,
        });
        assert_eq!(step.outcome, Outcome::Applied);
        assert!(
            !step.forced.is_empty(),
            "hiding the last wrong candidate must cascade at least one forced choice"
        );
        assert_eq!(step.forced[0].action, Action::Choose { cell, tile: answer });
        assert_eq!(
            session.view().cells[usize::from(cell.category)][usize::from(cell.position)].content,
            CellContent::Answered(answer)
        );
        assert!(session.can_undo());
        assert!(!session.can_redo());

        // One undo reverts the player's hide AND all cascaded forced moves atomically.
        let undone = session.undo().expect("undoable");
        assert_eq!(undone, step);
        assert_eq!(session.view(), before_cascade);
        assert!(session.can_redo());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn redo_restores_step_and_is_cleared_by_new_action() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::WarningOnly);
        let (cell, candidates) = first_open_cell(&session);
        let answer = truth(&puzzle, cell);
        let wrong: Vec<u8> = candidates.into_iter().filter(|&t| t != answer).collect();

        let first = session.apply(Action::Hide {
            cell,
            tile: wrong[0],
        });
        let after_first = session.view();
        assert!(session.can_undo());
        assert!(!session.can_redo());

        let undone = session.undo().expect("undone");
        assert_eq!(undone, first);
        assert!(!session.can_undo());
        assert!(session.can_redo());

        let redone = session.redo().expect("redone");
        assert_eq!(redone, first);
        assert_eq!(session.view(), after_first);
        assert!(session.can_undo());
        assert!(!session.can_redo());

        // Undo again, then make a different action: redo stack must clear.
        assert!(session.undo().is_some());
        assert!(session.can_redo());
        let alt = session.apply(Action::Choose { cell, tile: answer });
        assert!(alt.applied());
        assert!(!session.can_redo());
        assert_eq!(session.redo(), None);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn quiet_mode_does_not_cascade_forced_moves() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::Quiet);
        let (cell, candidates) = first_open_cell(&session);
        let (keep, hide_these) = candidates.split_last().expect("candidates");

        for &tile in hide_these {
            let step = session.apply(Action::Hide { cell, tile });
            assert_eq!(step.outcome, Outcome::Applied);
            assert!(
                step.forced.is_empty(),
                "quiet mode must never auto-cascade forced choices"
            );
        }
        assert_eq!(
            session.view().cells[usize::from(cell.category)][usize::from(cell.position)].content,
            CellContent::Open(vec![*keep])
        );

        // Manually choosing the last candidate is its own turn.
        let manual = session.apply(Action::Choose { cell, tile: *keep });
        assert_eq!(manual.outcome, Outcome::Applied);
        assert!(manual.forced.is_empty());
        let undone = session.undo().expect("undone");
        assert_eq!(undone.action, Action::Choose { cell, tile: *keep });
        assert!(undone.forced.is_empty());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn warning_and_refusal_are_not_pushed_to_history_and_preserve_redo() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::WarningOnly);
        let (cell, candidates) = first_open_cell(&session);
        let answer = truth(&puzzle, cell);
        let wrong = *candidates
            .iter()
            .find(|&&t| t != answer)
            .expect("wrong tile");

        // Make one valid move and undo it so redo stack is non-empty.
        assert!(session.apply(Action::Hide { cell, tile: wrong }).applied());
        assert!(session.undo().is_some());
        assert!(session.can_redo());

        // Trigger a Warning (choosing wrong tile).
        let warn = session.apply(Action::Choose { cell, tile: wrong });
        assert!(matches!(warn.outcome, Outcome::Warning { .. }));
        assert!(!warn.applied());
        assert!(!session.can_undo());
        assert!(session.can_redo());

        // Trigger a Refusal (clearing an unanswered cell).
        let refused = session.apply(Action::Clear { cell });
        assert!(matches!(refused.outcome, Outcome::Refused(_)));
        assert!(!refused.applied());
        assert!(!session.can_undo());
        assert!(session.can_redo());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn finished_puzzle_blocks_undo_and_redo() {
        let puzzle = sample_puzzle();
        // LossOnFail: one wrong move ends the puzzle in a loss.
        let mut losing = Session::from_puzzle(puzzle.clone(), Failure::LossOnFail);
        let (cell, candidates) = first_open_cell(&losing);
        let answer = truth(&puzzle, cell);
        let wrong = *candidates
            .iter()
            .find(|&&t| t != answer)
            .expect("wrong tile");
        let loss_step = losing.apply(Action::Choose { cell, tile: wrong });
        assert!(matches!(loss_step.outcome, Outcome::Lost { .. }));
        assert_eq!(losing.status(), Status::Lost);
        assert!(!losing.can_undo());
        assert_eq!(losing.undo(), None);
        assert!(!losing.can_redo());
        assert_eq!(losing.redo(), None);

        // Winning puzzle also blocks undo.
        let mut winning = Session::from_puzzle(puzzle.clone(), Failure::WarningOnly);
        let open: Vec<CellId> = winning
            .view()
            .cells
            .into_iter()
            .flatten()
            .filter(|c| matches!(c.content, CellContent::Open(_)))
            .map(|c| c.cell)
            .collect();
        for c in open {
            if winning.status() != Status::InProgress {
                break;
            }
            let _ = winning.apply(Action::Choose {
                cell: c,
                tile: truth(&puzzle, c),
            });
        }
        assert_eq!(winning.status(), Status::Won);
        assert!(!winning.can_undo());
        assert_eq!(winning.undo(), None);
    }

    #[test]
    fn replay_accepts_both_player_only_and_legacy_interleaved_logs() {
        let puzzle = sample_puzzle();
        let start = Play::new(puzzle.clone(), Failure::WarningOnly);
        let mut session = Session::new(start.clone());
        let (cell, candidates) = first_open_cell(&session);
        let answer = truth(&puzzle, cell);
        let wrong: Vec<u8> = candidates.into_iter().filter(|&t| t != answer).collect();

        let mut legacy = Vec::new();
        for &tile in &wrong {
            let step = session.apply(Action::Hide { cell, tile });
            legacy.extend(step.all_actions());
        }
        assert!(legacy.len() > session.player_moves().len());

        let from_player =
            Session::replay(start.clone(), session.player_moves()).expect("replays player log");
        let from_legacy = Session::replay(start, &legacy).expect("replays legacy log");

        assert_eq!(from_player.view(), session.view());
        assert_eq!(from_legacy.view(), session.view());
        assert_eq!(from_player.player_moves(), session.player_moves());
        assert_eq!(from_legacy.player_moves(), session.player_moves());
    }

    #[test]
    fn history_is_bounded_by_max_history() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::Quiet);
        let (cell, candidates) = first_open_cell(&session);
        let tile = candidates[0];

        // Alternate hide/restore beyond MAX_HISTORY.
        for _ in 0..(MAX_HISTORY / 2 + 10) {
            assert!(session.apply(Action::Hide { cell, tile }).applied());
            assert!(session.apply(Action::Restore { cell, tile }).applied());
        }
        assert_eq!(session.player_moves().len(), MAX_HISTORY);

        let mut undone_count = 0;
        while session.undo().is_some() {
            undone_count += 1;
        }
        assert_eq!(undone_count, MAX_HISTORY);
    }

    #[test]
    fn trial_mode_allows_unchecked_moves_and_discard_restores_checkpoint() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::LossOnFail);
        let (cell, candidates) = first_open_cell(&session);
        let truth =
            puzzle.solution().cells()[usize::from(cell.category)][usize::from(cell.position)];
        let wrong = candidates.into_iter().find(|&t| t != truth).unwrap();

        let base_view = session.view();
        assert!(session.start_trial());
        assert!(session.is_trying());
        assert!(!session.can_undo());

        // Even under LossOnFail, a wrong choice inside Try mode is applied
        // unchecked without ending the puzzle or touching committed history.
        let step = session.apply(Action::Choose { cell, tile: wrong });
        assert_eq!(step.outcome, Outcome::Applied);
        assert_eq!(session.status(), Status::InProgress);
        assert!(session.is_trial_answer(cell));
        assert!(session.trial_change_count() >= 1);
        assert!(session.player_moves().is_empty());
        assert!(session.can_undo());

        // Discard restores the exact checkpoint and leaves committed history clean.
        assert!(session.discard_trial());
        assert!(!session.is_trying());
        assert_eq!(session.view(), base_view);
        assert_eq!(session.status(), Status::InProgress);
        assert!(session.player_moves().is_empty());
        assert!(!session.can_undo());
    }

    #[test]
    fn trial_mode_locks_committed_cells_and_supports_undo_redo() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::WarningOnly);
        let (committed_cell, candidates) = first_open_cell(&session);
        let truth = puzzle.solution().cells()[usize::from(committed_cell.category)]
            [usize::from(committed_cell.position)];
        let wrong_hide = candidates.into_iter().find(|&t| t != truth).unwrap();
        assert!(session
            .apply(Action::Hide {
                cell: committed_cell,
                tile: wrong_hide
            })
            .applied());
        let committed_moves = session.player_moves().to_vec();

        assert!(session.start_trial());
        // Restoring a pre-checkpoint hide is refused so committed work stays locked.
        let refused = session.apply(Action::Restore {
            cell: committed_cell,
            tile: wrong_hide,
        });
        assert_eq!(
            refused.outcome,
            Outcome::Refused(crate::play::Refusal::Given)
        );

        // Making a trial move can be undone and redone inside Try mode.
        let trial_action = Action::Choose {
            cell: committed_cell,
            tile: truth,
        };
        assert!(session.apply(trial_action).applied());
        assert!(session.is_trial_answer(committed_cell));
        assert!(session.undo().is_some());
        assert!(!session.is_trial_answer(committed_cell));
        assert!(!session.can_undo());
        assert!(session.redo().is_some());
        assert!(session.is_trial_answer(committed_cell));

        assert!(session.discard_trial());
        assert_eq!(session.player_moves(), committed_moves.as_slice());
        assert!(session.can_undo());
    }

    #[test]
    fn trial_keep_replays_only_surviving_net_moves_through_normal_rules() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::LossOnFail);
        let (cell, candidates) = first_open_cell(&session);
        let truth =
            puzzle.solution().cells()[usize::from(cell.category)][usize::from(cell.position)];
        let wrong = candidates.into_iter().find(|&t| t != truth).unwrap();

        assert!(session.start_trial());
        // Place wrong tile, change mind and clear it, then place the right tile.
        assert!(session
            .apply(Action::Choose { cell, tile: wrong })
            .applied());
        assert!(session.apply(Action::Clear { cell }).applied());
        assert_eq!(session.trial_change_count(), 0);
        assert!(session
            .apply(Action::Choose { cell, tile: truth })
            .applied());
        assert_eq!(session.trial_change_count(), 1);

        // Keep replays ONLY the surviving right move, so LossOnFail does not trigger.
        let steps = session.keep_trial();
        assert!(!session.is_trying());
        assert_eq!(steps.len(), 1);
        assert!(steps[0].applied());
        assert_ne!(session.status(), Status::Lost);
        assert_eq!(session.play().cell_answer(cell), Some(truth));
    }

    #[test]
    fn trial_mode_never_spoils_even_when_whole_board_is_filled() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::WarningOnly);
        assert!(session.start_trial());
        for (c, row) in puzzle.solution().cells().iter().enumerate() {
            for (p, &tile) in row.iter().enumerate() {
                let cell = CellId {
                    category: u8::try_from(c).unwrap(),
                    position: u8::try_from(p).unwrap(),
                };
                if session.play().cell_answer(cell).is_none() {
                    let step = session.apply(Action::Choose { cell, tile });
                    assert_eq!(step.outcome, Outcome::Applied);
                    assert_eq!(session.status(), Status::InProgress);
                }
            }
        }
        // Even with the exact solution filled in Try mode, status never flips to Won
        // until the player explicitly chooses Keep.
        assert_eq!(session.status(), Status::InProgress);
        let steps = session.keep_trial();
        assert!(!steps.is_empty());
        assert_eq!(session.status(), Status::Won);
    }

    #[test]
    fn trial_mode_cascades_forced_moves_and_reverts_atomically_on_undo() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::WarningOnly);
        let (cell, candidates) = first_open_cell(&session);
        assert!(candidates.len() >= 2);

        assert!(session.start_trial());
        // Hide all but the last candidate in `cell`; the final Hide should
        // auto-choose the sole remaining tile in pencil style.
        let mut last_step = None;
        for &tile in &candidates[..candidates.len() - 1] {
            last_step = Some(session.apply(Action::Hide { cell, tile }));
        }
        let step = last_step.expect("at least one hide");
        assert!(
            step.forced
                .iter()
                .any(|f| matches!(f.action, Action::Choose { cell: c, .. } if c == cell)),
            "sole remaining candidate should auto-choose in Try mode"
        );
        assert!(session.is_trial_answer(cell));
        assert_eq!(session.play().cell_answer(cell), candidates.last().copied());

        // Undoing that final Hide reverts both the Hide and its cascaded Choose.
        let undone = session.undo().expect("undo trial cascade");
        assert!(!undone.forced.is_empty());
        assert!(!session.is_trial_answer(cell));
        assert_eq!(session.play().cell_answer(cell), None);

        // Under Quiet mode, Try mode does NOT auto-cascade either.
        let mut quiet = Session::from_puzzle(puzzle, Failure::Quiet);
        assert!(quiet.start_trial());
        for &tile in &candidates[..candidates.len() - 1] {
            let s = quiet.apply(Action::Hide { cell, tile });
            assert!(s.forced.is_empty());
        }
        assert_eq!(quiet.play().cell_answer(cell), None);
    }

    #[test]
    fn trial_mode_blocks_choose_overwrite_on_pre_checkpoint_answer() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle.clone(), Failure::WarningOnly);
        let (cell, candidates) = first_open_cell(&session);
        let truth =
            puzzle.solution().cells()[usize::from(cell.category)][usize::from(cell.position)];
        let other = candidates.into_iter().find(|&t| t != truth).unwrap();

        assert!(session
            .apply(Action::Choose { cell, tile: truth })
            .applied());
        assert!(session.start_trial());

        // Overwriting a pre-checkpoint answer with Choose must be refused.
        let overwrite = session.apply(Action::Choose { cell, tile: other });
        assert_eq!(
            overwrite.outcome,
            Outcome::Refused(crate::play::Refusal::Given)
        );
        assert_eq!(session.play().cell_answer(cell), Some(truth));
        assert!(!session.is_trial_answer(cell));
    }

    #[test]
    fn trial_net_moves_recovers_hides_missing_from_trial_move_log() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle, Failure::Quiet);
        let (cell, candidates) = first_open_cell(&session);
        let hidden_tile = candidates[0];

        assert!(session.start_trial());
        assert!(session
            .apply(Action::Hide {
                cell,
                tile: hidden_tile,
            })
            .applied());
        assert!(session.is_trial_hidden(cell, hidden_tile));
        // Simulate MAX_HISTORY eviction removing the hide from `trial.moves`.
        if let Some(trial) = session.trial.as_mut() {
            trial.moves.clear();
        }
        let net = session.trial_net_moves();
        assert_eq!(
            net,
            vec![Action::Hide {
                cell,
                tile: hidden_tile,
            }]
        );
        let steps = session.keep_trial();
        assert_eq!(steps.len(), 1);
        assert!(session.play().is_hidden(cell, hidden_tile));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn trial_moves_tracks_active_trial_history_and_is_empty_outside_try_mode() {
        let puzzle = sample_puzzle();
        let mut session = Session::from_puzzle(puzzle, Failure::Quiet);
        let (cell, candidates) = first_open_cell(&session);
        let hide = Action::Hide {
            cell,
            tile: candidates[0],
        };
        let choose = Action::Choose {
            cell,
            tile: candidates[1],
        };

        assert!(session.trial_moves().is_empty());
        assert!(session.start_trial());
        assert!(session.trial_moves().is_empty());

        assert!(session.apply(hide).applied());
        assert_eq!(session.trial_moves(), &[hide]);
        assert!(session.apply(choose).applied());
        assert_eq!(session.trial_moves(), &[hide, choose]);

        assert!(session.undo().is_some());
        assert_eq!(session.trial_moves(), &[hide]);
        assert!(session.redo().is_some());
        assert_eq!(session.trial_moves(), &[hide, choose]);

        assert!(session.discard_trial());
        assert!(session.trial_moves().is_empty());
    }
}

/// Bounded model checks, run by Kani in the nightly job and before release.
#[cfg(kani)]
mod proofs {
    use super::Session;
    use crate::clue::Clue;
    use crate::grid::{Board, Grid, Tile};
    use crate::play::{Action, CellId, Failure, Play, Status};
    use crate::puzzle::Puzzle;

    fn tiny_session() -> Session {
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
        let solution = Grid::from_rows_for_kani(vec![vec![0, 1], vec![1, 0]]);
        let puzzle = Puzzle::from_verified_for_kani(board, clues, solution);
        Session::new(Play::new(puzzle, Failure::Quiet))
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

    /// `Session::new` on a finished `Play` blocks `undo`/`redo`, refuses every
    /// arbitrary `Action` without panicking, and never mutates history.
    #[kani::proof]
    #[kani::unwind(6)]
    fn session_finished_refuses_without_mutating_history() {
        let mut session = tiny_session();
        let _ = session.apply(Action::Choose {
            cell: CellId {
                category: 0,
                position: 1,
            },
            tile: 1,
        });
        let _ = session.apply(Action::Choose {
            cell: CellId {
                category: 1,
                position: 0,
            },
            tile: 1,
        });
        let _ = session.apply(Action::Choose {
            cell: CellId {
                category: 1,
                position: 1,
            },
            tile: 0,
        });
        assert_eq!(session.status(), Status::Won);
        assert!(!session.can_undo());
        assert!(session.undo().is_none());
        assert!(!session.can_redo());
        assert!(session.redo().is_none());

        let moves_before = session.player_moves().len();
        let action = any_action();
        let step = session.apply(action);
        assert!(!step.applied());
        assert!(step.forced.is_empty());
        assert_eq!(session.status(), Status::Won);
        assert_eq!(session.player_moves().len(), moves_before);
    }
}
