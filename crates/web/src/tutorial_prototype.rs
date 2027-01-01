//! PROTOTYPE for #179, not for merging. Second round: the three ways of
//! teaching, as parts of one whole, switchable with `?tutorial=`:
//!
//! - `A` Guided first puzzle: one real small board that needs a path once.
//! - `B` Clue drills for every kind of clue, and for trying a path. Also opened
//!   for one kind from its explanation, over the puzzle in play.
//! - `C` Coach in normal play: help only when the player asks.
//! - no `tutorial`: the ordinary game, with the ways in to A and B.
//!
//! English only. Every judgement comes from the clues and the board as shown,
//! never from the solution.
#![allow(
    missing_docs,
    clippy::pedantic,
    reason = "throwaway prototype, never merged"
)]

use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use zebra_core::clue::{Branch, Clue};
use zebra_core::grid::{Board as Size, Tile};
use zebra_core::play::{Action, CellContent, CellId, Failure, Play, Status, View};
use zebra_core::puzzle::Puzzle;
use zebra_core::session::Session;
use zebra_core::tiles::Family;
use zebra_core::tutorial_prototype::{
    dead_end, example, places, refutable, refutation, supposing, targets, DeadEnd, Target,
};

use crate::board::Board;
use crate::branch_trial::{equation, BranchOf};
use crate::clues::{self, BranchesOut, Kind};
use crate::config::Config;
use crate::dom::focus_soon;
use crate::i18n::I18n;
use crate::teach::Topic;
use crate::toolbar::Screen;
use crate::ui::bool_attr;

// ---------------------------------------------------------------- variants

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Guided,
    Drills,
    InPlay,
}

/// The variant named in the page address, if any.
pub fn variant() -> Option<Variant> {
    let search = web_sys::window()?.location().search().ok()?;
    let pairs = search.trim_start_matches('?').split('&');
    let value = pairs.filter_map(|p| p.strip_prefix("tutorial=")).next()?;
    match value {
        "A" => Some(Variant::Guided),
        "B" => Some(Variant::Drills),
        "C" => Some(Variant::InPlay),
        _ => None,
    }
}

/// The ordinary generated puzzle C is played on.
pub const IN_PLAY_QUERY: &str = "c=4&p=4&o=2&seed=7&failure=warning";

const fn t(category: u8, index: u8) -> Tile {
    Tile { category, index }
}

/// A's board, found by `crates/core/examples/tutorial_search.rs`: it brings in
/// three kinds of clue one at a time, then stalls until a path is tried.
pub fn guided() -> Option<(Config, Puzzle)> {
    let left_of = |left, right| Clue::Directional { left, right };
    let either = |tile, first, second| Clue::Either {
        tile,
        first,
        second,
    };
    let clues = vec![
        left_of(t(2, 2), t(1, 0)),
        left_of(t(2, 1), t(1, 2)),
        Clue::Vertical(t(0, 1), t(2, 3)),
        left_of(t(0, 2), t(1, 2)),
        left_of(t(2, 0), t(0, 0)),
        Clue::Vertical(t(0, 3), t(2, 1)),
        either(t(1, 3), t(2, 1), t(2, 2)),
        either(t(1, 2), t(2, 1), t(2, 3)),
    ];
    let solution = [vec![2, 0, 3, 1], vec![1, 3, 0, 2], vec![0, 2, 1, 3]];
    let puzzle = Puzzle::new(Size::new(3, 4).ok()?, clues, &solution).ok()?;
    let config = Config {
        version: zebra_core::params::GENERATOR_VERSION,
        categories: 3,
        positions: 4,
        open: 0,
        failure: Failure::WarningOnly,
        seed: [0xA2; 32],
    };
    Some((config, puzzle))
}

/// The strip that switches between the variants. Not part of the design.
#[component]
pub fn Switcher(now: Option<Variant>) -> impl IntoView {
    let link =
        move |v: Option<Variant>, href: &'static str, key: &'static str, name: &'static str| {
            view! {
                <a href=href aria-current=(v == now).then_some("page")>
                    <b>{key}</b><span class="proto-name">{name}</span>
                </a>
            }
        };
    view! {
        <nav class="proto-bar" aria-label="Prototype variants">
            <span class="proto-tag">"PROTOTYPE 2"</span>
            {link(Some(Variant::Guided), "?tutorial=A", "A", "Guided puzzle")}
            {link(Some(Variant::Drills), "?tutorial=B", "B", "Clue drills")}
            {link(Some(Variant::InPlay), "?tutorial=C", "C", "Coach in play")}
            {link(None, "/", "D", "Whole game")}
        </nav>
    }
}

// ------------------------------------------------------- the ways in

/// Opens the drills for one topic over whatever is on the page.
#[derive(Clone, Copy)]
pub struct Practice {
    pub topic: RwSignal<Option<Topic>>,
    /// Where Back goes.
    pub from: RwSignal<Screen>,
    pub screen: RwSignal<Screen>,
    /// The open explanation, closed when a drill starts.
    pub explained: RwSignal<Option<Topic>>,
}

impl Practice {
    fn start(self, topic: Option<Topic>) {
        self.explained.set(None);
        self.from.set(self.screen.get_untracked());
        self.topic.set(topic);
        self.screen.set(Screen::Practice);
        focus_soon("practice-back".to_string());
    }
}

/// The id of the practice button in the explanation sheet.
pub const PRACTICE: &str = "practice-topic";

/// "Practice this clue", under the explanation of a topic that has drills.
pub fn practice_button(topic: Topic, in_sheet: bool) -> Option<impl IntoView> {
    let practice = use_context::<Practice>()?;
    chapter_name(topic).map(|_| {
        view! {
            <button type="button" class="practice-go" id=in_sheet.then_some(PRACTICE)
                on:click=move |_| practice.start(Some(topic))>
                {if topic == Topic::TryPath { "Practice trying a path" } else { "Practice this clue" }}
            </button>
        }
    })
}

/// The top of "How to play": learn by doing before reading.
pub fn help_card() -> Option<impl IntoView> {
    let practice = use_context::<Practice>()?;
    Some(view! {
        <section class="learn-card">
            <h3>"Learn by playing"</h3>
            <p>"Solve one small puzzle with a coach beside you, or practice each kind of clue on its own."</p>
            <div class="coach-actions">
                <a class="coach-link" href="?tutorial=A">"Play the guided puzzle"</a>
                <button type="button" class="practice-go" on:click=move |_| practice.start(None)>"Practice every clue"</button>
            </div>
        </section>
    })
}

/// The offer on the first screen. Nothing starts unless it is chosen.
#[component]
pub fn Welcome() -> impl IntoView {
    view! {
        <section class="learn-card">
            <h3>"New here?"</h3>
            <p>"Learn the clues by solving one small puzzle, with a coach beside you."</p>
            <div class="coach-actions"><a class="coach-link" href="?tutorial=A">"Start with a guided puzzle"</a></div>
        </section>
    }
}

