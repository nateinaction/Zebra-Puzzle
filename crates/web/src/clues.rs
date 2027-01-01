//! The clue panel: clues grouped under a heading for their kind, drawn as
//! pictures with a tint per kind and arrows, or shown as words. The sentence
//! is always the accessible name. Tapping a clue lights its tiles on the board
//! and opens a popup to cross it out; its Close button and moving on to
//! the board leave them lit, while Escape and a click on nothing put them out.
//!
//! Decision (recorded for ADRs 0001 and 0002): the default view is pictures,
//! with the sentence one setting away and always available to assistive
//! technology. No clue is arrow-only: the group heading names the kind, the
//! sentence names the clue, and the arrows are never the sole carrier of
//! meaning.

use leptos::either::EitherOf6;
use leptos::ev;
use leptos::prelude::*;
use zebra_core::clue::{Branch, Clue};
use zebra_core::grid::Tile;
use zebra_core::tiles::Family;

use crate::art::tile_art;
use crate::branch_trial::{equation, BranchOf};
use crate::dom::{close_on_tab_focusout, focus_soon, schedule_tab_exit};
use crate::dom_ids::{self, IdScope};
use crate::i18n::I18n;
use crate::teach::Topic;
use crate::teach_view::order_note;
use crate::ui::{bool_attr, boxed_ev, boxed_fn, say_text};
use zebra_text::Arg;

/// The six kinds of clue, in the order the panel groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Adjacent positions.
    Near,
    /// Somewhere to the left.
    Directional,
    /// Same position.
    Vertical,
    /// Same position as either of two tiles.
    Either,
    /// Directly between two tiles.
    Between,
    /// A revealed position.
    Open,
}

/// Whether a kind is listed in the panel. An open clue only repeats a cell the
/// board already shows solved from the start, so it adds nothing to read.
#[must_use]
pub const fn listed(kind: Kind) -> bool {
    !matches!(kind, Kind::Open)
}

/// The panel's group order.
pub const ORDER: [Kind; 6] = [
    Kind::Open,
    Kind::Near,
    Kind::Directional,
    Kind::Vertical,
    Kind::Either,
    Kind::Between,
];

impl Kind {
    /// The kind of a clue.
    #[must_use]
    pub const fn of(clue: &Clue) -> Self {
        match clue {
            Clue::Near(..) => Self::Near,
            Clue::Directional { .. } => Self::Directional,
            Clue::Vertical(..) => Self::Vertical,
            Clue::Either { .. } => Self::Either,
            Clue::Between { .. } => Self::Between,
            Clue::Open { .. } => Self::Open,
        }
    }

    /// The `data-kind` value the styles key on.
    #[must_use]
    pub const fn attr(self) -> &'static str {
        match self {
            Self::Near => "near",
            Self::Directional => "directional",
            Self::Vertical => "vertical",
            Self::Either => "either",
            Self::Between => "between",
            Self::Open => "open",
        }
    }

    /// The help topic that explains this kind.
    #[must_use]
    pub const fn topic(self) -> Topic {
        match self {
            Self::Near => Topic::Near,
            Self::Directional => Topic::Directional,
            Self::Vertical => Topic::Vertical,
            Self::Either => Topic::Either,
            Self::Between => Topic::Between,
            Self::Open => Topic::Open,
        }
    }

    /// The message id of the kind's name.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Near => "clue-kind-near",
            Self::Directional => "clue-kind-directional",
            Self::Vertical => "clue-kind-vertical",
            Self::Either => "clue-kind-either",
            Self::Between => "clue-kind-between",
            Self::Open => "clue-kind-open",
        }
    }
}

/// Pictures or words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Tiles joined by arrows.
    Pictures,
    /// The sentence.
    Words,
}

/// The border a highlighted clue puts on one of its tiles, on the clue and on
/// the board, so its tiles can be told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The first of two matching tiles.
    Solid,
    /// The second of two matching tiles.
    Double,
    /// The tile the other two relate to: the one an Either clue places, or the
    /// middle of a Between clue.
    Corners,
    /// The left tile of a Directional clue, the upper one on a turned board:
    /// solid, with a point on that side.
    Before,
    /// The right tile of a Directional clue, the lower one on a turned board:
    /// double, with a point on that side.
    After,
}

