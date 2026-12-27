//! The clue area and the bar under it: the clues a page at a time, with arrows
//! and swipes to turn the page, then the filters and undo. The styles put it
//! along the bottom, or down the right side in landscape.
//!
//! The clue area shows as many clues as fit, a page at a time. Which clues
//! pass the filters and where the page starts is the [`Pager`]; how many fit
//! can only be found by looking at the page, which is done here.

use std::time::Duration;

use leptos::ev;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use zebra_text::Arg;

use crate::clues::{group_listed, Kind, Mode};
use crate::dom::focus_soon;
use crate::dom_ids;
use crate::i18n::I18n;
use crate::pager::{swipe, Pager, Turn};
use crate::ui::{bool_attr, boxed_ev, boxed_fn, say_text};

/// Coalesces bursts of window resize events before re-measuring clue pages.
const RESIZE_DEBOUNCE: Duration = Duration::from_millis(60);

/// Minimum sideways travel (CSS px) before capturing a touch pointer for a
/// page swipe, so normal taps on clue cards never get swallowed.
const SWIPE_CAPTURE_THRESHOLD: i32 = 10;

/// Counts `(remaining, total)` clues of `kind` given the crossed-out `marks`.
#[must_use]
pub fn kind_counts(clues: &[(usize, Kind)], marks: &[bool], kind: Kind) -> (usize, usize) {
    let mut total = 0usize;
    let mut remaining = 0usize;
    for &(index, k) in clues {
        if k == kind {
            total += 1;
            if !marks.get(index).copied().unwrap_or(false) {
                remaining += 1;
            }
        }
    }
    (remaining, total)
}

/// Counts how many listed clues are currently crossed out.
#[must_use]
pub fn hidden_count(clues: &[(usize, Kind)], marks: &[bool]) -> usize {
    clues
        .iter()
        .filter(|&&(index, _)| marks.get(index).copied().unwrap_or(false))
        .count()
}

/// Compact visual count badge for a kind filter chip: `total` when every clue
/// of this kind is still active, or `remaining/total` once any are hidden.
#[must_use]
pub fn kind_count_badge(remaining: usize, total: usize) -> String {
    if remaining == total {
        total.to_string()
    } else {
        format!("{remaining}/{total}")
    }
}

/// Tracks a single active touch pointer across `pointerdown` / `pointermove`
/// / `pointerup` / `pointercancel` so multi-touch never corrupts swipe math.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SwipeTracker {
    active: Option<SwipePoint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SwipePoint {
    pointer_id: i32,
    start_x: i32,
    start_y: i32,
    captured: bool,
}

impl SwipeTracker {
    fn start(&mut self, pointer_id: i32, x: i32, y: i32) -> bool {
        if self.active.is_some() {
            return false;
        }
        self.active = Some(SwipePoint {
            pointer_id,
            start_x: x,
            start_y: y,
            captured: false,
        });
        true
    }

    fn should_capture(&mut self, pointer_id: i32, x: i32, y: i32) -> bool {
        let Some(point) = self.active.as_mut() else {
            return false;
        };
        if point.pointer_id != pointer_id || point.captured {
            return false;
        }
        let dx = x.saturating_sub(point.start_x).saturating_abs();
        let dy = y.saturating_sub(point.start_y).saturating_abs();
        if dx >= SWIPE_CAPTURE_THRESHOLD && dx > dy {
            point.captured = true;
            true
        } else {
            false
        }
    }

    fn finish(&mut self, pointer_id: i32, x: i32, y: i32) -> Option<Turn> {
        let point = self.active?;
        if point.pointer_id != pointer_id {
            return None;
        }
        self.active = None;
        let dx = x.saturating_sub(point.start_x);
        let dy = y.saturating_sub(point.start_y);
        swipe(dx, dy)
    }

    fn cancel(&mut self, pointer_id: i32) {
        if self.active.is_some_and(|p| p.pointer_id == pointer_id) {
            self.active = None;
        }
    }
}