/// The drills as a screen over the puzzle, which stays as it was.
#[component]
pub fn PracticeScreen(practice: Practice, i18n: I18n) -> impl IntoView {
    let back = move |_| practice.screen.set(practice.from.get_untracked());
    let to = if practice.from.get_untracked() == Screen::Help {
        "Back to How to play"
    } else {
        "Back to your puzzle"
    };
    view! {
        <div class="practice">
            <div class="page-head"><button type="button" id="practice-back" class="practice-go" on:click=back>{to}</button></div>
            <Drills i18n only=practice.topic.get_untracked() />
        </div>
    }
}

// ------------------------------------------------------- shared with the game

/// What the coach shares with the board and the game around it.
#[derive(Clone, Copy)]
pub struct Coach {
    /// Candidates to mark with a cross, as the clue being shown rules them out.
    pub marked: RwSignal<Vec<Target>>,
    /// The latest move, with the board as it was before it.
    pub saw: RwSignal<Option<Saw>>,
}

#[derive(Clone)]
pub struct Saw {
    pub before: View,
    pub action: Action,
    pub applied: bool,
}

impl Coach {
    pub fn new() -> Self {
        Self {
            marked: RwSignal::new(Vec::new()),
            saw: RwSignal::new(None),
        }
    }
}

// ------------------------------------------------------------------- wording

#[derive(Clone, Copy)]
struct Words {
    i18n: I18n,
    families: StoredValue<Vec<Family>>,
}

impl Words {
    fn name(self, tile: Tile) -> Option<zebra_core::tiles::Name> {
        self.families.with_value(|f| {
            f.get(usize::from(tile.category))
                .and_then(|fam| fam.tiles.get(usize::from(tile.index)))
                .map(|d| d.names.get(self.i18n.language()).clone())
        })
    }
    fn the(self, tile: Tile) -> String {
        format!(
            "the {}",
            self.name(tile).map(|n| n.text).unwrap_or_default()
        )
    }
    fn clue(self, clue: &Clue) -> String {
        self.i18n.clue(clue, |tile| self.name(tile))
    }

    /// Why `clue` rules `tile` out of `positions`.
    fn reason(self, clue: &Clue, tile: Tile, positions: &[u8]) -> String {
        let me = self.the(tile);
        let at = listed(positions);
        let (after, before) = if crate::dom::is_portrait() {
            ("below it", "above it")
        } else {
            ("to its right", "to its left")
        };
        match *clue {
            Clue::Directional { left, right } if tile == left => {
                format!(
                    "If {me} were in {at}, {} would have nowhere to go {after}.",
                    self.the(right)
                )
            }
            Clue::Directional { left, .. } => {
                format!(
                    "If {me} were in {at}, {} would have nowhere to go {before}.",
                    self.the(left)
                )
            }
            Clue::Vertical(a, b) => {
                let other = self.the(if tile == a { b } else { a });
                format!("{other} can't be in {at}, and the two go together. So {me} can't be there either.")
            }
            Clue::Either {
                tile: subject,
                first,
                second,
            } if tile == subject => format!(
                "Neither {} nor {} can be in {at}, so {me} can't be there.",
                self.the(first),
                self.the(second)
            ),
            Clue::Either {
                tile: subject,
                first,
                second,
            } if tile == first || tile == second => {
                let other = self.the(if tile == first { second } else { first });
                format!(
                    "{} can't go with {other}, so it must go with {me}. That can't happen in {at}.",
                    self.the(subject)
                )
            }
            Clue::Either { first, second, .. } => format!(
                "{} has to hold {} or {}, so there's no room for {me}.",
                listed(positions),
                self.the(first),
                self.the(second)
            ),
            Clue::Near(a, b) => {
                let other = self.the(if tile == a { b } else { a });
                format!("If {me} were in {at}, {other} would have no place right beside it.")
            }
            Clue::Between { middle, a, b } if tile == middle => format!(
                "If {me} were in {at}, {} and {} couldn't sit on both sides of it.",
                self.the(a),
                self.the(b)
            ),
            Clue::Between { middle, a, b } => {
                let far = self.the(if tile == a { b } else { a });
                format!(
                    "If {me} were in {at}, there'd be no room for {} beside it and {far} just beyond.",
                    self.the(middle)
                )
            }
            Clue::Open { .. } => String::new(),
        }
    }

    /// The reasons for everything in `found`, one line per tile.
    fn reasons(self, clue: &Clue, found: &[Target]) -> Vec<String> {
        let mut by_tile: Vec<(Tile, Vec<u8>)> = Vec::new();
        for target in found {
            let position = target.cell.position;
            match by_tile.iter_mut().find(|(t, _)| *t == target.as_tile()) {
                Some((_, ps)) => ps.push(position),
                None => by_tile.push((target.as_tile(), vec![position])),
            }
        }
        by_tile
            .into_iter()
            .map(|(tile, ps)| capital(&self.reason(clue, tile, &ps)))
            .collect()
    }

    /// Why a path cannot go on.
    fn dead(self, end: DeadEnd) -> String {
        match end {
            DeadEnd::Clue(Clue::Vertical(a, b)) => format!(
                "There's no position left where {} and {} can go together.",
                self.the(a),
                self.the(b)
            ),
            DeadEnd::Clue(clue) => format!("This can't be true any more: {}", self.clue(&clue)),
            DeadEnd::NoPlace(tile) => {
                format!("{} has nowhere left to go.", capital(&self.the(tile)))
            }
        }
    }

    /// Why `clue` does not rule `tile` out of `position`.
    fn still_fits(self, view: &View, clue: &Clue, tile: Tile, position: u8) -> String {
        let me = self.the(tile);
        if !clue.tiles().contains(&tile) {
            return format!("This clue doesn't rule out {me} there, so it has to stay for now.");
        }
        let others = example(view, clue, tile, position)
            .unwrap_or_default()
            .into_iter()
            .filter(|&(t, _)| t != tile && clue.tiles().contains(&t))
            .map(|(t, p)| format!("{} in position {}", self.the(t), p + 1))
            .collect::<Vec<_>>()
            .join(" and ");
        format!(
            "Not ruled out: {me} still fits in position {}, for example with {others}.",
            position + 1
        )
    }
}

fn listed(positions: &[u8]) -> String {
    let n: Vec<String> = positions.iter().map(|p| (p + 1).to_string()).collect();
    match n.split_last() {
        Some((last, rest)) if !rest.is_empty() => {
            format!("position {} or {last}", rest.join(", "))
        }
        Some((last, _)) => format!("position {last}"),
        None => String::new(),
    }
}

fn capital(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().collect::<String>() + chars.as_str()
    })
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Near => "Next to",
        Kind::Directional if crate::dom::is_portrait() => "Above",
        Kind::Directional => "Left of",
        Kind::Vertical => "Same position",
        Kind::Either => "Either",
        Kind::Between => "Between",
        Kind::Open => "Open clue",
    }
}

