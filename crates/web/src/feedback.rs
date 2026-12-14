//! A feedback button at the lower right that opens a notes form. What is typed
//! is kept in the browser's `localStorage` as it changes, and nowhere else.

use leptos::prelude::*;

use crate::dom::{focus_id, focus_soon};
use crate::i18n::I18n;
use crate::storage;

/// The floating button and the notes dialog it opens.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn Feedback(
    /// The language in force.
    i18n: I18n,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let notes = RwSignal::new(storage::load_feedback());
    let close = move || {
        open.set(false);
        focus_soon("feedback-button".to_string());
    };
    view! {
        <button
            type="button"
            id="feedback-button"
            on:click=move |_| {
                open.set(true);
                focus_soon("feedback-notes".to_string());
            }
        >
            {move || i18n.say("feedback-open", &[])}
        </button>
        <Show when=move || open.get()>
            // The backdrop closes the dialog when tapped; taps inside it do not.
            <div class="scrim" on:click=move |ev: web_sys::MouseEvent| {
                if ev.target() == ev.current_target() {
                    close();
                }
            }>
                <div
                    role="dialog"
                    aria-modal="true"
                    class="explainer feedback"
                    aria-labelledby="feedback-title"
                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                        match ev.key().as_str() {
                            "Escape" => {
                                ev.stop_propagation();
                                close();
                            }
                            // Two controls: keep focus inside the dialog.
                            "Tab" => {
                                ev.prevent_default();
                                let on_close = web_sys::window()
                                    .and_then(|w| w.document())
                                    .and_then(|d| d.active_element())
                                    .is_some_and(|e| e.id() == "feedback-close");
                                focus_id(if on_close { "feedback-notes" } else { "feedback-close" });
                            }
                            _ => {}
                        }
                    }
                >
                    <button
                        type="button"
                        id="explain-close"
                        class="feedback-close"
                        aria-label=move || i18n.say("help-close", &[])
                        on:click=move |_| close()
                    ></button>
                    <div class="explain-scroll feedback-body">
                        <h3 id="feedback-title">{move || i18n.say("feedback-title", &[])}</h3>
                        <p>{move || i18n.say("feedback-help", &[])}</p>
                        <textarea
                            id="feedback-notes"
                            rows="8"
                            placeholder=move || i18n.say("feedback-placeholder", &[])
                            prop:value=move || notes.get()
                            on:input=move |ev| {
                                let text = event_target_value(&ev);
                                storage::save_feedback(&text);
                                notes.set(text);
                            }
                        ></textarea>
                    </div>
                </div>
            </div>
        </Show>
    }
}
