//! Web puzzle session: wraps [`zebra_core::session::Session`] with interleaved
//! clue marks, `localStorage` hydration/persistence, sound cue selection, and
//! finished-puzzle stat/time recording.

use std::collections::VecDeque;

use leptos::prelude::*;
use zebra_core::play::{Action, Failure, Outcome, Play, Status, View};
use zebra_core::session::{Session, StepOutcome, MAX_HISTORY};
use zebra_data::{record, record_time, GameResult, PlayerData};

use crate::config::{seed_hex, Config};
use crate::game::{self, Step};
use crate::sound::{self, Cue};
use crate::storage::{self, commit, Notice};
use crate::timer;

/// Maximum combined timeline entries (board moves + clue toggles) kept for
/// undo and persistence.
const MAX_TIMELINE: usize = MAX_HISTORY * 2;

/// One entry in the web player's undo timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimelineItem {
    /// A board turn owned by `zebra_core::session::Session`.
    BoardMove,
    /// A clue hidden (`true`) or shown again (`false`).
    Clue { index: u8, hidden: bool },
}

/// What taking back the latest step reverted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UndoneStep {
    /// A board move together with any forced moves it cascaded.
    Move(StepOutcome),
    /// A clue visibility toggle.
    Clue {
        /// Index of the clue in the puzzle's clue list.
        index: u8,
        /// Whether the undone step had hidden (`true`) or shown (`false`) it.
        hidden: bool,
    },
}

impl UndoneStep {
    /// The player's own step that was taken back (used for the undo message).
    #[must_use]
    pub const fn primary_step(&self) -> Step {
        match self {
            Self::Move(step) => Step::Move(step.action),
            Self::Clue { index, hidden } => Step::Clue {
                index: *index,
                hidden: *hidden,
            },
        }
    }

    /// Every [`Step`] taken back, including any cascaded forced moves, for
    /// highlighting the reverted tiles/cells on the board.
    #[must_use]
    pub fn to_steps(&self) -> Vec<Step> {
        match self {
            Self::Move(step) => step.all_actions().into_iter().map(Step::Move).collect(),
            Self::Clue { index, hidden } => vec![Step::Clue {
                index: *index,
                hidden: *hidden,
            }],
        }
    }
}

/// Stable storage key for a puzzle configuration.
#[must_use]
pub fn puzzle_id(config: &Config) -> String {
    format!(
        "{}x{}/{}/v{}/{}",
        config.categories,
        config.positions,
        config.open,
        zebra_core::params::GENERATOR_VERSION,
        seed_hex(&config.seed)
    )
}

/// The cell, and for a hide the tile, of a move that lost the puzzle.
#[must_use]
pub fn lost_at(action: Action) -> Option<(usize, usize, Option<usize>)> {
    match action {
        Action::Choose { cell, .. } => {
            Some((usize::from(cell.category), usize::from(cell.position), None))
        }
        Action::Hide { cell, tile } => Some((
            usize::from(cell.category),
            usize::from(cell.position),
            Some(usize::from(tile)),
        )),
        Action::Restore { .. } | Action::Clear { .. } => None,
    }
}

/// The sound cue for a single move outcome, or `None` when the move stays
/// silent (under `Quiet`, for a refusal, or when taking a move back).
#[must_use]
pub const fn move_cue(action: Action, outcome: Outcome, failure: Failure) -> Option<Cue> {
    match outcome {
        Outcome::Applied => {
            let judged = matches!(action, Action::Choose { .. } | Action::Hide { .. });
            if judged && !matches!(failure, Failure::Quiet) {
                Some(Cue::Correct)
            } else {
                None
            }
        }
        Outcome::Warning { .. } => Some(Cue::Wrong),
        Outcome::Refused(_) => None,
        Outcome::Won => Some(Cue::Win),
        Outcome::Lost { .. } => Some(Cue::Loss),
    }
}