/// The question to ask of a clue: the habit the lesson is meant to leave.
const fn habit(kind: Kind) -> &'static str {
    match kind {
        Kind::Near => "Ask: with this tile here, is there a free place right beside it?",
        Kind::Directional => "Check the two ends first. The first tile can never be last, and the second can never be first.",
        Kind::Vertical => "Compare the two tiles. Wherever one is out, the other is out too.",
        Kind::Either => "Look for a position where neither of the two can be. Once one of them is out for good, the clue is just \u{201c}same position\u{201d}.",
        Kind::Between => "The middle tile can never be at an end, and the outer two are always exactly two apart.",
        Kind::Open => "",
    }
}

/// The clue that proves a move on the board before it, if one alone does.
fn proof(view: &View, clues: &[Clue], action: Action) -> Option<usize> {
    let all: Vec<Vec<Target>> = clues.iter().map(|c| targets(view, c)).collect();
    match action {
        Action::Hide { cell, tile } => all
            .iter()
            .position(|ts| ts.contains(&Target { cell, tile })),
        Action::Choose { cell, tile } => {
            let me = Target { cell, tile }.as_tile();
            let elsewhere: Vec<Target> = places(view, me)
                .into_iter()
                .filter(|&p| p != cell.position)
                .map(|position| Target {
                    cell: CellId {
                        category: cell.category,
                        position,
                    },
                    tile,
                })
                .collect();
            let here: Vec<Target> = match view
                .cells
                .get(usize::from(cell.category))
                .and_then(|r| r.get(usize::from(cell.position)))
                .map(|c| &c.content)
            {
                Some(CellContent::Open(open)) => open
                    .iter()
                    .filter(|&&o| o != tile)
                    .map(|&o| Target { cell, tile: o })
                    .collect(),
                _ => Vec::new(),
            };
            let covered =
                |need: &[Target]| need.iter().all(|n| all.iter().any(|ts| ts.contains(n)));
            let need = if covered(&elsewhere) {
                elsewhere
            } else if covered(&here) {
                here
            } else {
                return None;
            };
            let first = need.first()?;
            all.iter().position(|ts| ts.contains(first))
        }
        Action::Restore { .. } | Action::Clear { .. } => None,
    }
}

fn clue_card(clue: Clue, words: Words) -> impl IntoView {
    let sentence = move || words.clue(&clue);
    view! {
        <div class="example coach-clue" data-lit="true" data-kind=Kind::of(&clue).attr()>
            {clues::picture(&clue, words.families)}
            <p class="coach-sentence">{sentence}</p>
        </div>
    }
}

fn lines(items: Vec<String>) -> impl IntoView {
    items
        .into_iter()
        .map(|l| view! { <p>{l}</p> })
        .collect_view()
}

const HOW_TO_HIDE: &str = "Hide each tile marked \u{2715}: tap it, then Hide.";

// -------------------------------------------------------- A and C, in the game

/// What a coach needs from the running game.
#[derive(Clone, Copy)]
pub struct InGame {
    pub coach: Coach,
    pub view: Memo<View>,
    pub highlight: RwSignal<Option<usize>>,
    pub reveal: RwSignal<Option<usize>>,
    pub families: StoredValue<Vec<Family>>,
    pub i18n: I18n,
    pub play: RwSignal<Play>,
    pub trying: Signal<bool>,
    pub tried: Signal<Option<BranchOf>>,
    pub out: RwSignal<BranchesOut>,
    /// For each clue, whether its crossed-out branch really is impossible.
    pub sound: Memo<Vec<bool>>,
}

