//! Teaching in context: a "?" at each feature, the explanation it opens, the
//! "How to play" page, and one-time tips.
//!
//! Every explanation is one sentence plus a worked example, as a picture and
//! as text. The example's tiles are fixed, so it reads the same wherever it
//! is shown.

use leptos::prelude::*;
use zebra_core::grid::Tile;
use zebra_core::tiles::{builtin_sets, Family, Name};
use zebra_data::PlayerData;
use zebra_text::Arg;

use crate::art::art_view;
use crate::clues;
use crate::dom::{focus_back, focus_id, focus_soon};
use crate::i18n::I18n;
use crate::storage::{commit, Notice};
use crate::teach::{tip_visible, Topic, ALL, STRIP_POSITIONS, STRIP_ROWS};
use crate::toolbar::Screen;

/// The animals, fruit and food families the examples draw from.
fn example_families() -> Vec<Family> {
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

fn strip_view(
    topic: Topic,
    art: impl Fn(Tile) -> AnyView + Copy,
    label: impl Fn() -> String + Send + Sync + 'static,
) -> AnyView {
    let arrangement = topic.arrangement();
    if arrangement.is_empty() {
        return ().into_any();
    }
    let rows = (0..STRIP_ROWS)
        .map(|r| {
            let cells = (0..STRIP_POSITIONS)
                .map(|c| {
                    let tile = arrangement
                        .iter()
                        .find(|(t, p)| t.category == r && *p == c)
                        .map(|(t, _)| *t);
                    view! { <span class="strip-cell">{tile.map(art)}</span> }
                })
                .collect_view();
            view! { <div class="strip-row">{cells}</div> }
        })
        .collect_view();
    view! { <div class="strip" role="img" aria-label=label>{rows}</div> }.into_any()
}

/// A topic's title, sentence and worked example.
fn body(topic: Topic, i18n: I18n, heading_id: Option<&'static str>) -> AnyView {
    let families = StoredValue::new(example_families());
    let art = move |tile: Tile| -> AnyView {
        families.with_value(|f| {
            f.get(usize::from(tile.category))
                .and_then(|fam| fam.tiles.get(usize::from(tile.index)))
                .map_or_else(|| ().into_any(), |d| art_view(&d.art))
        })
    };
    let name = move |tile: Tile| -> Option<Name> {
        families.with_value(|f| {
            f.get(usize::from(tile.category))
                .and_then(|fam| fam.tiles.get(usize::from(tile.index)))
                .map(|d| d.names.get(i18n.language()).clone())
        })
    };
    let (title_id, text_id) = topic.messages();
    let arrangement_text = move || {
        let lines: Vec<String> = topic
            .arrangement()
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
            .collect();
        format!(
            "{} {}.",
            i18n.say("help-for-example", &[]),
            lines.join("; ")
        )
    };
    let picture: AnyView = match topic.clue() {
        Some(clue) => clues::picture(&clue, art),
        None if topic == Topic::Failure => {
            view! { <span class="picture" aria-hidden="true">"⚠ ✖ ◌"</span> }.into_any()
        }
        None => ().into_any(),
    };
    let sentence = move || match topic.clue() {
        Some(clue) => i18n.clue(&clue, name),
        None => topic
            .example_message()
            .map(|id| i18n.say(&id, &[]))
            .unwrap_or_default(),
    };
    view! {
        <div class="explain-body" data-topic=topic.id()>
            <h3 id=heading_id>{move || i18n.say(&title_id, &[])}</h3>
            <p class="explain-text">{move || i18n.say(&text_id, &[])}</p>
            <div class="example">
                <p class="example-label">{move || i18n.say("help-example", &[])}</p>
                {picture}
                {strip_view(topic, art, arrangement_text)}
                <p class="example-sentence">{sentence}</p>
                {topic.clue().map(|_| view! { <p class="example-arrangement">{arrangement_text}</p> })}
            </div>
        </div>
    }
    .into_any()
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
        let title = i18n.say(&title_id, &[]);
        i18n.say("help-label", &[("topic", Arg::from(&title))])
    };
    view! {
        <button type="button" class="help" id=format!("help-{}", topic.id())
            aria-haspopup="dialog" aria-label=label
            on:click=move |_| {
                open.set(Some(topic));
                focus_soon("explain-close".to_string());
            }>"?"</button>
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
    let close = move || {
        if let Some(topic) = open.get_untracked() {
            open.set(None);
            focus_back(&format!("help-{}", topic.id()));
        }
    };
    view! {
        <Show when=move || open.get().is_some()>
            // The backdrop closes the dialog when tapped; taps inside it do not.
            <div class="scrim" on:click=move |ev: web_sys::MouseEvent| {
                if ev.target() == ev.current_target() {
                    close();
                }
            }>
                <div role="dialog" aria-modal="true" class="explainer" aria-labelledby="explain-title"
                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                        match ev.key().as_str() {
                            "Escape" => {
                                ev.stop_propagation();
                                close();
                            }
                            // The close button is the only control inside, so
                            // focus stays on it rather than leaving the modal.
                            "Tab" => {
                                ev.prevent_default();
                                focus_id("explain-close");
                            }
                            _ => {}
                        }
                    }>
                    <button type="button" id="explain-close" class="dialog-close" aria-label=move || i18n.say("help-close", &[]) on:click=move |_| close()></button>
                    <div class="explain-scroll">
                        {move || open.get().map(|topic| body(topic, i18n, Some("explain-title")))}
                    </div>
                </div>
            </div>
        </Show>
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
        <main>
            <h2>{move || i18n.say("help-page-title", &[])}</h2>
            <p>
                <button type="button" id="screen-back" on:click=move |_| {
                    screen.set(Screen::Play);
                    focus_soon("menu-button".to_string());
                }>{move || i18n.say("back-to-puzzle", &[])}</button>
            </p>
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
        <Show when=visible>
            <aside role="note" class="note" data-note=id>
                <span>{move || i18n.say(message, &[])}</span>
                <button type="button" on:click=move |_| {
                    let mut next = data.get_untracked();
                    if !next.tips.dismissed.iter().any(|d| d == id) {
                        next.tips.dismissed.push(id.to_string());
                    }
                    commit(data, notice, next);
                }>{move || i18n.say("note-dismiss", &[])}</button>
            </aside>
        </Show>
    }
}
