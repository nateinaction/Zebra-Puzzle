//! PROTOTYPE, throwaway: layout experiments chosen from the address.
//!
//! `?clues=drawer|pager` tries ways of keeping the clues in view, both with
//! filter chips. `?cells=lines|bands` makes cells easier to tell apart. They
//! combine, and no parameter is today's look. Bars at the bottom switch.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use std::cell::{RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::set_interval;
use leptos::wasm_bindgen::closure::Closure;
use leptos::wasm_bindgen::convert::FromWasmAbi;
use leptos::wasm_bindgen::JsCast;
use web_sys::{Document, Element};

type Variants = [(&'static str, &'static str)];

const CLUES: &Variants = &[("", "Today"), ("drawer", "A: Drawer"), ("pager", "B: Pager")];
const CELLS: &Variants = &[("", "Today"), ("lines", "A: Lines"), ("bands", "B: Bands")];

/// Which clues show, and where the pager is.
#[derive(Default)]
struct State {
    off_kinds: Vec<String>,
    hide_used: bool,
    only_lit: bool,
    paged: bool,
    start: usize,
    size: usize,
    history: Vec<usize>,
}

type Shared = Rc<RefCell<State>>;

fn param(search: &str, name: &str) -> String {
    let prefix = format!("{name}=");
    search
        .trim_start_matches('?')
        .split('&')
        .find_map(|kv| kv.strip_prefix(prefix.as_str()))
        .unwrap_or("")
        .to_string()
}

fn make(document: &Document, tag: &str, class: &str, html: &str) -> Option<Element> {
    let el = document.create_element(tag).ok()?;
    let _ = el.set_attribute("class", class);
    el.set_inner_html(html);
    document.body()?.append_child(&el).ok()?;
    Some(el)
}

fn on<E: JsCast + FromWasmAbi + 'static>(target: &Element, event: &str, f: impl FnMut(E) + 'static) {
    let cb = Closure::<dyn FnMut(E)>::new(f);
    let _ = target.add_event_listener_with_callback(event, cb.as_ref().unchecked_ref());
    cb.forget();
}

fn clues(document: &Document) -> Vec<Element> {
    let Ok(list) = document.query_selector_all(".clue-panel .clue") else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|i| list.item(i).and_then(|n| n.dyn_into::<Element>().ok()))
        .collect()
}

/// Hides the clues the filters rule out and, when paged, shows the page.
fn apply(document: &Document, state: &Shared) {
    let all = clues(document);
    let mut s = state.borrow_mut();
    let passing: Vec<&Element> = all
        .iter()
        .filter(|el| {
            let kind = el.get_attribute("data-kind").unwrap_or_default();
            let used = el.get_attribute("data-used").as_deref() == Some("true");
            let lit = el.get_attribute("data-lit").as_deref() == Some("true");
            !s.off_kinds.contains(&kind) && !(s.hide_used && used) && !(s.only_lit && !lit)
        })
        .collect();
    for el in &all {
        let _ = el.remove_attribute("data-hide");
        let _ = el.remove_attribute("data-cur");
    }
    for el in &all {
        if !passing.iter().any(|p| *p == el) {
            let _ = el.set_attribute("data-hide", "1");
        }
    }
    if !s.paged {
        return;
    }
    if s.start >= passing.len() {
        s.start = 0;
        s.history.clear();
    }
    let panel = document.query_selector(".clue-panel").ok().flatten();
    let mut shown = 0;
    for el in passing.iter().skip(s.start) {
        let _ = el.set_attribute("data-cur", "1");
        shown += 1;
        let overflow = panel.as_ref().is_some_and(|p| p.scroll_height() > p.client_height());
        if overflow && shown > 1 {
            let _ = el.remove_attribute("data-cur");
            shown -= 1;
            break;
        }
    }
    s.size = shown.max(1);
    if let Ok(Some(label)) = document.query_selector(".proto-count") {
        let text = if passing.is_empty() {
            "no clues match".to_string()
        } else {
            format!("{}-{} of {}", s.start + 1, s.start + shown, passing.len())
        };
        label.set_text_content(Some(&text));
    }
}