/// Works out [`InGame::sound`]. While a path is tried it stays as it was.
pub fn sound(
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

impl InGame {
    fn words(self) -> Words {
        Words {
            i18n: self.i18n,
            families: self.families,
        }
    }
    fn out_of(self, index: usize) -> Option<Branch> {
        self.out.with(|o| o.get(index).copied().flatten())
    }
    /// What the clue says now: a branch being tried or crossed out makes an
    /// Either clue a same-position clue.
    fn clue(self, index: usize) -> Option<Clue> {
        let clue = self.view.with(|v| v.clues.get(index).map(|c| c.clue))?;
        if let Some(of) = self.tried.get().filter(|of| of.clue == index) {
            return clue
                .branch_pair(of.branch)
                .map(|(a, b)| Clue::Vertical(a, b));
        }
        let sound = self.sound.with(|s| s.get(index).copied().unwrap_or(false));
        let left = self
            .out_of(index)
            .filter(|_| sound)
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
    /// The first clue, other than an open one, that rules something out. A
    /// branch being tried comes first.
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

pub fn panel(which: Variant, game: InGame) -> AnyView {
    match which {
        Variant::Guided => view! { <GuidedCoach game /> }.into_any(),
        Variant::InPlay => view! { <InPlayCoach game /> }.into_any(),
        Variant::Drills => ().into_any(),
    }
}

/// How much the guided coach gives away for the step at hand.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Help {
    /// "Something can be ruled out."
    Alone,
    /// The clue is named and lit.
    Which,
    /// The tiles are faded, with the reasons.
    Show,
}

/// What the coach says about the player's latest move.
fn verdict(
    words: Words,
    saw: &Saw,
    clues: &[Clue],
    current: Option<usize>,
) -> Option<(bool, String)> {
    let proved = proof(&saw.before, clues, saw.action).and_then(|i| clues.get(i));
    match (saw.applied, saw.action, proved) {
        (true, Action::Hide { cell, tile }, Some(clue)) => {
            let tile = Target { cell, tile }.as_tile();
            Some((true, capital(&words.reason(clue, tile, &[cell.position]))))
        }
        (true, Action::Choose { .. }, Some(clue)) => {
            Some((true, format!("Yes. That follows from: {}", words.clue(clue))))
        }
        (true, Action::Hide { .. } | Action::Choose { .. }, None) => Some((
            true,
            "That's right, but no single clue shows it yet. If it was a guess, undo it and look for the clue that proves it.".into(),
        )),
        (false, Action::Hide { cell, tile }, _) => {
            let tile = Target { cell, tile }.as_tile();
            let clue = current.and_then(|i| clues.get(i)).filter(|c| c.tiles().contains(&tile));
            Some((false, match clue {
                Some(clue) => words.still_fits(&saw.before, clue, tile, cell.position),
                None => format!("No clue rules out {} there. Hide a tile only when a clue shows it can't fit.", words.the(tile)),
            }))
        }
        (false, Action::Choose { .. }, _) => Some((
            false,
            "The clues don't put that tile there. Hide what can't fit first, and the answer is what's left.".into(),
        )),
        _ => None,
    }
}

/// What there is to do now on the guided board.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Some clue rules something out, on the board or on the path.
    Clue,
    /// No clue helps alone; trying this branch would settle it.
    Suppose(BranchOf),
    /// The path cannot go on.
    Dead(BranchOf, DeadEnd),
    /// A path that filled the board without breaking a clue.
    Fits,
    /// A path with nothing more to follow, which proves nothing.
    Loose,
    /// This branch hit a dead end, and is not crossed out yet.
    Cross(BranchOf),
    /// This branch was crossed out without a reason.
    Unproved(BranchOf),
    Nothing,
}

fn full(view: &View) -> bool {
    let mut cells = view.cells.iter().flatten();
    cells.all(|c| !matches!(c.content, CellContent::Open(_)))
}

/// How to leave a path: the choice is behind this button.
fn finish(then: &str) -> String {
    let button = if crate::dom::is_portrait() {
        "Finish"
    } else {
        "Finish path"
    };
    format!("Press {button}, then {then}.")
}

fn stage(game: InGame, seen: RwSignal<Vec<BranchOf>>) -> Stage {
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
            None if game.view.with(full) => Stage::Fits,
            None if game.next().is_some() => Stage::Clue,
            None => Stage::Loose,
        };
    }
    let unsound = (0..clues.len()).find_map(|clue| {
        let branch = game.out_of(clue)?;
        let sound = game.sound.with(|s| s.get(clue).copied().unwrap_or(false));
        (!sound).then_some(BranchOf { clue, branch })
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

/// Variant A: always there, always knows the next step, says less each time.
#[component]
fn GuidedCoach(game: InGame) -> impl IntoView {
    let words = game.words();
    let seen = RwSignal::new(Vec::<BranchOf>::new());
    let stage = Memo::new(move |_| stage(game, seen));
    let current = RwSignal::new(None::<usize>);
    let help = RwSignal::new(Help::Show);
    let practiced = RwSignal::new(Vec::<Kind>::new());
    let times = move |kind: Kind| practiced.with(|p| p.iter().filter(|&&k| k == kind).count());

    // Stay on a clue until it has nothing more to give, then move on.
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
            .filter(|&i| show && game.highlight.get() == Some(i));
        game.coach
            .marked
            .set(lit.map(|i| game.found(i)).unwrap_or_default());
    });
    // Moving between the board and a path clears what was said about the last move.
    Effect::new(move |_| {
        game.trying.track();
        game.out.track();
        game.coach.saw.set(None);
    });
    let said = Memo::new(move |_| {
        game.coach.saw.with(|s| {
            let clues = untrack(|| game.clues());
            s.as_ref()
                .and_then(|s| verdict(words, s, &clues, current.get_untracked()))
        })
    });
    // The clue as given, whatever has been crossed out or supposed.
    let given = move |i: usize| game.view.with(|v| v.clues.get(i).map(|c| c.clue));
    let pair = move |of: BranchOf| given(of.clue).and_then(|c| c.branch_pair(of.branch));
    let heading = move || match (stage.get(), current.get()) {
        (Stage::Suppose(_), _) => "No clue helps on its own. Try a path".to_string(),
        (Stage::Dead(..), _) => "Dead end".to_string(),
        (Stage::Fits, _) => "Everything fits".to_string(),
        (Stage::Loose, _) => "This path proves nothing".to_string(),
        (Stage::Cross(_), _) => "Now you know something new".to_string(),
        (Stage::Unproved(_), _) => "Nothing rules that one out yet".to_string(),
        (Stage::Nothing, _) | (Stage::Clue, None) => String::new(),
        (Stage::Clue, Some(_)) if game.trying.get() => "On the path: what follows?".to_string(),
        (Stage::Clue, Some(i)) => {
            let Some(kind) = game.clue(i).map(|c| Kind::of(&c)) else {
                return String::new();
            };
            match help.get() {
                Help::Show if game.out_of(i).is_some() => {
                    "One option left, so it's now \u{201c}same position\u{201d}".to_string()
                }
                Help::Show if times(kind) == 0 => format!("New kind of clue: {}", kind_name(kind)),
                Help::Show => format!("Here's how: {}", kind_name(kind)),
                Help::Which => format!("{} again. What does it rule out?", kind_name(kind)),
                Help::Alone => "Your turn. Which clue rules something out now?".to_string(),
            }
        }
    };
    // Praise for the last hide is old news once the coach moves on to a path.
    let shown = move || said.get().filter(|s| !s.0 || stage.get() == Stage::Clue);
    let clue_step = move |i: usize| {
        let clue = game.clue(i)?;
        Some(match help.get() {
            Help::Show => view! {
                {clue_card(clue, words)}
                <div class="coach-text">{lines(words.reasons(&clue, &game.found(i)))}<p class="coach-do">{HOW_TO_HIDE}</p></div>
            }
            .into_any(),
            Help::Which => view! {
                {clue_card(clue, words)}
                <div class="coach-text"><p>{habit(Kind::of(&clue))}</p></div>
            }
            .into_any(),
            Help::Alone => view! {
                <div class="coach-text"><p>"Tap a clue to light up its tiles on the board."</p></div>
            }
            .into_any(),
        })
    };
    let told = move |why: String, act: String| {
        view! { <div class="coach-text"><p>{why}</p><p class="coach-do">{act}</p></div> }.into_any()
    };
    let body = move || {
        Some(match stage.get() {
            Stage::Clue => clue_step(current.get()?)?,
            Stage::Suppose(of) => {
                let (a, b) = pair(of)?;
                view! {
                    {clue_card(given(of.clue)?, words)}
                    {told(
                        format!("One of the two must be true. Suppose {} goes with {}, and see where it leads. On a path nothing is final.", words.the(a), words.the(b)),
                        "Tap the lit clue, then this Try:".to_string(),
                    )}
                    <span class="coach-equation">{equation(game.families, a, b)}</span>
                }
                .into_any()
            }
            Stage::Dead(of, end) => {
                let (a, b) = pair(of)?;
                told(
                    format!("{} So {} can't go with {}.", words.dead(end), words.the(a), words.the(b)),
                    format!("{} You'll be back where you started.", finish("Discard")),
                )
            }
            Stage::Fits => told(
                "Every cell is filled and every clue holds, so this is the answer.".to_string(),
                finish("Keep"),
            ),
            Stage::Loose => told(
                "Nothing broke, but that doesn't make the idea true. Only a dead end proves something.".to_string(),
                format!("{} Then try the other option.", finish("Discard")),
            ),
            Stage::Cross(of) => {
                let (a, b) = pair(of)?;
                told(
                    format!("{} can't go with {}, so the clue's other option must be true.", capital(&words.the(a)), words.the(b)),
                    format!("Tap the lit clue, then Cross out {}.", words.the(b)),
                )
            }
            Stage::Unproved(of) => {
                let (_, b) = pair(of)?;
                told(
                    format!("{} is still possible. Cross an option out only when it can't be true.", capital(&words.the(b))),
                    format!("Tap the lit clue, then Bring back {}.", words.the(b)),
                )
            }
            Stage::Nothing => return None,
        })
    };
    let more = move || match help.get() {
        _ if stage.get() != Stage::Clue => None,
        Help::Alone => Some(("Which clue?", Help::Which)),
        Help::Which => Some(("Show me", Help::Show)),
        Help::Show => None,
    };
    let name = move || match stage.get() {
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
        <Show when=move || game.view.with(|v| v.status == Status::InProgress)
            fallback=|| view! {
                <section class="coach"><h2>"You solved it."</h2>
                <p>"Every step came from a clue. When none helped on its own, you tried a path."</p>
                <p><a class="coach-link" href="?tutorial=B">"Practice each kind of clue"</a></p></section>
            }>
            <section class="coach" data-variant="A" data-stage=name aria-label="Coach">
                <h2>{heading}</h2>
                <div class="coach-body">{body}</div>
                <p class="coach-said" role="status" data-good=move || shown().map(|s| bool_attr(s.0))>
                    {move || shown().map(|s| s.1)}
                </p>
                {move || more().map(|(label, to)| view! {
                    <button type="button" class="coach-more" on:click=move |_| { game.coach.saw.set(None); help.set(to); }>{label}</button>
                })}
            </section>
        </Show>
    }
}

