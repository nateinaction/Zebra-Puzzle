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
use crate::ui::{bool_attr, boxed_ev, boxed_fn, say_text};
use zebra_text::Arg;

/// A small drawing of a board of this size: a row for each category and a
/// square for each position. Decorative: the button's text gives the size.
fn size_glyph(size: SizePreset) -> impl IntoView {
    let view_box = format!("0 0 {} {}", size.positions * 6 - 1, size.categories * 6 - 1);
    let squares = (0..size.categories)
        .flat_map(|y| (0..size.positions).map(move |x| (x * 6, y * 6)))
        .map(
            |(x, y)| view! { <rect x=x.to_string() y=y.to_string() width="5" height="5" rx="1" /> },
        )
        .collect_view();
    view! { <svg class="size-glyph" viewBox=view_box aria-hidden="true">{squares}</svg> }
}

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
    let preset_chosen = move |index: usize| {
        let (c, p) = numbers();
        let typed = open.get().trim().parse::<u8>().ok();
        typed.is_some() && typed.as_ref() == presets(c, p).get(index)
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

    let open_presets = [
        (0, "setup-preset-many"),
        (1, "setup-preset-some"),
        (2, "setup-preset-none"),
    ]
    .into_iter()
    .map(|(index, msg)| {
        view! {
            <button type="button"
                aria-pressed=boxed_fn(Box::new(move || bool_attr(preset_chosen(index))))
                on:click=boxed_ev(Box::new(move |_| preset(index)))>{say_text(i18n, msg)}</button>
        }
    })
    .collect_view();

    let failure_options = [
        (
            Failure::WarningOnly,
            "failure-warning-only",
            "failure-warning-only-help",
            "f-warning",
            "f-warning-help",
        ),
        (
            Failure::LossOnFail,
            "failure-loss-on-fail",
            "failure-loss-on-fail-help",
            "f-loss",
            "f-loss-help",
        ),
        (
            Failure::Quiet,
            "failure-quiet",
            "failure-quiet-help",
            "f-quiet",
            "f-quiet-help",
        ),
    ]
    .into_iter()
    .map(|(value, label, help_msg, id, help_id)| {
        view! {
            <div class="option">
                <input
                    type="radio" name="failure" id=id
                    aria-describedby=help_id
                    prop:checked=boxed_fn(Box::new(move || failure.get() == value))
                    on:change=boxed_ev(Box::new(move |_| failure.set(value)))
                />
                <label for=id>{say_text(i18n, label)}</label>
                <p class="help" id=help_id>{say_text(i18n, help_msg)}</p>
            </div>
        }
    })
    .collect_view();

    view! {
        <main class="page setup">
            <div class="page-head"><h2>{say_text(i18n, "setup-heading")}</h2></div>
            <form novalidate on:submit=submit>
                <p><button type="submit" class="primary">{say_text(i18n, "setup-start")}</button></p>
                <p role="alert" class="message warn">{boxed_fn(Box::new(move || error.get().unwrap_or_default()))}</p>
                <fieldset>
                    <legend>{say_text(i18n, "setup-size")}</legend>
                    <div class="size-presets" role="group" aria-label=say_text(i18n, "setup-size-preset-label")>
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
                                        aria-pressed=boxed_fn(Box::new(move || bool_attr(selected())))
                                        on:click=boxed_ev(Box::new(move |_| apply_size_preset(item)))
                                    >
                                        {size_glyph(item)}
                                        {boxed_fn(Box::new(move || say(
                                            item.label,
                                            &[
                                                ("categories", Arg::from(item.categories)),
                                                ("positions", Arg::from(item.positions)),
                                            ],
                                        )))}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                    <div class="size-fields">
                    <p>
                        <label for="categories">{say_text(i18n, "setup-categories")}</label>
                        <input type="number" id="categories" min="3" max="8" inputmode="numeric"
                            prop:value=boxed_fn(Box::new(move || categories.get()))
                            on:input=boxed_ev(Box::new(move |ev| {
                                categories.set(event_target_value(&ev));
                                refresh_open();
                            })) />
                    </p>
                    <p>
                        <label for="positions">{say_text(i18n, "setup-positions")}</label>
                        <input type="number" id="positions" min="4" max="8" inputmode="numeric"
                            prop:value=boxed_fn(Box::new(move || positions.get()))
                            on:input=boxed_ev(Box::new(move |ev| {
                                positions.set(event_target_value(&ev));
                                refresh_open();
                            })) />
                    </p>
                    </div>
                </fieldset>
                <fieldset>
                    <legend>{say_text(i18n, "setup-open")}<HelpButton topic=Topic::Open open=help i18n /></legend>
                    <p>
                        <label for="open" class="visually-hidden">{say_text(i18n, "setup-open")}</label>
                        <input type="number" id="open" min="0" inputmode="numeric"
                            aria-describedby="open-help"
                            prop:value=boxed_fn(Box::new(move || open.get()))
                            on:input=boxed_ev(Box::new(move |ev| {
                                open_touched.set(true);
                                open.set(event_target_value(&ev));
                            })) />
                    </p>
                    <p class="help" id="open-help">{boxed_fn(Box::new(move || say("setup-open-help", &[("max", Arg::from(cap()))])))}</p>
                    <div class="segments" role="group" aria-label=say_text(i18n, "setup-preset-label")>
                        {open_presets}
                    </div>
                </fieldset>
                <fieldset>
                    <legend>{say_text(i18n, "setup-failure")}<HelpButton topic=Topic::Failure open=help i18n /></legend>
                    {failure_options}
                    <p class="help">{say_text(i18n, "setup-failure-note")}</p>
                </fieldset>
            </form>
            <p role="status" class="notice">
                {boxed_fn(Box::new(move || notice.get().map(|n| say(n.message(), &[]))))}
            </p>
        </main>
    }
}