/// True when a pointer event began inside a clue popover or a non-card button
/// inside `.clue-panel`, so swipe tracking yields to those controls.
fn should_ignore_swipe_target(target: Option<web_sys::EventTarget>) -> bool {
    target
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|el| {
            el.closest(".popover, button:not(.clue-btn)")
                .ok()
                .flatten()
                .is_some()
        })
}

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
    /// 1-based page number (`0` when no clues pass).
    number: usize,
    /// Total pages for the current filtered list (`0` when no clues pass).
    total: usize,
    /// Whether there is a page before it.
    before: bool,
    /// Whether there is a page after it.
    after: bool,
}

/// Lays out the current page and counts how many pages follow it, leaving the
/// DOM marked with `data-cur` for the current page.
fn measure_pages(all: &[usize], passing: &[usize], current: &Pager) -> Page {
    if passing.is_empty() {
        let _ = fit_page(all, passing, 0);
        return Page::default();
    }
    let shown = fit_page(all, passing, current.start());
    let before = current.can_go_back();
    let after = current.can_go_forward(shown, passing.len());
    let number = current.page_number();
    if !after {
        return Page {
            shown,
            number,
            total: number,
            before,
            after,
        };
    }
    let mut offset = current.start() + shown.max(1);
    let mut after_pages = 0usize;
    for _ in passing {
        if offset >= passing.len() {
            break;
        }
        let count = fit_page(all, passing, offset);
        after_pages += 1;
        offset += count.max(1);
    }
    let _ = fit_page(all, passing, current.start());
    Page {
        shown,
        number,
        total: number + after_pages,
        before,
        after,
    }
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

/// Cancels a scheduled timeout handle if one is pending.
fn clear_timeout_slot(slot: StoredValue<Option<TimeoutHandle>>) {
    if let Some(handle) = slot.try_update_value(Option::take).flatten() {
        handle.clear();
    }
}

/// The clues that pass the filters, and what the page holds, kept up to date as
/// the filters, hidden clues, broken clue flag, and window change. A clue put
/// in `reveal` has its filters enabled if needed and is brought onto the page.
#[allow(
    clippy::too_many_arguments,
    reason = "reactive signals for the clue dock's layout dependencies"
)]
fn track_page(
    clues: &[(usize, Kind)],
    pager: RwSignal<Pager>,
    used: RwSignal<Vec<bool>>,
    broken: RwSignal<Option<usize>>,
    reveal: RwSignal<Option<usize>>,
    mode: Signal<Mode>,
    on_screen: Memo<bool>,
) -> (Memo<Vec<usize>>, RwSignal<Page>) {
    let all: Vec<usize> = clues.iter().map(|(index, _)| *index).collect();
    let clues_for_pass = clues.to_vec();
    let clues_for_reveal = clues.to_vec();
    let passing = Memo::new(move |_| {
        let pager = pager.get();
        used.with(|marks| {
            clues_for_pass
                .iter()
                .filter(|(index, kind)| {
                    pager.passes(*kind, marks.get(*index).copied().unwrap_or(false))
                })
                .map(|(index, _)| *index)
                .collect::<Vec<_>>()
        })
    });
    let page = RwSignal::new(Page::default());
    // Bumped after a debounced window resize or orientation change.
    let resized = RwSignal::new(0u32);
    let resize_timer = StoredValue::new(None::<TimeoutHandle>);
    let measure_timer = StoredValue::new(None::<TimeoutHandle>);
    let measure_gen = StoredValue::new(0u32);

    let on_resize = window_event_listener(ev::resize, move |_| {
        clear_timeout_slot(resize_timer);
        let handle = set_timeout_with_handle(
            move || {
                let _ = resize_timer.try_update_value(|slot| *slot = None);
                let _ = resized.try_update(|n| *n = n.wrapping_add(1));
            },
            RESIZE_DEBOUNCE,
        )
        .ok();
        let _ = resize_timer.try_update_value(|slot| *slot = handle);
    });
    on_cleanup(move || {
        on_resize.remove();
        clear_timeout_slot(resize_timer);
        clear_timeout_slot(measure_timer);
    });

    Effect::new(move |_| {
        let list = passing.get();
        let current = pager.get();
        let wanted = reveal.get();
        let _ = (mode.get(), broken.get(), resized.get());
        clear_timeout_slot(measure_timer);
        let gen = measure_gen.get_value().wrapping_add(1);
        measure_gen.set_value(gen);

        // Behind the settings the clues have no size, and every one would seem to
        // fit. This runs again when the puzzle is back.
        if !on_screen.get() {
            return;
        }
        // If a broken or undone clue is hidden by filters, open only the
        // filter(s) needed so the player sees it instead of dropping `reveal`.
        if let Some(clue_idx) = wanted {
            if let Some(&(_, kind)) = clues_for_reveal.iter().find(|&&(i, _)| i == clue_idx) {
                let is_used =
                    used.with_untracked(|marks| marks.get(clue_idx).copied().unwrap_or(false));
                let adjusted = current.allowing(kind, is_used);
                if adjusted != current {
                    pager.set(adjusted);
                    return;
                }
            }
        }
        let kept = current.within(list.len());
        if kept != current {
            // The list got shorter than the page; start again, which runs this again.
            pager.set(kept);
            return;
        }
        let all = all.clone();
        // Measured after the page has caught up with the change.
        let handle = set_timeout_with_handle(
            move || {
                if measure_gen.try_get_value() != Some(gen) {
                    return;
                }
                let _ = measure_timer.try_update_value(|slot| *slot = None);
                let next = measure_pages(&all, &list, &current);
                // Asked before the arrow goes, since it takes focus with it.
                let arrow = arrow_to_focus(next);
                let _ = page.try_set(next);
                if let Some(id) = arrow {
                    focus_soon(id.to_string());
                }
                let Some(clue) = wanted else { return };
                let _ = reveal.try_set(None);
                let on_page = current.start()..current.start() + next.shown;
                if let Some(at) = list.iter().position(|&index| index == clue) {
                    if !on_page.contains(&at) {
                        let _ = pager.try_set(page_with(&all, &list, at, &current));
                    }
                }
            },
            Duration::ZERO,
        )
        .ok();
        let _ = measure_timer.try_update_value(|slot| *slot = handle);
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

/// Which sign a filter button shows on an upright phone.
#[derive(Clone, Copy)]
enum FilterIcon {
    /// The arrow or symbol drawn on clues of this kind.
    Kind(Kind),
    /// A struck-out card for the hidden-clues filter.
    Hidden,
}

/// The sign a filter shows on a phone held upright, where its name has no room:
/// the arrow its clues are drawn with, or a struck-out card for hidden clues.
/// It runs down the screen, as clues do there. The styles hide it elsewhere.
fn chip_icon(icon: FilterIcon) -> impl IntoView {
    let shapes = match icon {
        FilterIcon::Kind(Kind::Near) => {
            view! { <path d="M8 4V12" /><path stroke="none" d="M8 0L12 5H4ZM8 16L12 11H4Z" /> }
                .into_any()
        }
        FilterIcon::Kind(Kind::Directional) => {
            view! { <path stroke-dasharray="3 2" d="M8 0V11" /><path stroke="none" d="M8 16L12 11H4Z" /> }
                .into_any()
        }
        FilterIcon::Kind(Kind::Vertical) => view! { <path d="M3 5.5H13M3 10.5H13" /> }.into_any(),
        FilterIcon::Kind(Kind::Either) => {
            view! { <path fill="none" d="M1.5 6H6M1.5 10H6M8 8H10.5M14.5 3.5H10.5V12.5H14.5" /> }
                .into_any()
        }
        FilterIcon::Kind(Kind::Between) => {
            view! { <path stroke="none" d="M8 5L12 0H4ZM8 11L12 16H4ZM3 7H13V9H3Z" /> }.into_any()
        }
        FilterIcon::Kind(Kind::Open) => ().into_any(),
        FilterIcon::Hidden => {
            view! { <path fill="none" d="M3.5 2H12.5V14H3.5ZM1 15L15 1" /> }.into_any()
        }
    };
    view! { <svg class="chip-icon" viewBox="0 0 16 16" aria-hidden="true">{shapes}</svg> }
}

/// The filters: a label, a toggle per kind of clue with remaining/total count,
/// and one for hidden clues with its count.
fn filters(
    kinds: Vec<Kind>,
    clues: StoredValue<Vec<(usize, Kind)>>,
    used: RwSignal<Vec<bool>>,
    pager: RwSignal<Pager>,
    i18n: I18n,
) -> impl IntoView {
    let chips = kinds
        .into_iter()
        .map(|kind| {
            let desc_id = dom_ids::dock_filter_count_id(kind.attr());
            let counts =
                move || clues.with_value(|all| used.with(|marks| kind_counts(all, marks, kind)));
            let badge = move || {
                let (remaining, total) = counts();
                kind_count_badge(remaining, total)
            };
            let desc = move || {
                let (remaining, total) = counts();
                i18n.say(
                    "dock-filter-count",
                    &[
                        ("remaining", Arg::from(remaining)),
                        ("total", Arg::from(total)),
                    ],
                )
            };
            view! {
                <button type="button"
                    data-kind=kind.attr()
                    aria-pressed=boxed_fn(Box::new(move || bool_attr(pager.with(|p| p.shows_kind(kind)))))
                    aria-describedby=desc_id.clone()
                    on:click=boxed_ev(Box::new(move |_| pager.update(|p| *p = p.toggled_kind(kind))))>
                    {chip_icon(FilterIcon::Kind(kind))}
                    <span class="dock-chip-label">{say_text(i18n, kind.message())}</span>
                    <span class="dock-count" aria-hidden="true">{boxed_fn(Box::new(badge))}</span>
                </button>
                <span id=desc_id class="visually-hidden">{boxed_fn(Box::new(desc))}</span>
            }
        })
        .collect_view();
    let hidden_badge = move || {
        clues
            .with_value(|all| used.with(|marks| hidden_count(all, marks)))
            .to_string()
    };
    let hidden_desc = move || {
        let count = clues.with_value(|all| used.with(|marks| hidden_count(all, marks)));
        i18n.say("dock-hidden-count", &[("count", Arg::from(count))])
    };
    view! {
        <div class="dock-filters" role="group" aria-labelledby=dom_ids::DOCK_FILTERS_LABEL>
            <span class="dock-filters-label" id=dom_ids::DOCK_FILTERS_LABEL>
                <svg viewBox="0 0 16 16" aria-hidden="true"><polygon points="1,2 15,2 10,8 10,14 6,12 6,8" /></svg>
                {say_text(i18n, "dock-filters")}
            </span>
            {chips}
            <button type="button"
                aria-pressed=boxed_fn(Box::new(move || bool_attr(pager.with(Pager::shows_hidden))))
                aria-describedby=dom_ids::DOCK_HIDDEN_COUNT
                on:click=boxed_ev(Box::new(move |_| pager.update(|p| *p = p.toggled_hidden())))>
                {chip_icon(FilterIcon::Hidden)}
                <span class="dock-chip-label">{say_text(i18n, "dock-hidden-clues")}</span>
                <span class="dock-count" aria-hidden="true">{boxed_fn(Box::new(hidden_badge))}</span>
            </button>
            <span id=dom_ids::DOCK_HIDDEN_COUNT class="visually-hidden">{boxed_fn(Box::new(hidden_desc))}</span>
        </div>
    }
}

/// The clue area with its page arrows, page indicator, filters and undo.
///
/// `clues` is every listed clue: its index and kind.
#[component]
#[allow(
    clippy::needless_pass_by_value,
    clippy::must_use_candidate,
    clippy::too_many_lines,
    reason = "component props are taken by value, and the macro generates this signature"
)]
pub fn ClueDock(
    /// Every clue in the clue area: its index and kind.
    clues: Vec<(usize, Kind)>,
    /// Which clues the player has crossed out.
    used: RwSignal<Vec<bool>>,
    /// The clue a warning currently points at, which can change card height.
    broken: RwSignal<Option<usize>>,
    /// The clue whose tiles are currently highlighted on the board.
    highlight: RwSignal<Option<usize>>,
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
    let (passing, page) = track_page(&clues, pager, used, broken, reveal, mode, on_screen);
    let clues_meta = StoredValue::new(clues.clone());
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
    // Tracks one active touch pointer across the clue panel, capturing only
    // after horizontal drag travel so taps on clue cards and popover buttons
    // never get swallowed.
    let touch = StoredValue::new(SwipeTracker::default());
    let on_down = move |ev: web_sys::PointerEvent| {
        if ev.pointer_type() == "mouse" || should_ignore_swipe_target(ev.target()) {
            return;
        }
        touch.update_value(|tracker| {
            let _ = tracker.start(ev.pointer_id(), ev.client_x(), ev.client_y());
        });
    };
    let on_move = move |ev: web_sys::PointerEvent| {
        let capture = touch.try_update_value(|tracker| {
            tracker.should_capture(ev.pointer_id(), ev.client_x(), ev.client_y())
        });
        if capture == Some(true) {
            if let Some(el) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            {
                let _ = el.set_pointer_capture(ev.pointer_id());
            }
        }
    };
    let on_up = move |ev: web_sys::PointerEvent| {
        let turned = touch
            .try_update_value(|tracker| {
                tracker.finish(ev.pointer_id(), ev.client_x(), ev.client_y())
            })
            .flatten();
        if let Some(to) = turned {
            turn(to);
        }
    };
    let on_cancel = move |ev: web_sys::PointerEvent| {
        touch.update_value(|tracker| tracker.cancel(ev.pointer_id()));
    };

    let all_crossed_out = move || {
        used.with(|marks| {
            listed_clues.with_value(|all| all.iter().all(|&i| marks.get(i) == Some(&true)))
        })
    };
    let show_all_visible =
        move || passing.with(Vec::is_empty) && !listed_clues.with_value(Vec::is_empty);

    let note = move || {
        let none_pass = passing.with(Vec::is_empty);
        if !none_pass {
            return String::new();
        }
        say(if all_crossed_out() && !pager.with(Pager::shows_hidden) {
            "dock-all-hidden"
        } else {
            "dock-none-match"
        })
    };

    view! {
        <div class="clue-dock">
            <div class="clue-area">
                <button type="button" class="dock-turn" id=dom_ids::DOCK_PREVIOUS
                    hidden=boxed_fn(Box::new(move || !page.get().before))
                    aria-label=say_text(i18n, "dock-previous")
                    on:click=boxed_ev(Box::new(move |_| turn(Turn::Previous)))>
                    "\u{2190}"
                </button>
                <section class="clue-panel"
                    on:pointerdown=boxed_ev(Box::new(on_down))
                    on:pointermove=boxed_ev(Box::new(on_move))
                    on:pointerup=boxed_ev(Box::new(on_up))
                    on:pointercancel=boxed_ev(Box::new(on_cancel))>
                    <h2>{say_text(i18n, "clues-heading")}</h2>
                    {children()}
                    <Show when=boxed_fn(Box::new(show_all_visible))>
                        <button
                            type="button"
                            id=dom_ids::DOCK_SHOW_ALL
                            class="dock-show-all"
                            on:click=boxed_ev(Box::new(move |_| {
                                let include_hidden = used.with_untracked(|marks| {
                                    listed_clues.with_value(|all| {
                                        all.iter().all(|&i| marks.get(i) == Some(&true))
                                    })
                                });
                                pager.update(|p| *p = p.show_all(include_hidden));
                            }))
                        >
                            {say_text(i18n, "dock-show-all")}
                        </button>
                    </Show>
                </section>
                <button type="button" class="dock-turn" id=dom_ids::DOCK_NEXT
                    hidden=boxed_fn(Box::new(move || !page.get().after))
                    aria-label=say_text(i18n, "dock-next")
                    on:click=boxed_ev(Box::new(move |_| turn(Turn::Next)))>
                    "\u{2192}"
                </button>
            </div>
            <Show when=boxed_fn(Box::new(move || page.with(|p| p.total > 1) || highlight.get().is_some()))>
                <div class="dock-meta">
                    <Show when=boxed_fn(Box::new(move || page.with(|p| p.total > 1)))>
                        <span
                            class="dock-page"
                            id=dom_ids::DOCK_PAGE
                            aria-label=boxed_fn(Box::new(move || {
                                let p = page.get();
                                i18n.say(
                                    "dock-page-label",
                                    &[
                                        ("current", Arg::from(p.number)),
                                        ("total", Arg::from(p.total)),
                                    ],
                                )
                            }))
                        >
                            {boxed_fn(Box::new(move || {
                                let p = page.get();
                                i18n.say(
                                    "dock-page",
                                    &[
                                        ("current", Arg::from(p.number)),
                                        ("total", Arg::from(p.total)),
                                    ],
                                )
                            }))}
                        </span>
                    </Show>
                    <Show when=boxed_fn(Box::new(move || highlight.get().is_some()))>
                        <button
                            type="button"
                            id=dom_ids::DOCK_CLEAR_HIGHLIGHT
                            class="dock-clear-highlight"
                            on:click=boxed_ev(Box::new(move |_| {
                                let prev = highlight.get_untracked();
                                highlight.set(None);
                                if let Some(idx) = prev {
                                    focus_soon(dom_ids::clue_button_id(idx));
                                }
                            }))
                        >
                            {say_text(i18n, "clue-unhighlight")}
                        </button>
                    </Show>
                </div>
            </Show>
            <p class="dock-note" role="status">{boxed_fn(Box::new(note))}</p>
            <div class="dock-bar">
                {filters(kinds, clues_meta, used, pager, i18n)}
                <button type="button" class="dock-undo"
                    disabled=boxed_fn(Box::new(move || off(!can_undo.get())))
                    aria-label=say_text(i18n, "dock-undo-label")
                    on:click=boxed_ev(Box::new(move |_| on_undo.run(())))>
                    {say_text(i18n, "dock-undo")}
                </button>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::{hidden_count, kind_count_badge, kind_counts, SwipeTracker};
    use crate::clues::Kind;
    use crate::pager::Turn;

    #[test]
    fn kind_and_hidden_counts_follow_crossed_out_marks() {
        let clues = [
            (0, Kind::Near),
            (1, Kind::Between),
            (2, Kind::Near),
            (4, Kind::Vertical),
        ];
        let marks = [false, true, false, false, true];
        assert_eq!(kind_counts(&clues, &marks, Kind::Near), (2, 2));
        assert_eq!(kind_counts(&clues, &marks, Kind::Between), (0, 1));
        assert_eq!(kind_counts(&clues, &marks, Kind::Vertical), (0, 1));
        assert_eq!(kind_counts(&clues, &marks, Kind::Directional), (0, 0));
        assert_eq!(hidden_count(&clues, &marks), 2);
    }

    #[test]
    fn kind_count_badge_shows_total_until_some_are_hidden() {
        assert_eq!(kind_count_badge(4, 4), "4");
        assert_eq!(kind_count_badge(3, 4), "3/4");
        assert_eq!(kind_count_badge(0, 4), "0/4");
    }

    #[test]
    fn swipe_tracker_ignores_second_finger_and_only_captures_horizontal_drags() {
        let mut tracker = SwipeTracker::default();
        assert!(tracker.start(1, 200, 100));
        // A second finger does not overwrite the active swipe.
        assert!(!tracker.start(2, 10, 10));
        // Small movement or mostly vertical movement does not capture pointer.
        assert!(!tracker.should_capture(1, 195, 100));
        assert!(!tracker.should_capture(1, 190, 120));
        // A second finger moving or lifting cannot interfere with pointer 1.
        assert!(!tracker.should_capture(2, 100, 10));
        assert_eq!(tracker.finish(2, 100, 10), None);
        tracker.cancel(2);
        // Horizontal drag past threshold captures once.
        assert!(tracker.should_capture(1, 185, 102));
        assert!(!tracker.should_capture(1, 160, 102));
        // Lifting pointer 1 finishes the swipe.
        assert_eq!(tracker.finish(1, 120, 105), Some(Turn::Next));
        // Subsequent release after finish does nothing.
        assert_eq!(tracker.finish(1, 120, 105), None);
    }

    #[test]
    fn swipe_tracker_cancel_clears_matching_pointer_only() {
        let mut tracker = SwipeTracker::default();
        assert!(tracker.start(7, 100, 100));
        tracker.cancel(8);
        assert_eq!(tracker.finish(7, 180, 100), Some(Turn::Previous));

        assert!(tracker.start(9, 100, 100));
        tracker.cancel(9);
        assert_eq!(tracker.finish(9, 180, 100), None);
    }
}