/// Variant C: an ordinary puzzle, with a one-line strip that opens only for a
/// clue the player taps or when they say they are stuck.
#[component]
fn InPlayCoach(game: InGame) -> impl IntoView {
    let words = game.words();
    let known = RwSignal::new(Vec::<Kind>::new());
    // The clue being talked about, and whether its tiles are shown.
    let topic = RwSignal::new(None::<usize>);
    let shown = RwSignal::new(false);
    // Whether the topic had something to give when it was opened.
    let useful = RwSignal::new(false);
    let nothing = RwSignal::new(false);

    let open = move |i: usize, show: bool| {
        topic.set(Some(i));
        shown.set(show);
        useful.set(untrack(|| !game.found(i).is_empty()));
        nothing.set(false);
    };
    let close = move || {
        if let Some(clue) = topic.get_untracked().and_then(|i| untrack(|| game.clue(i))) {
            known.update(|k| k.push(Kind::of(&clue)));
        }
        topic.set(None);
        shown.set(false);
    };
    // Tapping a clue of a kind not met before opens the strip for it.
    Effect::new(move |_| {
        let Some(i) = game.highlight.get() else {
            return;
        };
        if topic.get_untracked() == Some(i) {
            return;
        }
        let Some(kind) = untrack(|| game.clue(i)).map(|c| Kind::of(&c)) else {
            return;
        };
        if known.with_untracked(|k| k.contains(&kind)) {
            topic.set(None);
        } else {
            open(i, false);
        }
    });
    Effect::new(move |_| {
        let lit = topic.get().filter(|_| shown.get());
        game.coach
            .marked
            .set(lit.map(|i| game.found(i)).unwrap_or_default());
    });
    let done = move || useful.get() && topic.get().is_some_and(|i| game.found(i).is_empty());
    let stuck = move |_| match untrack(|| game.next()) {
        Some(i) => {
            open(i, false);
            game.light(i);
        }
        None => nothing.set(true),
    };
    let body = move || {
        let Some(i) = topic.get() else {
            let line = if nothing.get() {
                "No single clue helps now. Pick an Either clue, choose Try, and see which branch hits a dead end."
            } else {
                "New to a clue? Tap it to see how to use it."
            };
            return view! {
                <div class="coach-row"><p>{line}</p>
                <button type="button" class="coach-more" on:click=stuck>"I'm stuck"</button></div>
            }
            .into_any();
        };
        let Some(clue) = game.clue(i) else {
            return ().into_any();
        };
        let kind = Kind::of(&clue);
        let found = game.found(i);
        let text = if done() {
            view! { <p><b>"That's all this clue gives for now."</b></p><p>{habit(kind)}</p> }
                .into_any()
        } else if found.is_empty() {
            view! { <p>"This clue can't rule anything out yet. Come back when you know more about its tiles."</p> }.into_any()
        } else if shown.get() {
            view! { {lines(words.reasons(&clue, &found))}<p class="coach-do">{HOW_TO_HIDE}</p> }
                .into_any()
        } else {
            view! { <p>{habit(kind)}</p><p>"This one rules something out right now."</p> }
                .into_any()
        };
        let can_show = !found.is_empty() && !shown.get();
        view! {
            <h2>{kind_name(kind)}</h2>
            <div class="coach-body">{clue_card(clue, words)}<div class="coach-text">{text}</div></div>
            <div class="coach-actions">
                {can_show.then(|| view! { <button type="button" class="coach-more" on:click=move |_| { game.light(i); shown.set(true); }>"Show me"</button> })}
                <button type="button" on:click=move |_| close()>"Got it"</button>
            </div>
        }
        .into_any()
    };
    view! {
        <Show when=move || game.view.with(|v| v.status == Status::InProgress)>
            <section class="coach" data-variant="C" data-open=move || bool_attr(topic.get().is_some()) aria-label="Coach">{body}</section>
        </Show>
    }
}

// ------------------------------------------------------------------ B, drills

/// A small board and the clues that hold on it.
#[derive(Clone)]
struct Drill {
    topic: Topic,
    /// The clue being practiced comes first.
    clues: Vec<Clue>,
    /// A tile placed from the start.
    given: Option<(Tile, u8)>,
    /// Tiles already out, with their positions.
    out: Vec<(Tile, u8)>,
    solution: Vec<Vec<u8>>,
}

const DOG: Tile = t(0, 0);
const APPLE: Tile = t(1, 0);
const BANANA: Tile = t(1, 1);
const PIZZA: Tile = t(2, 0);

/// The drills' chapters, easiest first.
const CHAPTERS: [Topic; 6] = [
    Topic::Directional,
    Topic::Vertical,
    Topic::Near,
    Topic::Between,
    Topic::Either,
    Topic::TryPath,
];

fn chapter_name(topic: Topic) -> Option<&'static str> {
    Some(match topic {
        Topic::Directional => kind_name(Kind::Directional),
        Topic::Vertical => kind_name(Kind::Vertical),
        Topic::Near => kind_name(Kind::Near),
        Topic::Between => kind_name(Kind::Between),
        Topic::Either => kind_name(Kind::Either),
        Topic::TryPath => "Try a path",
        Topic::Goal | Topic::Board | Topic::Open | Topic::Failure => return None,
    })
}

