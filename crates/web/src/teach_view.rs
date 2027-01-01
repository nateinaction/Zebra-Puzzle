//! Teaching in context: a "?" at each feature, the explanation it opens, the
//! "How to play" page, and one-time tips.
//!
//! Every explanation is one sentence plus a worked example, as a picture and
//! as text. The example's tiles are fixed, so it reads the same wherever it
//! is shown.

use leptos::either::EitherOf4;
use leptos::prelude::*;
use zebra_core::grid::Tile;
use zebra_core::tiles::{builtin_sets, Family, Name};
use zebra_data::PlayerData;
use zebra_text::Arg;

use crate::art::tile_art;
use crate::clues;
use crate::dom::{focus_back, focus_soon};
use crate::dom_ids;
use crate::i18n::I18n;
use crate::storage::{commit, Notice};
use crate::teach::{tip_visible, Topic, ALL, STRIP_POSITIONS, STRIP_ROWS};
use crate::toolbar::Screen;
use crate::ui::{bool_attr, boxed_ev, boxed_fn, say_text, ModalDialog, PageHeader};

/// The animals, fruit and food families the examples draw from.
pub(crate) fn example_families() -> Vec<Family> {
    let sets = builtin_sets();
    ["animals", "fruit", "food"]
        .iter()
        .filter_map(|id| {
            sets.iter()
                .flat_map(|s| s.families.iter())
                .find(|f| f.id == *id)
                .cloned()
        })
        .collect()
}

/// A small board with `tiles` on it and its positions numbered.
fn strip_view(
    tiles: &[(Tile, u8)],
    families: StoredValue<Vec<Family>>,
    label: impl Fn() -> String + Send + Sync + 'static,
) -> impl IntoView {
    let indices = (1..=STRIP_POSITIONS)
        .map(|n| view! { <span class="strip-index">{n}</span> })
        .collect_view();
    let rows = (0..STRIP_ROWS)
        .map(|r| {
            let cells = (0..STRIP_POSITIONS)
                .map(|c| {
                    let tile = tiles
                        .iter()
                        .find(|(t, p)| t.category == r && *p == c)
                        .map(|(t, _)| *t);
                    view! {
                        <span class="strip-cell" data-filled=bool_attr(tile.is_some())>
                            {tile.map(|t| tile_art(families, t))}
                        </span>
                    }
                })
                .collect_view();
            view! { <div class="strip-row">{cells}</div> }
        })
        .collect_view();
    view! {
        <div class="strip" role="img" aria-label=label>
            <div class="strip-row">{indices}</div>
            {rows}
        </div>
    }
}

/// The note saying whether the order the tiles are drawn in matters. A sign
/// in front of it, drawn by the styles, follows the board's orientation.
#[must_use]
pub fn order_note(topic: Topic, i18n: I18n) -> Option<impl IntoView> {
    topic.order().map(|order| {
        view! { <span class="order" data-order=order.attr()>{say_text(i18n, order.message())}</span> }
    })
}

