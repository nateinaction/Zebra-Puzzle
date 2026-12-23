//! The settings page: language, theme, sound, how clues are shown and the timer.

use leptos::prelude::*;
use zebra_core::language::Language;
use zebra_data::{ClueView, PlayerData, Theme};

use crate::dom::focus_soon;
use crate::i18n::{lang_setting, I18n};
use crate::storage::{commit, Notice};
use crate::toolbar::{theme_attr, Screen};

/// `"true"` or `"false"`, the strings ARIA expects.
const fn pressed(on: bool) -> &'static str {
    if on {
        "true"
    } else {
        "false"
    }
}

/// The settings page.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
#[allow(
    clippy::too_many_lines,
    reason = "one component builds the whole page; each setting is a few lines"
)]
pub fn SettingsScreen(
    /// The language in force.
    i18n: I18n,
    /// The player's data.
    data: RwSignal<PlayerData>,
    /// The storage notice.
    notice: RwSignal<Option<Notice>>,
    /// The screen being shown, so Back can return to the puzzle.
    screen: RwSignal<Screen>,
) -> impl IntoView {
    let choose_language = move |language: Language| {
        i18n.set(language);
        let mut next = data.get_untracked();
        next.settings.language = Some(lang_setting(language));
        commit(data, notice, next);
    };
    let choose_theme = move |ev| {
        let theme = match event_target_value(&ev).as_str() {
            "light" => Theme::Light,
            "dark" => Theme::Dark,
            _ => Theme::System,
        };
        let mut next = data.get_untracked();
        next.settings.theme = theme;
        commit(data, notice, next);
    };
    let current_theme = move || theme_attr(data.with(|d| d.settings.theme)).unwrap_or("system");
    let toggle_sound = move |ev| {
        let mut next = data.get_untracked();
        next.settings.sound_on = event_target_checked(&ev);
        commit(data, notice, next);
    };
    let set_volume = move |ev| {
        let mut next = data.get_untracked();
        next.settings.volume = event_target_value(&ev)
            .parse()
            .unwrap_or(next.settings.volume)
            .min(100);
        commit(data, notice, next);
    };
    let toggle_timer = move |ev| {
        let mut next = data.get_untracked();
        next.times.enabled = event_target_checked(&ev);
        commit(data, notice, next);
    };
    let choose_clue_view = move |view: ClueView| {
        let mut next = data.get_untracked();
        next.settings.clue_view = view;
        commit(data, notice, next);
    };
    let clue_view = move || data.with(|d| d.settings.clue_view);
    // One option per language, each named in its own language.
    let choose_language_from_menu = move |ev| {
        let tag = event_target_value(&ev);
        if let Some(language) = Language::ALL.into_iter().find(|l| l.tag() == tag) {
            choose_language(language);
        }
    };
    let language_options = Language::ALL
        .into_iter()
        .map(|language| {
            view! {
                <option lang=language.tag() value=language.tag()>{language.endonym()}</option>
            }
        })
        .collect_view();
    view! {
        <main class="settings">
            <h2>{move || i18n.say("settings-title", &[])}</h2>
            <p>
                <button type="button" id="screen-back" on:click=move |_| {
                    screen.set(Screen::Play);
                    focus_soon("menu-button".to_string());
                }>{move || i18n.say("back-to-puzzle", &[])}</button>
            </p>
            <fieldset>
                <legend>{move || i18n.say("language-label", &[])}</legend>
                <label for="lang" class="visually-hidden">{move || i18n.say("language-label", &[])}</label>
                <select id="lang" on:change=choose_language_from_menu prop:value=move || i18n.language().tag()>
                    {language_options}
                </select>
            </fieldset>
            <fieldset>
                <legend>{move || i18n.say("theme-label", &[])}</legend>
                <label for="theme" class="visually-hidden">{move || i18n.say("theme-label", &[])}</label>
                <select id="theme" on:change=choose_theme prop:value=current_theme>
                    <option value="system">{move || i18n.say("theme-system", &[])}</option>
                    <option value="light">{move || i18n.say("theme-light", &[])}</option>
                    <option value="dark">{move || i18n.say("theme-dark", &[])}</option>
                </select>
            </fieldset>
            <fieldset>
                <legend>{move || i18n.say("sound-label", &[])}</legend>
                <p>
                    <input type="checkbox" id="sound-toggle" role="switch"
                        prop:checked=move || data.with(|d| d.settings.sound_on)
                        on:change=toggle_sound />
                    <label for="sound-toggle">{move || i18n.say("sound-label", &[])}</label>
                </p>
                <p>
                    <label for="volume">{move || i18n.say("volume-label", &[])}</label>
                    <input type="range" id="volume" min="0" max="100" step="5"
                        prop:value=move || data.with(|d| d.settings.volume).to_string()
                        on:change=set_volume />
                </p>
            </fieldset>
            <fieldset>
                <legend>{move || i18n.say("clue-view-label", &[])}</legend>
                <button type="button" id="clue-view-pictures"
                    aria-pressed=move || pressed(clue_view() == ClueView::Pictures)
                    on:click=move |_| choose_clue_view(ClueView::Pictures)>{move || i18n.say("clue-view-pictures", &[])}</button>
                <button type="button" id="clue-view-words"
                    aria-pressed=move || pressed(clue_view() == ClueView::Words)
                    on:click=move |_| choose_clue_view(ClueView::Words)>{move || i18n.say("clue-view-words", &[])}</button>
            </fieldset>
            <fieldset>
                <legend>{move || i18n.say("timer-label", &[])}</legend>
                <p>
                    <input type="checkbox" id="timer-toggle" role="switch" aria-describedby="timer-help"
                        prop:checked=move || data.with(|d| d.times.enabled)
                        on:change=toggle_timer />
                    <label for="timer-toggle">{move || i18n.say("timer-toggle", &[])}</label>
                </p>
                <p class="help" id="timer-help">{move || i18n.say("timer-help", &[])}</p>
            </fieldset>
        </main>
    }
}