fn drills() -> Vec<Drill> {
    let order = Clue::Directional {
        left: APPLE,
        right: DOG,
    };
    let same = Clue::Vertical(DOG, APPLE);
    let near = Clue::Near(DOG, APPLE);
    let between = Clue::Between {
        middle: DOG,
        a: APPLE,
        b: BANANA,
    };
    let either = Clue::Either {
        tile: DOG,
        first: APPLE,
        second: BANANA,
    };
    let one = |topic, clue, given, out: &[(Tile, u8)], animals: [u8; 4], fruit: [u8; 4]| Drill {
        topic,
        clues: vec![clue],
        given,
        out: out.to_vec(),
        solution: vec![animals.to_vec(), fruit.to_vec()],
    };
    use Topic::{Between, Directional, Either, Near, TryPath, Vertical};
    let (a, d, b) = (APPLE, DOG, BANANA);
    vec![
        one(Directional, order, None, &[], [1, 2, 0, 3], [1, 0, 2, 3]),
        one(
            Directional,
            order,
            None,
            &[(d, 3)],
            [1, 2, 0, 3],
            [1, 0, 2, 3],
        ),
        one(
            Directional,
            order,
            None,
            &[(a, 0), (a, 1)],
            [1, 2, 3, 0],
            [1, 2, 0, 3],
        ),
        one(
            Vertical,
            same,
            Some((d, 1)),
            &[],
            [1, 0, 2, 3],
            [1, 0, 2, 3],
        ),
        one(
            Vertical,
            same,
            None,
            &[(d, 0), (d, 3)],
            [1, 0, 2, 3],
            [1, 0, 2, 3],
        ),
        one(
            Vertical,
            same,
            None,
            &[(d, 0), (a, 2)],
            [1, 0, 2, 3],
            [1, 0, 2, 3],
        ),
        // The tile is placed; its neighbors are all that is left.
        one(Near, near, Some((d, 1)), &[], [1, 0, 2, 3], [1, 2, 0, 3]),
        // At an end, the only neighbor is gone.
        one(Near, near, None, &[(a, 1)], [1, 0, 2, 3], [1, 2, 0, 3]),
        // Two places left, with neighbors that meet in the middle.
        one(
            Near,
            near,
            None,
            &[(d, 1), (d, 2)],
            [0, 1, 2, 3],
            [1, 0, 2, 3],
        ),
        one(Between, between, None, &[], [1, 0, 2, 3], [0, 2, 1, 3]),
        one(
            Between,
            between,
            Some((a, 0)),
            &[],
            [1, 0, 2, 3],
            [0, 2, 1, 3],
        ),
        one(
            Between,
            between,
            None,
            &[(d, 0), (d, 3), (a, 0), (a, 2)],
            [1, 2, 0, 3],
            [2, 1, 3, 0],
        ),
        one(
            Either,
            either,
            None,
            &[(a, 0), (b, 0)],
            [1, 0, 2, 3],
            [2, 0, 3, 1],
        ),
        one(
            Either,
            either,
            Some((d, 1)),
            &[],
            [1, 0, 2, 3],
            [2, 0, 3, 1],
        ),
        one(
            Either,
            either,
            Some((d, 2)),
            &[(a, 2)],
            [1, 2, 0, 3],
            [0, 2, 1, 3],
        ),
        Drill {
            topic: TryPath,
            clues: vec![
                either,
                Clue::Directional {
                    left: DOG,
                    right: APPLE,
                },
            ],
            given: None,
            out: vec![(d, 3), (a, 0)],
            solution: vec![vec![1, 0, 2, 3], vec![2, 1, 0, 3]],
        },
        Drill {
            topic: TryPath,
            clues: vec![
                either,
                Clue::Vertical(APPLE, PIZZA),
                Clue::Directional {
                    left: PIZZA,
                    right: DOG,
                },
            ],
            given: None,
            out: vec![(PIZZA, 3), (d, 0), (a, 3)],
            solution: vec![vec![1, 2, 0, 3], vec![0, 2, 1, 3], vec![0, 1, 2, 3]],
        },
    ]
}

fn start(drill: &Drill) -> Option<Session> {
    let mut clues = drill.clues.clone();
    clues.extend(
        drill
            .given
            .map(|(tile, position)| Clue::Open { tile, position }),
    );
    let rows = u8::try_from(drill.solution.len()).ok()?;
    let puzzle = Puzzle::new(Size::new(rows, 4).ok()?, clues, &drill.solution).ok()?;
    let mut session = Session::from_puzzle(puzzle, Failure::WarningOnly);
    for &(tile, position) in &drill.out {
        let cell = CellId {
            category: tile.category,
            position,
        };
        session.apply(Action::Hide {
            cell,
            tile: tile.index,
        });
    }
    Some(session)
}

/// Variant B: one tiny board and one thing to do at a time, for every kind of
/// clue or for the one in `only`.
#[component]
pub fn Drills(i18n: I18n, only: Option<Topic>) -> impl IntoView {
    // Its own, as a puzzle with a coach may be waiting behind the drills.
    let coach = Coach::new();
    provide_context(coach);
    let families = StoredValue::new(crate::teach_view::example_families());
    let list: Vec<Drill> = drills()
        .into_iter()
        .filter(|d| only.is_none_or(|topic| d.topic == topic))
        .collect();
    let topics: Vec<Topic> = list.iter().map(|d| d.topic).collect();
    let topics = StoredValue::new(topics);
    let all = StoredValue::new(list);
    let at = RwSignal::new(0usize);
    let topic_at = move |i: usize| topics.with_value(|t| t.get(i).copied());
    let first_of =
        move |topic: Topic| topics.with_value(|t| t.iter().position(|&x| x == topic).unwrap_or(0));
    let chapters = only.is_none().then(|| {
        CHAPTERS
            .map(|topic| {
                view! {
                    <button type="button"
                        aria-current=move || (topic_at(at.get()) == Some(topic)).then_some("step")
                        on:click=move |_| at.set(first_of(topic))>{chapter_name(topic)}</button>
                }
            })
            .collect_view()
    });
    // On a phone the chapters scroll sideways: keep the current one on show.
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
    let dots = move || {
        let topic = topic_at(at.get())?;
        let first = first_of(topic);
        let count = topics.with_value(|t| t.iter().filter(|&&x| x == topic).count());
        Some(
            (0..count)
                .map(|n| {
                    let i = first + n;
                    let state = move || match at.get() {
                        now if i < now => "done",
                        now if i == now => "now",
                        _ => "later",
                    };
                    view! {
                        <button type="button" class="drill-dot" data-state=state
                            aria-label=format!("Round {}", n + 1) on:click=move |_| at.set(i)></button>
                    }
                })
                .collect_view(),
        )
    };
    let finished = move || {
        match only {
        Some(topic) => view! {
            <section class="coach" data-stage="finished">
                <h2>{format!("That's {}.", chapter_name(topic).unwrap_or_default())}</h2>
                <p>"Go back and look for one like it, or run through these again."</p>
                <div class="coach-actions"><button type="button" on:click=move |_| at.set(0)>"Again"</button></div>
            </section>
        }
        .into_any(),
        None => view! {
            <section class="coach" data-stage="finished">
                <h2>"You know every kind of clue."</h2>
                <p>"In a real puzzle they work together: what one rules out gives the next one something to do."</p>
                <p><a class="coach-link" href="?tutorial=A">"Use them on a small puzzle"</a></p>
            </section>
        }
        .into_any(),
    }
    };
    view! {
        <main class="drills">
            <nav class="drill-chapters" aria-label="Kinds of clue" hidden=only.is_some()>{chapters}</nav>
            <div class="drill-dots">{dots}</div>
            <For each=move || [at.get()] key=|i| *i children=move |i| {
                let round = topic_at(i).map_or(0, |topic| i - first_of(topic));
                match all.with_value(|a| a.get(i).cloned()) {
                    Some(drill) if drill.topic == Topic::TryPath => {
                        view! { <PathRound drill round at coach families i18n /> }.into_any()
                    }
                    Some(drill) => view! { <Round drill round at coach families i18n /> }.into_any(),
                    None => finished(),
                }
            } />
        </main>
    }
}

