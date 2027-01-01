//! Small helpers that touch the page.

use std::time::Duration;

use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

use crate::dom_ids;

/// True while the screen is taller than it is wide, when the board is turned.
#[must_use]
pub fn is_portrait() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(orientation: portrait)").ok().flatten())
        .is_some_and(|m| m.matches())
}

/// Keeps `turned` equal to whether the screen is in portrait, following
/// rotations and window resizes for as long as the page lives.
pub fn follow_portrait(turned: RwSignal<bool>) {
    use leptos::wasm_bindgen::closure::Closure;
    turned.set(is_portrait());
    let Some(list) =
        web_sys::window().and_then(|w| w.match_media("(orientation: portrait)").ok().flatten())
    else {
        return;
    };
    let on_change = Closure::<dyn FnMut(web_sys::MediaQueryListEvent)>::new(
        move |e: web_sys::MediaQueryListEvent| turned.set(e.matches()),
    );
    // A failed registration leaves the wording as it was at load, which is
    // correct until the next rotation, so it is only logged.
    if let Err(e) =
        list.add_event_listener_with_callback("change", on_change.as_ref().unchecked_ref())
    {
        tracing::warn!(error = ?e, "could not follow screen rotation");
    }
    // The listener lives as long as the page.
    on_change.forget();
}

/// Moves focus to the element with this id, if there is one.
pub fn focus_id(id: &str) {
    let found = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(element) = found {
        // A failed focus leaves focus where it was, which is the safe place.
        if let Err(e) = element.focus() {
            tracing::warn!(id, error = ?e, "could not move focus");
        }
    }
}

/// Runs `work` once the page has drawn what has already changed, for work that
/// will hold the page up.
pub fn after_paint(work: impl FnOnce() + 'static) {
    // The frame callback runs before that frame is drawn, the timer after it.
    request_animation_frame(move || set_timeout(work, Duration::ZERO));
}

/// Focus once the DOM has caught up with the state change.
pub fn focus_soon(id: String) {
    set_timeout(move || focus_id(&id), Duration::from_millis(0));
}

thread_local! {
    /// Where focus goes when an explanation closes and the "?" that opened it is
    /// not on the page, as when it was opened from a clue's popup.
    static FOCUS_BACK: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Remembers where focus should return to when the open explanation closes.
pub fn focus_back_to(id: String) {
    FOCUS_BACK.with(|slot| *slot.borrow_mut() = Some(id));
}

/// Returns focus after an explanation closes: to `preferred` when that is on
/// the page, otherwise to the place left by [`focus_back_to`].
pub fn focus_back(preferred: &str) {
    let on_page = web_sys::window()
        .and_then(|w| w.document())
        .is_some_and(|d| d.get_element_by_id(preferred).is_some());
    let left = FOCUS_BACK.with(|slot| slot.borrow_mut().take());
    match (on_page, left) {
        (true, _) => focus_soon(preferred.to_string()),
        (false, Some(id)) => focus_soon(id),
        (false, None) => {}
    }
}

/// Gap kept between a popover and the edge of its container or screen, in pixels.
const EDGE: f64 = 8.0;

/// How far to move a box spanning `left..right` so it sits inside
/// `bound_left..bound_right` with a margin. A box wider than the bounds keeps
/// its left edge visible.
#[must_use]
// Screen coordinates are fractional pixels, so the float lint is waived here.
#[allow(clippy::float_arithmetic)]
pub fn shift_into_bounds(left: f64, right: f64, bound_left: f64, bound_right: f64) -> f64 {
    let min_x = bound_left + EDGE;
    let max_x = bound_right - EDGE;
    let over = (right - max_x).max(0.0);
    let moved = left - over;
    if moved < min_x {
        min_x - left
    } else {
        -over
    }
}

/// How far to move a box spanning `left..right` so it sits inside a screen
/// `width` wide with a margin. A box wider than the screen keeps its left edge
/// visible.
#[must_use]
// Screen coordinates are fractional pixels, so the float lint is waived here.
#[allow(clippy::float_arithmetic)]
pub fn shift_into_view(left: f64, right: f64, width: f64) -> f64 {
    shift_into_bounds(left, right, 0.0, width)
}

/// Whether a popover hanging below a cell should flip above it because its
/// bottom edge would be clipped by `clip_bottom` and it fits above `cell_top`.
#[must_use]
// Screen coordinates are fractional pixels, so the float lint is waived here.
#[allow(clippy::float_arithmetic)]
pub fn should_flip_above(
    pop_bottom: f64,
    pop_height: f64,
    cell_top: f64,
    clip_top: f64,
    clip_bottom: f64,
) -> bool {
    pop_bottom > clip_bottom && cell_top - pop_height >= clip_top
}

/// True when the viewport uses the mobile bottom-sheet popover layout.
#[must_use]
pub fn is_narrow_sheet() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(max-width: 600px)").ok().flatten())
        .is_some_and(|m| m.matches())
}