/// The single highest-priority sound cue for a player turn and any forced moves
/// it cascaded.
#[must_use]
pub fn step_cue(step: &StepOutcome, failure: Failure) -> Option<Cue> {
    let initial = move_cue(step.action, step.outcome, failure);
    step.forced.iter().fold(initial, |chosen, forced| {
        sound::prefer(chosen, move_cue(forced.action, forced.outcome, failure))
    })
}

/// Pure web session state: combines [`Session`] (exact board moves, forced
/// cascades, and undo) with interleaved clue hide/show steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebSession {
    core: Session,
    timeline: VecDeque<TimelineItem>,
}

impl WebSession {
    /// Starts a fresh session from `play`.
    #[must_use]
    pub const fn new(play: Play) -> Self {
        Self {
            core: Session::new(play),
            timeline: VecDeque::new(),
        }
    }

    /// Rebuilds a session from saved `zebra.moves` text.
    ///
    /// Saved text is untrusted: if it fails to decode, names a clue out of
    /// range, or contains a move the core refuses or warns on, returns `None`
    /// so the caller starts fresh. Accepts both player-only saves and legacy
    /// saves that interleaved cascaded forced moves.
    #[must_use]
    pub fn hydrate(start: Play, clue_count: usize, encoded: &str) -> Option<Self> {
        let steps = game::decode_steps(encoded)?;
        let mut session = Self::new(start);
        let mut pending_forced: VecDeque<Action> = VecDeque::new();
        for step in steps {
            match step {
                Step::Clue { index, hidden } => {
                    if usize::from(index) >= clue_count {
                        return None;
                    }
                    pending_forced.clear();
                    session.record_clue(index, hidden);
                }
                Step::Move(action) => {
                    if pending_forced.front() == Some(&action) {
                        let _ = pending_forced.pop_front();
                        continue;
                    }
                    pending_forced.clear();
                    let outcome = session.apply(action);
                    if !outcome.applied() {
                        return None;
                    }
                    pending_forced.extend(outcome.forced.iter().map(|f| f.action));
                }
            }
        }
        Some(session)
    }

    /// Encodes the player's moves and clue toggles using the `zebra.moves` wire
    /// format.
    #[must_use]
    pub fn encode(&self) -> String {
        let mut moves = self.core.player_moves().iter().copied();
        let mut out = String::with_capacity(self.timeline.len() * 4);
        for &item in &self.timeline {
            match item {
                TimelineItem::BoardMove => {
                    if let Some(action) = moves.next() {
                        out.push_str(&game::encode_step(Step::Move(action)));
                    }
                }
                TimelineItem::Clue { index, hidden } => {
                    out.push_str(&game::encode_step(Step::Clue { index, hidden }));
                }
            }
        }
        out
    }

    /// The underlying [`Play`] state.
    #[must_use]
    pub const fn play(&self) -> &Play {
        self.core.play()
    }

    /// Where the puzzle stands.
    #[must_use]
    pub const fn status(&self) -> Status {
        self.core.status()
    }

    /// The semantic view of the current board.
    #[must_use]
    pub fn view(&self) -> View {
        self.core.view()
    }

    /// Whether there is any step recorded (used by the optional timer to tell
    /// whether the puzzle was already begun).
    #[must_use]
    pub fn has_steps(&self) -> bool {
        !self.timeline.is_empty()
    }