/// What a drill says after a move that went through.
fn after(words: Words, why: Option<String>, step: &zebra_core::session::StepOutcome) -> String {
    let filled = step.forced.iter().find_map(|f| match f.action {
        Action::Choose { cell, tile } => Some(format!(
            "Only one choice was left for {}, so the game filled it in.",
            words.the(Target { cell, tile }.as_tile())
        )),
        _ => None,
    });
    let parts: Vec<String> = why.into_iter().chain(filled).map(|s| capital(&s)).collect();
    parts.join(" ")
}

#[component]
fn Round(
    drill: Drill,
    round: usize,
    at: RwSignal<usize>,
    coach: Coach,
    families: StoredValue<Vec<Family>>,
    i18n: I18n,
) -> impl IntoView {
    let Some((session, &clue)) = start(&drill).zip(drill.clues.first()) else {
        return view! { <p role="alert">"This drill is broken."</p> }.into_any();
    };
    let kind = Kind::of(&clue);
    let words = Words { i18n, families };
    let play = RwSignal::new(session.play().clone());
    let session = StoredValue::new(session);
    let view = Memo::new(move |_| play.with(|p| p.view()));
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
            focus_soon("drill-next".to_string());
        }
    });
    let act = move |action: Action| {
        let before = view.get_untracked();
        let judged = matches!(action, Action::Hide { .. } | Action::Choose { .. });
        if judged && !done.get_untracked() && proof(&before, &[clue], action).is_none() {
            said.set(Some((false, match action {
                Action::Hide { cell, tile } => {
                    words.still_fits(&before, &clue, Target { cell, tile }.as_tile(), cell.position)
                }
                _ => "Not yet: this clue still leaves other places for that tile. Hide what can't fit first.".into(),
            })));
            return;
        }
        let Some(step) = session.try_update_value(|s| s.apply(action)) else {
            return;
        };
        play.set(session.with_value(|s| s.play().clone()));
        let why = match action {
            Action::Hide { cell, tile } => {
                Some(words.reason(&clue, Target { cell, tile }.as_tile(), &[cell.position]))
            }
            _ => None,
        };
        said.set(step.applied().then(|| (true, after(words, why, &step))));
    };
    let title = ["Watch how it works", "Your turn", "Now without help"]
        .get(round)
        .copied()
        .unwrap_or("");
    let clue_table = StoredValue::new(
        view.with_untracked(|v| v.clues.iter().map(|c| c.clue).collect::<Vec<_>>()),
    );
    let branches: RwSignal<BranchesOut> =
        RwSignal::new(vec![None; clue_table.with_value(Vec::len)]);
    let task = move || {
        if done.get() {
            return view! { <p><b>"That's everything this clue rules out."</b></p><p>{habit(kind)}</p> }.into_any();
        }
        if show.get() {
            return view! { {lines(words.reasons(&clue, &found.get()))}<p class="coach-do">{HOW_TO_HIDE}</p> }.into_any();
        }
        let hint = (round == 1).then(|| view! { <p>{habit(kind)}</p> });
        view! { <p>"Hide every tile this clue rules out."</p>{hint} }.into_any()
    };
    view! {
        <section class="coach" data-variant="B" aria-label="Lesson">
            <h2>{title}</h2>
            <div class="coach-body">{clue_card(clue, words)}<div class="coach-text">{task}</div></div>
        </section>
        <Board categories=2 positions=4 view families clue_table
            highlight=RwSignal::new(Some(0)) branches
            clue_pop=RwSignal::new(None) popover_open=RwSignal::new(false)
            failed=RwSignal::new(None) undone=RwSignal::new(Vec::new()) trial_base=RwSignal::new(None)
            on_action=Callback::new(act)
            on_announce=Callback::new(|_: String| ())
            on_show=Callback::new(move |(msg, _): (String, bool)| said.set(Some((false, msg))))
            i18n />
        <div class="drill-foot">
            <p class="coach-said" role="status" data-good=move || said.get().map(|s| bool_attr(s.0))>{move || said.get().map(|s| s.1)}</p>
            <div class="coach-actions">
                {move || (!done.get() && !show.get()).then(|| view! { <button type="button" on:click=move |_| show.set(true)>"Show me"</button> })}
                {move || done.get().then(|| view! { <button type="button" id="drill-next" class="coach-more" on:click=move |_| at.update(|i| *i += 1)>"Next"</button> })}
            </div>
        </div>
    }
    .into_any()
}

/// Where a path drill stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PathStage {
    Suppose,
    Follow(usize),
    Dead(DeadEnd),
    Loose,
    Cross,
    /// The branch is out, and this clue still rules something out.
    Finish(usize),
    Done,
}

