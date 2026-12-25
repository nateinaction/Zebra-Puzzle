//! Shared UI primitives used across screens and dialogs.

use leptos::ev;
use leptos::prelude::*;

use crate::dom::{focus_id, focus_soon};
use crate::dom_ids;
use crate::i18n::I18n;
use crate::toolbar::Screen;

/// A boolean as the `"true"`/`"false"` string ARIA and our styles expect.
#[must_use]
pub const fn bool_attr(on: bool) -> &'static str {
    if on {
        "true"
    } else {
        "false"
    }
}

/// Reactive lookup for a parameterless interface message. Returning one
/// concrete closure type across the app lets Leptos share one monomorphization
/// for every localized text node and label.
pub fn say_text(
    i18n: I18n,
    id: &'static str,
) -> impl Fn() -> String + Copy + Send + Sync + 'static {
    move || i18n.say(id, &[])
}

/// The element id of the currently focused DOM element, if any.
fn active_element_id() -> Option<String> {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .map(|e| e.id())
}

/// The next element id to focus inside a modal's Tab cycle.
#[must_use]
pub fn next_focus_id(cycle: &[&'static str], active: Option<&str>) -> Option<&'static str> {
    next_present_focus_id(cycle, active, false, |_| true)
}

/// The next (or previous, when `backward` is true) present element id in a
/// modal's Tab cycle, skipping ids that are not currently mounted.
#[must_use]
pub fn next_present_focus_id(
    cycle: &[&'static str],
    active: Option<&str>,
    backward: bool,
    present: impl Fn(&str) -> bool,
) -> Option<&'static str> {
    let available: Vec<&'static str> = cycle.iter().copied().filter(|id| present(id)).collect();
    if available.is_empty() {
        return None;
    }
    let len = available.len();
    let next_index = match active.and_then(|id| available.iter().position(|&item| item == id)) {
        Some(pos) if backward => (pos + len - 1) % len,
        Some(pos) => (pos + 1) % len,
        None if backward => len - 1,
        None => 0,
    };
    available.get(next_index).copied()
}

fn element_present(id: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
        .is_some()
}

/// Wraps a boxed DOM event listener in one concrete closure type per event
/// type `E`, so Leptos shares a single `On<E, F>::attach` monomorphization
/// across all handlers for `E`.
pub fn boxed_ev<E: 'static>(mut f: Box<dyn FnMut(E)>) -> impl FnMut(E) + 'static {
    move |ev| f(ev)
}

/// Wraps a boxed reactive getter in one concrete closure type per output type
/// `T`, so Leptos shares a single `Render`/`AttributeValue`/`Property`
/// monomorphization across all reactive closures returning `T`.
pub fn boxed_fn<T: 'static>(
    f: Box<dyn Fn() -> T + Send + Sync>,
) -> impl Fn() -> T + Send + Sync + 'static {
    move || f()
}

/// The top of a page that covers the puzzle: a way back, then the page's name.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn PageHeader(
    /// The language in force.
    i18n: I18n,
    /// The screen being shown, so Back returns to the puzzle.
    screen: RwSignal<Screen>,
    /// Message id of the page's name.
    name: &'static str,
) -> impl IntoView {
    view! {
        <div class="page-head">
            <button
                type="button"
                id=dom_ids::SCREEN_BACK
                on:click=boxed_ev(Box::new(move |_| {
                    screen.set(Screen::Play);
                    focus_soon(dom_ids::MENU_BUTTON.to_string());
                }))
            >
                {say_text(i18n, "back-to-puzzle")}
            </button>
            <h2>{say_text(i18n, name)}</h2>
        </div>
    }
}

/// A modal dialog over a clickable backdrop scrim, with Escape-to-close and
/// trapped Tab focus cycling across `focus_cycle`.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
#[allow(
    clippy::needless_pass_by_value,
    reason = "component props are taken by value"
)]
pub fn ModalDialog(
    /// Whether the dialog is open.
    open: Signal<bool>,
    /// CSS class list for the dialog element.
    dialog_class: &'static str,
    /// CSS class list for the scrollable body wrapper inside the dialog.
    body_class: &'static str,
    /// Element id of the dialog's accessible heading.
    title_id: &'static str,
    /// Element id of the close button.
    close_id: &'static str,
    /// Ordered element ids kept in the dialog's Tab cycle.
    focus_cycle: &'static [&'static str],
    /// Called when the player dismisses the dialog via backdrop, Escape, or Close.
    on_close: Callback<()>,
    /// The language in force.
    i18n: I18n,
    /// Dialog body content.
    children: ChildrenFn,
) -> impl IntoView {
    let on_escape = window_event_listener(ev::keydown, move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Escape" && open.try_get_untracked() == Some(true) {
            ev.stop_propagation();
            on_close.run(());
        }
    });
    on_cleanup(move || on_escape.remove());
    view! {
        <Show when=boxed_fn(Box::new(move || open.get()))>
            // The backdrop closes the dialog when tapped; taps inside it do not.
            <div
                class="scrim"
                on:click=boxed_ev(Box::new(move |ev: web_sys::MouseEvent| {
                    if ev.target() == ev.current_target() {
                        on_close.run(());
                    }
                }))
            >
                <div
                    role="dialog"
                    aria-modal="true"
                    class=dialog_class
                    aria-labelledby=title_id
                    on:keydown=boxed_ev(Box::new(move |ev: web_sys::KeyboardEvent| {
                        match ev.key().as_str() {
                            "Escape" => {
                                ev.stop_propagation();
                                on_close.run(());
                            }
                            "Tab" => {
                                ev.prevent_default();
                                if let Some(next_id) = next_present_focus_id(
                                    focus_cycle,
                                    active_element_id().as_deref(),
                                    ev.shift_key(),
                                    element_present,
                                ) {
                                    focus_id(next_id);
                                }
                            }
                            _ => {}
                        }
                    }))
                >
                    <button
                        type="button"
                        id=close_id
                        class="dialog-close"
                        aria-label=say_text(i18n, "help-close")
                        on:click=boxed_ev(Box::new(move |_| on_close.run(())))
                    ></button>
                    <div class=body_class>
                        {children()}
                    </div>
                </div>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::{bool_attr, next_focus_id, next_present_focus_id};

    #[test]
    fn bool_attr_matches_aria_strings() {
        assert_eq!(bool_attr(true), "true");
        assert_eq!(bool_attr(false), "false");
    }

    #[test]
    fn focus_cycle_wraps_across_single_and_multi_control_dialogs() {
        assert_eq!(next_focus_id(&[], None), None);
        assert_eq!(next_focus_id(&["only"], None), Some("only"));
        assert_eq!(next_focus_id(&["only"], Some("only")), Some("only"));
        assert_eq!(
            next_focus_id(&["close", "notes"], Some("close")),
            Some("notes")
        );
        assert_eq!(
            next_focus_id(&["close", "notes"], Some("notes")),
            Some("close")
        );
        assert_eq!(
            next_focus_id(&["close", "notes"], Some("outside")),
            Some("close")
        );
        let cycle = &["close", "notes", "hidden", "toggle"];
        assert_eq!(
            next_present_focus_id(cycle, Some("notes"), false, |id| id != "hidden"),
            Some("toggle")
        );
        assert_eq!(
            next_present_focus_id(cycle, Some("toggle"), true, |id| id != "hidden"),
            Some("notes")
        );
        assert_eq!(
            next_present_focus_id(cycle, None, true, |id| id != "hidden"),
            Some("toggle")
        );
    }
}
