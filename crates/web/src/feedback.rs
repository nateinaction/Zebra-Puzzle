//! Feedback controls: a button in the top bar that opens a notes dialog with
//! an optional, collapsible diagnostic summary preview. Notes are kept in the
//! browser's `localStorage` as they change; nothing is sent anywhere.

use leptos::prelude::*;
use leptos::wasm_bindgen::closure::Closure;
use leptos::wasm_bindgen::{JsCast, JsValue};
use web_sys::js_sys::{Function, Promise, Reflect};
use zebra_core::params::GENERATOR_VERSION;

use crate::data_panel::encode_data_url;
use crate::dom::focus_soon;
use crate::dom_ids;
use crate::i18n::I18n;
use crate::log::{self, DiagnosticBoard};
use crate::storage;
use crate::ui::ModalDialog;

/// Copies `text` via `navigator.clipboard.writeText`, reporting the localized
/// status message id into `status`. Falls back gracefully when unavailable.
fn copy_to_clipboard(text: &str, status: RwSignal<Option<&'static str>>) {
    let failed = || status.set(Some("feedback-diag-copy-failed"));
    let Some(navigator) = web_sys::window().map(|w| w.navigator()) else {
        failed();
        return;
    };
    let Ok(clipboard) = Reflect::get(&navigator, &JsValue::from_str("clipboard")) else {
        failed();
        return;
    };
    if clipboard.is_null() || clipboard.is_undefined() {
        failed();
        return;
    }
    let Ok(write_prop) = Reflect::get(&clipboard, &JsValue::from_str("writeText")) else {
        failed();
        return;
    };
    let Ok(write_fn) = write_prop.dyn_into::<Function>() else {
        failed();
        return;
    };
    let Ok(result) = write_fn.call1(&clipboard, &JsValue::from_str(text)) else {
        failed();
        return;
    };
    if let Ok(promise) = result.dyn_into::<Promise>() {
        let on_ok = Closure::once_into_js(move |_: JsValue| {
            let _ = status.try_set(Some("feedback-diag-copied"));
        });
        let on_err = Closure::once_into_js(move |_: JsValue| {
            let _ = status.try_set(Some("feedback-diag-copy-failed"));
        });
        let attached = Reflect::get(&promise, &JsValue::from_str("then"))
            .ok()
            .and_then(|v| v.dyn_into::<Function>().ok())
            .is_some_and(|then_fn| then_fn.call2(&promise, &on_ok, &on_err).is_ok());
        if !attached {
            failed();
        }
    } else {
        status.set(Some("feedback-diag-copied"));
    }
}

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

/// Collapsible opt-in diagnostic summary preview inside [`FeedbackDialog`].
#[component]
fn DiagnosticSummary(
    i18n: I18n,
    board: RwSignal<Option<DiagnosticBoard>>,
    diag_open: RwSignal<bool>,
    include_seed: RwSignal<bool>,
    diag_status: RwSignal<Option<&'static str>>,
    recent_logs: RwSignal<Vec<log::LogEntry>>,
) -> impl IntoView {
    let summary = Memo::new(move |_| {
        let entries = recent_logs.get();
        let with_seed = include_seed.get();
        board.with(|b| {
            log::format_diagnostic_summary(
                env!("CARGO_PKG_VERSION"),
                GENERATOR_VERSION,
                b.as_ref(),
                with_seed,
                &entries,
            )
        })
    });

    view! {
        <details
            class="feedback-diag"
            prop:open=move || diag_open.get()
            on:toggle=move |ev| {
                let is_open = ev
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|el| el.has_attribute("open"));
                if is_open {
                    recent_logs.set(log::recent_entries());
                }
                diag_open.set(is_open);
            }
        >
            <summary id=dom_ids::FEEDBACK_DIAG_TOGGLE>
                {move || i18n.say("feedback-diag-toggle", &[])}
            </summary>
            <Show when=move || diag_open.get()>
                <div class="feedback-diag-body">
                    <p class="help">{move || i18n.say("feedback-diag-help", &[])}</p>
                    <p class="feedback-diag-opt">
                        <input
                            type="checkbox"
                            id=dom_ids::FEEDBACK_DIAG_INCLUDE_SEED
                            prop:checked=move || include_seed.get()
                            on:change=move |ev| {
                                include_seed.set(event_target_checked(&ev));
                                diag_status.set(None);
                            }
                        />
                        <label for=dom_ids::FEEDBACK_DIAG_INCLUDE_SEED>
                            {move || i18n.say("feedback-diag-include-seed", &[])}
                        </label>
                    </p>
                    <textarea
                        id=dom_ids::FEEDBACK_DIAG_PREVIEW
                        readonly
                        rows="7"
                        aria-label=move || i18n.say("feedback-diag-preview-label", &[])
                        prop:value=move || summary.get()
                    ></textarea>
                    <div class="feedback-diag-actions">
                        <button
                            type="button"
                            id=dom_ids::FEEDBACK_DIAG_COPY
                            on:click=move |_| {
                                let entries = log::recent_entries();
                                recent_logs.set(entries);
                                let text = summary.get_untracked();
                                copy_to_clipboard(&text, diag_status);
                            }
                        >
                            {move || i18n.say("feedback-diag-copy", &[])}
                        </button>
                        <a
                            id=dom_ids::FEEDBACK_DIAG_DOWNLOAD
                            class="button"
                            download="zebra-puzzle-diagnostics.txt"
                            href=move || encode_data_url("text/plain", &summary.get())
                        >
                            {move || i18n.say("feedback-diag-download", &[])}
                        </a>
                    </div>
                    <p role="status" id=dom_ids::FEEDBACK_DIAG_STATUS class="feedback-diag-status">
                        {move || diag_status.get().map(|id| i18n.say(id, &[])).unwrap_or_default()}
                    </p>
                </div>
            </Show>
        </details>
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
    /// Active board settings for the opt-in diagnostic summary (seed omitted by default).
    board: RwSignal<Option<DiagnosticBoard>>,
) -> impl IntoView {
    const FOCUS_CYCLE: &[&str] = &[
        dom_ids::FEEDBACK_CLOSE,
        dom_ids::FEEDBACK_NOTES,
        dom_ids::FEEDBACK_DIAG_TOGGLE,
        dom_ids::FEEDBACK_DIAG_INCLUDE_SEED,
        dom_ids::FEEDBACK_DIAG_PREVIEW,
        dom_ids::FEEDBACK_DIAG_COPY,
        dom_ids::FEEDBACK_DIAG_DOWNLOAD,
    ];
    let diag_open = RwSignal::new(false);
    let include_seed = RwSignal::new(false);
    let diag_status = RwSignal::new(None::<&'static str>);
    let recent_logs = RwSignal::new(Vec::<log::LogEntry>::new());

    Effect::new(move |_| {
        if open.get() {
            recent_logs.set(log::recent_entries());
        }
    });

    let on_close = Callback::new(move |()| {
        open.set(false);
        diag_open.set(false);
        include_seed.set(false);
        diag_status.set(None);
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
            <DiagnosticSummary i18n board diag_open include_seed diag_status recent_logs />
        </ModalDialog>
    }
}
