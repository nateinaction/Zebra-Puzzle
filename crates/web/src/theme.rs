//! Document-level theme and language effects: sets `data-theme` and `lang` on
//! the root element and keeps `<meta name="theme-color">` in sync with the
//! active theme override.

use leptos::prelude::*;
use zebra_data::{PlayerData, Theme};

use crate::i18n::{html_lang, I18n};

/// The `data-theme` attribute value, or `None` to follow the system.
#[must_use]
pub const fn theme_attr(theme: Theme) -> Option<&'static str> {
    match theme {
        Theme::System => None,
        Theme::Light | Theme::Dark => Some(theme.token()),
    }
}

/// The `media` attributes for the light and dark `<meta name="theme-color">`
/// elements, matching `(light_media, dark_media)`.
#[must_use]
pub const fn theme_color_media(theme: Theme) -> (&'static str, &'static str) {
    match theme {
        Theme::System => (
            "(prefers-color-scheme: light)",
            "(prefers-color-scheme: dark)",
        ),
        Theme::Light => ("all", "not all"),
        Theme::Dark => ("not all", "all"),
    }
}

fn sync_theme_color(doc: &web_sys::Document, theme: Theme) {
    let (light_media, dark_media) = theme_color_media(theme);
    for (scheme, media) in [
        (Theme::Light.token(), light_media),
        (Theme::Dark.token(), dark_media),
    ] {
        let selector = format!("meta[name=\"theme-color\"][data-scheme=\"{scheme}\"]");
        if let Ok(Some(meta)) = doc.query_selector(&selector) {
            if let Err(e) = meta.set_attribute("media", media) {
                tracing::warn!(scheme, error = ?e, "could not update theme-color media");
            }
        }
    }
}

/// Applies the theme, theme-color metadata, and language to the document.
/// Call once at the top of the app.
pub fn apply_to_document(i18n: I18n, data: RwSignal<PlayerData>) {
    let theme = Memo::new(move |_| data.with(|d| d.settings.theme));
    Effect::new(move |_| {
        let theme = theme.get();
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let Some(root) = doc.document_element() else {
            return;
        };
        // A failed attribute write leaves the previous theme, which is safe.
        if let Err(e) = match theme_attr(theme) {
            Some(value) => root.set_attribute("data-theme", value),
            None => root.remove_attribute("data-theme"),
        } {
            tracing::warn!(error = ?e, "could not apply the theme");
        }
        sync_theme_color(&doc, theme);
    });
    Effect::new(move |_| {
        let lang = html_lang(i18n.language());
        let Some(root) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        else {
            return;
        };
        if let Err(e) = root.set_attribute("lang", lang) {
            tracing::warn!(lang, error = ?e, "could not set the page language");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{theme_attr, theme_color_media};
    use zebra_data::Theme;

    #[test]
    fn the_system_theme_sets_no_attribute() {
        assert_eq!(theme_attr(Theme::System), None);
        assert_eq!(theme_attr(Theme::Light), Some("light"));
        assert_eq!(theme_attr(Theme::Dark), Some("dark"));
    }

    #[test]
    fn theme_color_media_tracks_explicit_overrides_and_system_default() {
        assert_eq!(
            theme_color_media(Theme::System),
            (
                "(prefers-color-scheme: light)",
                "(prefers-color-scheme: dark)"
            )
        );
        assert_eq!(theme_color_media(Theme::Light), ("all", "not all"));
        assert_eq!(theme_color_media(Theme::Dark), ("not all", "all"));
    }
}
