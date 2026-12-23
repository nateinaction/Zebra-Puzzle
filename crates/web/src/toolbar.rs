//! The top bar: a hamburger menu at the top left, the game title beside it,
//! and the feedback button at the top right, plus the effects that apply the
//! theme and language to the page.

use leptos::prelude::*;
use zebra_data::{PlayerData, Theme};

use crate::dom::focus_soon;
use crate::dom_ids;
use crate::feedback::FeedbackButton;
use crate::i18n::{html_lang, I18n};
use crate::ui::bool_attr;

/// What the page is showing. The puzzle stays in place, hidden, while another
/// screen is up, so coming back finds it as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// The puzzle, or the form that starts one.
    Play,
    /// The settings page.
    Settings,
    /// "Your data": totals, tile sets, export, import and erase.
    Data,
    /// The "How to play" page.
    Help,
}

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
        if let Err(e) = match theme_attr(theme) {
            Some(value) => root.set_attribute("data-theme", value),
            None => root.remove_attribute("data-theme"),
        } {
            tracing::warn!(error = ?e, "could not apply the theme");
        }
        if let Err(e) = root.set_attribute("lang", lang) {
            tracing::warn!(lang, error = ?e, "could not set the page language");
        }
    });
}

/// Reloads the page at its own path, which drops the puzzle code and shows the form.
pub fn new_puzzle() {
    if let Some(w) = web_sys::window() {
        let path = w.location().pathname().unwrap_or_else(|e| {
            tracing::warn!(error = ?e, "could not read the page path");
            String::new()
        });
        // A failed navigation leaves the current puzzle on screen.
        if let Err(e) = w.location().set_href(&path) {
            tracing::warn!(error = ?e, "could not open a new puzzle");
        }
    }
}

/// The top bar with the hamburger menu, game title, and feedback button.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn TopBar(
    /// The language in force.
    i18n: I18n,
    /// The screen being shown.
    screen: RwSignal<Screen>,
    /// Whether the feedback notes dialog is open.
    feedback_open: RwSignal<bool>,
) -> impl IntoView {
    let menu = RwSignal::new(false);
    let close = move || {
        menu.set(false);
        focus_soon(dom_ids::MENU_BUTTON.to_string());
    };
    let go = move |to: Screen| {
        menu.set(false);
        screen.set(to);
        focus_soon(dom_ids::SCREEN_BACK.to_string());
    };
    view! {
        <header
            class="topbar"
            on:keydown=move |ev: web_sys::KeyboardEvent| {
                if ev.key() == "Escape" && menu.get_untracked() {
                    ev.stop_propagation();
                    close();
                }
            }
        >
            <button
                type="button"
                id=dom_ids::MENU_BUTTON
                aria-label=move || i18n.say("menu-label", &[])
                aria-controls=dom_ids::MENU
                aria-expanded=move || bool_attr(menu.get())
                on:click=move |_| {
                    if menu.get_untracked() {
                        menu.set(false);
                    } else {
                        menu.set(true);
                        focus_soon(dom_ids::MENU_NEW.to_string());
                    }
                }
            ></button>
            <h1>{move || i18n.say("title", &[])}</h1>
            <FeedbackButton i18n open=feedback_open />
            <Show when=move || menu.get()>
                // A tap anywhere else closes the menu.
                <div class="menu-scrim" on:click=move |_| menu.set(false)></div>
                <nav id=dom_ids::MENU class="menu" aria-label=move || i18n.say("menu-label", &[])>
                    <button type="button" id=dom_ids::MENU_NEW on:click=move |_| new_puzzle()>
                        {move || i18n.say("new-puzzle", &[])}
                    </button>
                    <button type="button" id=dom_ids::MENU_SETTINGS on:click=move |_| go(Screen::Settings)>
                        {move || i18n.say("menu-settings", &[])}
                    </button>
                    <button type="button" id=dom_ids::MENU_DATA on:click=move |_| go(Screen::Data)>
                        {move || i18n.say("data-heading", &[])}
                    </button>
                    <button type="button" id=dom_ids::MENU_HOWTO on:click=move |_| go(Screen::Help)>
                        {move || i18n.say("help-open", &[])}
                    </button>
                </nav>
            </Show>
        </header>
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
