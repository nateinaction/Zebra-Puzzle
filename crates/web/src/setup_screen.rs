//! The new-puzzle form.

use leptos::prelude::*;
use leptos::wasm_bindgen::JsValue;
use zebra_core::generate::GenerateError;
use zebra_core::play::Failure;

use zebra_data::{default_open, PlayerData};

use crate::config::random_seed;
use crate::i18n::I18n;
use crate::setup::{build, open_cap, presets, Planned, SetupError, SizePreset, SIZE_PRESETS};
use crate::storage::{load_setup, save_setup, Notice, SavedSetup};
use crate::teach::Topic;
use crate::teach_view::HelpButton;
use crate::ui::bool_attr;
use zebra_text::Arg;

/// The setup screen: board size, given positions and the failure setting.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
#[allow(
    clippy::needless_pass_by_value,
    reason = "component props are taken by value"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one component builds the whole form; the decisions are in `setup`"
)]
pub fn SetupScreen(
    /// The interface text.
    i18n: I18n,
    /// The player's data, which supplies the starting difficulty.
    data: RwSignal<PlayerData>,
    /// The storage notice.
    notice: RwSignal<Option<Notice>>,
    /// The open explanation, shared across the page.
    help: RwSignal<Option<Topic>>,
    /// Starts the generated puzzle in-app without reloading the page.
    on_start: Callback<Planned>,
) -> impl IntoView {
    let say = move |id: &str, args: &[(&str, Arg<'_>)]| i18n.say(id, args);
    let saved = load_setup();
    let categories = RwSignal::new(
        saved
            .as_ref()
            .map_or("4".to_string(), |s| s.categories.clone()),
    );
    let positions = RwSignal::new(
        saved
            .as_ref()
            .map_or("5".to_string(), |s| s.positions.clone()),
    );
    let (c0, p0) = (
        categories.get_untracked().trim().parse::<u8>().unwrap_or(4),
        positions.get_untracked().trim().parse::<u8>().unwrap_or(5),
    );
    let saved_open = saved.as_ref().and_then(|s| s.open.clone());
    // Until the player types a number, the field follows the default for the size.
    let open_touched = RwSignal::new(saved_open.is_some());
    let open = RwSignal::new(
        saved_open.unwrap_or_else(|| data.with_untracked(|d| default_open(d, c0, p0)).to_string()),
    );
    let failure = RwSignal::new(saved.map_or(Failure::WarningOnly, |s| s.failure));
    let error = RwSignal::new(None::<String>);

    let numbers = move || {
        let c = categories.get().trim().parse::<u8>().unwrap_or(4);
        let p = positions.get().trim().parse::<u8>().unwrap_or(5);
        (c, p)
    };
    let refresh_open = move || {
        if !open_touched.get_untracked() {
            let (c, p) = numbers();
            open.set(data.with_untracked(|d| default_open(d, c, p)).to_string());
        }
    };
    let cap = move || {
        let (c, p) = numbers();
        open_cap(c, p)
    };
    let preset = move |index: usize| {
        let (c, p) = numbers();
        if let Some(value) = presets(c, p).get(index) {
            open_touched.set(true);
            open.set(value.to_string());
        }
    };
    let apply_size_preset = move |chosen: SizePreset| {
        categories.set(chosen.categories.to_string());
        positions.set(chosen.positions.to_string());
        open_touched.set(false);
        open.set(
            data.with_untracked(|d| default_open(d, chosen.categories, chosen.positions))
                .to_string(),
        );
    };

    let numbers_untracked = move || {
        let c = categories.get_untracked().trim().parse::<u8>().unwrap_or(4);
        let p = positions.get_untracked().trim().parse::<u8>().unwrap_or(5);
        (c, p)
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let (c_text, p_text, o_text) = (
            categories.get_untracked(),
            positions.get_untracked(),
            open.get_untracked(),
        );
        let outcome: Result<Planned, String> = random_seed()
            .map_err(|e| {
                tracing::error!(error = e.as_str(), "could not generate random seed");
                format!("[{e}]")
            })
            .and_then(|seed| {
                build(
                    &c_text,
                    &p_text,
                    &o_text,
                    failure.get_untracked(),
                    &data.with_untracked(|d| d.tile_sets.enabled.clone()),
                    seed,
                )
                .map_err(|e: SetupError| {
                    let (c, p) = numbers_untracked();
                    match &e {
                        SetupError::Generate(GenerateError::NoPuzzleFound) => {
                            if let Ok(o) = o_text.trim().parse::<u8>() {
                                tracing::warn!(
                                    categories = c,
                                    positions = p,
                                    open = o,
                                    "no puzzle fits these settings"
                                );
                            } else {
                                tracing::warn!(
                                    categories = c,
                                    positions = p,
                                    "no puzzle fits these settings"
                                );
                            }
                        }
                        SetupError::Generate(GenerateError::Unverified(reason)) => {
                            tracing::error!(
                                ?reason,
                                "a generated puzzle failed its own verification"
                            );
                        }
                        SetupError::NotANumber | SetupError::Params(_) | SetupError::Tiles(_) => {}
                    }
                    let (id, args) = e.message(c, p);
                    say(id, &args)
                })
            });
        match outcome {
            Ok(planned) => {
                save_setup(&SavedSetup {
                    categories: c_text,
                    positions: p_text,
                    open: open_touched.get_untracked().then_some(o_text),
                    failure: failure.get_untracked(),
                });
                let pushed = web_sys::window().is_some_and(|w| {
                    w.history()
                        .and_then(|h| {
                            h.push_state_with_url(&JsValue::NULL, "", Some(&planned.query))
                        })
                        .map_err(|e| {
                            tracing::warn!(error = ?e, "could not update the page address");
                        })
                        .is_ok()
                });
                if pushed {
                    on_start.run(planned);
                } else if let Some(w) = web_sys::window() {
                    if let Err(e) = w.location().set_search(&planned.query) {
                        tracing::warn!(error = ?e, "could not start the puzzle");
                    }
                }
            }
            Err(message) => error.set(Some(message)),
        }
    };

    let failure_option =
        move |value: Failure, label: &'static str, help: &'static str, id: &'static str| {
            view! {
                <div class="option">
                    <input
                        type="radio" name="failure" id=id
                        aria-describedby=format!("{id}-help")
                        prop:checked=move || failure.get() == value
                        on:change=move |_| failure.set(value)
                    />
                    <label for=id>{move || say(label, &[])}</label>
                    <p class="help" id=format!("{id}-help")>{move || say(help, &[])}</p>
                </div>
            }
        };

    view! {
        <main>
            <h2>{move || say("setup-heading", &[])}</h2>
            <form novalidate on:submit=submit>
                <fieldset>
                    <legend>{move || say("setup-size", &[])}</legend>
                    <div class="size-presets" role="group" aria-label=move || say("setup-size-preset-label", &[])>
                        {SIZE_PRESETS
                            .into_iter()
                            .map(|item| {
                                let selected = move || {
                                    let (c, p) = numbers();
                                    c == item.categories && p == item.positions
                                };
                                view! {
                                    <button
                                        type="button"
                                        aria-pressed=move || bool_attr(selected())
                                        on:click=move |_| apply_size_preset(item)
                                    >
                                        {move || say(
                                            item.label,
                                            &[
                                                ("categories", Arg::from(item.categories)),
                                                ("positions", Arg::from(item.positions)),
                                            ],
                                        )}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                    <p>
                        <label for="categories">{move || say("setup-categories", &[])}</label>
                        <input type="number" id="categories" min="3" max="8" inputmode="numeric"
                            prop:value=move || categories.get()
                            on:input=move |ev| {
                                categories.set(event_target_value(&ev));
                                refresh_open();
                            } />
                    </p>
                    <p>
                        <label for="positions">{move || say("setup-positions", &[])}</label>
                        <input type="number" id="positions" min="4" max="8" inputmode="numeric"
                            prop:value=move || positions.get()
                            on:input=move |ev| {
                                positions.set(event_target_value(&ev));
                                refresh_open();
                            } />
                    </p>
                </fieldset>
                <fieldset>
                    <legend>{move || say("setup-open", &[])}<HelpButton topic=Topic::Open open=help i18n /></legend>
                    <p>
                        <label for="open" class="visually-hidden">{move || say("setup-open", &[])}</label>
                        <input type="number" id="open" min="0" inputmode="numeric"
                            aria-describedby="open-help"
                            prop:value=move || open.get()
                            on:input=move |ev| {
                                open_touched.set(true);
                                open.set(event_target_value(&ev));
                            } />
                    </p>
                    <p class="help" id="open-help">{move || say("setup-open-help", &[("max", Arg::from(cap()))])}</p>
                    <div role="group" aria-label=move || say("setup-preset-label", &[])>
                        <button type="button" on:click=move |_| preset(0)>{move || say("setup-preset-many", &[])}</button>
                        <button type="button" on:click=move |_| preset(1)>{move || say("setup-preset-some", &[])}</button>
                        <button type="button" on:click=move |_| preset(2)>{move || say("setup-preset-none", &[])}</button>
                    </div>
                </fieldset>
                <fieldset>
                    <legend>{move || say("setup-failure", &[])}<HelpButton topic=Topic::Failure open=help i18n /></legend>
                    {failure_option(Failure::WarningOnly, "failure-warning-only", "failure-warning-only-help", "f-warning")}
                    {failure_option(Failure::LossOnFail, "failure-loss-on-fail", "failure-loss-on-fail-help", "f-loss")}
                    {failure_option(Failure::Quiet, "failure-quiet", "failure-quiet-help", "f-quiet")}
                    <p class="help">{move || say("setup-failure-note", &[])}</p>
                </fieldset>
                <p role="alert" class="message warn">{move || error.get().unwrap_or_default()}</p>
                <p><button type="submit" class="primary">{move || say("setup-start", &[])}</button></p>
            </form>
            <p role="status" class="notice">
                {move || notice.get().map(|n| say(n.message(), &[]))}
            </p>
        </main>
    }
}