/// True when `target` is an element inside an ancestor matching `selector`.
#[must_use]
pub fn target_within(target: Option<web_sys::EventTarget>, selector: &str) -> bool {
    target
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|el| el.closest(selector).ok().flatten().is_some())
}

/// True when `target` is inside a text input, textarea, select, or editable
/// region where global keyboard shortcuts should yield to native editing.
#[must_use]
pub fn is_editable_target(target: Option<web_sys::EventTarget>) -> bool {
    target_within(target, "input, textarea, select, [contenteditable]")
}

/// True when the element with this id has the focus.
#[must_use]
pub fn has_focus(id: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .is_some_and(|el| el.id() == id)
}

/// True when `related` is a DOM node contained inside `container`.
#[must_use]
pub fn target_inside(
    container: Option<web_sys::EventTarget>,
    related: Option<web_sys::EventTarget>,
) -> bool {
    let Some(container) = container.and_then(|t| t.dyn_into::<web_sys::Node>().ok()) else {
        return false;
    };
    let Some(related) = related.and_then(|t| t.dyn_into::<web_sys::Node>().ok()) else {
        return false;
    };
    container.contains(Some(&related))
}

/// True when `document.activeElement` is inside an element matching `selector`.
#[must_use]
pub fn active_inside(selector: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .is_some_and(|el| el.closest(selector).ok().flatten().is_some())
}

/// Schedules a fallback check after a `Tab` keypress so a popover or menu
/// closes even when focus leaves the document viewport (`relatedTarget == null`).
pub fn schedule_tab_exit(
    tabbing: StoredValue<bool>,
    selector: &'static str,
    close: impl FnOnce() + 'static,
) {
    let _ = tabbing.try_set_value(true);
    set_timeout(
        move || {
            if tabbing.try_get_value() == Some(true) {
                let _ = tabbing.try_set_value(false);
                if !active_inside(selector) {
                    close();
                }
            }
        },
        Duration::ZERO,
    );
}

/// Handles `focusout` after a `Tab` keypress: closes a popover or menu when
/// focus moved to a node outside `current_target`.
pub fn close_on_tab_focusout(
    tabbing: StoredValue<bool>,
    ev: &web_sys::FocusEvent,
    close: impl FnOnce(),
) {
    if tabbing.try_get_value() == Some(true) {
        let _ = tabbing.try_set_value(false);
        if !target_inside(ev.current_target(), ev.related_target()) {
            close();
        }
    }
}

/// Keeps the tile popover inside its scroll container and the viewport: flips
/// bottom-row popovers above their cell on desktop viewports so `.board-wrap`
/// never clips them, and shifts sideways within visible bounds.
// Same reason as `shift_into_view`: the rectangle is measured in float pixels.
#[allow(clippy::float_arithmetic, clippy::float_cmp)]
pub fn keep_popover_in_view(scope: dom_ids::IdScope) {
    keep_in_view(scope.id(dom_ids::POP_PRIMARY), dom_ids::SEL_CELL_POPOVER);
}

/// The same for the popup of a clue card, which flips above its card near the
/// bottom of the clue rail.
pub fn keep_clue_popover_in_view(scope: dom_ids::IdScope) {
    keep_in_view(
        scope.id(dom_ids::CLUE_POP_PRIMARY),
        dom_ids::SEL_CLUE_POPOVER,
    );
}