/// A topic's title, sentence and worked example.
fn body(topic: Topic, i18n: I18n, heading_id: Option<&'static str>) -> impl IntoView {
    let families = StoredValue::new(example_families());
    let name = move |tile: Tile| -> Option<Name> {
        families.with_value(|f| {
            f.get(usize::from(tile.category))
                .and_then(|fam| fam.tiles.get(usize::from(tile.index)))
                .map(|d| d.names.get(i18n.language()).clone())
        })
    };
    let (title_id, text_id) = topic.messages();
    let tiles_text = move |tiles: &[(Tile, u8)]| -> String {
        tiles
            .iter()
            .map(|&(tile, position)| {
                let tile_name = name(tile).map(|n| n.text).unwrap_or_default();
                i18n.say(
                    "help-position-line",
                    &[
                        ("tile", Arg::from(&tile_name)),
                        ("position", Arg::from(position + 1)),
                    ],
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    let scenes = topic.scenes();
    // The first picture, in words, for the topics that illustrate a clue.
    let arrangement = topic.clue().and(scenes.first()).map(|scene| {
        let tiles = scene.tiles.clone();
        view! {
            <p class="example-arrangement">
                {boxed_fn(Box::new(move || format!("{} {}.", i18n.say("help-for-example", &[]), tiles_text(&tiles))))}
            </p>
        }
    });
    let pictures = scenes
        .into_iter()
        .map(|scene| {
            let caption = scene.caption.map(|c| {
                view! { <figcaption>{say_text(i18n, c.message())}</figcaption> }
            });
            let holds = scene.caption.map(|c| bool_attr(c.holds()));
            let tiles = scene.tiles.clone();
            view! {
                <figure class="scene" data-holds=holds>
                    {strip_view(&scene.tiles, families, boxed_fn(Box::new(move || tiles_text(&tiles))))}
                    {caption}
                </figure>
            }
        })
        .collect_view();
    // Drawn as a highlighted clue, so its borders are the ones the board will show.
    // An open clue is never in the list, so it is never highlighted.
    let lit = topic
        .clue()
        .is_some_and(|clue| clues::listed(clues::Kind::of(&clue)));
    let picture = match topic.clue() {
        Some(clue) => EitherOf4::A(clues::picture(&clue, families)),
        None if topic == Topic::Failure => {
            EitherOf4::B(view! { <span class="picture" aria-hidden="true">"⚠ ✖ ◌"</span> })
        }
        None if topic == Topic::TryPath => EitherOf4::C(view! {
            <span class="picture" aria-hidden="true">
                <svg class="trial-icon" viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M5 18V6M5 12h6l5-5M11 12l5 5" />
                </svg>
            </span>
        }),
        None => EitherOf4::D(()),
    };
    let sentence = move || match topic.clue() {
        Some(clue) => i18n.clue(&clue, name),
        None => topic
            .example_message()
            .map(|id| i18n.say(id, &[]))
            .unwrap_or_default(),
    };
    view! {
        <div class="explain-body" data-topic=topic.id()>
            <h3 id=heading_id>{say_text(i18n, title_id)}</h3>
            <p class="explain-text">{say_text(i18n, text_id)}</p>
            <div class="example" data-kind=topic.id() data-lit=bool_attr(lit)>
                <p class="example-label">{say_text(i18n, "help-example")}</p>
                <div class="example-clue">
                    {picture}
                    <div class="example-words">
                        <p class="example-sentence">{boxed_fn(Box::new(sentence))}</p>
                        {order_note(topic, i18n)}
                    </div>
                </div>
                <div class="scenes">{pictures}</div>
                {arrangement}
            </div>
            {crate::tutorial_prototype::practice_button(topic, heading_id.is_some())}
        </div>
    }
}

/// A "?" that opens the explanation of a topic.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn HelpButton(
    /// What it explains.
    topic: Topic,
    /// The open explanation, shared across the page.
    open: RwSignal<Option<Topic>>,
    /// The language in force.
    i18n: I18n,
) -> impl IntoView {
    let label = move || {
        let (title_id, _) = topic.messages();
        let title = i18n.say(title_id, &[]);
        i18n.say("help-label", &[("topic", Arg::from(&title))])
    };
    view! {
        <button type="button" class="help" id=dom_ids::help_id(topic.id())
            aria-haspopup="dialog" aria-label=boxed_fn(Box::new(label))
            on:click=boxed_ev(Box::new(move |_| {
                open.set(Some(topic));
                focus_soon(dom_ids::EXPLAIN_CLOSE.to_string());
            }))>"?"</button>
    }
}

/// The open explanation, as a sheet that does not block the page. Escape or
/// Close dismisses it and focus goes back to the "?" that opened it.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn Explainer(
    /// The open explanation.
    open: RwSignal<Option<Topic>>,
    /// The language in force.
    i18n: I18n,
) -> impl IntoView {
    const FOCUS_CYCLE: &[&str] = &[dom_ids::EXPLAIN_CLOSE, crate::tutorial_prototype::PRACTICE];
    let on_close = Callback::new(move |()| {
        if let Some(topic) = open.get_untracked() {
            open.set(None);
            focus_back(&dom_ids::help_id(topic.id()));
        }
    });
    let is_open = Signal::derive(move || open.get().is_some());
    view! {
        <ModalDialog
            open=is_open
            dialog_class="explainer"
            body_class="explain-scroll"
            title_id=dom_ids::EXPLAIN_TITLE
            close_id=dom_ids::EXPLAIN_CLOSE
            focus_cycle=FOCUS_CYCLE
            on_close
            i18n
        >
            {move || open.get().map(|topic| body(topic, i18n, Some(dom_ids::EXPLAIN_TITLE)))}
        </ModalDialog>
    }
}

/// The "How to play" page: every topic in full.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn HelpPage(
    /// The language in force.
    i18n: I18n,
    /// The screen being shown, so Back can return to the puzzle.
    screen: RwSignal<Screen>,
) -> impl IntoView {
    let topics = ALL
        .iter()
        .map(|&topic| view! { <section class="topic">{body(topic, i18n, None)}</section> })
        .collect_view();
    view! {
        <main class="page">
            <PageHeader i18n screen name="help-page-title" />
            {crate::tutorial_prototype::help_card()}
            {topics}
        </main>
    }
}

/// A tip that shows once and stays away after it is dismissed.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn Note(
    /// Stored when dismissed.
    id: &'static str,
    /// The message to show.
    message: &'static str,
    /// Extra condition for showing it at all.
    show: Signal<bool>,
    /// The player's data.
    data: RwSignal<PlayerData>,
    /// The storage notice.
    notice: RwSignal<Option<Notice>>,
    /// The language in force.
    i18n: I18n,
) -> impl IntoView {
    let visible = move || show.get() && data.with(|d| tip_visible(&d.tips.dismissed, id));
    view! {
        <Show when=boxed_fn(Box::new(visible))>
            <aside role="note" class="note" data-note=id>
                <span>{say_text(i18n, message)}</span>
                <button type="button" on:click=boxed_ev(Box::new(move |_| {
                    let mut next = data.get_untracked();
                    if !next.tips.dismissed.iter().any(|d| d == id) {
                        next.tips.dismissed.push(id.to_string());
                    }
                    commit(data, notice, next);
                }))>{say_text(i18n, "note-dismiss")}</button>
            </aside>
        </Show>
    }
}