/// A drill for Try a path: suppose, follow, hit a dead end, discard, cross out.
#[component]
fn PathRound(
    drill: Drill,
    round: usize,
    at: RwSignal<usize>,
    coach: Coach,
    families: StoredValue<Vec<Family>>,
    i18n: I18n,
) -> impl IntoView {
    let wrong = |s: &Session| refutable(s.play(), &drill.clues).map(|(_, branch, _)| branch);
    let broken = || view! { <p role="alert">"This drill is broken."</p> }.into_any();
    let Some((session, &fork)) = start(&drill).zip(drill.clues.first()) else {
        return broken();
    };
    let Some(bad) = wrong(&session) else {
        return broken();
    };
    let Some(((subject, gone), left)) = fork.branch_pair(bad).zip(fork.without(bad)) else {
        return broken();
    };
    let words = Words { i18n, families };
    let rows = drill.solution.len();
    let clue_table = StoredValue::new(drill.clues.clone());
    let play = RwSignal::new(session.play().clone());
    let session = StoredValue::new(session);
    let view = Memo::new(move |_| play.with(|p| p.view()));
    let tried = RwSignal::new(None::<Branch>);
    let base = RwSignal::new(None::<View>);
    let proved = RwSignal::new(false);
    let branches: RwSignal<BranchesOut> =
        RwSignal::new(vec![None; clue_table.with_value(Vec::len)]);
    let crossed = move || branches.with(|b| b.first().copied().flatten().is_some());
    let highlight = RwSignal::new(Some(0usize));
    let show = RwSignal::new(round == 0);
    let said = RwSignal::new(None::<(bool, String)>);
    // The clues as they stand: the fork is a same-position clue once a branch
    // is supposed or crossed out. It keeps its place, first.
    let clues = move || {
        clue_table.with_value(|all| {
            if let Some(branch) = tried.get() {
                return supposing(all, 0, branch).unwrap_or_default();
            }
            let mut now = all.clone();
            if let Some(first) = now.first_mut().filter(|_| crossed()) {
                *first = left;
            }
            now
        })
    };
    let stage = Memo::new(move |_| {
        let now = clues();
        let next = view.with(|v| now.iter().position(|c| !targets(v, c).is_empty()));
        if tried.get().is_some() {
            return match (view.with(|v| dead_end(v, &now)), next) {
                (Some(end), _) => PathStage::Dead(end),
                (None, Some(i)) => PathStage::Follow(i),
                (None, None) => PathStage::Loose,
            };
        }
        match next {
            _ if proved.get() && !crossed() => PathStage::Cross,
            _ if !crossed() => PathStage::Suppose,
            Some(i) => PathStage::Finish(i),
            None => PathStage::Done,
        }
    });
    let found = move || match stage.get() {
        PathStage::Follow(i) | PathStage::Finish(i) => {
            let now = clues();
            now.get(i)
                .map(|clue| (*clue, view.with(|v| targets(v, clue))))
        }
        _ => None,
    };
    Effect::new(move |_| {
        let marked = found().filter(|_| show.get()).map(|(_, f)| f);
        coach.marked.set(marked.unwrap_or_default());
    });
    Effect::new(move |_| match stage.get() {
        PathStage::Follow(i) | PathStage::Finish(i) if show.get() => highlight.set(Some(i)),
        PathStage::Dead(_) if tried.get_untracked() == Some(bad) => proved.set(true),
        PathStage::Suppose | PathStage::Cross => highlight.set(Some(0)),
        PathStage::Done => focus_soon("drill-next".to_string()),
        _ => {}
    });
    let sync = move || play.set(session.with_value(|s| s.play().clone()));
    let suppose = move |branch: Branch| {
        session.update_value(|s| {
            s.start_trial();
        });
        base.set(session.with_value(Session::trial_base_view));
        said.set(None);
        tried.set(Some(branch));
    };
    let discard = move |_| {
        session.update_value(|s| {
            s.discard_trial();
        });
        tried.set(None);
        base.set(None);
        said.set(None);
        sync();
    };
    let cross = move |_| {
        branches.update(|b| {
            if let Some(first) = b.first_mut() {
                *first = Some(bad);
            }
        });
    };
    let act = move |action: Action| {
        let before = view.get_untracked();
        let now = untrack(clues);
        let judged = matches!(action, Action::Hide { .. } | Action::Choose { .. });
        let by = proof(&before, &now, action).and_then(|i| now.get(i).copied());
        if judged && by.is_none() {
            let text = if tried.get_untracked().is_some() {
                "That doesn't follow from your idea and the clues yet."
            } else {
                "No clue shows that yet."
            };
            said.set(Some((false, text.into())));
            return;
        }
        let Some(step) = session.try_update_value(|s| s.apply(action)) else {
            return;
        };
        sync();
        let why = match (action, by) {
            (Action::Hide { cell, tile }, Some(clue)) => {
                Some(words.reason(&clue, Target { cell, tile }.as_tile(), &[cell.position]))
            }
            _ => None,
        };
        said.set(step.applied().then(|| (true, after(words, why, &step))));
    };
    let title = move || match stage.get() {
        PathStage::Suppose => "No clue helps on its own",
        PathStage::Follow(_) => "On the path: what follows?",
        PathStage::Dead(_) => "Dead end",
        PathStage::Loose => "This path proves nothing",
        PathStage::Cross => "Now you know something new",
        PathStage::Finish(_) => "One option left",
        PathStage::Done => "That's trying a path",
    };
    let cards = move || {
        clue_table.with_value(|all| {
            all.iter()
                .enumerate()
                .map(|(i, &clue)| {
                    view! {
                        <button type="button" class="path-clue" aria-label=move || words.clue(&clue)
                            aria-pressed=move || bool_attr(highlight.get() == Some(i))
                            on:click=move |_| highlight.set(Some(i))>
                            {move || {
                                let now = if i == 0 && crossed() { left } else { clue };
                                let lit = bool_attr(highlight.get() == Some(i));
                                view! {
                                    <span class="example coach-clue" data-lit=lit data-kind=Kind::of(&now).attr()>{clues::picture(&now, families)}</span>
                                }
                            }}
                        </button>
                    }
                })
                .collect_view()
        })
    };
    let task = move || {
        let (me, it) = (words.the(subject), words.the(gone));
        let line = |s: String| view! { <p>{s}</p> }.into_any();
        match stage.get() {
            PathStage::Suppose if round == 0 => line(format!(
                "{} goes with one of two tiles. Suppose it's {it}, and see where that leads.",
                capital(&me)
            )),
            PathStage::Suppose => line("Pick an option to test. You're looking for the one that breaks.".into()),
            PathStage::Follow(_) | PathStage::Finish(_) => match found().filter(|_| show.get()) {
                Some((clue, tiles)) => view! { {lines(words.reasons(&clue, &tiles))}<p class="coach-do">{HOW_TO_HIDE}</p> }.into_any(),
                None => line("Tap a clue to light up its tiles, and hide what it rules out.".into()),
            },
            PathStage::Dead(end) => line(format!("{} The idea was wrong, and that's what you wanted to find out.", words.dead(end))),
            PathStage::Loose => line("Nothing broke, but that doesn't make the idea true. Only a dead end proves something. Discard it and try the other.".into()),
            PathStage::Cross => line(format!("{} can't go with {it}. Cross that option out, and the clue says just what's left.", capital(&me))),
            PathStage::Done => line("Suppose, follow, and when it breaks, cross that option out.".into()),
        }
    };
    let buttons = move || {
        match stage.get() {
        PathStage::Suppose => [Branch::First, Branch::Second]
            .into_iter()
            .filter(|&branch| round > 0 || branch == bad)
            .filter_map(|branch| {
                let (a, b) = fork.branch_pair(branch)?;
                Some(view! {
                    <button type="button" class="coach-more path-try" aria-label=format!("Try: {} = {}", words.the(a), words.the(b))
                        on:click=move |_| suppose(branch)>"Try: " {equation(families, a, b)}</button>
                })
            })
            .collect_view()
            .into_any(),
        PathStage::Dead(_) | PathStage::Loose => {
            view! { <button type="button" class="coach-more" on:click=discard>"Discard"</button> }.into_any()
        }
        PathStage::Cross => view! {
            <button type="button" class="coach-more" on:click=cross>{format!("Cross out {}", words.the(gone))}</button>
        }
        .into_any(),
        PathStage::Follow(_) | PathStage::Finish(_) if !show.get() => {
            view! { <button type="button" on:click=move |_| show.set(true)>"Show me"</button> }.into_any()
        }
        PathStage::Done => view! {
            <button type="button" id="drill-next" class="coach-more" on:click=move |_| at.update(|i| *i += 1)>"Next"</button>
        }
        .into_any(),
        _ => ().into_any(),
    }
    };
    view! {
        <section class="coach" data-variant="B" aria-label="Lesson">
            <h2>{title}</h2>
            <div class="path-clues">{cards()}</div>
            <div class="coach-text">{task}</div>
        </section>
        <Board categories=rows positions=4 view families clue_table
            highlight branches
            clue_pop=RwSignal::new(None) popover_open=RwSignal::new(false)
            failed=RwSignal::new(None) undone=RwSignal::new(Vec::new()) trial_base=base
            on_action=Callback::new(act)
            on_announce=Callback::new(|_: String| ())
            on_show=Callback::new(move |(msg, _): (String, bool)| said.set(Some((false, msg))))
            i18n />
        <div class="drill-foot">
            <p class="coach-said" role="status" data-good=move || said.get().map(|s| bool_attr(s.0))>{move || said.get().map(|s| s.1)}</p>
            <div class="coach-actions">{buttons}</div>
        </div>
    }
    .into_any()
}