    /// Whether a step can be taken back. Finished puzzles cannot be undone.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.core.status() == Status::InProgress && !self.timeline.is_empty()
    }

    /// The failing cell/tile if the puzzle ended in a loss, for restoring the
    /// failure marker on reload.
    #[must_use]
    pub fn last_failed_at(&self) -> Option<(usize, usize, Option<usize>)> {
        match (self.core.last_outcome(), self.core.last_action()) {
            (Some(Outcome::Lost { .. }), Some(action)) => lost_at(action),
            _ => None,
        }
    }

    /// Applies a player board action and any forced cascade it triggers.
    pub fn apply(&mut self, action: Action) -> StepOutcome {
        let before_moves = self.core.player_moves().len();
        let step = self.core.apply(action);
        if step.applied() {
            // If core history was at capacity, drop the oldest board move marker
            // so `timeline` stays aligned with `core.player_moves()`.
            if before_moves == MAX_HISTORY {
                if let Some(pos) = self
                    .timeline
                    .iter()
                    .position(|item| matches!(item, TimelineItem::BoardMove))
                {
                    let _ = self.timeline.remove(pos);
                }
            }
            self.push_timeline(TimelineItem::BoardMove);
        }
        step
    }

    /// Records a clue hide/show toggle on the timeline.
    pub fn record_clue(&mut self, index: u8, hidden: bool) {
        self.push_timeline(TimelineItem::Clue { index, hidden });
    }

    /// Takes back the latest step: either a clue toggle on its own, or a board
    /// move together with every forced move it cascaded.
    pub fn undo(&mut self) -> Option<UndoneStep> {
        if !self.can_undo() {
            return None;
        }
        match self.timeline.pop_back()? {
            TimelineItem::Clue { index, hidden } => Some(UndoneStep::Clue { index, hidden }),
            TimelineItem::BoardMove => self.core.undo().map(UndoneStep::Move),
        }
    }

    fn push_timeline(&mut self, item: TimelineItem) {
        if self.timeline.len() == MAX_TIMELINE {
            // Drop oldest clue item if any; otherwise drop the front item.
            if let Some(pos) = self
                .timeline
                .iter()
                .position(|entry| matches!(entry, TimelineItem::Clue { .. }))
            {
                let _ = self.timeline.remove(pos);
            } else {
                let _ = self.timeline.pop_front();
            }
        }
        self.timeline.push_back(item);
    }
}

/// Hydrates a [`WebSession`] from `localStorage` for `id`, falling back to a
/// fresh session if nothing is saved or saved steps are invalid.
#[must_use]
pub fn load_or_fresh(play: Play, id: &str) -> WebSession {
    let clue_count = play.view().clues.len();
    storage::load_moves(id)
        .and_then(|text| WebSession::hydrate(play.clone(), clue_count, &text))
        .unwrap_or_else(|| WebSession::new(play))
}

/// Signals and puzzle metadata needed by [`attach_hooks`].
pub struct SessionHooks {
    /// Storage key of the current puzzle.
    pub id: String,
    /// Board dimensions, open-clue count, and failure setting.
    pub categories: u8,
    /// Number of positions on the board.
    pub positions: u8,
    /// Number of open clues the puzzle started with.
    pub open: u8,
    /// Failure setting in force for this puzzle.
    pub failure: Failure,
    /// Whether the puzzle was already finished when restored from storage.
    pub finished_on_load: bool,
    /// Whether the puzzle screen is currently visible.
    pub on_screen: Memo<bool>,
    /// Current semantic view of the puzzle.
    pub view: Memo<View>,
    /// Whether a warning has been shown during this puzzle.
    pub warned: RwSignal<bool>,
    /// Player data signal.
    pub data: RwSignal<PlayerData>,
    /// Storage notice signal.
    pub notice: RwSignal<Option<Notice>>,
}

