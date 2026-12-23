//! Feedback controls: a button in the top bar that opens a notes dialog. What
//! is typed is kept in the browser's `localStorage` as it changes, and nowhere
//! else.

use leptos::prelude::*;

use crate::dom::focus_soon;
use crate::dom_ids;
use crate::i18n::I18n;
use crate::storage;
use crate::ui::ModalDialog;

/// The top-bar button that opens the feedback notes dialog.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn FeedbackButton(
    /// The language in force.
    i18n: I18n,
    /// Whether the feedback dialog is open.
    open: RwSignal<bool>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            id=dom_ids::FEEDBACK_BUTTON
            aria-haspopup="dialog"
            on:click=move |_| {
                open.set(true);
                focus_soon(dom_ids::FEEDBACK_NOTES.to_string());
            }
        >
            {move || i18n.say("feedback-open", &[])}
        </button>
    }
}

/// The modal notes dialog opened by [`FeedbackButton`].
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn FeedbackDialog(
    /// The language in force.
    i18n: I18n,
    /// Whether the dialog is open.
    open: RwSignal<bool>,
    /// The notes text, shared with the shell so erasing local data clears it in place.
    notes: RwSignal<String>,
) -> impl IntoView {
    const FOCUS_CYCLE: &[&str] = &[dom_ids::FEEDBACK_CLOSE, dom_ids::FEEDBACK_NOTES];
    let on_close = Callback::new(move |()| {
        open.set(false);
        focus_soon(dom_ids::FEEDBACK_BUTTON.to_string());
    });
    view! {
        <ModalDialog
            open=open.into()
            dialog_class="explainer feedback"
            body_class="explain-scroll feedback-body"
            title_id=dom_ids::FEEDBACK_TITLE
            close_id=dom_ids::FEEDBACK_CLOSE
            focus_cycle=FOCUS_CYCLE
            on_close
            i18n
        >
            <h3 id=dom_ids::FEEDBACK_TITLE>{move || i18n.say("feedback-title", &[])}</h3>
            <p>{move || i18n.say("feedback-help", &[])}</p>
            <textarea
                id=dom_ids::FEEDBACK_NOTES
                aria-labelledby=dom_ids::FEEDBACK_TITLE
                rows="8"
                placeholder=move || i18n.say("feedback-placeholder", &[])
                prop:value=move || notes.get()
                on:input=move |ev| {
                    let text = event_target_value(&ev);
                    storage::save_feedback(&text);
                    notes.set(text);
                }
            ></textarea>
        </ModalDialog>
    }
}