impl Mark {
    /// The border `clue` puts on `tile`, or `None` if it does not mention it.
    #[must_use]
    pub fn of(clue: &Clue, tile: Tile) -> Option<Self> {
        let (centre, first, second) = match *clue {
            Clue::Directional { left, right } => {
                return if tile == left {
                    Some(Self::Before)
                } else {
                    (tile == right).then_some(Self::After)
                };
            }
            Clue::Near(a, b) | Clue::Vertical(a, b) => (None, a, Some(b)),
            Clue::Either {
                tile,
                first,
                second,
            } => (Some(tile), first, Some(second)),
            Clue::Between { middle, a, b } => (Some(middle), a, Some(b)),
            Clue::Open { tile, .. } => (None, tile, None),
        };
        if centre == Some(tile) {
            Some(Self::Corners)
        } else if first == tile {
            Some(Self::Solid)
        } else {
            (second == Some(tile)).then_some(Self::Double)
        }
    }

    /// The border `clue` puts on `tile` while its branch `out` is crossed out:
    /// none on that branch, and the same as before on the others.
    #[must_use]
    pub fn with_out(clue: &Clue, out: Option<Branch>, tile: Tile) -> Option<Self> {
        let crossed = out.and_then(|branch| clue.branch(branch)) == Some(tile);
        if crossed {
            None
        } else {
            Self::of(clue, tile)
        }
    }

    /// The `data-mark` value the styles key on.
    #[must_use]
    pub const fn attr(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Double => "double",
            Self::Corners => "corners",
            Self::Before => "before",
            Self::After => "after",
        }
    }

    /// The message that names an open candidate wearing this mark.
    #[must_use]
    pub const fn candidate_message(self) -> &'static str {
        match self {
            Self::Solid | Self::Double | Self::Corners => "candidate-in-clue",
            Self::Before => "candidate-before-in-clue",
            Self::After => "candidate-after-in-clue",
        }
    }

    /// The message that names a cell whose answer wears this mark.
    #[must_use]
    pub const fn cell_message(self) -> &'static str {
        match self {
            Self::Solid | Self::Double | Self::Corners => "cell-in-clue",
            Self::Before => "cell-before-in-clue",
            Self::After => "cell-after-in-clue",
        }
    }
}

/// One clue, ready to show.
#[derive(Clone, Copy)]
pub struct Item {
    /// Index in the puzzle's clue list.
    pub index: usize,
    /// Its kind.
    pub kind: Kind,
    /// The clue itself, used to draw its picture.
    pub clue: Clue,
    /// The sentence, in the language in force.
    pub sentence: Signal<String>,
}

/// Groups listed items by [`Kind`] in panel order, preserving puzzle order
/// within each group and omitting empty or unlisted groups.
#[must_use]
pub fn group_listed<T>(items: Vec<T>, kind_of: impl Fn(&T) -> Kind) -> Vec<(Kind, Vec<T>)> {
    let mut near = Vec::new();
    let mut directional = Vec::new();
    let mut vertical = Vec::new();
    let mut either = Vec::new();
    let mut between = Vec::new();
    for item in items {
        match kind_of(&item) {
            Kind::Near => near.push(item),
            Kind::Directional => directional.push(item),
            Kind::Vertical => vertical.push(item),
            Kind::Either => either.push(item),
            Kind::Between => between.push(item),
            Kind::Open => {}
        }
    }
    [
        (Kind::Near, near),
        (Kind::Directional, directional),
        (Kind::Vertical, vertical),
        (Kind::Either, either),
        (Kind::Between, between),
    ]
    .into_iter()
    .filter(|(_, group)| !group.is_empty())
    .collect()
}

/// An arrow, drawn with its head at the right unless `left`, and at both
/// ends if `both`.
#[must_use]
pub fn arrow(left: bool, both: bool, dashed: bool) -> impl IntoView {
    let dash = if dashed { "5 3" } else { "0" };
    let right_head = both || !left;
    let left_head = both || left;
    view! {
        <svg class="arrow" viewBox="0 0 40 16" aria-hidden="true">
            <line x1="6" y1="8" x2="34" y2="8" stroke-dasharray=dash />
            {right_head.then(|| view! { <polygon points="40,8 32,3 32,13" /> })}
            {left_head.then(|| view! { <polygon points="0,8 8,3 8,13" /> })}
        </svg>
        // The clue dock turns a card's arrow into this line when the card is
        // stretched, so the arrow can grow with it. Hidden otherwise.
        <span
            class="stretch-arrow"
            aria-hidden="true"
            data-dashed=bool_attr(dashed)
            data-start=bool_attr(left_head)
            data-end=bool_attr(right_head)
        ></span>
    }
}

