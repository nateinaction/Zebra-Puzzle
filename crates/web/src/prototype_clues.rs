//! PROTOTYPE, throwaway: layouts that keep the clues in view while playing.
//! Pick one with `?clues=dock` (clues pinned to the bottom of the screen) or
//! `?clues=sticky` (the board pinned to the top while the clues scroll under
//! it). No parameter is today's layout. A small bar at the bottom switches.

#![allow(clippy::format_collect)] // throwaway code

const VARIANTS: [(&str, &str); 3] = [
    ("", "Today"),
    ("dock", "A: Dock"),
    ("sticky", "B: Sticky board"),
];

/// Reads the variant from the address and puts the switcher on the page.
pub fn install() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let search = window.location().search().unwrap_or_default();
    let current = search
        .trim_start_matches('?')
        .split('&')
        .find_map(|kv| kv.strip_prefix("clues="))
        .unwrap_or("")
        .to_string();
    if let Some(root) = document.document_element() {
        // A refused attribute leaves today's layout, which is fine here.
        let _ = root.set_attribute("data-clues", &current);
    }
    let Ok(bar) = document.create_element("nav") else {
        return;
    };
    let _ = bar.set_attribute("class", "proto-bar");
    let links: String = VARIANTS
        .iter()
        .map(|(key, label)| {
            let on = if *key == current {
                " aria-current=\"true\""
            } else {
                ""
            };
            let href = if key.is_empty() {
                "?".to_string()
            } else {
                format!("?clues={key}")
            };
            format!("<a href=\"{href}\"{on}>{label}</a>")
        })
        .collect();
    bar.set_inner_html(&links);
    if let Some(body) = document.body() {
        let _ = body.append_child(&bar);
    }
}
