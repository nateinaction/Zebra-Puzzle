//! The settings page: language, theme, sound, how clues are shown and the timer.

use leptos::prelude::*;
use zebra_core::language::Language;
use zebra_data::{ClueView, PlayerData, Theme};
use zebra_text::Arg;

use crate::dom_ids;
use crate::i18n::{lang_setting, I18n};
use crate::sound::{self, Cue};
use crate::storage::{commit, Notice};
use crate::toolbar::{theme_attr, Screen};
use crate::ui::{bool_attr, boxed_ev, boxed_fn, say_text, BackButton};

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
    let volume_display = RwSignal::new(data.with_untracked(|d| d.settings.volume));
    Effect::new(move |_| {
        volume_display.set(data.with(|d| d.settings.volume));
    });
    let preview_volume = move |ev| {
        let current = volume_display.get_untracked();
        let value = event_target_value(&ev).parse().unwrap_or(current).min(100);
        volume_display.set(value);
    };
    let set_volume = move |ev| {
        let mut next = data.get_untracked();
        next.settings.volume = event_target_value(&ev)
            .parse()
            .unwrap_or(next.settings.volume)
            .min(100);
        volume_display.set(next.settings.volume);
        let play_preview = next.settings.sound_on;
        let preview_level = next.settings.volume;
        commit(data, notice, next);
        if play_preview {
            sound::play(Cue::Correct, preview_level);
        }
    };
    let volume_text = move || {
        i18n.say(
            "volume-percent",
            &[("percent", Arg::from(volume_display.get()))],
        )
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
    let theme_options = [
        ("system", "theme-system"),
        ("light", "theme-light"),
        ("dark", "theme-dark"),
    ]
    .into_iter()
    .map(|(value, msg)| view! { <option value=value>{say_text(i18n, msg)}</option> })
    .collect_view();
    let clue_view_buttons = [
        (
            "clue-view-pictures",
            ClueView::Pictures,
            "clue-view-pictures",
        ),
        ("clue-view-words", ClueView::Words, "clue-view-words"),
    ]
    .into_iter()
    .map(|(id, mode, msg)| {
        view! {
            <button type="button" id=id
                aria-pressed=boxed_fn(Box::new(move || bool_attr(clue_view() == mode)))
                on:click=boxed_ev(Box::new(move |_| choose_clue_view(mode)))>
                {say_text(i18n, msg)}
            </button>
        }
    })
    .collect_view();
    view! {
        <main class="settings">
            <h2>{say_text(i18n, "settings-title")}</h2>
            <BackButton i18n screen />
            <fieldset>
                <legend>{say_text(i18n, "language-label")}</legend>
                <label for="lang" class="visually-hidden">{say_text(i18n, "language-label")}</label>
                <select id="lang" on:change=boxed_ev(Box::new(choose_language_from_menu)) prop:value=boxed_fn(Box::new(move || i18n.language().tag()))>
                    {language_options}
                </select>
            </fieldset>
            <fieldset>
                <legend>{say_text(i18n, "theme-label")}</legend>
                <label for="theme" class="visually-hidden">{say_text(i18n, "theme-label")}</label>
                <select id="theme" on:change=boxed_ev(Box::new(choose_theme)) prop:value=boxed_fn(Box::new(current_theme))>
                    {theme_options}
                </select>
            </fieldset>
            <fieldset>
                <legend>{say_text(i18n, "sound-label")}</legend>
                <p>
                    <input type="checkbox" id="sound-toggle" role="switch"
                        prop:checked=boxed_fn(Box::new(move || data.with(|d| d.settings.sound_on)))
                        on:change=boxed_ev(Box::new(toggle_sound)) />
                    <label for="sound-toggle">{say_text(i18n, "sound-label")}</label>
                </p>
                <p class="volume-row">
                    <label for="volume">{say_text(i18n, "volume-label")}</label>
                    <input type="range" id="volume" min="0" max="100" step="5"
                        prop:value=boxed_fn(Box::new(move || volume_display.get().to_string()))
                        aria-valuetext=boxed_fn(Box::new(volume_text))
                        on:input=boxed_ev(Box::new(preview_volume))
                        on:change=boxed_ev(Box::new(set_volume)) />
                    <output for="volume" id=dom_ids::VOLUME_VALUE class="volume-value">{boxed_fn(Box::new(volume_text))}</output>
                </p>
            </fieldset>
            <fieldset>
                <legend>{say_text(i18n, "clue-view-label")}</legend>
                {clue_view_buttons}
            </fieldset>
            <fieldset>
                <legend>{say_text(i18n, "timer-label")}</legend>
                <p>
                    <input type="checkbox" id="timer-toggle" role="switch" aria-describedby="timer-help"
                        prop:checked=boxed_fn(Box::new(move || data.with(|d| d.times.enabled)))
                        on:change=boxed_ev(Box::new(toggle_timer)) />
                    <label for="timer-toggle">{say_text(i18n, "timer-toggle")}</label>
                </p>
                <p class="help" id="timer-help">{say_text(i18n, "timer-help")}</p>
            </fieldset>
        </main>
    }
}
