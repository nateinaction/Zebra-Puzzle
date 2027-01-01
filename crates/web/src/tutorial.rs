//! Interactive tutorial: the guided 3×4 puzzle with a fading coach and the
//! single-clue drills (including Either's "Compare the clues" rounds).
//!
//! All deduction logic lives in [`zebra_core::tutorial`], and every player-facing
//! sentence comes from the Fluent bundles via [`crate::i18n::I18n`]. Nothing
//! reads the solution or touches stats, totals, or saved progress.

use leptos::either::{Either, EitherOf3};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use zebra_core::clue::{Branch, Clue};
use zebra_core::grid::Tile;
use zebra_core::play::{Action, Play, Status, View};
use zebra_core::session::StepOutcome;
use zebra_core::tiles::{Family, Name};
use zebra_core::tutorial::{
    board_full, compare_answer, dead_end, drills, group_targets, proof, reason, refutable,
    refutation, start_drill, still_fits_witness, supposing, targets, Chapter, DeadEnd, Drill,
    Target,
};
use zebra_data::PlayerData;
use zebra_text::Arg;

use crate::announcer::Announcer;
use crate::board::Board;
use crate::branch_trial::BranchOf;
use crate::clues::{self, BranchesOut, Kind};
use crate::dom::{focus_back, focus_soon};
use crate::dom_ids::{self, IdScope};
use crate::i18n::I18n;
use crate::storage::{self, commit, Notice};
use crate::teach::{dismiss_tip, show_tutorial_offer, Topic, NOTE_TUTORIAL};
use crate::teach_view::example_families;
use crate::toolbar::Screen;
use crate::ui::{bool_attr, boxed_ev, boxed_fn, say_text};

/// What the coach shares with [`Board`] and the running guided game.
#[derive(Clone, Copy)]
pub struct Coach {
    /// Candidates marked with a ✕ badge because the active clue rules them out.
    pub marked: RwSignal<Vec<Target>>,
    /// The latest move made in the guided puzzle, with the board before it.
    pub saw: RwSignal<Option<Saw>>,
}

/// One player action observed by the guided coach, paired with the board view
/// immediately before it was applied.
#[derive(Clone)]
pub struct Saw {
    /// Board state before `action`.
    pub before: View,
    /// The action the player attempted.
    pub action: Action,
    /// Whether the core applied the action.
    pub applied: bool,
}

impl Coach {
    /// Creates an empty coach channel.
    #[must_use]
    pub fn new() -> Self {
        Self {
            marked: RwSignal::new(Vec::new()),
            saw: RwSignal::new(None),
        }
    }
}

impl Default for Coach {
    fn default() -> Self {
        Self::new()
    }
}

/// Navigation handle for opening and leaving the guided puzzle and clue drills
/// without replacing any puzzle in progress.
#[derive(Clone, Copy)]
pub struct Lessons {
    /// Active top-level screen.
    pub screen: RwSignal<Screen>,
    /// Player data signal (used only to retire the "New here?" offer).
    pub data: RwSignal<PlayerData>,
    /// Storage notice signal.
    pub notice: RwSignal<Option<Notice>>,
    /// Open explanation dialog, closed when starting a lesson.
    pub explained: RwSignal<Option<Topic>>,
    /// Chapter filter for the drills screen (`None` shows all chapters).
    pub drill_topic: RwSignal<Option<Topic>>,
    /// Screen to return to when leaving Drills.
    pub drill_from: RwSignal<Screen>,
    /// Screen to return to when leaving Guided.
    pub guided_from: RwSignal<Screen>,
    /// Counter bumped on each fresh Guided opening so it remounts cleanly.
    pub guided_gen: RwSignal<u32>,
    /// Counter bumped on each fresh Drills opening so it remounts cleanly.
    pub drill_gen: RwSignal<u32>,
    /// True when the page under [`Screen::Play`] is the new-puzzle form.
    pub on_setup: Signal<bool>,
}

impl Lessons {
    /// Opens the guided puzzle from start, retiring the "New here?" offer.
    pub fn open_guided(self) {
        self.explained.set(None);
        let mut next = self.data.get_untracked();
        if !next.tips.dismissed.iter().any(|d| d == NOTE_TUTORIAL) {
            dismiss_tip(&mut next.tips.dismissed, NOTE_TUTORIAL);
            commit(self.data, self.notice, next);
        }
        let from = match self.screen.get_untracked() {
            Screen::Help => Screen::Help,
            _ => Screen::Play,
        };
        self.guided_from.set(from);
        self.guided_gen.update(|n| *n = n.wrapping_add(1));
        self.screen.set(Screen::Guided);
        focus_soon(IdScope::GUIDED.id(dom_ids::SCREEN_BACK));
    }

    /// Opens clue drills for `topic` (`None` for all chapters), leaving any
    /// puzzle in progress untouched behind it.
    pub fn open_drills(self, topic: Option<Topic>) {
        self.explained.set(None);
        let from = match self.screen.get_untracked() {
            Screen::Drills => self.drill_from.get_untracked(),
            other => other,
        };
        self.drill_from.set(from);
        self.drill_topic.set(topic);
        self.drill_gen.update(|n| *n = n.wrapping_add(1));
        self.screen.set(Screen::Drills);
        focus_soon(dom_ids::SCREEN_BACK.to_string());
    }

    /// Leaves the guided puzzle back to where it was opened from.
    pub fn leave_guided(self) {
        let dest = self.guided_from.get_untracked();
        self.screen.set(dest);
        match dest {
            Screen::Help => focus_soon(dom_ids::SCREEN_BACK.to_string()),
            _ if self.on_setup.get_untracked() => focus_soon(dom_ids::SETUP_START.to_string()),
            _ => focus_soon(dom_ids::MENU_BUTTON.to_string()),
        }
    }

    /// Leaves clue drills back to the puzzle, How to play, or guided puzzle.
    pub fn leave_drills(self) {
        let dest = self.drill_from.get_untracked();
        self.screen.set(dest);
        match dest {
            Screen::Help => focus_soon(dom_ids::SCREEN_BACK.to_string()),
            Screen::Guided => focus_soon(dom_ids::COACH_HEADING.to_string()),
            _ if self.on_setup.get_untracked() => focus_soon(dom_ids::SETUP_START.to_string()),
            _ => focus_back(dom_ids::MENU_BUTTON),
        }
    }
}

/// Maps a drill [`Chapter`] to its [`Topic`].
#[must_use]
pub const fn chapter_topic(chapter: Chapter) -> Topic {
    match chapter {
        Chapter::Directional => Topic::Directional,
        Chapter::Vertical => Topic::Vertical,
        Chapter::Near => Topic::Near,
        Chapter::Between => Topic::Between,
        Chapter::Either => Topic::Either,
    }
}

