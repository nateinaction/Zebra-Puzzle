//! PROTOTYPE for #179, not for merging. Three ways to teach a new player to
//! use clues, switchable with `?tutorial=`:
//!
//! - `A` Guided first puzzle: one real small board; the coach leads every step
//!   and says less each time a kind of clue comes back.
//! - `B` Clue drills: one clue and one tiny board at a time, three rounds each.
//! - `C` Coach in normal play: an ordinary puzzle; help comes only for the clue
//!   the player taps, or when they ask.
//!
//! English only. Every judgement comes from the clues and the board as shown,
//! never from the solution.
#![allow(
    missing_docs,
    clippy::pedantic,
    reason = "throwaway prototype, never merged"
)]

use leptos::prelude::*;
use zebra_core::clue::Clue;
use zebra_core::grid::{Board as Size, Tile};
use zebra_core::play::{Action, CellContent, CellId, Failure, Status, View};
use zebra_core::puzzle::Puzzle;
use zebra_core::session::Session;
use zebra_core::tiles::Family;
use zebra_core::tutorial_prototype::{example, places, targets, Target};

use crate::board::Board;
use crate::clues::{self, BranchesOut, Kind};
use crate::config::Config;
use crate::dom::focus_soon;
use crate::i18n::I18n;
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
/// the three kinds of clue one at a time and comes back to each.
pub fn guided() -> Option<(Config, Puzzle)> {
    let left_of = |left, right| Clue::Directional { left, right };
    let either = |tile, first, second| Clue::Either {
        tile,
        first,
        second,
    };
    let clues = vec![
        Clue::Vertical(t(0, 0), t(1, 3)),
        either(t(1, 0), t(2, 1), t(2, 3)),
        Clue::Vertical(t(0, 2), t(1, 1)),
        left_of(t(1, 0), t(2, 3)),
        either(t(0, 2), t(2, 0), t(2, 1)),
        left_of(t(0, 0), t(2, 1)),
        left_of(t(1, 1), t(2, 2)),
        Clue::Vertical(t(1, 2), t(2, 3)),
        left_of(t(2, 1), t(0, 1)),
    ];
    let solution = [vec![2, 0, 3, 1], vec![1, 3, 0, 2], vec![0, 2, 1, 3]];
    let puzzle = Puzzle::new(Size::new(3, 4).ok()?, clues, &solution).ok()?;
    let config = Config {
        version: zebra_core::params::GENERATOR_VERSION,
        categories: 3,
        positions: 4,
        open: 0,
        failure: Failure::WarningOnly,
        seed: [0xA1; 32],
    };
    Some((config, puzzle))
}

/// The strip that switches between the variants. Not part of the design.
#[component]
pub fn Switcher(now: Variant) -> impl IntoView {
    let link = move |v: Variant, key: &'static str, name: &'static str| {
        view! {
            <a href=format!("?tutorial={key}") aria-current=(v == now).then_some("page")>
                <b>{key}</b><span class="proto-name">{name}</span>
            </a>
        }
    };
    view! {
        <nav class="proto-bar" aria-label="Prototype variants">
            <span class="proto-tag">"PROTOTYPE"</span>
            {link(Variant::Guided, "A", "Guided puzzle")}
            {link(Variant::Drills, "B", "Clue drills")}
            {link(Variant::InPlay, "C", "Coach in play")}
        </nav>
    }
}

// ------------------------------------------------------- shared with the game

