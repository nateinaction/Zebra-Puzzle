//! The play-by-play notification: a short message that drops in from the top
//! of the page, goes away by itself after two seconds, and can be swiped away
//! sooner.
//!
//! It is a visual copy. The same text is always sent to the page's live
//! region, so a screen reader hears every message whether or not the toast is
//! still showing.

use std::time::Duration;

use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

use crate::i18n::I18n;
use crate::toolbar::new_puzzle;
use crate::ui::{bool_attr, boxed_ev, boxed_fn, say_text};

/// How long a notification stays before it goes away on its own.
pub const LIFETIME: Duration = Duration::from_secs(2);

/// How long a new notification waits above the screen before it drops in.
const ENTER_DELAY: Duration = Duration::from_millis(20);

/// How far, in CSS pixels, a drag must go sideways to dismiss.
const SWIPE_SIDEWAYS: i32 = 40;

/// How far, in CSS pixels, a drag must go up to dismiss.
const SWIPE_UP: i32 = 24;

/// One notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    /// Tells this notification from the one before it, so an old timer never
    /// dismisses a newer message.
    pub id: u32,
    /// The words.
    pub text: String,
    /// True for a warning, which looks different.
    pub warn: bool,
    /// True for a loss: it stays until dismissed and offers a new puzzle.
    pub new_game: bool,
}

/// Whether a drag of `(dx, dy)` CSS pixels, with y growing downward, is a
/// swipe away: a long way sideways, or up toward the edge it dropped from.
/// A drag downward never dismisses.
#[must_use]
pub const fn swiped(dx: i32, dy: i32) -> bool {
    dx.saturating_abs() >= SWIPE_SIDEWAYS || dy <= -SWIPE_UP
}

/// The page's notification: the one showing, if any, and the count that gives
/// each its id. Copyable, like the signals it holds.
#[derive(Clone, Copy)]
pub struct Toaster {
    current: RwSignal<Option<Toast>>,
    issued: RwSignal<u32>,
    /// False while a new notification waits above the screen, true once it has
    /// been told to drop down. The style sheet turns the change into a slide.
    entered: RwSignal<bool>,
}

impl Toaster {
    /// A toaster with nothing showing.
    #[must_use]
    pub fn new() -> Self {
        Self {
            current: RwSignal::new(None),
            issued: RwSignal::new(0),
            entered: RwSignal::new(false),
        }
    }

    /// Shows `text`, replacing any notification already showing, and takes it
    /// down after [`LIFETIME`] unless a newer one has replaced it by then.
    pub fn post(self, text: String, warn: bool) {
        self.show(text, warn, false);
    }

    /// Shows the loss: a warning that stays until swiped away, with a button
    /// for a new puzzle, so the player is never left at a dead end.
    pub fn post_loss(self, text: String) {
        self.show(text, true, true);
    }

    fn show(self, text: String, warn: bool, new_game: bool) {
        let id = self.issued.get_untracked().wrapping_add(1);
        self.issued.set(id);
        self.entered.set(false);
        self.current.set(Some(Toast {
            id,
            text,
            warn,
            new_game,
        }));
        // A moment later, so the browser has drawn it above the screen first.
        set_timeout(move || self.mark_entered(id), ENTER_DELAY);
        if new_game {
            return;
        }
        set_timeout(
            move || {
                let _ = self.current.try_update(|shown| {
                    if shown.as_ref().is_some_and(|t| t.id == id) {
                        *shown = None;
                    }
                });
            },
            LIFETIME,
        );
    }

    fn mark_entered(self, id: u32) {
        if self
            .current
            .try_with_untracked(|shown| shown.as_ref().is_some_and(|t| t.id == id))
            == Some(true)
        {
            let _ = self.entered.try_set(true);
        }
    }
}

impl Default for Toaster {
    fn default() -> Self {
        Self::new()
    }
}

