//! PROTOTYPE, throwaway: layout experiments chosen from the address.
//!
//! `?clues=dock|sticky` keeps the clues in view. `?cells=lines|bands` makes
//! rows and columns easier to tell apart. The two combine, and no parameter is
//! today's look. Small bars at the bottom of the screen switch between them.
#![allow(clippy::format_collect)] // throwaway code

type Variants = [(&'static str, &'static str)];

const CLUES: &Variants = &[
    ("", "Today"),
    ("dock", "A: Dock"),
    ("sticky", "B: Sticky board"),
];
const CELLS: &Variants = &[("", "Today"), ("lines", "A: Lines"), ("bands", "B: Bands")];

fn param(search: &str, name: &str) -> String {
    let prefix = format!("{name}=");
    search
        .trim_start_matches('?')
        .split('&')
        .find_map(|kv| kv.strip_prefix(prefix.as_str()))
        .unwrap_or("")
        .to_string()
}

/// Reads the variants from the address and puts the switchers on the page.
pub fn install() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let search = window.location().search().unwrap_or_default();
    let clues = param(&search, "clues");
    let cells = param(&search, "cells");
    if let Some(root) = document.document_element() {
        // A refused attribute leaves today's look, which is fine here.
        let _ = root.set_attribute("data-clues", &clues);
        let _ = root.set_attribute("data-cells", &cells);
    }
    let bars = [("clues", CLUES, &clues, 4), ("cells", CELLS, &cells, 36)];
    for (name, variants, current, bottom) in bars {
        let Ok(bar) = document.create_element("nav") else {
            continue;
        };
        let _ = bar.set_attribute("class", &format!("proto-bar proto-{name}"));
        let links: String = variants
            .iter()
            .map(|(key, label)| {
                let on = if key == current {
                    " aria-current=\"true\""
                } else {
                    ""
                };
                let (c, k) = if name == "clues" {
                    (*key, cells.as_str())
                } else {
                    (clues.as_str(), *key)
                };
                let href = format!("?c=4&p=5&o=0&seed=3&failure=warning&clues={c}&cells={k}");
                format!("<a href=\"{href}\"{on}>{name}: {label}</a>")
            })
            .collect();
        bar.set_inner_html(&links);
        let _ = bar.set_attribute("data-bottom", &bottom.to_string());
        if let Some(body) = document.body() {
            let _ = body.append_child(&bar);
        }
    }
}
