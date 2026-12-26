//! The new-puzzle form.

use leptos::prelude::*;
use leptos::wasm_bindgen::JsValue;
use zebra_core::generate::GenerateError;
use zebra_core::params::{MIN_CATEGORIES, MIN_POSITIONS};
use zebra_core::play::Failure;

use zebra_data::{default_open, PlayerData};

use crate::config::random_seed;
use crate::dom::{after_paint, focus_soon};
use crate::dom_ids::SETUP_SHORTAGE;
use crate::i18n::I18n;
use crate::setup::{
    build, open_cap, presets, stepped, validate_inputs, Planned, SetupError, SizePreset,
    SIZE_PRESETS,
};
use crate::storage::{load_setup, save_setup, Notice, SavedSetup};
use crate::teach::Topic;
use crate::teach_view::HelpButton;
use crate::tile_shortage::{set_all_sets, shortage_view, TileAvailability};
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

/// The most categories a puzzle starts at once with. Making a larger one can
/// take long enough to notice, so the page says so first.
const QUICK_CATEGORIES: u8 = 8;

/// Descriptor for a numeric board-size stepper field.
#[derive(Clone, Copy)]
struct SizeField {
    id: &'static str,
    label: &'static str,
    min: u8,
    max: Signal<u8>,
    most: &'static str,
}

/// A size field: a number the player can type, between a button for one fewer
/// and one for one more, with a line saying what the most is.
fn size_field(
    i18n: I18n,
    spec: SizeField,
    value: RwSignal<String>,
    changed: impl Fn() + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let SizeField {
        id,
        label,
        min,
        max,
        most,
    } = spec;
    let number = move || value.with(|v| v.trim().parse::<u8>().ok());
    let step = move |up: bool, name: &'static str, sign: &'static str| {
        // The most can be too few for any board, or fewer than what was typed.
        let most = move || max.get().max(min);
        let at_end = move || number().is_some_and(|n| if up { n >= most() } else { n <= min });
        view! {
            <button type="button" class="step"
                aria-label=boxed_fn(Box::new(move || i18n.say(name, &[("what", Arg::from(i18n.say(label, &[])))])))
                aria-disabled=boxed_fn(Box::new(move || bool_attr(at_end())))
                on:click=boxed_ev(Box::new(move |_| {
                    if !untrack(at_end) {
                        let most = untrack(most);
                        value.update(|v| *v = stepped(v, up, min, most).to_string());
                        changed();
                    }
                }))
            >{sign}</button>
        }
    };
    let most_id = format!("{id}-most");
    view! {
        <div class="size-field">
            <label for=id>{say_text(i18n, label)}</label>
            <div class="stepper">
                {step(false, "setup-step-down", "\u{2212}")}
                <input type="number" id=id min=min.to_string() inputmode="numeric"
                    max=boxed_fn(Box::new(move || max.get().to_string()))
                    aria-describedby=most_id.clone()
                    prop:value=boxed_fn(Box::new(move || value.get()))
                    on:input=boxed_ev(Box::new(move |ev| {
                        value.set(event_target_value(&ev));
                        changed();
                    })) />
                {step(true, "setup-step-up", "+")}
            </div>
            <p class="help" id=most_id>{boxed_fn(Box::new(move || i18n.say(most, &[("max", Arg::from(max.get()))])))}</p>
        </div>
    }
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
    /// Opens the settings page at the tile sets.
    on_settings: Callback<()>,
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
    let availability =
        use_context::<TileAvailability>().unwrap_or_else(|| TileAvailability::new(data, None));
    availability.set_wanted_from_text(&categories.get_untracked());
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
    let short = availability.short();
    let most = availability.most_categories();
    let most_pos = availability.most_positions();
    let starting = RwSignal::new(false);
    let enable_all = move || set_all_sets(data, notice, true);
    let refresh_open = move || {
        if !open_touched.get_untracked() {
            let (c, p) = numbers();
            open.set(data.with_untracked(|d| default_open(d, c, p)).to_string());
        }
    };
    let on_categories_changed = move || {
        availability.set_wanted_from_text(&categories.get_untracked());
        refresh_open();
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
        availability.set_wanted_categories(Some(chosen.categories));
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
    let start = move || {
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
            Err(message) => {
                starting.set(false);
                error.set(Some(message));
            }
        }
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if starting.get_untracked() {
            return;
        }
        error.set(None);
        // The panel already says what is wrong; take the player to it.
        if short.with_untracked(Option::is_some) {
            focus_soon(SETUP_SHORTAGE.to_string());
            return;
        }
        // Validate synchronously so invalid inputs never flash or announce
        // "Making your puzzle…".
        let (c_text, p_text, o_text) = (
            categories.get_untracked(),
            positions.get_untracked(),
            open.get_untracked(),
        );
        if let Err(err) = validate_inputs(&c_text, &p_text, &o_text, [0; 32]) {
            let (c, p) = numbers_untracked();
            let (id, args) = err.message(c, p);
            error.set(Some(say(id, &args)));
            return;
        }
        if numbers_untracked().0 <= QUICK_CATEGORIES {
            start();
            return;
        }
        starting.set(true);
        after_paint(move || {
            // Gone if the player went to another page in the meantime.
            if starting.try_get_untracked() == Some(true) {
                start();
            }
        });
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
                <p><button type="submit" class="primary" aria-disabled=boxed_fn(Box::new(move || bool_attr(starting.get())))>
                    {boxed_fn(Box::new(move || say(if starting.get() { "setup-starting" } else { "setup-start" }, &[])))}
                </button></p>
                <p role="status" class="visually-hidden">
                    {boxed_fn(Box::new(move || if starting.get() { say("setup-starting", &[]) } else { String::new() }))}
                </p>
                <p role="alert" class="message warn">{boxed_fn(Box::new(move || error.get().unwrap_or_default()))}</p>
                <div role="alert">
                    {move || short.get().map(|s| view! {
                        <div class="shortage" id=SETUP_SHORTAGE tabindex="-1">
                            {shortage_view(i18n, &s)}
                            <div class="pills">
                                <button type="button" id="shortage-all" on:click=boxed_ev(Box::new(move |_| enable_all()))>
                                    {say_text(i18n, "tileset-enable-all")}
                                </button>
                                <button type="button" id="shortage-choose" on:click=boxed_ev(Box::new(move |_| on_settings.run(())))>
                                    {say_text(i18n, "tileset-choose")}
                                </button>
                            </div>
                        </div>
                    })}
                </div>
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
                        {size_field(
                            i18n,
                            SizeField {
                                id: "categories",
                                label: "setup-categories",
                                min: MIN_CATEGORIES,
                                max: most.into(),
                                most: "setup-categories-most",
                            },
                            categories,
                            on_categories_changed,
                        )}
                        {size_field(
                            i18n,
                            SizeField {
                                id: "positions",
                                label: "setup-positions",
                                min: MIN_POSITIONS,
                                max: most_pos.into(),
                                most: "setup-positions-most",
                            },
                            positions,
                            refresh_open,
                        )}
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