/// Maps a [`Topic`] to its drill [`Chapter`], if it has drills.
#[must_use]
pub const fn topic_chapter(topic: Topic) -> Option<Chapter> {
    match topic {
        Topic::Directional => Some(Chapter::Directional),
        Topic::Vertical => Some(Chapter::Vertical),
        Topic::Near => Some(Chapter::Near),
        Topic::Between => Some(Chapter::Between),
        Topic::Either => Some(Chapter::Either),
        Topic::Goal | Topic::Board | Topic::Open | Topic::Failure | Topic::TryPath => None,
    }
}

/// The message id for a chapter's localized name (which adapts to portrait for
/// Directional via `I18n::say`).
#[must_use]
pub const fn chapter_message(chapter: Chapter) -> &'static str {
    match chapter {
        Chapter::Directional => "clue-kind-directional",
        Chapter::Vertical => "clue-kind-vertical",
        Chapter::Near => "clue-kind-near",
        Chapter::Between => "clue-kind-between",
        Chapter::Either => "clue-kind-either",
    }
}

const fn habit_message(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Near => Some("tutorial-habit-near"),
        Kind::Directional => Some("tutorial-habit-directional"),
        Kind::Vertical => Some("tutorial-habit-vertical"),
        Kind::Either => Some("tutorial-habit-either"),
        Kind::Between => Some("tutorial-habit-between"),
        Kind::Open => None,
    }
}

// ------------------------------------------------------------------ entry points

/// The "New here?" offer on the new-puzzle form. Shown only to players who have
/// not dismissed it, have no saved stats, and have no puzzle in progress.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn WelcomeOffer(
    /// Interface text.
    i18n: I18n,
    /// Player data signal.
    data: RwSignal<PlayerData>,
    /// Storage notice signal.
    notice: RwSignal<Option<Notice>>,
) -> impl IntoView {
    let lessons = use_context::<Lessons>();
    let visible = move || {
        let has_progress = storage::has_saved_progress();
        data.with(|d| show_tutorial_offer(d, has_progress))
    };
    let dismiss = move |_| {
        let mut next = data.get_untracked();
        dismiss_tip(&mut next.tips.dismissed, NOTE_TUTORIAL);
        commit(data, notice, next);
        focus_soon(dom_ids::SETUP_START.to_string());
    };
    view! {
        <Show when=boxed_fn(Box::new(visible))>
            <section class="learn-card welcome-offer" id=dom_ids::TUTORIAL_OFFER aria-labelledby="welcome-offer-title">
                <div class="welcome-head">
                    <h3 id="welcome-offer-title">{say_text(i18n, "tutorial-welcome-title")}</h3>
                    <button
                        type="button"
                        id=dom_ids::TUTORIAL_OFFER_DISMISS
                        class="welcome-dismiss"
                        aria-label=say_text(i18n, "tutorial-welcome-dismiss")
                        on:click=boxed_ev(Box::new(dismiss))
                    >"\u{2715}"</button>
                </div>
                <p>{say_text(i18n, "tutorial-welcome-text")}</p>
                <div class="coach-actions">
                    <button
                        type="button"
                        id=dom_ids::TUTORIAL_OFFER_START
                        class="coach-link"
                        on:click=boxed_ev(Box::new(move |_| {
                            if let Some(lessons) = lessons {
                                lessons.open_guided();
                            }
                        }))
                    >
                        {say_text(i18n, "tutorial-welcome-start")}
                    </button>
                </div>
            </section>
        </Show>
    }
}

/// Top card on "How to play" linking to both the guided puzzle and clue drills.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn HelpLearnCard(
    /// Interface text.
    i18n: I18n,
) -> impl IntoView {
    let lessons = use_context::<Lessons>();
    view! {
        <section class="learn-card">
            <h3>{say_text(i18n, "tutorial-help-title")}</h3>
            <p>{say_text(i18n, "tutorial-help-text")}</p>
            <div class="coach-actions">
                <button
                    type="button"
                    class="coach-link"
                    on:click=boxed_ev(Box::new(move |_| {
                        if let Some(lessons) = lessons {
                            lessons.open_guided();
                        }
                    }))
                >
                    {say_text(i18n, "tutorial-help-guided")}
                </button>
                <button
                    type="button"
                    class="practice-go"
                    on:click=boxed_ev(Box::new(move |_| {
                        if let Some(lessons) = lessons {
                            lessons.open_drills(None);
                        }
                    }))
                >
                    {say_text(i18n, "tutorial-help-drills")}
                </button>
            </div>
        </section>
    }
}

/// Contextual button under a topic explanation: "Practice this clue" for the
/// five drill chapters, or "Try one in the guided puzzle" under Try a path on
/// the How to play page.
#[must_use]
pub fn topic_practice_button(topic: Topic, in_sheet: bool, i18n: I18n) -> Option<impl IntoView> {
    let lessons = use_context::<Lessons>()?;
    let (class, id, label, guided) = if topic == Topic::TryPath {
        if in_sheet {
            return None;
        }
        (
            "coach-link topic-action",
            None,
            "tutorial-try-in-guided",
            true,
        )
    } else {
        topic_chapter(topic)?;
        (
            "practice-go",
            in_sheet.then_some(dom_ids::EXPLAIN_PRACTICE),
            "tutorial-practice-clue",
            false,
        )
    };
    Some(view! {
        <button
            type="button"
            class=class
            id=id
            on:click=boxed_ev(Box::new(move |_| {
                if guided {
                    lessons.open_guided();
                } else {
                    lessons.open_drills(Some(topic));
                }
            }))
        >
            {say_text(i18n, label)}
        </button>
    })
}

// ------------------------------------------------------------------ wording helpers

#[derive(Clone, Copy)]
struct Words {
    i18n: I18n,
    families: StoredValue<Vec<Family>>,
}

impl Words {
    fn name(self, tile: Tile) -> Option<Name> {
        self.families.with_value(|f| {
            f.get(usize::from(tile.category))
                .and_then(|fam| fam.tiles.get(usize::from(tile.index)))
                .map(|d| d.names.get(self.i18n.language()).clone())
        })
    }

    fn plain(self, tile: Tile) -> String {
        self.name(tile).map(|n| n.text).unwrap_or_default()
    }

    fn clue(self, clue: Clue) -> String {
        self.i18n.clue(&clue, |tile| self.name(tile))
    }