/// The picture for a clue: tiles joined by arrows, drawn from `families`.
#[must_use]
pub fn picture(clue: &Clue, families: StoredValue<Vec<Family>>) -> AnyView {
    let boxed = |t: Tile| {
        let mark = Mark::of(clue, t).map(Mark::attr);
        view! { <span class="tile" data-mark=mark>{tile_art(families, t)}</span> }
    };
    match *clue {
        Clue::Near(a, b) => EitherOf6::A(view! {
            <span class="picture">{boxed(a)}{arrow(false, true, false)}{boxed(b)}</span>
        }),
        Clue::Directional { left, right } => EitherOf6::B(view! {
            <span class="picture">{boxed(left)}{arrow(false, false, true)}{boxed(right)}</span>
        }),
        Clue::Vertical(a, b) => EitherOf6::C(view! {
            <span class="picture stack">{boxed(a)}<span class="tag">"="</span>{boxed(b)}</span>
        }),
        Clue::Either { first, second, .. } => EitherOf6::D(picture_of_fork(
            *clue,
            families,
            boxed(first),
            boxed(second),
        )),
        Clue::Between { middle, a, b } => EitherOf6::E(view! {
            <span class="picture">
                {boxed(a)}{arrow(false, false, false)}{boxed(middle)}
                {arrow(true, false, false)}{boxed(b)}
            </span>
        }),
        Clue::Open { tile, position } => EitherOf6::F(view! {
            <span class="picture">{boxed(tile)}<span class="tag">{format!("#{}", position + 1)}</span></span>
        }),
    }
    .into_any()
}

/// The branches crossed out, one entry per clue.
pub type BranchesOut = Vec<Option<Branch>>;

/// The branches of Either clues, and what a card needs to cross them out and try them.
#[derive(Clone, Copy)]
pub struct Branches {
    /// Which branch of each clue is crossed out.
    pub out: RwSignal<BranchesOut>,
    /// The same when the path being tried started, if any.
    pub before: Signal<Option<BranchesOut>>,
    /// Crosses out a branch of an Either clue, or brings it back.
    pub on_cross: Callback<BranchOf>,
    /// The branch being tried on a path, if any.
    pub tried: Signal<Option<BranchOf>>,
    /// Whether the puzzle is still being played, so a path can be tried.
    pub in_progress: Signal<bool>,
    /// Tries a branch on a path.
    pub on_try: Callback<BranchOf>,
}

/// The picture of an Either clue, which reads as a same-position clue once a
/// branch is crossed out. As on the board, a right-click on a branch crosses
/// it out, or brings it back.
fn either_picture(index: usize, clue: Clue, shared: Shared) -> AnyView {
    let families = shared.families;
    let cross = move |branch: Branch| {
        boxed_ev(Box::new(move |ev: web_sys::MouseEvent| {
            ev.prevent_default();
            ev.stop_propagation();
            shared.branches.on_cross.run(BranchOf {
                clue: index,
                branch,
            });
        }))
    };
    let branch = move |branch: Branch| {
        let tile = clue.branch(branch)?;
        let mark = Mark::of(&clue, tile).map(Mark::attr);
        Some(view! {
            <span class="tile" data-mark=mark on:contextmenu=cross(branch)>{tile_art(families, tile)}</span>
        })
    };
    let out = Memo::new(move |_| branch_at(shared.branches, index));
    (move || {
        let Some(gone) = out.get() else {
            return picture_of_fork(
                clue,
                families,
                branch(Branch::First),
                branch(Branch::Second),
            );
        };
        let (kept, was) = match gone {
            Branch::First => (Branch::Second, "first"),
            Branch::Second => (Branch::First, "second"),
        };
        let lost = clue
            .branch(gone)
            .map(|t| view! { <span class="tile">{tile_art(families, t)}</span> });
        view! {
            <span class="picture either one-left">
                {fixed_tile(clue, families)}
                <span class="tag">"="</span>
                {branch(kept)}
                <span class="gone" data-was=was on:contextmenu=cross(gone)>{lost}</span>
            </span>
        }
        .into_any()
    })
    .into_any()
}

/// The picture of the clue at `index` as it now stands, for its card and its popup.
fn card_picture(index: usize, clue: Clue, shared: Shared) -> AnyView {
    if matches!(clue, Clue::Either { .. }) {
        either_picture(index, clue, shared)
    } else {
        picture(&clue, shared.families)
    }
}

