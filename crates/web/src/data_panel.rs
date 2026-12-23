//! "Your data": what is stored, totals, the starting difficulty, tile sets,
//! export, import and erase. Written plainly: the data is only on this device.

use leptos::either::Either;
use leptos::prelude::*;
use zebra_core::tiles::{builtin_sets, Art};
use zebra_data::{all_tile_sets, from_json, preview, to_json, DataError, PlayerData, Preview};
use zebra_text::Arg;

use crate::i18n::I18n;
use crate::storage::{commit, erase, reason, Notice};
use crate::timer::clock;
use crate::toolbar::Screen;
use crate::ui::{boxed_ev, boxed_fn, say_text, BackButton};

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

/// Turns every tile set on, or every one off.
fn set_all_tile_sets(data: RwSignal<PlayerData>, notice: RwSignal<Option<Notice>>, on: bool) {
    let mut next = data.get_untracked();
    next.tile_sets.enabled = if on { all_tile_sets() } else { Vec::new() };
    commit(data, notice, next);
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

/// The data section of the page.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one component builds the whole panel; the rules are in `zebra-data`"
)]
pub fn DataPanel(
    /// The language in force.
    i18n: I18n,
    /// The player's data.
    data: RwSignal<PlayerData>,
    /// The storage notice, shared with the page.
    notice: RwSignal<Option<Notice>>,
    /// The screen being shown, so Back can return to the puzzle.
    screen: RwSignal<Screen>,
    /// Called after local data is erased so the shell can clear other in-memory state.
    on_erase: Callback<()>,
) -> impl IntoView {
    let say = move |id: &str, args: &[(&str, Arg<'_>)]| i18n.say(id, args);
    let import_text = RwSignal::new(String::new());
    let pending = RwSignal::new(None::<PlayerData>);
    let feedback = RwSignal::new(String::new());

    let totals = move || {
        let rows = data.with(|d| d.totals.by_kind.clone());
        if rows.is_empty() {
            return Either::Left(view! { <p>{say_text(i18n, "data-totals-empty")}</p> });
        }
        let items = rows
            .iter()
            .map(|(kind, t)| {
                let line = say(
                    "data-totals-row",
                    &[
                        ("kind", Arg::from(kind)),
                        ("wins", Arg::from(t.wins)),
                        ("losses", Arg::from(t.losses)),
                    ],
                );
                view! { <li>{line}</li> }
            })
            .collect_view();
        Either::Right(view! { <ul id="totals">{items}</ul> })
    };

    // One line per kind of puzzle. Shown only while the timer is on: a feature
    // that is off is not shown at all (ADR 0003).
    let times = move || {
        let rows = data.with(|d| d.times.by_kind.clone());
        if rows.is_empty() {
            return Either::Left(view! { <p>{say("data-times-empty", &[])}</p> });
        }
        let items = rows
            .iter()
            .map(|(kind, t)| {
                let line = say(
                    "data-times-row",
                    &[
                        ("kind", Arg::from(kind)),
                        ("average", Arg::from(clock(t.average().unwrap_or(0)))),
                        ("count", Arg::from(t.solved)),
                        ("total", Arg::from(clock(t.seconds))),
                    ],
                );
                view! { <li>{line}</li> }
            })
            .collect_view();
        Either::Right(view! {
            <p class="help">{say("data-times-note", &[])}</p>
            <ul id="times">{items}</ul>
        })
    };

    let tile_set_boxes = builtin_sets()
        .iter()
        .map(|set| {
            let id = set.id.clone();
            let checked_id = id.clone();
            let label_for = format!("ts-{}", set.id);
            let key = if id == "shapes" {
                "tileset-shapes".to_string()
            } else {
                format!("family-{id}")
            };
            let preview: String = set
                .families
                .iter()
                .flat_map(|f| f.tiles.iter().take(3))
                .filter_map(|t| if let Art::Emoji(e) = &t.art { Some(e.as_str()) } else { None })
                .collect();
            view! {
                <p>
                    <input type="checkbox" id=format!("ts-{id}")
                        prop:checked=boxed_fn(Box::new(move || data.with(|d| d.tile_sets.enabled.contains(&checked_id))))
                        on:change=boxed_ev(Box::new(move |ev| {
                            let on = event_target_checked(&ev);
                            let mut next = data.get_untracked();
                            next.tile_sets.enabled.retain(|e| e != &id);
                            if on {
                                next.tile_sets.enabled.push(id.clone());
                            }
                            commit(data, notice, next);
                        })) />
                    <label for=label_for><span aria-hidden="true">{preview}</span>" "{boxed_fn(Box::new(move || say(&key, &[])))}</label>
                </p>
            }
        })
        .collect_view();

    let on_preview = move |_| {
        pending.set(None);
        match from_json(&import_text.get_untracked()) {
            Ok(parsed) => {
                let p: Preview = preview(&parsed);
                feedback.set(say(
                    "data-import-summary",
                    &[
                        ("wins", Arg::from(p.wins)),
                        ("losses", Arg::from(p.losses)),
                        ("sizes", Arg::from(p.sizes)),
                        ("sets", Arg::from(p.tile_sets)),
                        ("tips", Arg::from(p.tips)),
                        ("timed", Arg::from(p.timed)),
                    ],
                ));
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
            feedback.set(say("data-import-done", &[]));
        }
    };
    let on_reset_tips = move |_| {
        let mut next = data.get_untracked();
        next.tips.dismissed.clear();
        commit(data, notice, next);
        feedback.set(say("data-tips-reset-done", &[]));
    };
    let handle_erase = move |_| {
        let result = erase();
        pending.set(None);
        data.set(PlayerData::default());
        notice.set(result.err());
        on_erase.run(());
        feedback.set(say("data-erased", &[]));
    };
    // A failed serialization shows an empty box rather than stale text, and is
    // logged so an empty export is not a mystery.
    let export = move || {
        to_json(&data.get()).unwrap_or_else(|e| {
            tracing::error!(reason = reason(&e), "player data could not be exported");
            String::new()
        })
    };

    view! {
        <main class="settings data" id="data">
            <h2>{say_text(i18n, "data-heading")}</h2>
            <BackButton i18n screen />
            <p>{say_text(i18n, "data-local-only")}</p>
            <h3>{say_text(i18n, "data-totals")}</h3>
            {totals}
            <Show when=boxed_fn(Box::new(move || data.with(|d| d.times.enabled)))>
                <h3>{say_text(i18n, "data-times")}</h3>
                {times}
            </Show>
            <h3>{say_text(i18n, "data-difficulty")}</h3>
            <p>
                <input type="checkbox" id="frozen"
                    prop:checked=boxed_fn(Box::new(move || data.with(|d| d.difficulty.frozen)))
                    on:change=boxed_ev(Box::new(move |ev| {
                        let mut next = data.get_untracked();
                        next.difficulty.frozen = event_target_checked(&ev);
                        commit(data, notice, next);
                    })) />
                <label for="frozen">{say_text(i18n, "data-frozen")}</label>
            </p>
            <h3>{say_text(i18n, "data-tilesets")}</h3>
            <p class="pills">
                {[
                    ("ts-all", true, "data-tilesets-all"),
                    ("ts-none", false, "data-tilesets-none"),
                ]
                .into_iter()
                .map(|(id, on, msg)| {
                    view! {
                        <button type="button" id=id on:click=boxed_ev(Box::new(move |_| set_all_tile_sets(data, notice, on)))>
                            {say_text(i18n, msg)}
                        </button>
                    }
                })
                .collect_view()}
            </p>
            <div class="tilesets">{tile_set_boxes}</div>
            <h3>{say_text(i18n, "data-export")}</h3>
            <p class="help">{say_text(i18n, "data-export-note")}</p>
            <p><a id="download" class="button" download="zebra-puzzle-data.json" href=boxed_fn(Box::new(move || data_url(&export())))>{say_text(i18n, "data-export-download")}</a></p>
            <h3>{say_text(i18n, "data-import")}</h3>
            <p><label for="import-text">{say_text(i18n, "data-import-label")}</label></p>
            <textarea id="import-text" rows="6"
                prop:value=boxed_fn(Box::new(move || import_text.get()))
                on:input=boxed_ev(Box::new(move |ev| { import_text.set(event_target_value(&ev)); pending.set(None); }))></textarea>
            <p>
                <button type="button" id="import-preview" on:click=boxed_ev(Box::new(on_preview))>{say_text(i18n, "data-import-preview")}</button>
                <button type="button" id="import-apply" disabled=boxed_fn(Box::new(move || pending.get().is_none())) on:click=boxed_ev(Box::new(on_apply))>{say_text(i18n, "data-import-apply")}</button>
            </p>
            <p role="status" id="import-feedback">{boxed_fn(Box::new(move || feedback.get()))}</p>
            <p><button type="button" id="tips-reset" on:click=boxed_ev(Box::new(on_reset_tips))>{say_text(i18n, "data-tips-reset")}</button></p>
            <p class="help">{say_text(i18n, "data-erase-note")}</p>
            <p><button type="button" id="erase" on:click=boxed_ev(Box::new(handle_erase))>{say_text(i18n, "data-erase")}</button></p>
        </main>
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