/// Shows the notification, if there is one.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn Toasts(
    /// The page's toaster.
    toaster: Toaster,
    /// The language in force, for the new-puzzle button.
    i18n: I18n,
) -> impl IntoView {
    let current = toaster.current;
    let entered = toaster.entered;
    // Where the finger or pointer went down, to measure the drag at release.
    let start = StoredValue::new(None::<(i32, i32)>);
    view! {
        <Show when=boxed_fn(Box::new(move || current.with(Option::is_some)))>
            <div
                class=boxed_fn(Box::new(move || {
                    if current.with(|t| t.as_ref().is_some_and(|t| t.warn)) { "toast warn" } else { "toast" }
                }))
                data-id=boxed_fn(Box::new(move || current.with(|t| t.as_ref().map(|t| t.id.to_string()))))
                data-entered=boxed_fn(Box::new(move || bool_attr(entered.get())))
                // The live region carries the words for assistive technology. A
                // toast with a button stays visible to it so the button can be reached.
                aria-hidden=boxed_fn(Box::new(move || bool_attr(!current.with(|t| t.as_ref().is_some_and(|t| t.new_game)))))
                on:pointerdown=boxed_ev(Box::new(move |ev: web_sys::PointerEvent| {
                    // Let clicks and taps on buttons inside the toast reach the button
                    // instead of capturing the pointer for a swipe.
                    if ev
                        .target()
                        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                        .is_some_and(|el| el.closest("button").ok().flatten().is_some())
                    {
                        start.set_value(None);
                        return;
                    }
                    // Keep the drag, so a mouse that leaves a narrow notification still
                    // ends it here. A touch already does. If capture fails the drag
                    // simply ends where the pointer is released, as before.
                    if let Some(el) = ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
                        let _captured = el.set_pointer_capture(ev.pointer_id());
                    }
                    start.set_value(Some((ev.client_x(), ev.client_y())));
                }))
                on:pointerup=boxed_ev(Box::new(move |ev: web_sys::PointerEvent| {
                    let Some((x, y)) = start.get_value() else { return };
                    start.set_value(None);
                    let dx = ev.client_x().saturating_sub(x);
                    let dy = ev.client_y().saturating_sub(y);
                    if swiped(dx, dy) {
                        current.set(None);
                    }
                }))
                on:pointercancel=boxed_ev(Box::new(move |_| start.set_value(None)))
            >
                {boxed_fn(Box::new(move || current.with(|t| t.as_ref().map(|t| t.text.clone()))))}
                <Show when=boxed_fn(Box::new(move || current.with(|t| t.as_ref().is_some_and(|t| t.new_game))))>
                    <button type="button" class="toast-new" on:click=boxed_ev(Box::new(move |_| new_puzzle()))>
                        {say_text(i18n, "new-puzzle")}
                    </button>
                </Show>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use leptos::prelude::*;

    use super::{swiped, Toast, Toaster};

    #[test]
    fn a_long_drag_sideways_or_up_dismisses() {
        assert!(swiped(60, 0));
        assert!(swiped(-60, 5));
        assert!(swiped(0, -30));
        assert!(swiped(10, -24));
    }

    #[test]
    fn a_tap_a_short_drag_or_a_drag_down_does_not() {
        assert!(!swiped(0, 0));
        assert!(!swiped(10, 10));
        assert!(!swiped(0, -10));
        assert!(!swiped(0, 200));
        assert!(!swiped(39, 0));
    }

    #[test]
    fn a_stale_enter_timer_does_not_mark_a_newer_or_dismissed_toast_entered() {
        let owner = Owner::new();
        owner.with(|| {
            let toaster = Toaster::new();
            toaster.current.set(Some(Toast {
                id: 2,
                text: String::from("newer"),
                warn: false,
                new_game: false,
            }));
            toaster.mark_entered(1);
            assert!(!toaster.entered.get_untracked());
            toaster.mark_entered(2);
            assert!(toaster.entered.get_untracked());

            toaster.entered.set(false);
            toaster.current.set(None);
            toaster.mark_entered(2);
            assert!(!toaster.entered.get_untracked());
        });
    }
}