    fn reason_line(self, clue: Clue, tile: Tile, positions: &[u8]) -> String {
        let Some(r) = reason(&clue, tile) else {
            return String::new();
        };
        let name = |t| self.name(t);
        self.i18n.tutorial_reason(r, positions, &name)
    }

    fn reasons(self, clue: Clue, found: &[Target]) -> Vec<String> {
        group_targets(found)
            .into_iter()
            .map(|(tile, ps)| self.reason_line(clue, tile, &ps))
            .filter(|s| !s.is_empty())
            .collect()
    }

    fn dead(self, end: DeadEnd) -> String {
        let name = |t| self.name(t);
        self.i18n.tutorial_dead_end(end, &name)
    }

    fn still_fits(self, view: &View, clue: Clue, tile: Tile, position: u8) -> String {
        let witness = still_fits_witness(view, &clue, tile, position);
        let name = |t| self.name(t);
        self.i18n
            .tutorial_still_fits(tile, position, witness.as_deref(), &name)
    }

    fn tiles(
        self,
        id: &str,
        a: Tile,
        b: Option<Tile>,
        c: Option<Tile>,
        extra: &[(&str, Arg<'_>)],
    ) -> String {
        let name = |t| self.name(t);
        self.i18n.tutorial_tile_message(id, a, b, c, extra, &name)
    }

    fn finish_button(self) -> String {
        self.i18n.say(
            if self.i18n.is_turned() {
                "trial-finish-short"
            } else {
                "trial-finish"
            },
            &[],
        )
    }
}

fn clue_card(clue: Clue, words: Words) -> impl IntoView {
    let sentence = move || words.clue(clue);
    view! {
        <div class="example coach-clue" data-lit="true" data-kind=Kind::of(&clue).attr()>
            {clues::picture(&clue, words.families)}
            <p class="coach-sentence">{boxed_fn(Box::new(sentence))}</p>
        </div>
    }
}

fn lines(items: Vec<String>) -> impl IntoView {
    items
        .into_iter()
        .map(|l| view! { <p>{l}</p> })
        .collect_view()
}

fn focus_first_target(scope: IdScope, found: &[Target], fallback_id: &str) {
    if let Some(first) = found.first() {
        focus_soon(scope.candidate_id(
            usize::from(first.cell.category),
            usize::from(first.cell.position),
            usize::from(first.tile),
        ));
    } else {
        focus_soon(fallback_id.to_string());
    }
}

// ------------------------------------------------------------------ guided coach

/// Signals shared between the guided puzzle view and [`GuidedCoach`].
#[derive(Clone, Copy)]
pub struct GuidedSignals {
    /// Shared coach channel.
    pub coach: Coach,
    /// Current board view.
    pub view: Memo<View>,
    /// Currently highlighted clue index.
    pub highlight: RwSignal<Option<usize>>,
    /// Clue index to scroll into view in the dock.
    pub reveal: RwSignal<Option<usize>>,
    /// Tile families drawn on the guided board.
    pub families: StoredValue<Vec<Family>>,
    /// Localized text handle.
    pub i18n: I18n,
    /// Live [`Play`] state.
    pub play: RwSignal<Play>,
    /// Whether Try a path is active.
    pub trying: Signal<bool>,
    /// Branch currently being tested on a path, if any.
    pub tried: Signal<Option<BranchOf>>,
    /// Crossed-out branches per clue.
    pub out: RwSignal<BranchesOut>,
    /// For each clue, whether its crossed-out branch is provably impossible.
    pub sound: Memo<Vec<bool>>,
    /// Shared live-region announcer.
    pub announcer: Announcer,
}

/// Computes [`GuidedSignals::sound`]. Frozen while trying a path.
#[must_use]
pub fn sound_branches(
    play: RwSignal<Play>,
    trying: Signal<bool>,
    out: RwSignal<BranchesOut>,
) -> Memo<Vec<bool>> {
    Memo::new(move |old: Option<&Vec<bool>>| {
        if trying.get() {
            return old.cloned().unwrap_or_default();
        }
        let play = play.get();
        let clues: Vec<Clue> = play.view().clues.iter().map(|c| c.clue).collect();
        out.with(|out| {
            out.iter()
                .enumerate()
                .map(|(i, branch)| {
                    branch
                        .and_then(|b| supposing(&clues, i, b))
                        .is_some_and(|supposed| refutation(&play, &supposed).is_some())
                })
                .collect()
        })
    })
}

impl GuidedSignals {
    fn words(self) -> Words {
        Words {
            i18n: self.i18n,
            families: self.families,
        }
    }

    fn out_of(self, index: usize) -> Option<Branch> {
        self.out.with(|o| o.get(index).copied().flatten())
    }

    /// Effective clue at `index`: a branch being tried or soundly crossed out
    /// turns an Either clue into a Vertical clue.
    fn clue(self, index: usize) -> Option<Clue> {
        let clue = self.view.with(|v| v.clues.get(index).map(|c| c.clue))?;
        if let Some(of) = self.tried.get().filter(|of| of.clue == index) {
            return clue
                .branch_pair(of.branch)
                .map(|(a, b)| Clue::Vertical(a, b));
        }
        let is_sound = self.sound.with(|s| s.get(index).copied().unwrap_or(false));
        let left = self
            .out_of(index)
            .filter(|_| is_sound)
            .and_then(|b| clue.without(b));
        Some(left.unwrap_or(clue))
    }

    fn clues(self) -> Vec<Clue> {
        let count = self.view.with(|v| v.clues.len());
        (0..count).filter_map(|i| self.clue(i)).collect()
    }

    fn found(self, index: usize) -> Vec<Target> {
        self.clue(index)
            .map(|clue| self.view.with(|v| targets(v, &clue)))
            .unwrap_or_default()
    }

    /// First non-open clue that currently rules something out, preferring the
    /// clue whose branch is being tried.
    fn next(self) -> Option<usize> {
        let clues = self.clues();
        let first = self.tried.get().map(|of| of.clue);
        first.into_iter().chain(0..clues.len()).find(|&i| {
            clues.get(i).is_some_and(|c| {
                !matches!(c, Clue::Open { .. }) && self.view.with(|v| !targets(v, c).is_empty())
            })
        })
    }

    fn light(self, index: usize) {
        self.highlight.set(Some(index));
        self.reveal.set(Some(index));
    }
}

/// How much help the guided coach gives for the current clue step.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Help {
    Alone,
    Which,
    Show,
}

/// What the guided coach says in response to the player's latest move.
fn verdict(
    words: Words,
    saw: &Saw,
    clues: &[Clue],
    current: Option<usize>,
) -> Option<(bool, String)> {
    let proved = proof(&saw.before, clues, saw.action).and_then(|i| clues.get(i).copied());
    match (saw.applied, saw.action, proved) {
        (true, Action::Hide { cell, tile }, Some(clue)) => {
            let tile = Target { cell, tile }.as_tile();
            Some((true, words.reason_line(clue, tile, &[cell.position])))
        }
        (true, Action::Choose { .. }, Some(clue)) => {
            let sentence = words.clue(clue);
            Some((
                true,
                words
                    .i18n
                    .say("tutorial-verdict-choose", &[("clue", Arg::from(&sentence))]),
            ))
        }
        (true, Action::Hide { .. } | Action::Choose { .. }, None) => {
            Some((true, words.i18n.say("tutorial-verdict-unproved", &[])))
        }
        (false, Action::Hide { cell, tile }, _) => {
            let tile = Target { cell, tile }.as_tile();
            let clue = current
                .and_then(|i| clues.get(i).copied())
                .filter(|c| c.tiles().contains(&tile));
            let msg = match clue {
                Some(clue) => words.still_fits(&saw.before, clue, tile, cell.position),
                None => words.tiles("tutorial-no-clue-rules-out", tile, None, None, &[]),
            };
            Some((false, msg))
        }
        (false, Action::Choose { .. }, _) => {
            Some((false, words.i18n.say("tutorial-verdict-wrong-choose", &[])))
        }
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Clue,
    Suppose(BranchOf),
    Dead(BranchOf, DeadEnd),
    Fits,
    Loose,
    Cross(BranchOf),
    Unproved(BranchOf),
    Nothing,
}

fn current_stage(game: GuidedSignals, seen: RwSignal<Vec<BranchOf>>) -> Stage {
    if game.view.with(|v| v.status != Status::InProgress) {
        return Stage::Nothing;
    }
    let clues = game.clues();
    if game.trying.get() {
        let Some(of) = game.tried.get() else {
            return Stage::Loose;
        };
        return match game.view.with(|v| dead_end(v, &clues)) {
            Some(end) => Stage::Dead(of, end),
            None if game.view.with(board_full) => Stage::Fits,
            None if game.next().is_some() => Stage::Clue,
            None => Stage::Loose,
        };
    }
    let unsound = (0..clues.len()).find_map(|clue| {
        let branch = game.out_of(clue)?;
        let is_sound = game.sound.with(|s| s.get(clue).copied().unwrap_or(false));
        (!is_sound).then_some(BranchOf { clue, branch })
    });
    if let Some(of) = unsound {
        return Stage::Unproved(of);
    }
    let uncrossed = seen.with(|s| s.iter().find(|of| game.out_of(of.clue).is_none()).copied());
    if let Some(of) = uncrossed {
        return Stage::Cross(of);
    }
    if game.next().is_some() {
        return Stage::Clue;
    }
    refutable(&game.play.get(), &clues).map_or(Stage::Nothing, |(clue, branch, _)| {
        Stage::Suppose(BranchOf { clue, branch })
    })
}

/// Coach panel shown above the guided 3×4 puzzle.
#[component]
#[allow(
    clippy::must_use_candidate,
    clippy::too_many_lines,
    reason = "component macro signature; coordinates guided coach stage, help fading, and announcements"
)]
pub fn GuidedCoach(
    /// Live signals from the guided puzzle.
    game: GuidedSignals,
) -> impl IntoView {
    let lessons = use_context::<Lessons>();
    let words = game.words();
    let i18n = game.i18n;
    let seen = RwSignal::new(Vec::<BranchOf>::new());
    let stage = Memo::new(move |_| current_stage(game, seen));
    let current = RwSignal::new(None::<usize>);
    let help = RwSignal::new(Help::Show);
    let practiced = RwSignal::new(Vec::<Kind>::new());
    let times = move |kind: Kind| practiced.with(|p| p.iter().filter(|&&k| k == kind).count());

    // Stay on a clue until it rules nothing more out, then advance and fade help.
    Effect::new(move |_| {
        game.view.track();
        let now = stage.get();
        let old = current.get_untracked();
        if now == Stage::Clue && old.is_some_and(|i| untrack(|| !game.found(i).is_empty())) {
            return;
        }
        let on_path = game.trying.get_untracked();
        if let Some(clue) = old
            .filter(|_| !on_path)
            .and_then(|i| untrack(|| game.clue(i)))
        {
            practiced.update(|p| p.push(Kind::of(&clue)));
        }
        match now {
            Stage::Clue => {
                let next = untrack(|| game.next());
                current.set(next);
                let Some((i, clue)) = next.and_then(|i| Some((i, untrack(|| game.clue(i))?)))
                else {
                    return;
                };
                let told = on_path || untrack(|| game.out_of(i)).is_some();
                help.set(match untrack(|| times(Kind::of(&clue))) {
                    _ if told => Help::Show,
                    0 => Help::Show,
                    1 => Help::Which,
                    _ => Help::Alone,
                });
                if help.get_untracked() == Help::Alone {
                    game.highlight.set(None);
                }
            }
            Stage::Dead(of, _) => {
                current.set(None);
                if !seen.with_untracked(|s| s.contains(&of)) {
                    seen.update(|s| s.push(of));
                }
            }
            Stage::Suppose(of) | Stage::Cross(of) | Stage::Unproved(of) => {
                current.set(None);
                game.light(of.clue);
            }
            Stage::Fits | Stage::Loose | Stage::Nothing => current.set(None),
        }
    });

    Effect::new(move |_| {
        let (now, level) = (current.get(), help.get());
        if let Some(i) = now.filter(|_| level >= Help::Which) {
            game.light(i);
        }
    });

    Effect::new(move |_| {
        let show = help.get() == Help::Show;
        let lit = current
            .get()
            .filter(|&i| show && game.highlight.get().is_none_or(|h| h == i));
        game.coach
            .marked
            .set(lit.map(|i| game.found(i)).unwrap_or_default());
    });

    Effect::new(move |_| {
        game.trying.track();
        game.out.track();
        game.coach.saw.set(None);
    });

    // Move focus to the next step when the guided puzzle is solved.
    Effect::new(move |_| {
        if game.view.with(|v| v.status == Status::Won) {
            focus_soon(dom_ids::GUIDED_DONE_ACTION.to_string());
        }
    });

    let said = Memo::new(move |_| {
        game.coach.saw.with(|s| {
            let clues = untrack(|| game.clues());
            s.as_ref()
                .and_then(|s| verdict(words, s, &clues, current.get_untracked()))
        })
    });

    let given = move |i: usize| game.view.with(|v| v.clues.get(i).map(|c| c.clue));
    let pair = move |of: BranchOf| given(of.clue).and_then(|c| c.branch_pair(of.branch));

    let heading = move || match (stage.get(), current.get()) {
        (Stage::Suppose(_), _) => i18n.say("tutorial-stage-suppose", &[]),
        (Stage::Dead(..), _) => i18n.say("tutorial-stage-dead", &[]),
        (Stage::Fits, _) => i18n.say("tutorial-stage-fits", &[]),
        (Stage::Loose, _) => i18n.say("tutorial-stage-loose", &[]),
        (Stage::Cross(_), _) => i18n.say("tutorial-stage-cross", &[]),
        (Stage::Unproved(_), _) => i18n.say("tutorial-stage-unproved", &[]),
        (Stage::Nothing, _) | (Stage::Clue, None) => String::new(),
        (Stage::Clue, Some(_)) if game.trying.get() => i18n.say("tutorial-stage-on-path", &[]),
        (Stage::Clue, Some(i)) => {
            let Some(kind) = game.clue(i).map(|c| Kind::of(&c)) else {
                return String::new();
            };
            let kind_name = i18n.say(kind.message(), &[]);
            match help.get() {
                Help::Show if game.out_of(i).is_some() => {
                    i18n.say("tutorial-stage-one-branch", &[])
                }
                Help::Show if times(kind) == 0 => i18n.say(
                    "tutorial-stage-new-kind",
                    &[("kind", Arg::from(&kind_name))],
                ),
                Help::Show => i18n.say("tutorial-stage-how", &[("kind", Arg::from(&kind_name))]),
                Help::Which => i18n.say("tutorial-stage-again", &[("kind", Arg::from(&kind_name))]),
                Help::Alone => i18n.say("tutorial-stage-alone", &[]),
            }
        }
    };

    // Announce stage transitions to screen readers once the puzzle is underway.
    Effect::new(move |prev: Option<(Stage, Option<usize>)>| {
        let now = (stage.get(), current.get());
        if prev.is_some_and(|p| p != now) {
            let text = untrack(heading);
            if !text.is_empty() {
                game.announcer.announce(text);
            }
        }
        now
    });

    let shown = move || said.get().filter(|s| !s.0 || stage.get() == Stage::Clue);

    let body_content = move || -> Option<(Option<Clue>, Vec<String>, Option<String>)> {
        let finish = words.finish_button();
        let discard = i18n.say("trial-discard", &[]);
        let keep = i18n.say("trial-keep", &[]);
        Some(match stage.get() {
            Stage::Clue => {
                let i = current.get()?;
                let clue = game.clue(i)?;
                match help.get() {
                    Help::Show => (
                        Some(clue),
                        words.reasons(clue, &game.found(i)),
                        Some(i18n.say("tutorial-how-to-hide", &[])),
                    ),
                    Help::Which => (
                        Some(clue),
                        habit_message(Kind::of(&clue))
                            .map(|id| i18n.say(id, &[]))
                            .into_iter()
                            .collect(),
                        None,
                    ),
                    Help::Alone => (None, vec![i18n.say("tutorial-alone-tip", &[])], None),
                }
            }
            Stage::Suppose(of) => {
                let clue = given(of.clue)?;
                let (a, b) = clue.branch_pair(Branch::First)?;
                let (_, c) = clue.branch_pair(Branch::Second)?;
                (
                    Some(clue),
                    vec![words.tiles("tutorial-suppose-why", a, Some(b), Some(c), &[])],
                    Some(i18n.say("tutorial-suppose-do", &[])),
                )
            }
            Stage::Dead(of, end) => {
                let (a, b) = pair(of)?;
                let why = words.dead(end);
                (
                    None,
                    vec![words.tiles(
                        "tutorial-dead-branch",
                        a,
                        Some(b),
                        None,
                        &[("reason", Arg::from(&why))],
                    )],
                    Some(i18n.say(
                        "tutorial-dead-do",
                        &[
                            ("finish", Arg::from(&finish)),
                            ("discard", Arg::from(&discard)),
                        ],
                    )),
                )
            }
            Stage::Fits => (
                None,
                vec![i18n.say("tutorial-fits-why", &[])],
                Some(i18n.say(
                    "tutorial-fits-do",
                    &[("finish", Arg::from(&finish)), ("keep", Arg::from(&keep))],
                )),
            ),
            Stage::Loose => (
                None,
                vec![i18n.say("tutorial-loose-why", &[])],
                Some(i18n.say(
                    "tutorial-loose-do",
                    &[
                        ("finish", Arg::from(&finish)),
                        ("discard", Arg::from(&discard)),
                    ],
                )),
            ),
            Stage::Cross(of) => {
                let (a, b) = pair(of)?;
                let tile_text = words.plain(b);
                (
                    None,
                    vec![words.tiles("tutorial-cross-why", a, Some(b), None, &[])],
                    Some(i18n.say("tutorial-cross-do", &[("tile", Arg::from(&tile_text))])),
                )
            }
            Stage::Unproved(of) => {
                let (_, b) = pair(of)?;
                let tile_text = words.plain(b);
                (
                    None,
                    vec![words.tiles("tutorial-unproved-why", b, None, None, &[])],
                    Some(i18n.say("tutorial-unproved-do", &[("tile", Arg::from(&tile_text))])),
                )
            }
            Stage::Nothing => return None,
        })
    };

    let body = move || {
        body_content().map(|(clue, text, act)| {
            view! {
                {clue.map(|c| clue_card(c, words))}
                <div class="coach-text">
                    {lines(text)}
                    {act.map(|a| view! { <p class="coach-do">{a}</p> })}
                </div>
            }
        })
    };

    let more = move || match help.get() {
        _ if stage.get() != Stage::Clue => None,
        Help::Alone => Some(("tutorial-more-which", Help::Which)),
        Help::Which => Some(("tutorial-more-show", Help::Show)),
        Help::Show => None,
    };

    let stage_attr = move || match stage.get() {
        Stage::Clue if game.trying.get() => "follow",
        Stage::Clue => "clue",
        Stage::Suppose(_) => "suppose",
        Stage::Dead(..) => "dead",
        Stage::Fits => "fits",
        Stage::Loose => "loose",
        Stage::Cross(_) => "cross",
        Stage::Unproved(_) => "unproved",
        Stage::Nothing => "nothing",
    };

    view! {
        <Show
            when=boxed_fn(Box::new(move || game.view.with(|v| v.status == Status::InProgress)))
            fallback=move || view! {
                <section class="coach" data-stage="won" aria-label=say_text(i18n, "tutorial-coach-label")>
                    <h2 id=dom_ids::COACH_HEADING tabindex="-1">{say_text(i18n, "won")}</h2>
                    <p>{say_text(i18n, "tutorial-guided-done-text")}</p>
                    <div class="coach-actions">
                        <button
                            type="button"
                            id=dom_ids::GUIDED_DONE_ACTION
                            class="coach-link"
                            on:click=boxed_ev(Box::new(move |_| {
                                if let Some(lessons) = lessons {
                                    lessons.open_drills(None);
                                }
                            }))
                        >
                            {say_text(i18n, "tutorial-guided-done-drills")}
                        </button>
                    </div>
                </section>
            }
        >
            <section class="coach" data-stage=boxed_fn(Box::new(stage_attr)) aria-label=say_text(i18n, "tutorial-coach-label")>
                <h2 id=dom_ids::COACH_HEADING tabindex="-1">{boxed_fn(Box::new(heading))}</h2>
                <div class="coach-body">{body}</div>
                <p
                    class="coach-said"
                    role="status"
                    data-good=boxed_fn(Box::new(move || shown().map(|s| bool_attr(s.0))))
                >
                    {boxed_fn(Box::new(move || shown().map(|s| s.1)))}
                </p>
                {move || more().map(|(label_id, to)| view! {
                    <button
                        type="button"
                        class="coach-more"
                        on:click=boxed_ev(Box::new(move |_| {
                            game.coach.saw.set(None);
                            help.set(to);
                            if to == Help::Show {
                                let targets_now = current
                                    .get_untracked()
                                    .map(|i| untrack(|| game.found(i)))
                                    .unwrap_or_default();
                                focus_first_target(IdScope::GUIDED, &targets_now, dom_ids::COACH_HEADING);
                            }
                        }))
                    >
                        {say_text(i18n, label_id)}
                    </button>
                })}
            </section>
        </Show>
    }
}

