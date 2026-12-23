//! The clue area and the bar under it: the clues a page at a time, with arrows
//! at its sides and swipes to turn the page, then the filters and undo.
//!
//! The clue area shows as many clues as fit, a page at a time. Which clues
//! pass the filters and where the page starts is the [`Pager`]; how many fit
//! can only be found by looking at the page, which is done here.

use leptos::ev;
use leptos::prelude::*;

use crate::clues::{group_listed, Kind, Mode};
use crate::dom::focus_soon;
use crate::dom_ids;
use crate::i18n::I18n;
use crate::pager::{swipe, Pager, Turn};
use crate::ui::bool_attr;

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
    let card = |index: usize| document.get_element_by_id(&dom_ids::clue_id(index));
    for &index in all {
        if let Some(element) = card(index) {
            set_flag(&element, "data-cur", false);
            set_flag(&element, "data-hide", !passing.contains(&index));
        }
    }
    let panel = document
        .query_selector(dom_ids::SEL_CLUE_PANEL)
        .ok()
        .flatten();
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

/// What the page on show turned out to hold, once measured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Page {
    /// How many clues are on it.
    shown: usize,
    /// Whether there is a page before it.
    before: bool,
    /// Whether there is a page after it.
    after: bool,
}

/// The page that holds the clue at `target` among those passing, found by
/// laying the pages out from the first. Each page holds at least one clue, so
/// the number of clues bounds the loop.
fn page_with(all: &[usize], passing: &[usize], target: usize, from: &Pager) -> Pager {
    let mut pager = from.at_first_page();
    for _ in passing {
        let shown = fit_page(all, passing, pager.start());
        if target < pager.start() + shown {
            break;
        }
        pager = pager.forward(shown);
    }
    pager
}

/// The clues that pass the filters, and what the page holds, kept up to date as
/// the filters, the hidden clues and the window change. A clue put in `reveal`
/// is brought onto the page if it passes the filters.
fn track_page(
    clues: &[(usize, Kind)],
    pager: RwSignal<Pager>,
    used: RwSignal<Vec<bool>>,
    reveal: RwSignal<Option<usize>>,
    mode: Signal<Mode>,
    on_screen: Memo<bool>,
) -> (Memo<Vec<usize>>, RwSignal<Page>) {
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
    let page = RwSignal::new(Page::default());
    // Bumped when the window changes size or turns, which changes how many fit.
    let resized = RwSignal::new(0u32);
    let on_resize = window_event_listener(ev::resize, move |_| {
        resized.update(|n| *n = n.wrapping_add(1));
    });
    on_cleanup(move || on_resize.remove());
    Effect::new(move |_| {
        let list = passing.get();
        let current = pager.get();
        let wanted = reveal.get();
        let _ = (mode.get(), resized.get());
        // Behind the settings the clues have no size, and every one would seem to
        // fit. This runs again when the puzzle is back.
        if !on_screen.get() {
            return;
        }
        let kept = current.within(list.len());
        if kept != current {
            // The list got shorter than the page; start again, which runs this again.
            pager.set(kept);
            return;
        }
        let all = all.clone();
        // Measured after the page has caught up with the change.
        set_timeout(
            move || {
                let shown = fit_page(&all, &list, current.start());
                let next = Page {
                    shown,
                    before: current.can_go_back(),
                    after: current.can_go_forward(shown, list.len()),
                };
                // Asked before the arrow goes, since it takes focus with it.
                let arrow = arrow_to_focus(next);
                page.set(next);
                if let Some(id) = arrow {
                    focus_soon(id.to_string());
                }
                let Some(clue) = wanted else { return };
                reveal.set(None);
                let on_page = current.start()..current.start() + shown;
                if let Some(at) = list.iter().position(|&index| index == clue) {
                    if !on_page.contains(&at) {
                        pager.set(page_with(&all, &list, at, &current));
                    }
                }
            },
            std::time::Duration::from_millis(0),
        );
    });
    (passing, page)
}

/// Whether the element with this id has focus.
fn has_focus(id: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .is_some_and(|e| e.id() == id)
}

/// An arrow goes away at the end of the pages. If it has focus now, this is the
/// other arrow, where focus should go once `next` is on show, so a keyboard
/// player is not sent back to the top.
fn arrow_to_focus(next: Page) -> Option<&'static str> {
    if !next.after && next.before && has_focus(dom_ids::DOCK_NEXT) {
        Some(dom_ids::DOCK_PREVIOUS)
    } else if !next.before && next.after && has_focus(dom_ids::DOCK_PREVIOUS) {
        Some(dom_ids::DOCK_NEXT)
    } else {
        None
    }
}

/// A button's disabled state as a plain attribute value.
const fn off(disabled: bool) -> Option<&'static str> {
    if disabled {
        Some("")
    } else {
        None
    }
}