/// The tile an Either clue places.
fn fixed_tile(clue: Clue, families: StoredValue<Vec<Family>>) -> Option<impl IntoView> {
    let Clue::Either { tile, .. } = clue else {
        return None;
    };
    let mark = Mark::of(&clue, tile).map(Mark::attr);
    Some(view! { <span class="tile" data-mark=mark>{tile_art(families, tile)}</span> })
}

/// An Either clue with both branches: its tile, a fork, and the two branches.
fn picture_of_fork(
    clue: Clue,
    families: StoredValue<Vec<Family>>,
    first: impl IntoView,
    second: impl IntoView,
) -> AnyView {
    view! {
        <span class="picture either">
            {fixed_tile(clue, families)}
            <svg class="fork" viewBox="0 0 28 36" aria-hidden="true">
                <path d="M1 14.5H9M1 21.5H9M13 18H19M27 7H19V29H27" />
            </svg>
            <span class="either-pair">{first}{second}</span>
        </span>
    }
    .into_any()
}

/// The branch of the clue at `index` that is crossed out, if any.
fn branch_at(branches: Branches, index: usize) -> Option<Branch> {
    branches.out.with(|b| b.get(index).copied().flatten())
}

/// Whether the clue at `index` had its crossed-out branch changed while trying
/// a path: it differs from `before`, the branches from when the path started.
#[must_use]
pub fn branch_changed_on_path(
    index: usize,
    branches: &[Option<Branch>],
    before: Option<&[Option<Branch>]>,
) -> bool {
    before.is_some_and(|b| b.get(index) != branches.get(index))
}

/// Whether the clue at `index` was crossed out while trying a path: it is now,
/// and was not in `before`, the marks from when the path started.
#[must_use]
pub fn hidden_on_path(index: usize, marks: &[bool], before: Option<&[bool]>) -> bool {
    marks.get(index) == Some(&true) && before.is_some_and(|b| b.get(index) != Some(&true))
}

/// The groups and cards.
///
/// `used` is shared with the clue dock so crossed-out clues can be filtered
/// and restored on undo.
#[component]
#[allow(
    clippy::must_use_candidate,
    clippy::needless_pass_by_value,
    reason = "component props are taken by value, and the macro generates this signature"
)]
pub fn Panel(
    /// The clues, ready to show.
    items: Vec<Item>,
    /// Tile families drawn for each category.
    families: StoredValue<Vec<Family>>,
    /// Pictures or words, from the settings.
    mode: Signal<Mode>,
    /// Which clues the player has crossed out.
    used: RwSignal<Vec<bool>>,
    /// Which clues were crossed out when the path being tried started, if any.
    marks_before: Signal<Option<Vec<bool>>>,
    /// The clue whose tiles are lit on the board.
    highlight: RwSignal<Option<usize>>,
    /// The clue whose popup is open, shared so the board can close it.
    popup: RwSignal<Option<usize>>,
    /// The clue the latest undo changed, if it changed one.
    undone: Signal<Option<usize>>,
    /// Hides a clue, or shows it again.
    on_toggle: Callback<usize>,
    /// The branches of Either clues, and crossing them out.
    branches: Branches,
    /// A tile's name, in the language in force.
    name: Callback<Tile, String>,
    /// Interface text and language.
    i18n: I18n,
    /// The open explanation, shared across the page.
    open: RwSignal<Option<Topic>>,
) -> impl IntoView {
    // The page decides whether the same click puts the highlight out.
    let on_doc_click = window_event_listener(ev::click, move |_| {
        if popup.try_get_untracked().flatten().is_some() {
            let _ = popup.try_set(None);
        }
    });
    on_cleanup(move || on_doc_click.remove());
    let scope = use_context::<IdScope>().unwrap_or(IdScope::MAIN);
    let shared = Shared {
        scope,
        families,
        branches,
        name,
        used,
        marks_before,
        highlight,
        popup,
        undone,
        on_toggle,
        open,
    };
    let by_kind = group_listed(items, |item| item.kind);
    by_kind
        .into_iter()
        .map(|(kind, group)| {
            let cards = group
                .into_iter()
                .map(|item| card(item, mode, shared, i18n))
                .collect_view();
            view! {
                <section class="clue-group">
                    <h3>{say_text(i18n, kind.message())}</h3>
                    <ul>{cards}</ul>
                </section>
            }
        })
        .collect_view()
}