fn chip(document: &Document, bar: &Element, label: &str, pressed: bool, state: &Shared, toggle: impl Fn(&mut State) + 'static) {
    let Ok(button) = document.create_element("button") else {
        return;
    };
    button.set_text_content(Some(label));
    let _ = button.set_attribute("aria-pressed", if pressed { "true" } else { "false" });
    let (doc, st, b) = (document.clone(), state.clone(), button.clone());
    on::<web_sys::Event>(&button, "click", move |_| {
        toggle(&mut st.borrow_mut());
        st.borrow_mut().start = 0;
        st.borrow_mut().history.clear();
        let now = b.get_attribute("aria-pressed").as_deref() != Some("true");
        let _ = b.set_attribute("aria-pressed", if now { "true" } else { "false" });
        apply(&doc, &st);
    });
    let _ = bar.append_child(&button);
}

/// Builds the chips once the clues are on the page: one per kind of clue
/// (pressed means shown), plus "hide crossed out" and "highlighted only".
fn build_chips(document: &Document, bar: &Element, state: &Shared) {
    if bar.child_element_count() > 0 {
        return;
    }
    let mut kinds: Vec<String> = Vec::new();
    for el in clues(document) {
        let k = el.get_attribute("data-kind").unwrap_or_default();
        if !kinds.contains(&k) {
            kinds.push(k);
        }
    }
    if kinds.is_empty() {
        return;
    }
    for k in kinds {
        let k2 = k.clone();
        chip(document, bar, &k, true, state, move |s| {
            if let Some(i) = s.off_kinds.iter().position(|x| *x == k2) {
                s.off_kinds.remove(i);
            } else {
                s.off_kinds.push(k2.clone());
            }
        });
    }
    chip(document, bar, "hide crossed out", false, state, |s| s.hide_used = !s.hide_used);
    chip(document, bar, "highlighted only", false, state, |s| s.only_lit = !s.only_lit);
}

fn drawer(document: &Document) {
    let Some(tab) = make(document, "button", "proto-tab", "Clues") else {
        return;
    };
    let doc = document.clone();
    on::<web_sys::Event>(&tab, "click", move |_| {
        if let Some(root) = doc.document_element() {
            let open = root.get_attribute("data-drawer").as_deref() == Some("open");
            let _ = root.set_attribute("data-drawer", if open { "" } else { "open" });
        }
    });
}

fn pager(document: &Document, state: &Shared) {
    let Some(bar) = make(
        document,
        "div",
        "proto-pager",
        "<button class=\"prev\">&larr;</button><span class=\"proto-count\"></span><button class=\"next\">&rarr;</button>",
    ) else {
        return;
    };
    for (sel, forward) in [(".prev", false), (".next", true)] {
        let Ok(Some(button)) = bar.query_selector(sel) else {
            continue;
        };
        let (doc, st) = (document.clone(), state.clone());
        on::<web_sys::Event>(&button, "click", move |_| {
            {
                let mut s = st.borrow_mut();
                if forward {
                    let next = s.start + s.size;
                    let here = s.start;
                    s.history.push(here);
                    s.start = next;
                } else if let Some(back) = s.history.pop() {
                    s.start = back;
                }
            }
            apply(&doc, &st);
        });
    }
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
    let clue_variant = param(&search, "clues");
    let cells = param(&search, "cells");
    if let Some(root) = document.document_element() {
        let _ = root.set_attribute("data-clues", &clue_variant);
        let _ = root.set_attribute("data-cells", &cells);
    }
    let state: Shared = Rc::new(RefCell::new(State {
        paged: clue_variant == "pager",
        ..State::default()
    }));
    if clue_variant == "drawer" || clue_variant == "pager" {
        if clue_variant == "drawer" {
            drawer(&document);
        } else {
            pager(&document, &state);
        }
        if let Some(bar) = make(&document, "div", "proto-filters", "") {
            let (doc, st) = (document.clone(), state.clone());
            // Crossing a clue out redraws the list, so the filters are applied again.
            let _ = set_interval(
                move || {
                    build_chips(&doc, &bar, &st);
                    apply(&doc, &st);
                },
                Duration::from_millis(400),
            );
        }
    }
    for (name, variants, current) in [("clues", CLUES, &clue_variant), ("cells", CELLS, &cells)] {
        let links: String = variants
            .iter()
            .map(|(key, label)| {
                let sel = if key == current { " aria-current=\"true\"" } else { "" };
                let (c, k) = if name == "clues" { (*key, cells.as_str()) } else { (clue_variant.as_str(), *key) };
                let href = format!("?c=4&p=5&o=0&seed=3&failure=warning&clues={c}&cells={k}");
                format!("<a href=\"{href}\"{sel}>{label}</a>")
            })
            .collect();
        make(&document, "nav", &format!("proto-bar proto-{name}"), &links);
    }
}