/// The filters: a label, a toggle per kind of clue, and one for hidden clues.
fn filters(kinds: Vec<Kind>, pager: RwSignal<Pager>, i18n: I18n) -> impl IntoView {
    let say = move |id: &str| i18n.say(id, &[]);
    let chips = kinds
        .into_iter()
        .map(|kind| {
            view! {
                <button type="button"
                    aria-pressed=move || bool_attr(pager.with(|p| p.shows_kind(kind)))
                    on:click=move |_| pager.update(|p| *p = p.toggled_kind(kind))>
                    {move || say(kind.message())}
                </button>
            }
        })
        .collect_view();
    view! {
        <div class="dock-filters" role="group" aria-labelledby=dom_ids::DOCK_FILTERS_LABEL>
            <span class="dock-filters-label" id=dom_ids::DOCK_FILTERS_LABEL>
                <svg viewBox="0 0 16 16" aria-hidden="true"><polygon points="1,2 15,2 10,8 10,14 6,12 6,8" /></svg>
                {move || say("dock-filters")}
            </span>
            {chips}
            <button type="button"
                aria-pressed=move || bool_attr(pager.with(Pager::shows_hidden))
                on:click=move |_| pager.update(|p| *p = p.toggled_hidden())>
                {move || say("dock-hidden-clues")}
            </button>
        </div>
    }
}

/// The clue area with its page arrows, the filters and undo.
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
    /// Which clues the player has crossed out.
    used: RwSignal<Vec<bool>>,
    /// Pictures or words, which change how many clues fit.
    mode: Signal<Mode>,
    /// Whether the puzzle is showing, rather than the settings or another page.
    on_screen: Memo<bool>,
    /// The clue whose popup is open; turning the page closes it.
    popup: RwSignal<Option<usize>>,
    /// A clue to bring onto the page; cleared once done.
    reveal: RwSignal<Option<usize>>,
    /// Whether there is a move to take back.
    can_undo: Signal<bool>,
    /// Takes back the latest move.
    on_undo: Callback<()>,
    /// The language in force.
    i18n: I18n,
    /// The clue cards.
    children: Children,
) -> impl IntoView {
    // The pages follow the clues as they are shown: only the listed kinds, grouped
    // by kind via the single ordering source of truth in `clues`.
    let grouped = group_listed(clues, |&(_, kind)| kind);
    let kinds: Vec<Kind> = grouped.iter().map(|&(kind, _)| kind).collect();
    let clues: Vec<(usize, Kind)> = grouped.into_iter().flat_map(|(_, group)| group).collect();
    let say = move |id: &str| i18n.say(id, &[]);
    let pager = RwSignal::new(Pager::default());
    let (passing, page) = track_page(&clues, pager, used, reveal, mode, on_screen);
    let listed_clues = StoredValue::new(
        clues
            .iter()
            .map(|(index, _)| *index)
            .collect::<Vec<usize>>(),
    );
    Effect::new(move |_| {
        pager.track();
        popup.set(None);
    });
    let turn = move |to: Turn| {
        let now = page.get_untracked();
        match to {
            Turn::Previous if now.before => pager.update(|p| *p = p.back()),
            Turn::Next if now.after => pager.update(|p| *p = p.forward(now.shown)),
            Turn::Previous | Turn::Next => {}
        }
    };
    // Where a finger went down on the clues, to measure the drag at release. A
    // mouse has the arrows, and a drag that scrolls the page is cancelled.
    let touch = StoredValue::new(None::<(i32, i32)>);
    let on_down = move |ev: web_sys::PointerEvent| {
        let finger = ev.pointer_type() != "mouse";
        touch.set_value(finger.then(|| (ev.client_x(), ev.client_y())));
    };
    let on_up = move |ev: web_sys::PointerEvent| {
        let Some((x, y)) = touch.get_value() else {
            return;
        };
        touch.set_value(None);
        let (dx, dy) = (
            ev.client_x().saturating_sub(x),
            ev.client_y().saturating_sub(y),
        );
        if let Some(to) = swipe(dx, dy) {
            turn(to);
        }
    };

    let note = move || {
        let none_pass = passing.with(Vec::is_empty);
        if !none_pass {
            return String::new();
        }
        let every_one_crossed_out = used.with(|marks| {
            listed_clues.with_value(|all| all.iter().all(|&i| marks.get(i) == Some(&true)))
        });
        say(
            if every_one_crossed_out && !pager.with(Pager::shows_hidden) {
                "dock-all-hidden"
            } else {
                "dock-none-match"
            },
        )
    };

    view! {
        <div class="clue-dock">
            <div class="clue-area">
                <button type="button" class="dock-turn" id=dom_ids::DOCK_PREVIOUS
                    hidden=move || !page.get().before
                    aria-label=move || say("dock-previous")
                    on:click=move |_| turn(Turn::Previous)>
                    "\u{2190}"
                </button>
                <section class="clue-panel"
                    on:pointerdown=on_down
                    on:pointerup=on_up
                    on:pointercancel=move |_| touch.set_value(None)>
                    <h2>{move || say("clues-heading")}</h2>
                    {children()}
                </section>
                <button type="button" class="dock-turn" id=dom_ids::DOCK_NEXT
                    hidden=move || !page.get().after
                    aria-label=move || say("dock-next")
                    on:click=move |_| turn(Turn::Next)>
                    "\u{2192}"
                </button>
            </div>
            <p class="dock-note" role="status">{note}</p>
            <div class="dock-bar">
                {filters(kinds, pager, i18n)}
                <button type="button" class="dock-undo"
                    disabled=move || off(!can_undo.get())
                    aria-label=move || say("dock-undo-label")
                    on:click=move |_| on_undo.run(())>
                    {move || format!("\u{21B6} {}", say("dock-undo"))}
                </button>
            </div>
        </div>
    }
}
