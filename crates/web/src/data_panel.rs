//! "Your data", the last part of the settings page: export, import, tips, stats and
//! erase. Written plainly: the data is only on this device.

use leptos::prelude::*;
use zebra_data::{from_json, preview, to_json, DataError, PlayerData, Preview};
use zebra_text::Arg;

use crate::dom::focus_soon;
use crate::dom_ids;
use crate::i18n::I18n;
use crate::storage::{commit, erase, reason, Notice};
use crate::ui::{boxed_ev, boxed_fn, say_text, ModalDialog};

/// A `data:` address carrying `content` with `mime`, percent-encoded.
#[must_use]
pub fn encode_data_url(mime: &str, content: &str) -> String {
    let mut out = format!("data:{mime};charset=utf-8,");
    for byte in content.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.extend(
                [byte >> 4, byte & 0xf]
                    .iter()
                    .filter_map(|&n| char::from_digit(u32::from(n), 16)),
            );
        }
    }
    out
}

/// A `data:` address that downloads `json`, percent-encoded.
#[must_use]
pub fn data_url(json: &str) -> String {
    encode_data_url("application/json", json)
}

fn error_message(error: &DataError) -> (&'static str, Vec<(&'static str, Arg<'static>)>) {
    match error {
        DataError::Malformed(detail) => (
            "data-error-malformed",
            vec![("detail", Arg::from(detail.clone()))],
        ),
        DataError::WrongFormat(_) => ("data-error-format", vec![]),
        DataError::UnknownVersion { section, .. } => {
            ("data-error-version", vec![("section", Arg::from(*section))])
        }
        DataError::Invalid(detail) => (
            "data-error-invalid",
            vec![("detail", Arg::from(detail.clone()))],
        ),
    }
}

/// Something the player can remove. It cannot be brought back, so each is asked
/// about first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Removal {
    /// The counts and times.
    Stats,
    /// Everything stored.
    Everything,
}

impl Removal {
    /// The button that asks for it.
    const fn button(self) -> &'static str {
        match self {
            Self::Stats => dom_ids::STATS_CLEAR,
            Self::Everything => dom_ids::ERASE,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Stats => "data-stats-clear",
            Self::Everything => "data-erase",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Stats => "confirm-stats-title",
            Self::Everything => "confirm-erase-title",
        }
    }

    const fn heading(self) -> &'static str {
        match self {
            Self::Stats => "settings-stats",
            Self::Everything => "data-erase-heading",
        }
    }

    const fn note(self) -> &'static str {
        match self {
            Self::Stats => "data-stats-note",
            Self::Everything => "data-erase-note",
        }
    }
}

fn preview_summary(i18n: I18n, parsed: &PlayerData) -> String {
    let p: Preview = preview(parsed);
    i18n.say(
        "data-import-summary",
        &[
            ("wins", Arg::from(p.wins)),
            ("losses", Arg::from(p.losses)),
            ("sizes", Arg::from(p.sizes)),
            ("sets", Arg::from(p.tile_sets)),
            ("tips", Arg::from(p.tips)),
            ("timed", Arg::from(p.timed)),
        ],
    )
}

fn export_json(data: RwSignal<PlayerData>) -> String {
    // A failed serialization shows an empty box rather than stale text, and is
    // logged so an empty export is not a mystery.
    to_json(&data.get()).unwrap_or_else(|e| {
        tracing::error!(reason = reason(&e), "player data could not be exported");
        String::new()
    })
}

fn removal_row(i18n: I18n, removal: Removal, on_ask: Callback<Removal>) -> impl IntoView {
    view! {
        <div class="set-row set-action">
            <div>
                <h4>{say_text(i18n, removal.heading())}</h4>
                <p class="help">{say_text(i18n, removal.note())}</p>
            </div>
            <button type="button" id=removal.button() class="danger" aria-haspopup="dialog"
                on:click=boxed_ev(Box::new(move |_| on_ask.run(removal)))>
                {say_text(i18n, removal.label())}
            </button>
        </div>
    }
}

/// Asks before removing data. It opens on Cancel, so a second tap or a held
/// Enter removes nothing.
#[component]
fn ConfirmRemoval(
    i18n: I18n,
    asking: RwSignal<Option<Removal>>,
    on_confirm: Callback<Removal>,
) -> impl IntoView {
    let leave = move || {
        if let Some(removal) = asking.get_untracked() {
            asking.set(None);
            focus_soon(removal.button().to_string());
        }
    };
    let go_ahead = move || {
        if let Some(removal) = asking.get_untracked() {
            leave();
            on_confirm.run(removal);
        }
    };
    // Empty only for the moment in which the dialog goes away.
    let words = move |of: fn(Removal) -> &'static str| {
        move || {
            asking
                .get()
                .map_or_else(String::new, |removal| i18n.say(of(removal), &[]))
        }
    };
    view! {
        <ModalDialog
            open=Signal::derive(move || asking.with(Option::is_some))
            dialog_class="explainer confirm"
            body_class="explain-scroll"
            title_id=dom_ids::CONFIRM_TITLE
            close_id=dom_ids::CONFIRM_CLOSE
            focus_cycle=&[dom_ids::CONFIRM_CANCEL, dom_ids::CONFIRM_YES, dom_ids::CONFIRM_CLOSE]
            on_close=Callback::new(move |()| leave())
            i18n
        >
            <h3 id=dom_ids::CONFIRM_TITLE>{boxed_fn(Box::new(words(Removal::title)))}</h3>
            <div id=dom_ids::CONFIRM_NOTE>
                <p>{boxed_fn(Box::new(words(Removal::note)))}</p>
                <p>{say_text(i18n, "confirm-note")}</p>
            </div>
            <div class="pills">
                <button type="button" id=dom_ids::CONFIRM_CANCEL aria-describedby=dom_ids::CONFIRM_NOTE
                    on:click=boxed_ev(Box::new(move |_| leave()))>{say_text(i18n, "action-cancel")}</button>
                <button type="button" id=dom_ids::CONFIRM_YES class="danger"
                    on:click=boxed_ev(Box::new(move |_| go_ahead()))>{boxed_fn(Box::new(words(Removal::label)))}</button>
            </div>
        </ModalDialog>
    }
}