/// What the coach shares with the board and the game around it.
#[derive(Clone, Copy)]
pub struct Coach {
    /// Candidates to fade, as the clue being shown rules them out.
    pub faded: RwSignal<Vec<Target>>,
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
            faded: RwSignal::new(Vec::new()),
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
            Clue::Between { .. } => {
                format!("If {me} were in {at}, the other two would not fit around it.")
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
        Kind::Between => "The middle tile can never be at an end.",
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

const HOW_TO_HIDE: &str = "Hide the faded tiles: tap one, then Hide.";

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
}

impl InGame {
    fn words(self) -> Words {
        Words {
            i18n: self.i18n,
            families: self.families,
        }
    }
    fn clue(self, index: usize) -> Option<Clue> {
        self.view.with(|v| v.clues.get(index).map(|c| c.clue))
    }
    fn found(self, index: usize) -> Vec<Target> {
        self.view
            .with(|v| v.clues.get(index).map(|c| targets(v, &c.clue)))
            .unwrap_or_default()
    }
    /// The first clue, other than an open one, that rules something out.
    fn next(self) -> Option<usize> {
        self.view.with(|v| {
            v.clues
                .iter()
                .find(|c| !matches!(c.clue, Clue::Open { .. }) && !targets(v, &c.clue).is_empty())
                .map(|c| c.index)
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
fn verdict(words: Words, saw: &Saw, current: Option<usize>) -> Option<(bool, String)> {
    let clues: Vec<Clue> = saw.before.clues.iter().map(|c| c.clue).collect();
    let proved = proof(&saw.before, &clues, saw.action).and_then(|i| clues.get(i));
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

/// Variant A: always there, always knows the next step, says less each time.
#[component]
fn GuidedCoach(game: InGame) -> impl IntoView {
    let words = game.words();
    let current = RwSignal::new(untrack(|| game.next()));
    let help = RwSignal::new(Help::Show);
    let practised = RwSignal::new(Vec::<Kind>::new());
    let times = move |kind: Kind| practised.with(|p| p.iter().filter(|&&k| k == kind).count());
    let kind_now = move || {
        current
            .get()
            .and_then(|i| game.clue(i))
            .map(|c| Kind::of(&c))
    };

    // Stay on a clue until it has nothing more to give, then move on.
    Effect::new(move |_| {
        game.view.track();
        let now = current.get_untracked();
        if now.is_some_and(|i| !game.found(i).is_empty()) {
            return;
        }
        if let Some(clue) = now.and_then(|i| untrack(|| game.clue(i))) {
            practised.update(|p| p.push(Kind::of(&clue)));
        }
        let next = game.next();
        current.set(next);
        if let Some(clue) = next.and_then(|i| untrack(|| game.clue(i))) {
            help.set(match untrack(|| times(Kind::of(&clue))) {
                0 => Help::Show,
                1 => Help::Which,
                _ => Help::Alone,
            });
            if help.get_untracked() == Help::Alone {
                game.highlight.set(None);
            }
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
            .faded
            .set(lit.map(|i| game.found(i)).unwrap_or_default());
    });
    let said = Memo::new(move |_| {
        game.coach.saw.with(|s| {
            s.as_ref()
                .and_then(|s| verdict(words, s, current.get_untracked()))
        })
    });
    let heading = move || match (kind_now(), help.get()) {
        (None, _) => String::new(),
        (Some(k), Help::Show) if times(k) == 0 => format!("New kind of clue: {}", kind_name(k)),
        (Some(k), Help::Show) => format!("Here's how: {}", kind_name(k)),
        (Some(k), Help::Which) => format!("{} again. What does it rule out?", kind_name(k)),
        (Some(_), Help::Alone) => "Your turn. Which clue rules something out now?".to_string(),
    };
    let body = move || {
        let i = current.get()?;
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
    let more = move || match help.get() {
        Help::Alone => Some(("Which clue?", Help::Which)),
        Help::Which => Some(("Show me", Help::Show)),
        Help::Show => None,
    };
    view! {
        <Show when=move || game.view.with(|v| v.status == Status::InProgress)
            fallback=|| view! {
                <section class="coach"><h2>"You solved it."</h2>
                <p>"Every hide came from a clue, never from a guess. That's the whole game."</p></section>
            }>
            <section class="coach" data-variant="A" aria-label="Coach">
                <h2>{heading}</h2>
                <div class="coach-body">{body}</div>
                <p class="coach-said" role="status" data-good=move || said.get().map(|s| bool_attr(s.0))>
                    {move || said.get().map(|s| s.1)}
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
            .faded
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

#[derive(Clone)]
struct Drill {
    clue: Clue,
    /// A tile placed from the start.
    given: Option<(Tile, u8)>,
    /// Tiles already out, with their positions.
    out: Vec<(Tile, u8)>,
    solution: [Vec<u8>; 2],
}

const DOG: Tile = t(0, 0);
const APPLE: Tile = t(1, 0);
const BANANA: Tile = t(1, 1);
const ROUNDS: usize = 3;

fn drills() -> Vec<Drill> {
    let order = Clue::Directional {
        left: APPLE,
        right: DOG,
    };
    let same = Clue::Vertical(DOG, APPLE);
    let either = Clue::Either {
        tile: DOG,
        first: APPLE,
        second: BANANA,
    };
    let drill = |clue, given, out: &[(Tile, u8)], animals: [u8; 4], fruit: [u8; 4]| Drill {
        clue,
        given,
        out: out.to_vec(),
        solution: [animals.to_vec(), fruit.to_vec()],
    };
    vec![
        drill(order, None, &[], [1, 2, 0, 3], [1, 0, 2, 3]),
        drill(order, None, &[(DOG, 3)], [1, 2, 0, 3], [1, 0, 2, 3]),
        drill(
            order,
            None,
            &[(APPLE, 0), (APPLE, 1)],
            [1, 2, 3, 0],
            [1, 2, 0, 3],
        ),
        drill(same, Some((DOG, 1)), &[], [1, 0, 2, 3], [1, 0, 2, 3]),
        drill(
            same,
            None,
            &[(DOG, 0), (DOG, 3)],
            [1, 0, 2, 3],
            [1, 0, 2, 3],
        ),
        drill(
            same,
            None,
            &[(DOG, 0), (APPLE, 2)],
            [1, 0, 2, 3],
            [1, 0, 2, 3],
        ),
        drill(
            either,
            None,
            &[(APPLE, 0), (BANANA, 0)],
            [1, 0, 2, 3],
            [2, 0, 3, 1],
        ),
        drill(either, Some((DOG, 1)), &[], [1, 0, 2, 3], [2, 0, 3, 1]),
        drill(
            either,
            Some((DOG, 2)),
            &[(APPLE, 2)],
            [1, 2, 0, 3],
            [0, 2, 1, 3],
        ),
    ]
}

fn start(drill: &Drill) -> Option<Session> {
    let mut clues = vec![drill.clue];
    clues.extend(
        drill
            .given
            .map(|(tile, position)| Clue::Open { tile, position }),
    );
    let puzzle = Puzzle::new(Size::new(2, 4).ok()?, clues, &drill.solution).ok()?;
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

/// Variant B: one clue, one tiny board, one thing to do.
#[component]
pub fn Drills(i18n: I18n) -> impl IntoView {
    let coach = expect_context::<Coach>();
    let families = StoredValue::new(crate::teach_view::example_families());
    let all = StoredValue::new(drills());
    let count = all.with_value(Vec::len);
    let at = RwSignal::new(0usize);
    let chapter = |i: usize| {
        [Kind::Directional, Kind::Vertical, Kind::Either]
            .get(i / ROUNDS)
            .map_or("", |&k| kind_name(k))
    };
    let steps = move || {
        (0..count)
            .step_by(ROUNDS)
            .map(|first| {
                let dots = (first..first + ROUNDS)
                    .map(|i| {
                        let state = move || match at.get() {
                            now if i < now => "done",
                            now if i == now => "now",
                            _ => "later",
                        };
                        view! {
                            <button type="button" class="drill-dot" data-state=state
                                aria-label=format!("{} round {}", chapter(i), i % ROUNDS + 1)
                                on:click=move |_| at.set(i)></button>
                        }
                    })
                    .collect_view();
                view! { <li><span>{chapter(first)}</span><span class="drill-dots">{dots}</span></li> }
            })
            .collect_view()
    };
    view! {
        <main class="drills">
            <ol class="drill-steps">{steps()}</ol>
            <For each=move || [at.get()] key=|i| *i children=move |i| {
                match all.with_value(|a| a.get(i).cloned()) {
                    Some(drill) => view! { <Round drill round=i % ROUNDS at coach families i18n /> }.into_any(),
                    None => view! {
                        <section class="coach">
                            <h2>"You know three kinds of clue."</h2>
                            <p>"In a real puzzle several clues work together: what one rules out gives the next one something to do."</p>
                            <p><a class="coach-link" href="?tutorial=A">"Use them on a small puzzle"</a></p>
                        </section>
                    }
                    .into_any(),
                }
            } />
        </main>
    }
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
    let Some(session) = start(&drill) else {
        return view! { <p role="alert">"This drill is broken."</p> }.into_any();
    };
    let clue = drill.clue;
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
            .faded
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
        let filled = step.forced.iter().find_map(|f| match f.action {
            Action::Choose { cell, tile } => Some(format!(
                "Only one choice was left for {}, so the game filled it in.",
                words.the(Target { cell, tile }.as_tile())
            )),
            _ => None,
        });
        said.set(step.applied().then(|| {
            let parts: Vec<String> = why.into_iter().chain(filled).map(|s| capital(&s)).collect();
            (true, parts.join(" "))
        }));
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
