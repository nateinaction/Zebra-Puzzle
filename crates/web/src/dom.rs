//! Small helpers that touch the page.

use std::time::Duration;

use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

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
    // correct until the next rotation.
    let _ = list.add_event_listener_with_callback("change", on_change.as_ref().unchecked_ref());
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
        let _ = element.focus();
    }
}

/// Focus once the DOM has caught up with the state change.
pub fn focus_soon(id: String) {
    set_timeout(move || focus_id(&id), Duration::from_millis(0));
}