/// The data section of the settings page.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn DataPanel(
    /// The language in force.
    i18n: I18n,
    /// The player's data.
    data: RwSignal<PlayerData>,
    /// The storage notice, shared with the page.
    notice: RwSignal<Option<Notice>>,
    /// Called after local data is erased so the shell can clear other in-memory state.
    on_erase: Callback<()>,
) -> impl IntoView {
    let say = move |id: &str, args: &[(&str, Arg<'_>)]| i18n.say(id, args);
    let import_text = RwSignal::new(String::new());
    let pending = RwSignal::new(None::<PlayerData>);
    let feedback = RwSignal::new(String::new());
    // Tips, stats and erase answer beside their own buttons, not under the import box.
    let done = RwSignal::new(String::new());

    let on_preview = move |_| {
        pending.set(None);
        done.set(String::new());
        match from_json(&import_text.get_untracked()) {
            Ok(parsed) => {
                feedback.set(preview_summary(i18n, &parsed));
                pending.set(Some(parsed));
            }
            Err(e) => {
                let (id, args) = error_message(&e);
                feedback.set(say(id, &args));
            }
        }
    };
    let on_apply = move |_| {
        if let Some(next) = pending.get_untracked() {
            commit(data, notice, next);
            pending.set(None);
            import_text.set(String::new());
            done.set(String::new());
            feedback.set(say("data-import-done", &[]));
        }
    };
    let on_reset_tips = move |_| {
        let mut next = data.get_untracked();
        next.tips.dismissed.clear();
        commit(data, notice, next);
        feedback.set(String::new());
        done.set(say("data-tips-reset-done", &[]));
    };
    let clear_stats = move || {
        commit(data, notice, data.with_untracked(PlayerData::without_stats));
        feedback.set(String::new());
        done.set(say("data-stats-cleared", &[]));
    };
    let erase_everything = move || {
        let result = erase();
        pending.set(None);
        data.set(PlayerData::default());
        notice.set(result.err());
        on_erase.run(());
        feedback.set(String::new());
        done.set(say("data-erased", &[]));
    };
    let asking = RwSignal::new(None::<Removal>);
    let ask = Callback::new(move |removal: Removal| {
        done.set(String::new());
        asking.set(Some(removal));
        focus_soon(dom_ids::CONFIRM_CANCEL.to_string());
    });
    let on_confirm = Callback::new(move |removal: Removal| match removal {
        Removal::Stats => clear_stats(),
        Removal::Everything => erase_everything(),
    });

    view! {
        <section class="card" id="data" aria-labelledby="data-title">
            <h3 id="data-title">{say_text(i18n, "data-heading")}</h3>
            <p class="help">{say_text(i18n, "data-local-only")}</p>
            <div class="set-row set-action">
                <div>
                    <h4>{say_text(i18n, "data-export")}</h4>
                    <p class="help">{say_text(i18n, "data-export-note")}</p>
                </div>
                <a id="download" class="button" download="zebra-puzzle-data.json" href=boxed_fn(Box::new(move || data_url(&export_json(data))))>{say_text(i18n, "data-export-download")}</a>
            </div>
            <div class="set-row set-stack">
                <h4>{say_text(i18n, "data-import")}</h4>
                <label for="import-text">{say_text(i18n, "data-import-label")}</label>
                <textarea id="import-text" rows="4"
                    prop:value=boxed_fn(Box::new(move || import_text.get()))
                    on:input=boxed_ev(Box::new(move |ev| { import_text.set(event_target_value(&ev)); pending.set(None); }))></textarea>
                <div class="pills">
                    <button type="button" id="import-preview" on:click=boxed_ev(Box::new(on_preview))>{say_text(i18n, "data-import-preview")}</button>
                    <button type="button" id="import-apply" disabled=boxed_fn(Box::new(move || pending.get().is_none())) on:click=boxed_ev(Box::new(on_apply))>{say_text(i18n, "data-import-apply")}</button>
                </div>
                <p role="status" id="import-feedback">{boxed_fn(Box::new(move || feedback.get()))}</p>
            </div>
            <div class="set-row set-action">
                <div>
                    <h4>{say_text(i18n, "data-tips")}</h4>
                    <p class="help">{say_text(i18n, "data-tips-note")}</p>
                </div>
                <button type="button" id="tips-reset" on:click=boxed_ev(Box::new(on_reset_tips))>{say_text(i18n, "data-tips-reset")}</button>
            </div>
            {removal_row(i18n, Removal::Stats, ask)}
            {removal_row(i18n, Removal::Everything, ask)}
            <p role="status" id="data-feedback">{boxed_fn(Box::new(move || done.get()))}</p>
            <ConfirmRemoval i18n asking on_confirm />
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::data_url;

    #[test]
    fn data_urls_encode_everything_unsafe() {
        assert_eq!(
            data_url("{\"a\": 1}\n"),
            "data:application/json;charset=utf-8,%7b%22a%22%3a%201%7d%0a"
        );
        assert!(data_url("abc-._~").ends_with(",abc-._~"));
    }
}
