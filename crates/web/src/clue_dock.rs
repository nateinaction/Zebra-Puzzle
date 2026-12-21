//! The bar under the clues: filters by kind, paging, a fold button and undo.
//!
//! The clue area shows as many clues as fit, a page at a time. Which clues
//! pass the filters and where the page starts is the [`Pager`]; how many fit
//! can only be found by looking at the page, which is done here.

use leptos::ev;
use leptos::prelude::*;

use crate::clues::{listed, Kind, Mode, ORDER};
use crate::i18n::I18n;
use crate::pager::Pager;

/// Sets or clears a flag attribute on an element. A refused attribute leaves
/// the clue as it was, so it is only logged.
fn set_flag(element: &web_sys::Element, name: &str, on: bool) {
    let done = if on {
        element.set_attribute(name, "")
    } else {
        element.remove_attribute(name)
    };
    if let Err(e) = done {
        tracing::warn!(name, error = ?e, "could not mark a clue");
    }
}

/// Whether the clue area has more in it than it can show: taller than its
/// limit when the cards are in rows, wider than the screen when they are in
/// columns.
fn overflows(panel: &web_sys::Element) -> bool {
    panel.scroll_height() > panel.client_height() || panel.scroll_width() > panel.client_width()
}

/// Marks the clues for a page: those in `passing` from `start` on, as many as
/// fit, get `data-cur`; those that do not pass the filters get `data-hide`.
/// Returns how many are on the page. The styles show only the clues marked.
fn fit_page(all: &[usize], passing: &[usize], start: usize) -> usize {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return 0;
    };
    let card = |index: usize| document.get_element_by_id(&format!("clue-{index}"));
    for &index in all {
        if let Some(element) = card(index) {
            set_flag(&element, "data-cur", false);
            set_flag(&element, "data-hide", !passing.contains(&index));
        }
    }
    let panel = document.query_selector(".clue-panel").ok().flatten();
    let mut shown = 0;
    for &index in passing.iter().skip(start) {
        let Some(element) = card(index) else {
            continue;
        };
        set_flag(&element, "data-cur", true);
        shown += 1;
        // One clue always stays, however tall, so a page is never empty.
        if shown > 1 && panel.as_ref().is_some_and(overflows) {
            set_flag(&element, "data-cur", false);
            shown -= 1;
            break;
        }
    }
    shown
}

/// The clues that pass the filters, and how many of them are on the page, kept
/// up to date as the filters, the crossed-out clues and the window change.
fn track_page(
    clues: &[(usize, Kind)],
    pager: RwSignal<Pager>,
    used: RwSignal<Vec<bool>>,
    mode: Signal<Mode>,
) -> (Memo<Vec<usize>>, RwSignal<usize>) {
    let all: Vec<usize> = clues.iter().map(|(index, _)| *index).collect();
    let clues = clues.to_vec();
    let passing = Memo::new(move |_| {
        let pager = pager.get();
        used.with(|marks| {
            clues
                .iter()
                .filter(|(index, kind)| {
                    pager.passes(*kind, marks.get(*index).copied().unwrap_or(false))
                })
                .map(|(index, _)| *index)
                .collect::<Vec<_>>()
        })
    });
    let shown = RwSignal::new(0usize);
    // Bumped when the window changes size or turns, which changes how many fit.
    let resized = RwSignal::new(0u32);
    let on_resize = window_event_listener(ev::resize, move |_| {
        resized.update(|n| *n = n.wrapping_add(1));
    });
    on_cleanup(move || on_resize.remove());
    Effect::new(move |_| {
        let list = passing.get();
        let current = pager.get();
        let _ = (mode.get(), resized.get());
        let kept = current.within(list.len());
        if kept != current {
            // The list got shorter than the page; start again, which runs this again.
            pager.set(kept);
            return;
        }
        let all = all.clone();
        // Measured after the page has caught up with the change.
        set_timeout(
            move || shown.set(fit_page(&all, &list, current.start())),
            std::time::Duration::from_millis(0),
        );
    });
    (passing, shown)
}

