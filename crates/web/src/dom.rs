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

/// Gap kept between a popover and the edge of the screen, in pixels.
const EDGE: f64 = 8.0;

/// How far to move a box spanning `left..right` so it sits inside a screen
/// `width` wide with a margin. A box wider than the screen keeps its left edge
/// visible.
#[must_use]
// Screen coordinates are fractional pixels, so the float lint is waived here.
#[allow(clippy::float_arithmetic)]
pub fn shift_into_view(left: f64, right: f64, width: f64) -> f64 {
    let over = right - (width - EDGE);
    let moved = left - over.max(0.0);
    if moved < EDGE {
        EDGE - left
    } else {
        -over.max(0.0)
    }
}

/// Moves the tile popover sideways when it would run off the screen, as it
/// does beside the rightmost column. Runs once the popover is in the DOM.
// Same reason as `shift_into_view`: the rectangle is measured in float pixels.
#[allow(clippy::float_arithmetic, clippy::float_cmp)]
pub fn keep_popover_in_view() {
    keep_in_view(dom_ids::SEL_CELL_POPOVER);
}

/// The same for the popup of a clue card.
pub fn keep_clue_popover_in_view() {
    keep_in_view(dom_ids::SEL_CLUE_POPOVER);
}

// Same reason as `shift_into_view`: the rectangle is measured in float pixels.
#[allow(clippy::float_arithmetic, clippy::float_cmp)]
fn keep_in_view(selector: &'static str) {
    set_timeout(
        move || {
            let Some(window) = web_sys::window() else {
                return;
            };
            let Some(pop) = window
                .document()
                .and_then(|d| d.query_selector(selector).ok().flatten())
            else {
                return;
            };
            // The page's own width: on a phone the window's grows to take in a
            // popover that runs off the side, and the shift would fall short.
            let Some(width) = window
                .document()
                .and_then(|d| d.document_element())
                .map(|root| f64::from(root.client_width()))
            else {
                return;
            };
            let Ok(pop) = pop.dyn_into::<web_sys::HtmlElement>() else {
                return;
            };
            // The page's style policy blocks style attributes, but setting a
            // property through the style object is allowed. Clearing it first
            // measures the unshifted position.
            let style = pop.style();
            if let Err(e) = style.remove_property("--shift") {
                tracing::warn!(error = ?e, "could not reset the popover shift");
            }
            let rect = pop.get_bounding_client_rect();
            let dx = shift_into_view(rect.left(), rect.right(), width);
            if dx != 0.0 {
                // A refused property leaves the popover where it was.
                if let Err(e) = style.set_property("--shift", &format!("{dx}px")) {
                    tracing::warn!(error = ?e, "could not shift the popover");
                }
            }
        },
        Duration::from_millis(0),
    );
}

#[cfg(test)]
mod tests {
    use super::shift_into_view;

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
}
