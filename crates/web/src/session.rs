//! Web puzzle session: wraps [`zebra_core::session::Session`] with interleaved
//! clue marks, `localStorage` hydration/persistence, sound cue selection, and
//! finished-puzzle stat/time recording.

use std::collections::VecDeque;

use leptos::prelude::*;
use zebra_core::clue::Branch;
use zebra_core::play::{Action, Failure, Outcome, Play, Status, View};
use zebra_core::session::{Session, StepOutcome, MAX_HISTORY};
use zebra_data::{record, record_details, record_time, GameResult, PlayerData};

use crate::branch_trial::BranchOf;
use crate::config::{seed_hex, Config};
use crate::game::{self, Step};
use crate::sound::{self, Cue};
use crate::storage::{self, commit, ClueMark, Notice};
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
    Clue { index: u16, hidden: bool },
    /// The crossed-out branch of an Either clue changed.
    Branch {
        index: u16,
        from: Option<Branch>,
        to: Option<Branch>,
    },
}

/// What taking back the latest step reverted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UndoneStep {
    /// A board move together with any forced moves it cascaded.
    Move(StepOutcome),
    /// A clue visibility toggle.
    Clue {
        /// Index of the clue in the puzzle's clue list.
        index: u16,
        /// Whether the undone step had hidden (`true`) or shown (`false`) it.
        hidden: bool,
    },
    /// The crossed-out branch of an Either clue.
    Branch {
        /// Index of the clue in the puzzle's clue list.
        index: u16,
        /// The branch crossed out before the undone step, if any.
        from: Option<Branch>,
        /// The branch the undone step had crossed out, if any.
        to: Option<Branch>,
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
            Self::Branch { index, from, to } => Step::Branch {
                index: *index,
                from: *from,
                to: *to,
            },
        }
    }

    /// Every [`Step`] taken back, including any cascaded forced moves, for
    /// highlighting the reverted tiles/cells on the board.
    #[must_use]
    pub fn to_steps(&self) -> Vec<Step> {
        match self {
            Self::Move(step) => step.all_actions().into_iter().map(Step::Move).collect(),
            Self::Clue { .. } | Self::Branch { .. } => vec![self.primary_step()],
        }
    }
}