/// A button's disabled state as a plain attribute value.
const fn off(disabled: bool) -> Option<&'static str> {
    if disabled {
        Some("")
    } else {
        None
    }
}

/// The filter chips, the page arrows, the fold button and undo.
///
/// `clues` is every listed clue: its index and kind.
#[component]
#[allow(
    clippy::needless_pass_by_value,
    clippy::must_use_candidate,
    reason = "component props are taken by value, and the macro generates this signature"
)]
pub fn ClueDock(
    /// Every clue in the clue area: its index and kind.
    clues: Vec<(usize, Kind)>,
    /// Filters and place, shared with the clue area so it can fold.
    pager: RwSignal<Pager>,
    /// Which clues the player has crossed out.
    used: RwSignal<Vec<bool>>,
    /// Pictures or words, which change how many clues fit.
    mode: Signal<Mode>,
    /// Whether there is a move to take back.
    can_undo: Signal<bool>,
    /// Takes back the latest move.
    on_undo: Callback<()>,
    /// The language in force.
    i18n: I18n,
) -> impl IntoView {
    // The pages follow the clues as they are shown: only the listed kinds, grouped
    // by kind. The sort is stable, so each group keeps its own order.
    let mut clues = clues;
    clues.retain(|(_, kind)| listed(*kind));
    clues.sort_by_key(|(_, kind)| ORDER.iter().position(|k| k == kind));
    let kinds: Vec<Kind> = ORDER
        .iter()
        .copied()
        .filter(|kind| clues.iter().any(|(_, k)| k == kind))
        .collect();
    let say = move |id: &str| i18n.say(id, &[]);
    let (passing, shown) = track_page(&clues, pager, used, mode);

    let note = move || {
        let none_pass = passing.with(Vec::is_empty);
        if !none_pass {
            return String::new();
        }
        let every_one_crossed_out = used.with(|marks| marks.iter().all(|m| *m));
        say(
            if every_one_crossed_out && !pager.with(Pager::shows_hidden) {
                "dock-all-hidden"
            } else {
                "dock-none-match"
            },
        )
    };
    let chips = kinds
        .into_iter()
        .map(|kind| {
            view! {
                <button type="button"
                    aria-pressed=move || pager.with(|p| p.shows_kind(kind)).to_string()
                    on:click=move |_| pager.update(|p| *p = p.toggled_kind(kind))>
                    {move || say(kind.message())}
                </button>
            }
        })
        .collect_view();
    let can_back = move || pager.with(Pager::can_go_back);
    let can_forward = move || pager.with(|p| p.can_go_forward(shown.get(), passing.with(Vec::len)));

    view! {
        <p class="dock-note" role="status">{note}</p>
        <div class="dock-filters" role="group" aria-label=move || say("dock-filters")>
            {chips}
            <button type="button"
                aria-pressed=move || pager.with(Pager::shows_hidden).to_string()
                on:click=move |_| pager.update(|p| *p = p.toggled_hidden())>
                {move || say("dock-show-hidden")}
            </button>
        </div>
        <div class="dock-bar">
            <button type="button" class="dock-undo"
                disabled=move || off(!can_undo.get())
                aria-label=move || say("dock-undo-label")
                on:click=move |_| on_undo.run(())>
                {move || format!("\u{21B6} {}", say("dock-undo"))}
            </button>
            <button type="button"
                disabled=move || off(!can_back())
                aria-label=move || say("dock-previous")
                on:click=move |_| pager.update(|p| *p = p.back())>
                "\u{2190}"
            </button>
            <button type="button" class="dock-fold"
                aria-expanded=move || (!pager.with(Pager::folded)).to_string()
                on:click=move |_| pager.update(|p| *p = p.toggled_fold())>
                {move || if pager.with(Pager::folded) {
                    format!("{} \u{25B4}", say("dock-show"))
                } else {
                    format!("{} \u{25BE}", say("dock-hide"))
                }}
            </button>
            <button type="button"
                disabled=move || off(!can_forward())
                aria-label=move || say("dock-next")
                on:click=move |_| pager.update(|p| *p = p.forward(shown.get_untracked()))>
                "\u{2192}"
            </button>
        </div>
    }
}