// ------------------------------------------------------------------ clue drills

/// Screen wrapper for clue drills with a Back button returning to the caller.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn DrillsScreen(
    /// Navigation handle.
    lessons: Lessons,
    /// Localized text handle.
    i18n: I18n,
) -> impl IntoView {
    let only = lessons.drill_topic.get_untracked();
    let back_label = move || match lessons.drill_from.get() {
        Screen::Help => i18n.say("tutorial-back-help", &[]),
        Screen::Play if lessons.on_setup.get() => i18n.say("tutorial-back-setup", &[]),
        _ => i18n.say("back-to-puzzle", &[]),
    };
    view! {
        <div class="practice">
            <div class="page-head">
                <button
                    type="button"
                    id=dom_ids::SCREEN_BACK
                    on:click=boxed_ev(Box::new(move |_| lessons.leave_drills()))
                >
                    {boxed_fn(Box::new(back_label))}
                </button>
                <h2>{say_text(i18n, "tutorial-drills-title")}</h2>
            </div>
            <Drills i18n only />
        </div>
    }
}

/// Interactive clue drills: one chapter per clue kind (or only `only`), with
/// three graduated board rounds per kind plus Either's three "Compare the
/// clues" rounds.
#[component]
#[allow(
    clippy::must_use_candidate,
    clippy::too_many_lines,
    reason = "component macro signature; coordinates chapter nav, progress dots, and round views"
)]
pub fn Drills(
    /// Localized text handle.
    i18n: I18n,
    /// Restricts drills to a single clue topic when `Some`.
    only: Option<Topic>,
) -> impl IntoView {
    provide_context(IdScope::DRILL);
    let coach = Coach::new();
    provide_context(coach);
    let lessons = use_context::<Lessons>();
    let families = StoredValue::new(example_families());
    let only_chapter = only.and_then(topic_chapter);
    let list: Vec<Drill> = drills()
        .into_iter()
        .filter(|d| only_chapter.is_none_or(|ch| d.chapter == ch))
        .collect();
    let chapters_of: Vec<Chapter> = list.iter().map(|d| d.chapter).collect();
    let chapters_of = StoredValue::new(chapters_of);
    let all = StoredValue::new(list);
    let at = RwSignal::new(0usize);
    let chapter_at = move |i: usize| chapters_of.with_value(|c| c.get(i).copied());
    let first_of =
        move |ch: Chapter| chapters_of.with_value(|c| c.iter().position(|&x| x == ch).unwrap_or(0));

    let chapter_nav = only_chapter.is_none().then(|| {
        Chapter::ALL
            .map(|ch| {
                view! {
                    <button
                        type="button"
                        aria-current=boxed_fn(Box::new(move || {
                            (chapter_at(at.get()) == Some(ch)).then_some("step")
                        }))
                        on:click=boxed_ev(Box::new(move |_| at.set(first_of(ch))))
                    >
                        {say_text(i18n, chapter_message(ch))}
                    </button>
                }
            })
            .collect_view()
    });

    // Keep the active chapter pill scrolled into view on narrow phones.
    Effect::new(move |_| {
        at.track();
        crate::dom::after_paint(|| {
            let current = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| {
                    d.query_selector(".drill-chapters [aria-current]")
                        .ok()
                        .flatten()
                })
                .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
            if let Some((button, bar)) =
                current.and_then(|b| Some((b.clone(), b.parent_element()?)))
            {
                bar.set_scroll_left(button.offset_left() - 60);
            }
        });
    });

    // When advancing between rounds (after initial mount), move focus to the
    // new round heading or completion button so keyboard and screen-reader
    // players land on the next step.
    Effect::new(move |prev: Option<usize>| {
        let now = at.get();
        if prev.is_some_and(|p| p != now) {
            let done_all = all.with_value(|a| now >= a.len());
            focus_soon(
                if done_all {
                    dom_ids::DRILL_DONE_ACTION
                } else {
                    dom_ids::DRILL_HEADING
                }
                .to_string(),
            );
        }
        now
    });

    let dots = move || {
        let ch = chapter_at(at.get())?;
        let first = first_of(ch);
        let count = chapters_of.with_value(|c| c.iter().filter(|&&x| x == ch).count());
        Some(
            (0..count)
                .map(|n| {
                    let i = first + n;
                    let state = move || match at.get() {
                        now if i < now => "done",
                        now if i == now => "now",
                        _ => "later",
                    };
                    let label =
                        move || i18n.say("tutorial-round-label", &[("number", Arg::from(n + 1))]);
                    view! {
                        <button
                            type="button"
                            class="drill-dot"
                            data-state=boxed_fn(Box::new(state))
                            aria-label=boxed_fn(Box::new(label))
                            on:click=boxed_ev(Box::new(move |_| at.set(i)))
                        ></button>
                    }
                })
                .collect_view(),
        )
    };

    let finished = move || {
        let title = move || match only_chapter {
            Some(ch) => {
                let kind = i18n.say(chapter_message(ch), &[]);
                i18n.say(
                    "tutorial-drill-done-one-title",
                    &[("kind", Arg::from(&kind))],
                )
            }
            None => i18n.say("tutorial-drill-done-all-title", &[]),
        };
        let text_id = if only_chapter.is_some() {
            "tutorial-drill-done-one-text"
        } else {
            "tutorial-drill-done-all-text"
        };
        let action_id = if only_chapter.is_some() {
            "tutorial-drill-again"
        } else {
            "tutorial-drill-done-all-guided"
        };
        let class = only_chapter.is_none().then_some("coach-link");
        view! {
            <section class="coach" data-stage="finished" aria-label=say_text(i18n, "tutorial-lesson-label")>
                <h2 id=dom_ids::DRILL_HEADING tabindex="-1">{boxed_fn(Box::new(title))}</h2>
                <p>{say_text(i18n, text_id)}</p>
                <div class="coach-actions">
                    <button
                        type="button"
                        id=dom_ids::DRILL_DONE_ACTION
                        class=class
                        on:click=boxed_ev(Box::new(move |_| {
                            if only_chapter.is_some() {
                                at.set(0);
                            } else if let Some(lessons) = lessons {
                                lessons.open_guided();
                            }
                        }))
                    >
                        {say_text(i18n, action_id)}
                    </button>
                </div>
            </section>
        }
    };

    view! {
        <main class="drills">
            <nav
                class="drill-chapters"
                aria-label=say_text(i18n, "tutorial-chapters-label")
                hidden=only_chapter.is_some()
            >
                {chapter_nav}
            </nav>
            <div class="drill-dots">{dots}</div>
            {move || {
                let i = at.get();
                let round = chapter_at(i).map_or(0, |ch| i - first_of(ch));
                match all.with_value(|a| a.get(i).cloned()) {
                    Some(drill) if drill.is_compare() => {
                        EitherOf3::A(view! { <CompareRound drill at coach families i18n /> })
                    }
                    Some(drill) => {
                        EitherOf3::B(view! { <BoardRound drill round at coach families i18n /> })
                    }
                    None => EitherOf3::C(finished()),
                }
            }}
        </main>
    }
}