/// Sets up the timer and finished-puzzle stat/play-time recording hooks.
/// Returns the elapsed-seconds signal.
pub fn attach_hooks(
    hooks: SessionHooks,
    has_steps: impl Fn() -> bool + 'static,
) -> RwSignal<Option<u32>> {
    let SessionHooks {
        id,
        categories,
        positions,
        open,
        failure,
        finished_on_load,
        on_screen,
        view,
        warned,
        data,
        notice,
    } = hooks;
    let elapsed = timer::track(
        id,
        Memo::new(move |_| data.with(|d| d.times.enabled)),
        has_steps,
        Memo::new(move |_| on_screen.get() && view.with(|v| v.status == Status::InProgress)),
    );
    // A finished puzzle is recorded once. Abandoning records nothing.
    // A puzzle restored as finished was recorded when it finished.
    let recorded = StoredValue::new(finished_on_load);
    Effect::new(move |_| {
        let status = view.with(|v| v.status);
        if status == Status::InProgress || recorded.get_value() {
            return;
        }
        recorded.set_value(true);
        let result = if status == Status::Won {
            GameResult::Win {
                unaided: !warned.get_untracked(),
            }
        } else {
            GameResult::Loss
        };
        let next = match record(
            &data.get_untracked(),
            categories,
            positions,
            failure,
            result,
        ) {
            Ok(next) => next,
            Err(e) => {
                tracing::error!(error = ?e, "finished puzzle could not be recorded");
                return;
            }
        };
        // Only a solved puzzle has a time worth averaging: a loss can come at once.
        let next = match (status, elapsed.get_untracked()) {
            (Status::Won, Some(seconds)) => {
                match record_time(&next, categories, positions, open, failure, seconds) {
                    Ok(timed) => timed,
                    Err(e) => {
                        tracing::error!(error = ?e, "play time could not be recorded");
                        next
                    }
                }
            }
            _ => next,
        };
        commit(data, notice, next);
    });
    elapsed
}

#[cfg(test)]
mod tests {
    use zebra_core::generate::generate;
    use zebra_core::params::Params;
    use zebra_core::play::{Action, CellContent, CellId, Failure, Outcome, Play, Refusal};

    use super::{move_cue, step_cue, UndoneStep, WebSession};
    use crate::game::{encode_step, Step};
    use crate::sound::Cue;

    const CELL: CellId = CellId {
        category: 0,
        position: 0,
    };

    fn start_play(failure: Failure) -> Play {
        let params = Params::new(3, 4, 2, [9; 32]).expect("valid");
        Play::new(generate(&params).expect("a puzzle"), failure)
    }

    fn first_open_cell(play: &Play) -> (CellId, Vec<u8>) {
        play.view()
            .cells
            .into_iter()
            .flatten()
            .find_map(|c| match c.content {
                CellContent::Open(open) if open.len() >= 2 => Some((c.cell, open)),
                _ => None,
            })
            .expect("an open cell")
    }

    #[test]
    fn quiet_mode_stays_silent_on_single_moves_but_sounds_on_finish() {
        let choose = Action::Choose {
            cell: CELL,
            tile: 0,
        };
        assert_eq!(move_cue(choose, Outcome::Applied, Failure::Quiet), None);
        assert_eq!(
            move_cue(choose, Outcome::Won, Failure::Quiet),
            Some(Cue::Win)
        );
        assert_eq!(
            move_cue(choose, Outcome::Lost { broken: None }, Failure::Quiet),
            Some(Cue::Loss)
        );
    }

    #[test]
    fn clear_restore_and_refusal_are_silent() {
        assert_eq!(
            move_cue(
                Action::Clear { cell: CELL },
                Outcome::Applied,
                Failure::WarningOnly
            ),
            None
        );
        assert_eq!(
            move_cue(
                Action::Restore {
                    cell: CELL,
                    tile: 0
                },
                Outcome::Applied,
                Failure::WarningOnly
            ),
            None
        );
        assert_eq!(
            move_cue(
                Action::Choose {
                    cell: CELL,
                    tile: 0
                },
                Outcome::Refused(Refusal::Finished),
                Failure::WarningOnly
            ),
            None
        );
    }