/// Stable storage key for a puzzle configuration, including its failure
/// setting so saved progress never crosses between failure settings.
#[must_use]
pub fn puzzle_id(config: &Config) -> String {
    format!(
        "{}x{}/{}/{}/v{}/{}",
        config.categories,
        config.positions,
        config.open,
        config.failure.token(),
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

/// The result to record in player totals once a puzzle finishes, or `None`
/// while it is still in progress.
#[must_use]
pub const fn game_result(status: Status, warned: bool) -> Option<GameResult> {
    match status {
        Status::InProgress => None,
        Status::Won => Some(GameResult::Win { unaided: !warned }),
        Status::Lost => Some(GameResult::Loss),
    }
}

/// Pure web session state: combines [`Session`] (exact board moves, forced
/// cascades, and undo) with interleaved clue hide/show steps and how many
/// warnings have been shown during this puzzle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebSession {
    core: Session,
    timeline: VecDeque<TimelineItem>,
    trial_timeline: VecDeque<TimelineItem>,
    warnings: u32,
}

impl WebSession {
    /// Starts a fresh session from `play`.
    #[must_use]
    pub const fn new(play: Play) -> Self {
        Self {
            core: Session::new(play),
            timeline: VecDeque::new(),
            trial_timeline: VecDeque::new(),
            warnings: 0,
        }
    }

    /// Rebuilds a session from saved `zebra.moves` text.
    ///
    /// Saved text is untrusted: if it fails to decode, names a clue out of
    /// range, or contains a move the core refuses or warns on, returns `None`
    /// so the caller starts fresh. Accepts an optional leading `!` and count for
    /// prior warnings, player-only saves, and legacy saves that interleaved
    /// cascaded forced moves.
    #[must_use]
    pub fn hydrate(start: Play, encoded: &str) -> Option<Self> {
        let (warnings, step_text) = storage::decode_moves_payload(encoded);
        let steps = game::decode_steps(step_text)?;
        let clues = start.view().clues;
        let mut session = Self::new(start);
        session.warnings = warnings;
        let mut pending_forced: VecDeque<Action> = VecDeque::new();
        for step in steps {
            match step {
                Step::Clue { index, hidden } => {
                    if usize::from(index) >= clues.len() {
                        return None;
                    }
                    pending_forced.clear();
                    session.record_clue(index, hidden);
                }
                Step::Branch { index, from, to } => {
                    // Only an Either clue has branches to cross out.
                    clues.get(usize::from(index))?.clue.branch(Branch::First)?;
                    pending_forced.clear();
                    session.record_branch(index, from, to);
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

    /// Encodes the warning count, player moves, and clue toggles using the
    /// `zebra.moves` wire format.
    #[must_use]
    pub fn encode(&self) -> String {
        let steps = encode_timeline(&self.timeline, self.core.player_moves());
        storage::encode_moves_payload(self.warnings, &steps)
    }

    /// Encodes the active Try-a-path scratchpad timeline using the step wire
    /// format, or returns `None` when not in Try mode.
    #[must_use]
    pub fn encode_trial(&self) -> Option<String> {
        self.core
            .is_trying()
            .then(|| encode_timeline(&self.trial_timeline, self.core.trial_moves()))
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

    /// Whether a warning has been shown during this puzzle.
    #[must_use]
    pub const fn warned(&self) -> bool {
        self.warnings > 0
    }

    /// How many player moves met a warning during this puzzle.
    #[must_use]
    pub const fn warnings(&self) -> u32 {
        self.warnings
    }

    /// The result to record once finished, or `None` while still in progress.
    #[must_use]
    pub const fn result(&self) -> Option<GameResult> {
        game_result(self.core.status(), self.warned())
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
    /// While trying a path, reflects only steps taken inside the trial.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        if self.core.status() != Status::InProgress {
            return false;
        }
        if self.core.is_trying() {
            !self.trial_timeline.is_empty()
        } else {
            !self.timeline.is_empty()
        }
    }

    /// Whether the session is currently in Try-a-path scratchpad mode.
    #[must_use]
    pub const fn is_trying(&self) -> bool {
        self.core.is_trying()
    }

    /// Number of surviving tentative board changes in Try mode.
    #[must_use]
    pub fn trial_change_count(&self) -> usize {
        self.core.trial_change_count()
    }

    /// Semantic [`View`] of the committed checkpoint saved when Try mode began,
    /// if active.
    #[must_use]
    pub fn trial_base_view(&self) -> Option<View> {
        self.core.trial_base_view()
    }

    /// Drops a checkpoint and enters Try-a-path mode.
    pub fn start_trial(&mut self) -> bool {
        if self.core.start_trial() {
            self.trial_timeline.clear();
            true
        } else {
            false
        }
    }

    /// Leaves Try-a-path mode and restores the exact committed checkpoint.
    pub fn discard_trial(&mut self) -> bool {
        if self.core.discard_trial() {
            self.trial_timeline.clear();
            true
        } else {
            false
        }
    }

    fn record_committed_step(&mut self, current_moves: &mut usize, step: &StepOutcome) {
        if matches!(step.outcome, Outcome::Warning { .. })
            || step
                .forced
                .iter()
                .any(|f| matches!(f.outcome, Outcome::Warning { .. }))
        {
            self.warnings = self.warnings.saturating_add(1);
        }
        if step.applied() {
            // If core history was at capacity, drop the oldest board move marker
            // so `timeline` stays aligned with `core.player_moves()`.
            if *current_moves == MAX_HISTORY {
                if let Some(pos) = self
                    .timeline
                    .iter()
                    .position(|item| matches!(item, TimelineItem::BoardMove))
                {
                    let _ = self.timeline.remove(pos);
                }
            } else {
                *current_moves += 1;
            }
            self.push_timeline(TimelineItem::BoardMove);
        }
    }

    /// Leaves Try-a-path mode and commits all surviving tentative board moves
    /// through normal [`Session::apply`] rules, updating committed timeline and
    /// warning counts.
    pub fn keep_trial(&mut self) -> Vec<StepOutcome> {
        self.trial_timeline.clear();
        let mut current_moves = self.core.player_moves().len();
        let steps = self.core.keep_trial();
        for step in &steps {
            self.record_committed_step(&mut current_moves, step);
        }
        steps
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
    /// While trying a path, records the unchecked trial move separately without
    /// touching committed history or warning counts.
    pub fn apply(&mut self, action: Action) -> StepOutcome {
        if self.core.is_trying() {
            let at_limit = self.core.trial_moves().len() == MAX_HISTORY;
            let step = self.core.apply(action);
            if step.applied() {
                if at_limit {
                    if let Some(pos) = self
                        .trial_timeline
                        .iter()
                        .position(|item| matches!(item, TimelineItem::BoardMove))
                    {
                        let _ = self.trial_timeline.remove(pos);
                    }
                }
                push_bounded_timeline(&mut self.trial_timeline, TimelineItem::BoardMove);
            }
            return step;
        }
        let mut current_moves = self.core.player_moves().len();
        let step = self.core.apply(action);
        self.record_committed_step(&mut current_moves, &step);
        step
    }

    /// Records a clue hide/show toggle on the active timeline.
    pub fn record_clue(&mut self, index: u16, hidden: bool) {
        self.record_mark(TimelineItem::Clue { index, hidden });
    }

    /// Records a change of crossed-out branch on the active timeline.
    pub fn record_branch(&mut self, index: u16, from: Option<Branch>, to: Option<Branch>) {
        self.record_mark(TimelineItem::Branch { index, from, to });
    }

    fn record_mark(&mut self, item: TimelineItem) {
        if self.core.is_trying() {
            push_bounded_timeline(&mut self.trial_timeline, item);
        } else {
            self.push_timeline(item);
        }
    }

    /// Takes back the latest step: either a clue mark on its own, or a board
    /// move together with every forced move it cascaded.
    pub fn undo(&mut self) -> Option<UndoneStep> {
        if !self.can_undo() {
            return None;
        }
        let item = if self.core.is_trying() {
            self.trial_timeline.pop_back()?
        } else {
            self.timeline.pop_back()?
        };
        match item {
            TimelineItem::Clue { index, hidden } => Some(UndoneStep::Clue { index, hidden }),
            TimelineItem::Branch { index, from, to } => {
                Some(UndoneStep::Branch { index, from, to })
            }
            TimelineItem::BoardMove => self.core.undo().map(UndoneStep::Move),
        }
    }

    fn push_timeline(&mut self, item: TimelineItem) {
        push_bounded_timeline(&mut self.timeline, item);
    }
}

fn encode_timeline(timeline: &VecDeque<TimelineItem>, player_moves: &[Action]) -> String {
    let mut moves = player_moves.iter().copied();
    let mut steps = String::with_capacity(timeline.len() * 4);
    for &item in timeline {
        match item {
            TimelineItem::BoardMove => {
                if let Some(action) = moves.next() {
                    steps.push_str(&game::encode_step(Step::Move(action)));
                }
            }
            TimelineItem::Clue { index, hidden } => {
                steps.push_str(&game::encode_step(Step::Clue { index, hidden }));
            }
            TimelineItem::Branch { index, from, to } => {
                steps.push_str(&game::encode_step(Step::Branch { index, from, to }));
            }
        }
    }
    steps
}

fn push_bounded_timeline(timeline: &mut VecDeque<TimelineItem>, item: TimelineItem) {
    if timeline.len() == MAX_TIMELINE {
        // Drop the oldest clue mark if any; otherwise drop the front item.
        if let Some(pos) = timeline
            .iter()
            .position(|entry| !matches!(entry, TimelineItem::BoardMove))
        {
            let _ = timeline.remove(pos);
        } else {
            let _ = timeline.pop_front();
        }
    }
    timeline.push_back(item);
}

/// Restored Try-a-path state layered on top of committed puzzle progress.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoredTrial {
    /// Committed clue marks from when the path started.
    pub base_marks: Vec<ClueMark>,
    /// The branch of an Either clue being tried, if any.
    pub tried_branch: Option<BranchOf>,
}

/// Restored puzzle progress built from saved `zebra.moves`, `zebra.marks`,
/// `zebra.time`, and `zebra.trial` entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restored {
    /// The hydrated (or fresh) session, already in Try mode when `trial` is
    /// `Some`.
    pub session: WebSession,
    /// Current clue marks consistent with `session` (including any tentative
    /// clue/branch marks when `trial` is `Some`).
    pub marks: Vec<ClueMark>,
    /// Restored Try-a-path checkpoint state, if a valid saved path replayed.
    pub trial: Option<RestoredTrial>,
    /// Elapsed timer seconds consistent with `session`, if any.
    pub time: Option<u32>,
    /// True when saved moves were present for this puzzle but failed to replay,
    /// meaning stale progress entries must be cleared from storage.
    pub reset_storage: bool,
    /// True when a saved trial was present for this puzzle but failed to
    /// replay, meaning stale `zebra.trial` must be cleared while keeping
    /// committed progress.
    pub reset_trial: bool,
}

/// Replays saved `zebra.trial` text on top of an in-progress committed
/// `session` and its committed `base_marks`. On any invalid step or mismatch,
/// discards the partial trial so `session` stays at its committed checkpoint
/// and returns `None`.
fn replay_trial(
    session: &mut WebSession,
    base_marks: &[ClueMark],
    encoded: &str,
) -> Option<(Vec<ClueMark>, Option<BranchOf>)> {
    if session.status() != Status::InProgress {
        return None;
    }
    let (branch_opt, step_text) = storage::decode_trial_payload(encoded)?;
    let steps = game::decode_steps(step_text)?;
    let clues = session.view().clues;
    let tried_branch = match branch_opt {
        None => None,
        Some((clue_idx, branch)) => {
            let clue = usize::from(clue_idx);
            clues.get(clue)?.clue.branch(branch)?;
            Some(BranchOf { clue, branch })
        }
    };
    if !session.start_trial() {
        return None;
    }
    let mut marks = base_marks.to_vec();
    for step in steps {
        match step {
            Step::Clue { index, hidden } => {
                let Some(slot) = marks.get_mut(usize::from(index)) else {
                    let _ = session.discard_trial();
                    return None;
                };
                slot.hidden = hidden;
                session.record_clue(index, hidden);
            }
            Step::Branch { index, from, to } => {
                let idx = usize::from(index);
                if clues
                    .get(idx)
                    .and_then(|cv| cv.clue.branch(Branch::First))
                    .is_none()
                {
                    let _ = session.discard_trial();
                    return None;
                }
                let Some(slot) = marks.get_mut(idx) else {
                    let _ = session.discard_trial();
                    return None;
                };
                slot.out = to;
                session.record_branch(index, from, to);
            }
            Step::Move(action) => {
                let outcome = session.apply(action);
                if !outcome.applied() {
                    let _ = session.discard_trial();
                    return None;
                }
            }
        }
    }
    if let Some(of) = tried_branch {
        if marks
            .get(of.clue)
            .is_some_and(|mark| mark.out == Some(of.branch))
        {
            let _ = session.discard_trial();
            return None;
        }
    }
    Some((marks, tried_branch))
}

/// Rebuilds puzzle progress from saved `zebra.moves`, `zebra.marks`,
/// `zebra.time`, and `zebra.trial` entries for the same puzzle id.
///
/// When saved moves are present and fail to replay cleanly, resets marks,
/// trial, and elapsed time too and sets `reset_storage` so storage stays
/// consistent with the fresh session. When committed progress is valid but a
/// saved trial fails to replay, keeps the committed progress and sets
/// `reset_trial` so stale trial storage is cleared.
#[must_use]
pub fn restore_progress(
    play: Play,
    saved_moves: Option<&str>,
    saved_marks: Option<Vec<ClueMark>>,
    saved_time: Option<u32>,
    saved_trial: Option<&str>,
) -> Restored {
    let clues = play.view().clues;
    let clue_count = clues.len();
    let fresh_marks = || vec![ClueMark::default(); clue_count];
    // Only an Either clue has branches, so a branch mark anywhere else is damage.
    let fits = |marks: &[ClueMark]| {
        marks.len() == clue_count
            && marks
                .iter()
                .zip(&clues)
                .all(|(m, cv)| m.out.is_none_or(|b| cv.clue.branch(b).is_some()))
    };
    let marks_or_fresh =
        |m: Option<Vec<ClueMark>>| m.filter(|v| fits(v)).unwrap_or_else(fresh_marks);
    let (mut session, base_marks) = match saved_moves {
        None => (WebSession::new(play), marks_or_fresh(saved_marks)),
        Some(text) => match WebSession::hydrate(play.clone(), text) {
            Some(session) => (session, marks_or_fresh(saved_marks)),
            None => {
                return Restored {
                    session: WebSession::new(play),
                    marks: fresh_marks(),
                    trial: None,
                    time: None,
                    reset_storage: true,
                    reset_trial: false,
                };
            }
        },
    };
    let (marks, trial, reset_trial) = match saved_trial {
        None => (base_marks, None, false),
        Some(text) => match replay_trial(&mut session, &base_marks, text) {
            Some((trial_marks, tried_branch)) => (
                trial_marks,
                Some(RestoredTrial {
                    base_marks,
                    tried_branch,
                }),
                false,
            ),
            None => (base_marks, None, true),
        },
    };
    Restored {
        session,
        marks,
        trial,
        time: saved_time,
        reset_storage: false,
        reset_trial,
    }
}

/// Hydrates a [`WebSession`] and its matching clue marks (and any active
/// Try-a-path state) from `localStorage` for `id`. If saved moves exist for
/// `id` but cannot be replayed cleanly, clears stale `zebra.moves`,
/// `zebra.marks`, `zebra.trial`, and `zebra.time` for `id`. If only saved trial
/// progress fails to replay, clears `zebra.trial` and keeps committed progress.
#[must_use]
pub fn load_or_fresh(play: Play, id: &str) -> Restored {
    let clue_count = play.view().clues.len();
    let saved_moves = storage::load_moves(id);
    let saved_marks = storage::load_saved_marks(id, clue_count);
    let saved_time = storage::load_time(id);
    let saved_trial = storage::load_trial(id);
    let restored = restore_progress(
        play,
        saved_moves.as_deref(),
        saved_marks,
        saved_time,
        saved_trial.as_deref(),
    );
    if restored.reset_storage {
        tracing::warn!(
            key = storage::MOVES,
            reason = "unreplayable",
            "saved progress could not be replayed and was cleared"
        );
        storage::clear_progress(id);
    } else if restored.reset_trial {
        tracing::warn!(
            key = storage::TRIAL,
            reason = "unreplayable",
            "saved trial progress could not be replayed and was cleared"
        );
        storage::clear_trial(id);
    }
    restored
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
    /// Whether the puzzle is actively on screen with no overlay or modal open.
    pub timer_active: Memo<bool>,
    /// Current semantic view of the puzzle.
    pub view: Memo<View>,
    /// How many warnings have been shown during this puzzle.
    pub warnings: RwSignal<u32>,
    /// Player data signal.
    pub data: RwSignal<PlayerData>,
    /// Storage notice signal.
    pub notice: RwSignal<Option<Notice>>,
}

/// Sets up the timer and finished-puzzle stat/play-time recording hooks.
/// Returns the elapsed-seconds signal.
pub fn attach_hooks(
    hooks: SessionHooks,
    has_steps: impl Fn() -> bool + Copy + 'static,
) -> RwSignal<Option<u32>> {
    let SessionHooks {
        id,
        categories,
        positions,
        open,
        failure,
        finished_on_load,
        timer_active,
        view,
        warnings,
        data,
        notice,
    } = hooks;
    let elapsed = timer::track(
        id,
        Memo::new(move |_| data.with(PlayerData::is_timing)),
        has_steps,
        Memo::new(move |_| timer_active.get() && view.with(|v| v.status == Status::InProgress)),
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
        let Some(result) = game_result(status, warnings.get_untracked() > 0) else {
            return;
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
                tracing::error!(
                    categories,
                    positions,
                    reason = storage::reason(&e),
                    "finished puzzle could not be recorded"
                );
                return;
            }
        };
        // Only a solved puzzle has a time worth averaging: a loss can come at once.
        let next = match (status, elapsed.get_untracked()) {
            (Status::Won, Some(seconds)) => {
                match record_time(&next, categories, positions, open, failure, seconds) {
                    Ok(timed) => timed,
                    Err(e) => {
                        tracing::error!(
                            categories,
                            positions,
                            open,
                            reason = storage::reason(&e),
                            "play time could not be recorded"
                        );
                        next
                    }
                }
            }
            _ => next,
        };
        let next = match record_details(
            &next,
            categories,
            positions,
            failure,
            result,
            warnings.get_untracked(),
            elapsed.get_untracked(),
        ) {
            Ok(detailed) => detailed,
            Err(e) => {
                tracing::error!(
                    categories,
                    positions,
                    reason = storage::reason(&e),
                    "finished puzzle details could not be recorded"
                );
                next
            }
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
    use crate::storage::ClueMark;
    use zebra_core::clue::Branch;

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
        let from_new = WebSession::hydrate(start.clone(), &encoded).expect("hydrates");
        let from_legacy = WebSession::hydrate(start.clone(), &legacy).expect("legacy");
        assert_eq!(from_new.view(), session.view());
        assert_eq!(from_new.warned(), session.warned());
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
        assert!(WebSession::hydrate(start.clone(), "K255;").is_none());
        let (_, steps) = crate::storage::decode_moves_payload(&encoded);
        let first_hide = steps
            .split_inclusive(';')
            .nth(1)
            .expect("hide step after K0;");
        assert!(first_hide.starts_with('H'));
        let dup = format!("{first_hide}{first_hide}");
        assert!(WebSession::hydrate(start, &dup).is_none());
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

    #[test]
    fn puzzle_id_differs_across_failure_settings_for_the_same_seed() {
        use super::puzzle_id;
        use crate::config::Config;

        let make = |failure| Config {
            version: zebra_core::params::GENERATOR_VERSION,
            categories: 3,
            positions: 4,
            open: 2,
            failure,
            seed: [9; 32],
        };
        let warning = puzzle_id(&make(Failure::WarningOnly));
        let loss = puzzle_id(&make(Failure::LossOnFail));
        let quiet = puzzle_id(&make(Failure::Quiet));

        assert_ne!(warning, loss);
        assert_ne!(warning, quiet);
        assert_ne!(loss, quiet);
        assert_eq!(warning, puzzle_id(&make(Failure::WarningOnly)));
        assert!(warning.contains("/warning/"));
        assert!(loss.contains("/loss/"));
        assert!(quiet.contains("/quiet/"));
    }

    #[test]
    fn replay_failure_resets_stale_marks_and_time() {
        use super::restore_progress;

        let start = start_play(Failure::WarningOnly);
        let clue_count = start.view().clues.len();
        let mut marks = vec![ClueMark::default(); clue_count];
        if let Some(first) = marks.first_mut() {
            first.hidden = true;
        }

        // Corrupted moves drop stale marks and elapsed time and signal storage reset.
        let reset = restore_progress(
            start.clone(),
            Some("Q999"),
            Some(marks.clone()),
            Some(95),
            Some(""),
        );
        assert!(reset.reset_storage);
        assert!(!reset.reset_trial);
        assert!(reset.trial.is_none());
        assert!(!reset.session.has_steps());
        assert!(!reset.session.warned());
        assert_eq!(reset.marks, vec![ClueMark::default(); clue_count]);
        assert_eq!(reset.time, None);

        // No saved moves keeps valid marks and timer (e.g. timer ticking before first move).
        let untimed_moves =
            restore_progress(start.clone(), None, Some(marks.clone()), Some(65), None);
        assert!(!untimed_moves.reset_storage);
        assert!(!untimed_moves.reset_trial);
        assert_eq!(untimed_moves.marks, marks);
        assert_eq!(untimed_moves.time, Some(65));

        // Valid saved moves keep marks and time.
        let valid = restore_progress(start, Some("K000"), Some(marks.clone()), Some(42), None);
        assert!(!valid.reset_storage);
        assert!(!valid.reset_trial);
        assert!(valid.session.has_steps());
        assert_eq!(valid.marks, marks);
        assert_eq!(valid.time, Some(42));
    }

    /// A puzzle with an Either clue, that clue's index, and another clue's.
    fn play_with_either() -> (Play, u16, u16) {
        let params = Params::new(6, 6, 2, [1; 32]).expect("valid");
        let play = Play::new(generate(&params).expect("a puzzle"), Failure::Quiet);
        let clues = play.view().clues;
        let at = |either: bool| {
            let found = clues
                .iter()
                .position(|cv| cv.clue.branch(Branch::First).is_some() == either);
            u16::try_from(found.expect("such a clue")).expect("small")
        };
        let (either, other) = (at(true), at(false));
        (play, either, other)
    }

    #[test]
    fn a_crossed_out_branch_undoes_in_one_step_and_survives_a_reload() {
        let (start, either, other) = play_with_either();
        let count = start.view().clues.len();
        let (first, second) = (Some(Branch::First), Some(Branch::Second));
        let mut session = WebSession::new(start.clone());
        session.record_branch(either, None, first);
        session.record_branch(either, first, second);

        let saved = session.encode();
        let mut reloaded = WebSession::hydrate(start.clone(), &saved).expect("hydrates");
        assert_eq!(reloaded.encode(), saved);
        let undone = |from, to| {
            Some(UndoneStep::Branch {
                index: either,
                from,
                to,
            })
        };
        assert_eq!(reloaded.undo(), undone(first, second));
        assert_eq!(reloaded.undo(), undone(None, first));
        assert_eq!(reloaded.undo(), None);

        // A step or a mark on a clue without branches is damage.
        assert!(WebSession::hydrate(start.clone(), &format!("B{other}.01;")).is_none());
        let mut marks = vec![ClueMark::default(); count];
        marks[usize::from(either)].out = second;
        let restore = |m: &Vec<ClueMark>| {
            super::restore_progress(start.clone(), None, Some(m.clone()), None, None).marks
        };
        assert_eq!(restore(&marks), marks);
        marks[usize::from(other)].out = first;
        assert_eq!(restore(&marks), vec![ClueMark::default(); count]);
    }

    #[test]
    fn a_branch_crossed_out_on_a_path_is_dropped_with_it() {
        let (start, either, _) = play_with_either();
        let mut session = WebSession::new(start);
        assert!(session.start_trial());
        session.record_branch(either, None, Some(Branch::First));
        assert!(session.can_undo());
        assert_eq!(session.encode(), "");
        assert!(session.discard_trial());
        assert!(!session.has_steps());
    }

    #[test]
    fn warned_persists_across_reload_and_keeps_win_aided() {
        use zebra_core::play::Status;
        use zebra_data::GameResult;

        let start = start_play(Failure::WarningOnly);
        let mut session = WebSession::new(start.clone());
        let (cell, candidates) = first_open_cell(&start);

        // Trigger a warning with a wrong Choose; the move is refused, but warned sticks.
        let mut triggered = false;
        for tile in candidates {
            let step = session.apply(Action::Choose { cell, tile });
            if matches!(step.outcome, Outcome::Warning { .. }) {
                triggered = true;
                break;
            }
            // If we accidentally guessed the right tile, undo it so the puzzle stays fresh.
            if step.applied() {
                let _ = session.undo();
            }
        }
        assert!(triggered, "expected a warning on a wrong choice");
        assert!(session.warned());
        assert!(!session.has_steps());

        // Reload from encoded storage (even with zero applied moves).
        let encoded = session.encode();
        assert_eq!(encoded, "!");
        let mut reloaded = WebSession::hydrate(start.clone(), &encoded).expect("hydrates warned");
        assert!(reloaded.warned());

        // Solve the reloaded puzzle completely by trial under WarningOnly.
        for r in 0..3u8 {
            for c in 0..4u8 {
                let target = CellId {
                    category: r,
                    position: c,
                };
                for tile in 0..4u8 {
                    if reloaded.status() != Status::InProgress {
                        break;
                    }
                    let open = matches!(
                        reloaded
                            .view()
                            .cells
                            .get(usize::from(r))
                            .and_then(|row| row.get(usize::from(c)))
                            .map(|cv| &cv.content),
                        Some(CellContent::Open(_))
                    );
                    if !open {
                        break;
                    }
                    let _ = reloaded.apply(Action::Choose { cell: target, tile });
                }
            }
        }
        assert_eq!(reloaded.status(), Status::Won);
        assert_eq!(reloaded.result(), Some(GameResult::Win { unaided: false }));
    }

    #[test]
    fn trial_moves_never_persist_and_discard_or_keep_updates_committed_timeline() {
        let start = start_play(Failure::WarningOnly);
        let mut session = WebSession::new(start.clone());
        let (cell, candidates) = first_open_cell(&start);
        let first = candidates[0];

        assert!(session.start_trial());
        assert!(session.is_trying());
        assert!(!session.can_undo());

        let step = session.apply(Action::Hide { cell, tile: first });
        assert!(step.applied());
        assert!(!session.warned());
        assert_eq!(session.trial_change_count(), 1);
        assert!(session.can_undo());
        // Saved wire payload stays strictly committed-only while trying a path.
        assert_eq!(session.encode(), "");

        // Undo inside Try mode reverts the trial move without leaving Try mode.
        assert!(session.undo().is_some());
        assert!(session.is_trying());
        assert_eq!(session.trial_change_count(), 0);
        assert!(!session.can_undo());

        // Re-apply and discard restores the checkpoint cleanly.
        assert!(session.apply(Action::Hide { cell, tile: first }).applied());
        assert!(session.encode_trial().is_some());
        assert!(session.discard_trial());
        assert!(!session.is_trying());
        assert_eq!(session.encode_trial(), None);
        assert_eq!(session.encode(), "");
        assert!(!session.has_steps());
    }

    #[test]
    fn trial_progress_round_trips_across_reload_with_moves_marks_and_either_branch() {
        use super::{restore_progress, RestoredTrial};
        use crate::branch_trial::BranchOf;
        use crate::storage::encode_trial_payload;

        let (start, either, other) = play_with_either();
        let (cell, candidates) = first_open_cell(&start);
        let clue_count = start.view().clues.len();
        let mut session = WebSession::new(start.clone());
        let mut base_marks = vec![ClueMark::default(); clue_count];

        // Commit one move and one clue hide before starting the trial.
        assert!(session
            .apply(Action::Hide {
                cell,
                tile: candidates[0],
            })
            .applied());
        session.record_clue(other, true);
        base_marks[usize::from(other)].hidden = true;
        let committed_moves = session.encode();

        // Start a trial, try an Either branch, make a trial move, hide a clue, and cross out a branch on another step.
        assert!(session.start_trial());
        assert_eq!(session.encode_trial().as_deref(), Some(""));
        assert!(session
            .apply(Action::Choose {
                cell,
                tile: candidates[1],
            })
            .applied());
        session.record_clue(0, true);
        session.record_branch(either, None, Some(Branch::Second));
        // Committed moves stay untouched by trial edits.
        assert_eq!(session.encode(), committed_moves);

        let trial_steps = session.encode_trial().expect("trial encoded");
        let trial_payload = encode_trial_payload(Some((either, Branch::First)), &trial_steps);

        let mut restored = restore_progress(
            start.clone(),
            Some(&committed_moves),
            Some(base_marks.clone()),
            Some(77),
            Some(&trial_payload),
        );
        assert!(!restored.reset_storage);
        assert!(!restored.reset_trial);
        assert!(restored.session.is_trying());
        assert_eq!(restored.session.view(), session.view());
        assert_eq!(
            restored.session.trial_change_count(),
            session.trial_change_count()
        );
        assert_eq!(restored.time, Some(77));
        assert_eq!(
            restored.trial,
            Some(RestoredTrial {
                base_marks: base_marks.clone(),
                tried_branch: Some(BranchOf {
                    clue: usize::from(either),
                    branch: Branch::First,
                }),
            })
        );
        assert!(restored.marks[0].hidden);
        assert_eq!(
            restored.marks[usize::from(either)].out,
            Some(Branch::Second)
        );
        assert!(restored.marks[usize::from(other)].hidden);

        // Trial undo works in exact reverse order and stops at the checkpoint.
        assert_eq!(
            restored.session.undo(),
            Some(UndoneStep::Branch {
                index: either,
                from: None,
                to: Some(Branch::Second),
            })
        );
        assert_eq!(
            restored.session.undo(),
            Some(UndoneStep::Clue {
                index: 0,
                hidden: true,
            })
        );
        assert!(matches!(restored.session.undo(), Some(UndoneStep::Move(_))));
        assert!(!restored.session.can_undo());
        assert_eq!(restored.session.undo(), None);

        // An empty saved trial still restores Try mode.
        let empty = restore_progress(
            start,
            Some(&committed_moves),
            Some(base_marks),
            None,
            Some(""),
        );
        assert!(!empty.reset_trial);
        assert!(empty.session.is_trying());
        assert_eq!(empty.session.trial_change_count(), 0);
        assert!(!empty.session.can_undo());
    }

    #[test]
    fn corrupt_or_incompatible_trial_drops_only_the_trial_and_keeps_committed_progress() {
        use super::restore_progress;

        let (start, either, other) = play_with_either();
        let (cell, candidates) = first_open_cell(&start);
        let clue_count = start.view().clues.len();
        let mut committed = WebSession::new(start.clone());
        assert!(committed
            .apply(Action::Choose {
                cell,
                tile: candidates[0],
            })
            .applied());
        let saved_moves = committed.encode();
        let mut base_marks = vec![ClueMark::default(); clue_count];
        base_marks[0].hidden = true;

        // Touching the already-answered (locked) cell in a trial must be refused.
        let locked_move = encode_step(Step::Move(Action::Clear { cell }));
        // Crossing out the exact branch named as tried violates the invariant.
        let crossed_tried = format!("@{either}.1;B{either}.01;");
        let cases = [
            "@bad",
            "Q999",
            "K999;",
            &format!("B{other}.01;"),
            &format!("@{other}.1;"),
            &crossed_tried,
            &locked_move,
        ];
        for bad_trial in cases {
            let restored = restore_progress(
                start.clone(),
                Some(&saved_moves),
                Some(base_marks.clone()),
                Some(55),
                Some(bad_trial),
            );
            assert!(!restored.reset_storage, "bad_trial={bad_trial}");
            assert!(restored.reset_trial, "bad_trial={bad_trial}");
            assert!(!restored.session.is_trying(), "bad_trial={bad_trial}");
            assert!(restored.trial.is_none(), "bad_trial={bad_trial}");
            assert_eq!(
                restored.session.view(),
                committed.view(),
                "bad_trial={bad_trial}"
            );
            assert_eq!(restored.marks, base_marks, "bad_trial={bad_trial}");
            assert_eq!(restored.time, Some(55), "bad_trial={bad_trial}");
        }

        // A saved trial on a finished (lost) puzzle is also dropped cleanly.
        let loss_start = start_play(Failure::LossOnFail);
        let (lcell, lcands) = first_open_cell(&loss_start);
        let mut lost = WebSession::new(loss_start.clone());
        for tile in lcands {
            let step = lost.apply(Action::Choose { cell: lcell, tile });
            if matches!(step.outcome, Outcome::Lost { .. }) {
                break;
            }
            if step.applied() {
                let _ = lost.undo();
            }
        }
        assert_eq!(lost.status(), zebra_core::play::Status::Lost);
        let lost_moves = lost.encode();
        let restored_lost = restore_progress(loss_start, Some(&lost_moves), None, None, Some(""));
        assert!(!restored_lost.reset_storage);
        assert!(restored_lost.reset_trial);
        assert!(!restored_lost.session.is_trying());
        assert_eq!(
            restored_lost.session.status(),
            zebra_core::play::Status::Lost
        );
    }
}
