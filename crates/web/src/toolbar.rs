//! Theme and language controls, and the effects that apply them to the page.

use leptos::prelude::*;
use zebra_core::language::Language;
use zebra_data::{PlayerData, Theme};

use crate::i18n::{html_lang, lang_setting, I18n};
use crate::storage::{commit, Notice};

/// The `data-theme` attribute value, or `None` to follow the system.
#[must_use]
pub const fn theme_attr(theme: Theme) -> Option<&'static str> {
    match theme {
        Theme::System => None,
        Theme::Light => Some("light"),
        Theme::Dark => Some("dark"),
    }
}

/// Applies the theme and the language to the document. Call once at the top.
pub fn apply_to_document(i18n: I18n, data: RwSignal<PlayerData>) {
    Effect::new(move |_| {
        let theme = data.with(|d| d.settings.theme);
        let lang = html_lang(i18n.language());
        let Some(root) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        else {
            return;
        };
        // A failed attribute write leaves the previous theme, which is safe.
        let _ = match theme_attr(theme) {
            Some(value) => root.set_attribute("data-theme", value),
            None => root.remove_attribute("data-theme"),
        };
        let _ = root.set_attribute("lang", lang);
    });
}

/// The language buttons and the theme choice.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn Toolbar(
    /// The language in force.
    i18n: I18n,
    /// The player's data.
    data: RwSignal<PlayerData>,
    /// The storage notice.
    notice: RwSignal<Option<Notice>>,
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
    let current = move || theme_attr(data.with(|d| d.settings.theme)).unwrap_or("system");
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
    view! {
        <div class="toolbar" role="group" aria-label=move || i18n.say("toolbar-label", &[])>
            <span role="group" aria-label=move || i18n.say("language-label", &[])>
                <button type="button" lang="en" id="lang-en"
                    aria-pressed=move || if i18n.language() == Language::English { "true" } else { "false" }
                    on:click=move |_| choose_language(Language::English)>"English"</button>
                <button type="button" lang="es" id="lang-es"
                    aria-pressed=move || if i18n.language() == Language::Spanish { "true" } else { "false" }
                    on:click=move |_| choose_language(Language::Spanish)>"Español"</button>
            </span>
            <a id="help-link" href="?help=1">{move || i18n.say("help-open", &[])}</a>
            <label for="theme">{move || i18n.say("theme-label", &[])}</label>
            <select id="theme" on:change=choose_theme prop:value=current>
                <option value="system">{move || i18n.say("theme-system", &[])}</option>
                <option value="light">{move || i18n.say("theme-light", &[])}</option>
                <option value="dark">{move || i18n.say("theme-dark", &[])}</option>
            </select>
            <input type="checkbox" id="sound-toggle" role="switch"
                prop:checked=move || data.with(|d| d.settings.sound_on)
                on:change=toggle_sound />
            <label for="sound-toggle">{move || i18n.say("sound-label", &[])}</label>
            <label for="volume">{move || i18n.say("volume-label", &[])}</label>
            <input type="range" id="volume" min="0" max="100" step="5"
                prop:value=move || data.with(|d| d.settings.volume).to_string()
                on:change=set_volume />
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::theme_attr;
    use zebra_data::Theme;

    #[test]
    fn the_system_theme_sets_no_attribute() {
        assert_eq!(theme_attr(Theme::System), None);
        assert_eq!(theme_attr(Theme::Light), Some("light"));
        assert_eq!(theme_attr(Theme::Dark), Some("dark"));
    }
}