/// Formats what a drill says after a move is applied, appending a note if a
/// forced move filled in a tile automatically.
fn after_drill_move(words: Words, why: Option<String>, step: &StepOutcome) -> String {
    let filled = step.forced.iter().find_map(|f| match f.action {
        Action::Choose { cell, tile } => {
            let t = Target { cell, tile }.as_tile();
            Some(words.tiles("tutorial-forced-filled", t, None, None, &[]))
        }
        _ => None,
    });
    let parts: Vec<String> = why
        .into_iter()
        .filter(|s| !s.is_empty())
        .chain(filled)
        .collect();
    parts.join(" ")
}

#[component]
#[allow(
    clippy::too_many_lines,
    reason = "single-clue drill board, coach card, and move feedback"
)]
fn BoardRound(
    drill: Drill,
    round: usize,
    at: RwSignal<usize>,
    coach: Coach,
    families: StoredValue<Vec<Family>>,
    i18n: I18n,
) -> impl IntoView {
    let Some((session, &clue)) = start_drill(&drill).zip(drill.clues.first()) else {
        return Either::Left(view! { <p role="alert">{say_text(i18n, "tutorial-broken")}</p> });
    };
    let kind = Kind::of(&clue);
    let words = Words { i18n, families };
    let play = RwSignal::new(session.play().clone());
    let session = StoredValue::new(session);
    let view = Memo::new(move |_| play.with(Play::view));
    let found = Memo::new(move |_| view.with(|v| targets(v, &clue)));
    let done = Memo::new(move |_| found.with(Vec::is_empty));
    let show = RwSignal::new(round == 0);
    let said = RwSignal::new(None::<(bool, String)>);

    Effect::new(move |_| {
        coach
            .marked
            .set(if show.get() { found.get() } else { Vec::new() });
    });

    Effect::new(move |_| {
        if done.get() {
            focus_soon(dom_ids::DRILL_NEXT.to_string());
        }
    });

    let act = move |action: Action| {
        let before = view.get_untracked();
        let judged = matches!(action, Action::Hide { .. } | Action::Choose { .. });
        if judged && !done.get_untracked() && proof(&before, &[clue], action).is_none() {
            let msg = match action {
                Action::Hide { cell, tile } => words.still_fits(
                    &before,
                    clue,
                    Target { cell, tile }.as_tile(),
                    cell.position,
                ),
                _ => i18n.say("tutorial-drill-wrong-choose", &[]),
            };
            said.set(Some((false, msg)));
            return;
        }
        let Some(step) = session.try_update_value(|s| s.apply(action)) else {
            return;
        };
        play.set(session.with_value(|s| s.play().clone()));
        let why = match action {
            Action::Hide { cell, tile } => {
                Some(words.reason_line(clue, Target { cell, tile }.as_tile(), &[cell.position]))
            }
            _ => None,
        };
        said.set(
            step.applied()
                .then(|| (true, after_drill_move(words, why, &step))),
        );
    };

    let title_id = match round {
        0 => "tutorial-drill-title-watch",
        1 => "tutorial-drill-title-turn",
        _ => "tutorial-drill-title-alone",
    };

    let clue_table = StoredValue::new(
        view.with_untracked(|v| v.clues.iter().map(|c| c.clue).collect::<Vec<_>>()),
    );
    let branches: RwSignal<BranchesOut> =
        RwSignal::new(vec![None; clue_table.with_value(Vec::len)]);

    let task = move || {
        let habit_text = habit_message(kind).map(|id| i18n.say(id, &[]));
        let (lead, body_lines, action) = if done.get() {
            (
                Some(i18n.say("tutorial-drill-done", &[])),
                habit_text.into_iter().collect::<Vec<_>>(),
                None,
            )
        } else if show.get() {
            (
                None,
                words.reasons(clue, &found.get()),
                Some(i18n.say("tutorial-how-to-hide", &[])),
            )
        } else {
            let mut ps = vec![i18n.say("tutorial-drill-task", &[])];
            if round == 1 {
                ps.extend(habit_text);
            }
            (None, ps, None)
        };
        view! {
            {lead.map(|l| view! { <p><strong>{l}</strong></p> })}
            {lines(body_lines)}
            {action.map(|a| view! { <p class="coach-do">{a}</p> })}
        }
    };

    Either::Right(view! {
        <section class="coach" data-variant="drill" aria-label=say_text(i18n, "tutorial-lesson-label")>
            <h2 id=dom_ids::DRILL_HEADING tabindex="-1">{say_text(i18n, title_id)}</h2>
            <div class="coach-body">
                {clue_card(clue, words)}
                <div class="coach-text">{task}</div>
            </div>
        </section>
        <Board
            categories=2
            positions=4
            view
            families
            clue_table
            highlight=RwSignal::new(Some(0))
            branches
            clue_pop=RwSignal::new(None)
            popover_open=RwSignal::new(false)
            failed=RwSignal::new(None)
            undone=RwSignal::new(Vec::new())
            trial_base=RwSignal::new(None)
            on_action=Callback::new(act)
            on_announce=Callback::new(|_: String| ())
            on_show=Callback::new(move |(msg, _): (String, bool)| said.set(Some((false, msg))))
            i18n
        />
        <div class="drill-foot">
            <p
                class="coach-said"
                role="status"
                data-good=boxed_fn(Box::new(move || said.get().map(|s| bool_attr(s.0))))
            >
                {boxed_fn(Box::new(move || said.get().map(|s| s.1)))}
            </p>
            <div class="coach-actions">
                {move || (!done.get() && !show.get()).then(|| view! {
                    <button
                        type="button"
                        on:click=boxed_ev(Box::new(move |_| {
                            show.set(true);
                            let targets_now = found.get_untracked();
                            focus_first_target(IdScope::DRILL, &targets_now, dom_ids::DRILL_HEADING);
                        }))
                    >
                        {say_text(i18n, "tutorial-more-show")}
                    </button>
                })}
                {move || done.get().then(|| view! {
                    <button
                        type="button"
                        id=dom_ids::DRILL_NEXT
                        class="coach-more"
                        on:click=boxed_ev(Box::new(move |_| at.update(|i| *i += 1)))
                    >
                        {say_text(i18n, "tutorial-drill-next")}
                    </button>
                })}
            </div>
        </div>
    })
}