// Same reason as `shift_into_view`: the rectangle is measured in float pixels.
#[allow(clippy::float_arithmetic, clippy::float_cmp)]
fn keep_in_view(primary_id: String, fallback_selector: &'static str) {
    set_timeout(
        move || {
            let Some(window) = web_sys::window() else {
                return;
            };
            let Some(document) = window.document() else {
                return;
            };
            let Some(pop) = document
                .get_element_by_id(&primary_id)
                .and_then(|el| el.closest(fallback_selector).ok().flatten())
                .or_else(|| document.query_selector(fallback_selector).ok().flatten())
            else {
                return;
            };
            // The page's own width: on a phone the window's grows to take in a
            // popover that runs off the side, and the shift would fall short.
            let Some(root) = window.document().and_then(|d| d.document_element()) else {
                return;
            };
            let width = f64::from(root.client_width());
            let height = f64::from(root.client_height());
            let Ok(pop) = pop.dyn_into::<web_sys::HtmlElement>() else {
                return;
            };
            // The page's style policy blocks style attributes, but setting a
            // property through the style object is allowed. Clearing it first
            // measures the unshifted position.
            let style = pop.style();
            for offset in ["--shift", "--rise"] {
                if let Err(e) = style.remove_property(offset) {
                    tracing::warn!(offset, error = ?e, "could not reset the popover offset");
                }
            }
            if let Err(e) = pop.remove_attribute("data-above") {
                tracing::warn!(error = ?e, "could not reset popover vertical placement");
            }
            // Only the board clips its popovers; a clue's is bounded by the screen.
            let wrap_rect = pop
                .closest(dom_ids::SEL_BOARD_WRAP)
                .ok()
                .flatten()
                .map(|w| w.get_bounding_client_rect());
            let rect = pop.get_bounding_client_rect();
            if !is_narrow_sheet() {
                let clip_top = wrap_rect.as_ref().map_or(0.0, |w| w.top().max(0.0));
                let clip_bottom = wrap_rect
                    .as_ref()
                    .map_or(height, |w| w.bottom().min(height));
                let cell_top = pop
                    .parent_element()
                    .map_or_else(|| rect.top(), |p| p.get_bounding_client_rect().top());
                if should_flip_above(
                    rect.bottom(),
                    rect.height(),
                    cell_top,
                    clip_top,
                    clip_bottom,
                ) {
                    if let Err(e) = pop.set_attribute("data-above", "true") {
                        tracing::warn!(error = ?e, "could not flip popover above cell");
                    }
                }
            }
            let rect = pop.get_bounding_client_rect();
            let bound_left = wrap_rect.as_ref().map_or(0.0, |w| w.left().max(0.0));
            let bound_right = wrap_rect.as_ref().map_or(width, |w| w.right().min(width));
            let dx = shift_into_bounds(rect.left(), rect.right(), bound_left, bound_right);
            // One that fits neither above nor below its card slides over it.
            let dy = if wrap_rect.is_some() {
                0.0
            } else {
                shift_into_bounds(rect.top(), rect.bottom(), 0.0, height)
            };
            for (offset, by) in [("--shift", dx), ("--rise", dy)] {
                if by != 0.0 {
                    // A refused property leaves the popover where it was.
                    if let Err(e) = style.set_property(offset, &format!("{by}px")) {
                        tracing::warn!(offset, error = ?e, "could not move the popover");
                    }
                }
            }
        },
        Duration::from_millis(0),
    );
}

#[cfg(test)]
mod tests {
    use super::{shift_into_bounds, shift_into_view, should_flip_above};

    #[test]
    fn a_popover_inside_the_screen_stays_put() {
        assert!(shift_into_view(10.0, 200.0, 400.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_popover_past_the_right_edge_moves_left_to_the_margin() {
        assert!((shift_into_view(300.0, 450.0, 400.0) + 58.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_popover_wider_than_the_screen_keeps_its_left_edge() {
        assert!((shift_into_view(20.0, 500.0, 400.0) + 12.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_popover_clamps_within_board_wrap_bounds() {
        assert!((shift_into_bounds(620.0, 760.0, 16.0, 700.0) + 68.0).abs() < f64::EPSILON);
        assert!((shift_into_bounds(4.0, 160.0, 16.0, 700.0) - 20.0).abs() < f64::EPSILON);
    }

    #[test]
    fn bottom_row_popover_flips_above_when_clipped_and_room_exists() {
        assert!(should_flip_above(460.0, 60.0, 320.0, 80.0, 410.0));
        assert!(!should_flip_above(380.0, 60.0, 240.0, 80.0, 410.0));
        assert!(!should_flip_above(140.0, 60.0, 90.0, 80.0, 120.0));
    }
}