    #[test]
    fn forced_cascade_reduces_to_single_highest_priority_cue() {
        use zebra_core::session::{ForcedMove, StepOutcome};

        let choose = Action::Choose {
            cell: CELL,
            tile: 0,
        };
        let winning_cascade = StepOutcome {
            action: choose,
            outcome: Outcome::Applied,
            forced: vec![
                ForcedMove {
                    action: choose,
                    outcome: Outcome::Applied,
                },
                ForcedMove {
                    action: choose,
                    outcome: Outcome::Won,
                },
            ],
        };
        assert_eq!(
            step_cue(&winning_cascade, Failure::WarningOnly),
            Some(Cue::Win)
        );

        let hide = Action::Hide {
            cell: CELL,
            tile: 1,
        };
        assert_eq!(
            move_cue(hide, Outcome::Applied, Failure::WarningOnly),
            Some(Cue::Correct)
        );
        assert_eq!(
            move_cue(
                hide,
                Outcome::Warning { broken: Some(0) },
                Failure::WarningOnly
            ),
            Some(Cue::Wrong)
        );

        let losing_cascade = StepOutcome {
            action: choose,
            outcome: Outcome::Applied,
            forced: vec![ForcedMove {
                action: choose,
                outcome: Outcome::Lost { broken: Some(0) },
            }],
        };
        assert_eq!(
            step_cue(&losing_cascade, Failure::LossOnFail),
            Some(Cue::Loss)
        );
    }

    #[test]
    fn web_session_interleaves_clues_and_forced_moves_and_round_trips() {
        let start = start_play(Failure::WarningOnly);
        let clue_count = start.view().clues.len();
        let mut session = WebSession::new(start.clone());
        let (cell, candidates) = first_open_cell(&start);
        // Hide wrong candidates until a forced move cascades.
        let mut legacy = String::new();
        session.record_clue(0, true);
        legacy.push_str(&encode_step(Step::Clue {
            index: 0,
            hidden: true,
        }));
        let mut cascaded = false;
        for tile in candidates {
            let outcome = session.apply(Action::Hide { cell, tile });
            if outcome.applied() {
                for a in outcome.all_actions() {
                    legacy.push_str(&encode_step(Step::Move(a)));
                }
                if !outcome.forced.is_empty() {
                    cascaded = true;
                    break;
                }
            }
        }
        assert!(cascaded, "expected at least one forced move");
        session.record_clue(1, true);
        legacy.push_str(&encode_step(Step::Clue {
            index: 1,
            hidden: true,
        }));

        // Both the new player-only encoding and legacy interleaved encoding hydrate identically.
        let encoded = session.encode();
        let from_new = WebSession::hydrate(start.clone(), clue_count, &encoded).expect("hydrates");
        let from_legacy = WebSession::hydrate(start.clone(), clue_count, &legacy).expect("legacy");
        assert_eq!(from_new.view(), session.view());
        assert_eq!(from_legacy.view(), session.view());

        // Undo takes back clue 1 first, then the move + its forced cascade atomically.
        assert_eq!(
            session.undo(),
            Some(UndoneStep::Clue {
                index: 1,
                hidden: true
            })
        );
        let undone_move = session.undo().expect("undone move");
        let UndoneStep::Move(step) = undone_move else {
            panic!("expected board move");
        };
        assert!(!step.forced.is_empty());

        // Invalid clue index or duplicate move is rejected on hydrate.
        assert!(WebSession::hydrate(start.clone(), clue_count, "K255").is_none());
        let first_hide = encoded.get(4..8).expect("4-char hide step after K000");
        assert!(first_hide.starts_with('H'));
        let dup = format!("{first_hide}{first_hide}");
        assert!(WebSession::hydrate(start, clue_count, &dup).is_none());
    }

    #[test]
    fn quiet_mode_undo_reverts_only_manual_choose() {
        let start = start_play(Failure::Quiet);
        let mut session = WebSession::new(start.clone());
        let (cell, candidates) = first_open_cell(&start);
        let (last, rest) = candidates.split_last().expect("candidates");
        for &tile in rest {
            let step = session.apply(Action::Hide { cell, tile });
            assert!(step.forced.is_empty());
        }
        let manual = session.apply(Action::Choose { cell, tile: *last });
        assert!(manual.applied() && manual.forced.is_empty());
        let undone = session.undo().expect("undoable");
        assert_eq!(
            undone.primary_step(),
            Step::Move(Action::Choose { cell, tile: *last })
        );
        assert_eq!(undone.to_steps().len(), 1);
    }
}