/// Stops lighting the clue at `index`, if it is the one lit.
fn unlight(highlight: RwSignal<Option<usize>>, index: usize) {
    if highlight.try_get_untracked().flatten() == Some(index) {
        let _ = highlight.try_set(None);
    }
}

/// Closes the popup of the clue at `index` and gives its card the focus back.
fn close_popup(scope: IdScope, popup: RwSignal<Option<usize>>, index: usize) {
    popup.set(None);
    focus_soon(scope.clue_button_id(index));
}

/// What the cards share with the rest of the page.
#[derive(Clone, Copy)]
struct Shared {
    /// DOM id prefix scoping clue ids to the active screen.
    scope: IdScope,
    /// Tile families drawn for each category.
    families: StoredValue<Vec<Family>>,
    /// The branches of Either clues, and crossing them out.
    branches: Branches,
    /// A tile's name.
    name: Callback<Tile, String>,
    /// Which clues the player has crossed out.
    used: RwSignal<Vec<bool>>,
    /// Which clues were crossed out when the path being tried started, if any.
    marks_before: Signal<Option<Vec<bool>>>,
    /// The clue whose tiles are lit on the board.
    highlight: RwSignal<Option<usize>>,
    /// The clue whose popup is open.
    popup: RwSignal<Option<usize>>,
    /// The clue the latest undo changed.
    undone: Signal<Option<usize>>,
    /// Hides a clue, or shows it again.
    on_toggle: Callback<usize>,
    /// The open explanation.
    open: RwSignal<Option<Topic>>,
}

fn card(item: Item, mode: Signal<Mode>, shared: Shared, i18n: I18n) -> impl IntoView {
    let Shared {
        scope,
        used,
        marks_before,
        highlight,
        popup,
        undone,
        branches,
        ..
    } = shared;
    let Item {
        index,
        kind,
        clue,
        sentence,
    } = item;
    let clue_picture = card_picture(index, clue, shared);
    let branch_out = move || branch_at(branches, index).is_some();
    let branch_tried = move || {
        branches.out.with(|b| {
            branches
                .before
                .with(|before| branch_changed_on_path(index, b, before.as_deref()))
        })
    };
    let is_used = move || used.with(|u| u.get(index).copied().unwrap_or(false));
    let is_tried = move || {
        used.with(|marks| {
            marks_before.with(|before| hidden_on_path(index, marks, before.as_deref()))
        })
    };
    let is_lit = move || highlight.get() == Some(index);
    let is_open = move || popup.get() == Some(index);
    view! {
        <li
            class="clue"
            id=scope.clue_id(index)
            data-kind=kind.attr()
            data-used=boxed_fn(Box::new(move || bool_attr(is_used())))
            data-trial=boxed_fn(Box::new(move || bool_attr(is_tried())))
            data-branch-out=boxed_fn(Box::new(move || bool_attr(branch_out())))
            data-branch-trial=boxed_fn(Box::new(move || bool_attr(branch_tried())))
            data-lit=boxed_fn(Box::new(move || bool_attr(is_lit())))
            data-undone=boxed_fn(Box::new(move || bool_attr(undone.get() == Some(index))))
            // Escape closes the popup from the card or from inside the popup.
            on:keydown=boxed_ev(Box::new(move |ev: web_sys::KeyboardEvent| {
                if ev.key() == "Escape" && is_open() {
                    ev.stop_propagation();
                    unlight(highlight, index);
                    close_popup(scope, popup, index);
                }
            }))
        >
            <button
                type="button"
                class="clue-btn"
                id=scope.clue_button_id(index)
                aria-haspopup="dialog"
                aria-expanded=boxed_fn(Box::new(move || bool_attr(is_open())))
                on:click=boxed_ev(Box::new(move |ev: web_sys::MouseEvent| {
                    ev.stop_propagation();
                    if is_open() {
                        popup.set(None);
                        unlight(highlight, index);
                    } else {
                        popup.set(Some(index));
                        if !untrack(is_used) {
                            highlight.set(Some(index));
                        }
                        crate::dom::keep_clue_popover_in_view(scope);
                        focus_soon(scope.id(dom_ids::CLUE_POP_PRIMARY));
                    }
                }))
            >
                <span class="picture-wrap" hidden=boxed_fn(Box::new(move || mode.get() != Mode::Pictures))>
                    <span role="img" aria-label=boxed_fn(Box::new(move || sentence.get()))>{clue_picture}</span>
                </span>
                <span class="words" hidden=boxed_fn(Box::new(move || mode.get() != Mode::Words))>{boxed_fn(Box::new(move || sentence.get()))}</span>
            </button>
            <span class="visually-hidden" hidden=boxed_fn(Box::new(move || !is_used()))>
                {boxed_fn(Box::new(move || {
                    i18n.say(if is_tried() { "clue-trial-used" } else { "clue-used" }, &[])
                }))}
            </span>
            <span class="visually-hidden" hidden=boxed_fn(Box::new(move || !is_lit()))>
                {say_text(i18n, "clue-lit")}
            </span>
            <Show when=boxed_fn(Box::new(is_open))>
                {move || card_popover(index, clue, sentence, shared, i18n)}
            </Show>
        </li>
    }
}

