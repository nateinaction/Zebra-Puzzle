//! The new-puzzle form.

use leptos::prelude::*;
use zebra_core::play::Failure;
use zebra_text::Text;

use crate::setup::{open_cap, plan, presets, SetupError};

fn seed() -> Result<[u8; 32], String> {
    let crypto = web_sys::window()
        .ok_or("no window")?
        .crypto()
        .map_err(|e| format!("{e:?}"))?;
    let mut bytes = [0u8; 32];
    crypto
        .get_random_values_with_u8_array(&mut bytes)
        .map_err(|e| format!("{e:?}"))?;
    Ok(bytes)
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
    text: Text,
) -> impl IntoView {
    let text = StoredValue::new_local(text);
    let say = move |id: &str, args: &[(&str, &str)]| {
        text.with_value(|t| t.format(id, args).unwrap_or_else(|e| format!("[{e:?}]")))
    };
    let categories = RwSignal::new("4".to_string());
    let positions = RwSignal::new("5".to_string());
    let open = RwSignal::new("2".to_string());
    let failure = RwSignal::new(Failure::WarningOnly);
    let error = RwSignal::new(None::<String>);

    let numbers = move || {
        let c = categories.get().trim().parse::<u8>().unwrap_or(4);
        let p = positions.get().trim().parse::<u8>().unwrap_or(5);
        (c, p)
    };
    let cap = move || {
        let (c, p) = numbers();
        open_cap(c, p)
    };
    let preset = move |index: usize| {
        let (c, p) = numbers();
        if let Some(value) = presets(c, p).get(index) {
            open.set(value.to_string());
        }
    };

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let outcome: Result<String, String> =
            seed().map_err(|e| format!("[{e}]")).and_then(|seed| {
                plan(
                    &categories.get(),
                    &positions.get(),
                    &open.get(),
                    failure.get(),
                    seed,
                )
                .map_err(|e: SetupError| {
                    let (c, p) = numbers();
                    let (id, args) = e.message(c, p);
                    let args: Vec<(&str, &str)> =
                        args.iter().map(|(k, v)| (*k, v.as_str())).collect();
                    say(id, &args)
                })
            });
        match outcome {
            Ok(query) => {
                if let Some(w) = web_sys::window() {
                    // A failed navigation leaves the form on screen.
                    let _ = w.location().set_search(&query);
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
                    <label for=id>{say(label, &[])}</label>
                    <p class="help" id=format!("{id}-help")>{say(help, &[])}</p>
                </div>
            }
        };

    view! {
        <main>
            <h1>{say("title", &[])}</h1>
            <h2>{say("setup-heading", &[])}</h2>
            <form novalidate on:submit=submit>
                <fieldset>
                    <legend>{say("setup-size", &[])}</legend>
                    <p>
                        <label for="categories">{say("setup-categories", &[])}</label>
                        <input type="number" id="categories" min="3" max="8" inputmode="numeric"
                            prop:value=move || categories.get()
                            on:input=move |ev| categories.set(event_target_value(&ev)) />
                    </p>
                    <p>
                        <label for="positions">{say("setup-positions", &[])}</label>
                        <input type="number" id="positions" min="4" max="8" inputmode="numeric"
                            prop:value=move || positions.get()
                            on:input=move |ev| positions.set(event_target_value(&ev)) />
                    </p>
                </fieldset>
                <fieldset>
                    <legend>{say("setup-open", &[])}</legend>
                    <p>
                        <label for="open" class="visually-hidden">{say("setup-open", &[])}</label>
                        <input type="number" id="open" min="0" inputmode="numeric"
                            aria-describedby="open-help"
                            prop:value=move || open.get()
                            on:input=move |ev| open.set(event_target_value(&ev)) />
                    </p>
                    <p class="help" id="open-help">{move || say("setup-open-help", &[("max", &cap().to_string())])}</p>
                    <div role="group" aria-label=say("setup-preset-label", &[])>
                        <button type="button" on:click=move |_| preset(0)>{say("setup-preset-many", &[])}</button>
                        <button type="button" on:click=move |_| preset(1)>{say("setup-preset-some", &[])}</button>
                        <button type="button" on:click=move |_| preset(2)>{say("setup-preset-none", &[])}</button>
                    </div>
                </fieldset>
                <fieldset>
                    <legend>{say("setup-failure", &[])}</legend>
                    {failure_option(Failure::WarningOnly, "failure-warning-only", "failure-warning-only-help", "f-warning")}
                    {failure_option(Failure::LossOnFail, "failure-loss-on-fail", "failure-loss-on-fail-help", "f-loss")}
                    {failure_option(Failure::Quiet, "failure-quiet", "failure-quiet-help", "f-quiet")}
                    <p class="help">{say("setup-failure-note", &[])}</p>
                </fieldset>
                <p role="alert" class="message warn">{move || error.get().unwrap_or_default()}</p>
                <p><button type="submit" class="primary">{say("setup-start", &[])}</button></p>
            </form>
        </main>
    }
}