/// Either's "Compare the clues" round: clues with no board, asking whether one
/// branch can be crossed out or whether you can't tell yet.
#[component]
#[allow(
    clippy::too_many_lines,
    reason = "renders the clue cards, three-way choice, and localized explanations"
)]
fn CompareRound(
    drill: Drill,
    at: RwSignal<usize>,
    coach: Coach,
    families: StoredValue<Vec<Family>>,
    i18n: I18n,
) -> impl IntoView {
    let Some(&fork) = drill.clues.first() else {
        return Either::Left(view! { <p role="alert">{say_text(i18n, "tutorial-broken")}</p> });
    };
    let Some((subject, _)) = fork.branch_pair(Branch::First) else {
        return Either::Left(view! { <p role="alert">{say_text(i18n, "tutorial-broken")}</p> });
    };
    coach.marked.set(Vec::new());
    let words = Words { i18n, families };
    let bad = compare_answer(&drill);
    let others: Vec<Clue> = drill.clues.iter().skip(1).copied().collect();
    let others_for_cards = others.clone();
    let done = RwSignal::new(false);
    let said = RwSignal::new(None::<String>);

    let pick = move |choice: Option<Branch>| {
        if choice == bad {
            said.set(None);
            done.set(true);
            focus_soon(dom_ids::DRILL_NEXT.to_string());
            return;
        }
        let msg = match choice.and_then(|b| fork.branch(b)) {
            Some(branch_tile) => words.tiles(
                "tutorial-compare-wrong-branch",
                branch_tile,
                None,
                None,
                &[],
            ),
            None => words.tiles("tutorial-compare-cant-tell-wrong", subject, None, None, &[]),
        };
        said.set(Some(msg));
    };
    let pick = StoredValue::new(pick);

    let cards = move || {
        let first = bad
            .filter(|_| done.get())
            .and_then(|b| fork.without(b))
            .unwrap_or(fork);
        std::iter::once(first)
            .chain(others_for_cards.iter().copied())
            .map(|clue| clue_card(clue, words))
            .collect_view()
    };

    let task = move || {
        let ps = match (done.get(), bad) {
            (false, _) => vec![words.tiles("tutorial-compare-ask", subject, None, None, &[])],
            (true, Some(branch)) => {
                let because = others
                    .iter()
                    .map(|&c| words.clue(c))
                    .collect::<Vec<_>>()
                    .join(" ");
                let first = match fork.branch(branch) {
                    Some(branch_tile) => words.tiles(
                        "tutorial-compare-solved",
                        subject,
                        Some(branch_tile),
                        None,
                        &[("clues", Arg::from(&because))],
                    ),
                    None => because,
                };
                vec![first, i18n.say("tutorial-compare-one-left", &[])]
            }
            (true, None) => vec![
                i18n.say("tutorial-compare-both-fit-1", &[]),
                i18n.say("tutorial-compare-both-fit-2", &[]),
            ],
        };
        lines(ps)
    };

    let buttons = move || {
        if done.get() {
            return Either::Left(view! {
                <button
                    type="button"
                    id=dom_ids::DRILL_NEXT
                    class="coach-more"
                    on:click=boxed_ev(Box::new(move |_| at.update(|i| *i += 1)))
                >
                    {say_text(i18n, "tutorial-drill-next")}
                </button>
            });
        }
        Either::Right(
            [Some(Branch::First), Some(Branch::Second), None]
                .map(|choice| {
                    let label = move || match choice.and_then(|b| fork.branch(b)) {
                        Some(tile) => {
                            let text = words.plain(tile);
                            i18n.say("branch-cross-out-label", &[("tile", Arg::from(&text))])
                        }
                        None => i18n.say("tutorial-compare-cant-tell", &[]),
                    };
                    view! {
                        <button
                            type="button"
                            class="compare-pick"
                            on:click=boxed_ev(Box::new(move |_| pick.with_value(|p| p(choice))))
                        >
                            {boxed_fn(Box::new(label))}
                        </button>
                    }
                })
                .collect_view(),
        )
    };

    Either::Right(view! {
        <section class="coach" data-variant="compare" aria-label=say_text(i18n, "tutorial-lesson-label")>
            <h2 id=dom_ids::DRILL_HEADING tabindex="-1">{say_text(i18n, "tutorial-compare-title")}</h2>
            <div class="path-clues">{cards}</div>
            <div class="coach-text" role="status">{task}</div>
        </section>
        <div class="drill-foot">
            <p class="coach-said" role="status" data-good="false">
                {boxed_fn(Box::new(move || said.get()))}
            </p>
            <div class="coach-actions compare-picks">{buttons}</div>
        </div>
    })
}