/// The button that tries a branch on a path: `Try: A = B`.
fn try_button(
    of: BranchOf,
    clue: Clue,
    shared: Shared,
    close: impl Fn() + Copy + Send + Sync + 'static,
    i18n: I18n,
) -> impl IntoView {
    let BranchOf {
        clue: index,
        branch,
    } = of;
    let (tile, other) = clue.branch_pair(branch)?;
    let branches = shared.branches;
    let is_tried = move || branches.tried.get() == Some(of);
    // A hidden clue is out of play, and is not highlighted either.
    let is_used = move || shared.used.with(|u| u.get(index).copied().unwrap_or(false));
    let can_try = move || {
        branches.in_progress.get() && !is_used() && branch_at(branches, index) != Some(branch)
    };
    let label = move || {
        let (a, b) = (shared.name.run(tile), shared.name.run(other));
        i18n.say(
            if is_tried() {
                "branch-trying-label"
            } else {
                "branch-try-label"
            },
            &[("a", Arg::from(&a)), ("b", Arg::from(&b))],
        )
    };
    Some(view! {
        <Show when=boxed_fn(Box::new(can_try))>
            <button
                type="button"
                class="branch-try"
                aria-label=boxed_fn(Box::new(label))
                aria-current=boxed_fn(Box::new(move || bool_attr(is_tried())))
                on:click=boxed_ev(Box::new(move |_| {
                    close();
                    branches.on_try.run(of);
                }))
            >
                <span>{boxed_fn(Box::new(move || i18n.say(if is_tried() { "branch-trying" } else { "branch-try" }, &[])))}</span>
                {equation(shared.families, tile, other)}
            </button>
        </Show>
    })
}

/// The buttons for each branch of an Either clue; nothing for other clues.
fn branch_buttons(
    index: usize,
    clue: Clue,
    shared: Shared,
    close: impl Fn() + Copy + Send + Sync + 'static,
    i18n: I18n,
) -> impl IntoView {
    let button = move |branch: Branch| {
        let tile = clue.branch(branch)?;
        let is_out = move || branch_at(shared.branches, index) == Some(branch);
        let label = move || {
            let name = shared.name.run(tile);
            let id = if is_out() {
                "branch-restore-label"
            } else {
                "branch-cross-out-label"
            };
            i18n.say(id, &[("tile", Arg::from(&name))])
        };
        Some(view! {
            <button
                type="button"
                class="branch-cross"
                data-act=boxed_fn(Box::new(move || if is_out() { "show" } else { "hide" }))
                aria-label=boxed_fn(Box::new(label))
                on:click=boxed_ev(Box::new(move |_| {
                    shared.branches.on_cross.run(BranchOf { clue: index, branch });
                    close();
                }))
            >
                <span>{boxed_fn(Box::new(move || i18n.say(if is_out() { "branch-restore" } else { "branch-cross-out" }, &[])))}</span>
                <span class="branch-art" aria-hidden="true">{tile_art(shared.families, tile)}</span>
            </button>
        })
    };
    let either = matches!(clue, Clue::Either { .. });
    either.then(|| {
        view! {
            <div class="pop-branches">
                {[Branch::First, Branch::Second]
                    .map(|branch| view! {
                        <div class="pop-branch">
                            {try_button(BranchOf { clue: index, branch }, clue, shared, close, i18n)}
                            {button(branch)}
                        </div>
                    })
                    .collect_view()}
            </div>
        }
    })
}

