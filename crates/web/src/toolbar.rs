//! The top bar: a hamburger menu at the top left, the game title beside it,
//! and the feedback button at the top right, plus the effects that apply the
//! theme and language to the page.

use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use zebra_data::{PlayerData, Theme};

use crate::dom::{close_on_tab_focusout, focus_id, focus_soon, schedule_tab_exit};
use crate::dom_ids;
use crate::feedback::FeedbackButton;
use crate::i18n::{html_lang, I18n};
use crate::ui::{bool_attr, boxed_ev, boxed_fn, say_text};

/// The menu items on show, in order. Stats is there only while something
/// is being counted.
#[must_use]
pub fn menu_items(stats: bool) -> Vec<&'static str> {
    [
        Some(dom_ids::MENU_NEW),
        stats.then_some(dom_ids::MENU_STATS),
        Some(dom_ids::MENU_SETTINGS),
        Some(dom_ids::MENU_HOWTO),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Next of `items` for arrow / Home / End navigation inside `#menu`.
#[must_use]
pub fn step_menu_item(items: &[&'static str], current: &str, key: &str) -> Option<&'static str> {
    let index = items.iter().position(|&id| id == current);
    let last = items.len().checked_sub(1)?;
    match key {
        "ArrowDown" => {
            let next = index.map_or(0, |i| if i == last { 0 } else { i + 1 });
            items.get(next).copied()
        }
        "ArrowUp" => {
            let prev = index.map_or(last, |i| i.checked_sub(1).unwrap_or(last));
            items.get(prev).copied()
        }
        "Home" => items.first().copied(),
        "End" => items.last().copied(),
        _ => None,
    }
}

/// What the page is showing. The puzzle stays in place, hidden, while another
/// screen is up, so coming back finds it as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Screen {
    /// The puzzle, or the form that starts one.
    Play,
    /// The stats page.
    Stats,
    /// The settings page, which also holds export, import and erase.
    Settings,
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

/// Icon drawn beside a top-bar menu item.
#[derive(Clone, Copy)]
enum MenuIcon {
    New,
    Stats,
    Settings,
    Help,
}

impl MenuIcon {
    const fn path(self) -> &'static str {
        match self {
            Self::New => "M10 4v12M4 10h12",
            Self::Stats => "M4 16v-5M10 16V4M16 16V8",
            Self::Settings => {
                "M3 6h6M13 6h4M3 14h4M11 14h6M13 6a2 2 0 1 1-4 0a2 2 0 1 1 4 0M11 14a2 2 0 1 1-4 0a2 2 0 1 1 4 0"
            }
            Self::Help => "M7 7.5a3 3 0 1 1 4.5 2.6Q10 11 10 12.5M10 16v.01",
        }
    }
}

/// The line drawing beside a menu item. The item's text names it.
fn menu_icon(icon: MenuIcon) -> impl IntoView {
    view! { <svg class="menu-icon" viewBox="0 0 20 20" aria-hidden="true"><path d=icon.path() /></svg> }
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
    /// The player's data, which says whether there is a stats page.
    data: RwSignal<PlayerData>,
    /// The screen being shown.
    screen: RwSignal<Screen>,
    /// Whether the feedback notes dialog is open.
    feedback_open: RwSignal<bool>,
) -> impl IntoView {
    let menu = RwSignal::new(false);
    let menu_tabbing = StoredValue::new(false);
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
            on:keydown=boxed_ev(Box::new(move |ev: web_sys::KeyboardEvent| {
                if ev.key() == "Escape" && menu.get_untracked() {
                    ev.stop_propagation();
                    close();
                }
            }))
        >
            <button
                type="button"
                id=dom_ids::MENU_BUTTON
                aria-label=say_text(i18n, "menu-label")
                aria-controls=dom_ids::MENU
                aria-expanded=boxed_fn(Box::new(move || bool_attr(menu.get())))
                on:click=boxed_ev(Box::new(move |_| {
                    if menu.get_untracked() {
                        menu.set(false);
                    } else {
                        menu.set(true);
                        focus_soon(dom_ids::MENU_NEW.to_string());
                    }
                }))
            ></button>
            <h1>{say_text(i18n, "title")}</h1>
            <FeedbackButton i18n open=feedback_open />
            <Show when=boxed_fn(Box::new(move || menu.get()))>
                // A tap anywhere else closes the menu.
                <div class="menu-scrim" on:click=boxed_ev(Box::new(move |_| menu.set(false)))></div>
                <nav
                    id=dom_ids::MENU
                    class="menu"
                    aria-label=say_text(i18n, "menu-label")
                    on:keydown=boxed_ev(Box::new(move |ev: web_sys::KeyboardEvent| {
                        let key = ev.key();
                        if key == "Tab" {
                            schedule_tab_exit(menu_tabbing, "#menu", move || {
                                let _ = menu.try_set(false);
                            });
                            return;
                        }
                        let current = ev
                            .target()
                            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                            .map(|e| e.id())
                            .unwrap_or_default();
                        let items = menu_items(data.with_untracked(PlayerData::counts_anything));
                        if let Some(target) = step_menu_item(&items, &current, &key) {
                            ev.prevent_default();
                            focus_id(target);
                        }
                    }))
                    on:focusout=boxed_ev(Box::new(move |ev: web_sys::FocusEvent| {
                        close_on_tab_focusout(menu_tabbing, &ev, || {
                            let _ = menu.try_set(false);
                        });
                    }))
                >
                    <button type="button" id=dom_ids::MENU_NEW on:click=boxed_ev(Box::new(move |_| new_puzzle()))>
                        {menu_icon(MenuIcon::New)}
                        {say_text(i18n, "new-puzzle")}
                    </button>
                    {[
                        (dom_ids::MENU_STATS, Screen::Stats, MenuIcon::Stats, "stats-title"),
                        (dom_ids::MENU_SETTINGS, Screen::Settings, MenuIcon::Settings, "menu-settings"),
                        (dom_ids::MENU_HOWTO, Screen::Help, MenuIcon::Help, "help-open"),
                    ]
                    .into_iter()
                    .filter(|&(id, _, _, _)| {
                        id != dom_ids::MENU_STATS || data.with_untracked(PlayerData::counts_anything)
                    })
                    .map(|(id, target, icon, msg)| {
                        view! {
                            <button type="button" id=id on:click=boxed_ev(Box::new(move |_| go(target)))>
                                {menu_icon(icon)}
                                {say_text(i18n, msg)}
                            </button>
                        }
                    })
                    .collect_view()}
                </nav>
            </Show>
        </header>
    }
}

#[cfg(test)]
mod tests {
    use super::{menu_items, step_menu_item, theme_attr};
    use crate::dom_ids;
    use zebra_data::Theme;

    #[test]
    fn the_system_theme_sets_no_attribute() {
        assert_eq!(theme_attr(Theme::System), None);
        assert_eq!(theme_attr(Theme::Light), Some("light"));
        assert_eq!(theme_attr(Theme::Dark), Some("dark"));
    }

    #[test]
    fn menu_arrows_step_and_wrap_between_items() {
        // With stats off the arrows pass from New puzzle straight to Settings.
        assert_eq!(
            step_menu_item(&menu_items(false), dom_ids::MENU_NEW, "ArrowDown"),
            Some(dom_ids::MENU_SETTINGS)
        );
        assert_eq!(step_menu_item(&[], dom_ids::MENU_NEW, "ArrowDown"), None);
        assert_eq!(
            step_menu_item(&menu_items(true), dom_ids::MENU_NEW, "ArrowDown"),
            Some(dom_ids::MENU_STATS)
        );
        assert_eq!(
            step_menu_item(&menu_items(true), dom_ids::MENU_HOWTO, "ArrowDown"),
            Some(dom_ids::MENU_NEW)
        );
        assert_eq!(
            step_menu_item(&menu_items(true), dom_ids::MENU_NEW, "ArrowUp"),
            Some(dom_ids::MENU_HOWTO)
        );
        assert_eq!(
            step_menu_item(&menu_items(true), dom_ids::MENU_SETTINGS, "ArrowUp"),
            Some(dom_ids::MENU_STATS)
        );
        assert_eq!(
            step_menu_item(&menu_items(true), dom_ids::MENU_STATS, "Home"),
            Some(dom_ids::MENU_NEW)
        );
        assert_eq!(
            step_menu_item(&menu_items(true), dom_ids::MENU_NEW, "End"),
            Some(dom_ids::MENU_HOWTO)
        );
        assert_eq!(
            step_menu_item(&menu_items(true), dom_ids::MENU_NEW, "Enter"),
            None
        );
    }
}