fn card_popover(
    index: usize,
    clue: Clue,
    sentence: Signal<String>,
    shared: Shared,
    i18n: I18n,
) -> impl IntoView {
    let kind = Kind::of(&clue);
    let Shared {
        scope,
        used,
        popup,
        on_toggle,
        open,
        ..
    } = shared;
    let is_used = move || used.with(|u| u.get(index).copied().unwrap_or(false));
    let pop_tabbing = StoredValue::new(false);
    let close = move || close_popup(scope, popup, index);
    let explain = move |_| {
        popup.set(None);
        crate::dom::focus_back_to(scope.clue_button_id(index));
        open.set(Some(kind.topic()));
        focus_soon(dom_ids::EXPLAIN_CLOSE.to_string());
    };
    let cross_out = move |_| {
        on_toggle.run(index);
        close();
    };
    view! {
        <div
            role="dialog"
            class="popover"
            aria-label=boxed_fn(Box::new(move || sentence.get()))
            on:click=boxed_ev(Box::new(move |ev: web_sys::MouseEvent| ev.stop_propagation()))
            on:keydown=boxed_ev(Box::new(move |ev: web_sys::KeyboardEvent| {
                if ev.key() == "Tab" {
                    schedule_tab_exit(pop_tabbing, dom_ids::SEL_CLUE_POPOVER, move || {
                        let _ = popup.try_set(None);
                    });
                }
            }))
            on:focusout=boxed_ev(Box::new(move |ev: web_sys::FocusEvent| {
                close_on_tab_focusout(pop_tabbing, &ev, || {
                    let _ = popup.try_set(None);
                });
            }))
        >
            <div class="pop-head" data-kind=kind.attr()>
                // For when the popup covers the card. The dialog's label says the same.
                <span class="pop-picture" aria-hidden="true">{card_picture(index, clue, shared)}</span>
                <div class="pop-says">
                    <span class="pop-kind">
                        <span>{say_text(i18n, kind.message())}</span>
                        {order_note(kind.topic(), i18n)}
                    </span>
                    // The dialog is already labelled with this sentence.
                    <span class="pop-sentence" aria-hidden="true">{boxed_fn(Box::new(move || sentence.get()))}</span>
                </div>
            </div>
            <div class="pop-actions">
                <button
                    type="button"
                    id=scope.id(dom_ids::CLUE_POP_PRIMARY)
                    data-act=boxed_fn(Box::new(move || if is_used() { "show" } else { "hide" }))
                    on:click=boxed_ev(Box::new(cross_out))
                >
                    {boxed_fn(Box::new(move || i18n.say(if is_used() { "clue-uncross" } else { "clue-cross-out" }, &[])))}
                </button>
                <button type="button" class="pop-close" data-act="close" on:click=boxed_ev(Box::new(move |_| close()))>
                    {say_text(i18n, "action-close")}
                </button>
                <button type="button" class="explain" aria-label=say_text(i18n, "clue-explain") on:click=boxed_ev(Box::new(explain))>"?"</button>
            </div>
            {branch_buttons(index, clue, shared, close, i18n)}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::{branch_changed_on_path, group_listed, hidden_on_path, listed, Kind, Mark};
    use zebra_core::clue::{Branch, Clue};
    use zebra_core::grid::Tile;

    fn t(category: u8, index: u8) -> Tile {
        Tile { category, index }
    }

    #[test]
    fn a_crossed_out_branch_loses_its_border_and_the_rest_keep_theirs() {
        let (tile, first, second) = (t(0, 0), t(1, 0), t(1, 1));
        let clue = Clue::Either {
            tile,
            first,
            second,
        };
        let marks = |out| [tile, first, second].map(|x| Mark::with_out(&clue, out, x));
        let (corners, solid, double) = (Some(Mark::Corners), Some(Mark::Solid), Some(Mark::Double));
        assert_eq!(marks(None), [corners, solid, double]);
        assert_eq!(marks(Some(Branch::First)), [corners, None, double]);
        assert_eq!(marks(Some(Branch::Second)), [corners, solid, None]);
    }

    #[test]
    fn a_branch_counts_as_tried_only_if_it_changed_on_the_path() {
        let before = [None, Some(Branch::First), Some(Branch::First)];
        let now = [
            Some(Branch::First),
            Some(Branch::First),
            Some(Branch::Second),
        ];
        let tried = |i| branch_changed_on_path(i, &now, Some(&before));
        assert_eq!([tried(0), tried(1), tried(2)], [true, false, true]);
        assert!(!branch_changed_on_path(0, &now, None));
    }

    #[test]
    fn clues_group_by_kind_in_panel_order_and_keep_puzzle_order() {
        let clues = [
            Clue::Between {
                middle: t(0, 0),
                a: t(1, 0),
                b: t(1, 1),
            },
            Clue::Near(t(0, 0), t(1, 0)),
            Clue::Open {
                tile: t(0, 1),
                position: 0,
            },
            Clue::Near(t(0, 2), t(1, 2)),
        ];
        let indexed: Vec<(usize, Kind)> = clues
            .iter()
            .enumerate()
            .map(|(i, c)| (i, Kind::of(c)))
            .collect();
        assert_eq!(
            group_listed(indexed, |&(_, k)| k),
            vec![
                (Kind::Near, vec![(1, Kind::Near), (3, Kind::Near)]),
                (Kind::Between, vec![(0, Kind::Between)]),
            ]
        );
    }

    #[test]
    fn only_clues_crossed_out_since_the_path_started_are_hidden_on_it() {
        let before = [true, false, false];
        let now = [true, true, false];
        let tried = |i| hidden_on_path(i, &now, Some(&before));
        assert_eq!([0, 1, 2, 3].map(tried), [false, true, false, false]);
        assert!(!hidden_on_path(1, &now, None), "no path is being tried");
    }

    #[test]
    fn a_pair_of_tiles_is_marked_solid_then_double() {
        let (a, b) = (t(0, 0), t(1, 2));
        for clue in [Clue::Near(a, b), Clue::Vertical(a, b)] {
            assert_eq!(Mark::of(&clue, a), Some(Mark::Solid));
            assert_eq!(Mark::of(&clue, b), Some(Mark::Double));
            assert_eq!(Mark::of(&clue, t(0, 2)), None);
        }
    }

    #[test]
    fn a_directional_clue_marks_which_tile_comes_first() {
        let (left, right) = (t(1, 2), t(0, 0));
        let clue = Clue::Directional { left, right };
        assert_eq!(Mark::of(&clue, left), Some(Mark::Before));
        assert_eq!(Mark::of(&clue, right), Some(Mark::After));
        assert_eq!(Mark::of(&clue, t(0, 2)), None);
        // Only these two say a side, so only they have wording of their own.
        assert_ne!(
            Mark::Before.candidate_message(),
            Mark::After.candidate_message()
        );
        assert_ne!(Mark::Before.cell_message(), Mark::After.cell_message());
        for plain in [Mark::Solid, Mark::Double, Mark::Corners] {
            assert_eq!(plain.candidate_message(), "candidate-in-clue");
            assert_eq!(plain.cell_message(), "cell-in-clue");
        }
    }

    #[test]
    fn corners_mark_the_tile_the_other_two_relate_to() {
        let (centre, a, b) = (t(0, 1), t(1, 0), t(1, 2));
        for clue in [
            Clue::Either {
                tile: centre,
                first: a,
                second: b,
            },
            Clue::Between {
                middle: centre,
                a,
                b,
            },
        ] {
            assert_eq!(Mark::of(&clue, centre), Some(Mark::Corners));
            assert_eq!(Mark::of(&clue, a), Some(Mark::Solid));
            assert_eq!(Mark::of(&clue, b), Some(Mark::Double));
            assert_eq!(Mark::of(&clue, t(1, 1)), None);
        }
    }

    #[test]
    fn an_open_clue_marks_its_only_tile() {
        let open = Clue::Open {
            tile: t(1, 1),
            position: 2,
        };
        assert_eq!(Mark::of(&open, t(1, 1)), Some(Mark::Solid));
        assert_eq!(Mark::of(&open, t(1, 2)), None);
    }

    #[test]
    fn open_clues_are_the_only_kind_left_out_of_the_panel() {
        assert!(!listed(Kind::Open));
        for kind in [
            Kind::Near,
            Kind::Directional,
            Kind::Vertical,
            Kind::Either,
            Kind::Between,
        ] {
            assert!(listed(kind));
        }
    }

    #[test]
    fn every_kind_has_distinct_attributes() {
        let kinds = [
            Kind::Near,
            Kind::Directional,
            Kind::Vertical,
            Kind::Either,
            Kind::Between,
            Kind::Open,
        ];
        for (i, a) in kinds.iter().enumerate() {
            for b in &kinds[i + 1..] {
                assert_ne!(a.attr(), b.attr());
                assert_ne!(a.message(), b.message());
            }
        }
    }
}
