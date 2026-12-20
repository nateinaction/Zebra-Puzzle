//! PROTOTYPE, throwaway: layout experiments chosen from the address.
//!
//! `?clues=ticker|drawer|float|pager` tries ways of keeping the clues in view.
//! `?cells=lines|bands` makes rows and columns easier to tell apart. They
//! combine, and no parameter is today's look. Bars at the bottom switch.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::set_interval;
use leptos::wasm_bindgen::closure::Closure;
use leptos::wasm_bindgen::convert::FromWasmAbi;
use leptos::wasm_bindgen::JsCast;
use web_sys::{Document, Element, HtmlElement, PointerEvent};

type Variants = [(&'static str, &'static str)];

const CLUES: &Variants = &[
    ("", "Today"),
    ("ticker", "A: Ticker"),
    ("drawer", "B: Drawer"),
    ("float", "C: Floating"),
    ("pager", "D: One at a time"),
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

/// The drawer: a tab on the right edge that slides the clues over the board.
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

/// The floating window: drag the handle anywhere.
fn float(document: &Document) {
    let Some(handle) = make(document, "div", "proto-drag", "&#x2807; Clues - drag me") else {
        return;
    };
    let grab = Rc::new(Cell::new(None::<(f64, f64)>));
    let h = handle.clone();
    let g = grab.clone();
    on::<PointerEvent>(&handle, "pointerdown", move |e| {
        let r = h.get_bounding_client_rect();
        g.set(Some((f64::from(e.client_x()) - r.left(), f64::from(e.client_y()) - r.top())));
        let _ = h.set_pointer_capture(e.pointer_id());
    });
    let doc = document.clone();
    let g = grab.clone();
    on::<PointerEvent>(&handle, "pointermove", move |e| {
        let Some((ox, oy)) = g.get() else {
            return;
        };
        if let Some(root) = doc.document_element().and_then(|r| r.dyn_into::<HtmlElement>().ok()) {
            let s = root.style();
            let _ = s.set_property("--fx", &format!("{}px", f64::from(e.client_x()) - ox));
            let _ = s.set_property("--fy", &format!("{}px", f64::from(e.client_y()) - oy));
        }
    });
    on::<PointerEvent>(&handle, "pointerup", move |_| grab.set(None));
}

/// Shows one clue at a time; returns the index it settled on.
fn show(document: &Document, wanted: isize) -> isize {
    let Ok(list) = document.query_selector_all(".clue-panel .clue") else {
        return 0;
    };
    let n = list.length() as isize;
    if n == 0 {
        return 0;
    }
    let i = wanted.rem_euclid(n);
    for k in 0..n {
        if let Some(el) = list.item(k as u32).and_then(|x| x.dyn_into::<Element>().ok()) {
            if k == i {
                let _ = el.set_attribute("data-cur", "1");
            } else {
                let _ = el.remove_attribute("data-cur");
            }
        }
    }
    if let Ok(Some(label)) = document.query_selector(".proto-count") {
        label.set_text_content(Some(&format!("clue {} of {n}", i + 1)));
    }
    i
}

fn pager(document: &Document) {
    let Some(bar) = make(
        document,
        "div",
        "proto-pager",
        "<button class=\"prev\">&larr;</button><span class=\"proto-count\"></span><button class=\"next\">&rarr;</button>",
    ) else {
        return;
    };
    let at = Rc::new(Cell::new(0isize));
    for (sel, step) in [(".prev", -1isize), (".next", 1)] {
        let Ok(Some(button)) = bar.query_selector(sel) else {
            continue;
        };
        let (doc, at) = (document.clone(), at.clone());
        on::<web_sys::Event>(&button, "click", move |_| at.set(show(&doc, at.get() + step)));
    }
    // Crossing a clue out redraws the list, so the choice is applied again.
    let (doc, at) = (document.clone(), at);
    let _ = set_interval(move || at.set(show(&doc, at.get())), Duration::from_millis(400));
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
        let _ = root.set_attribute("data-clues", &clues);
        let _ = root.set_attribute("data-cells", &cells);
    }
    match clues.as_str() {
        "drawer" => drawer(&document),
        "float" => float(&document),
        "pager" => pager(&document),
        _ => {}
    }
    for (name, variants, current) in [("clues", CLUES, &clues), ("cells", CELLS, &cells)] {
        let links: String = variants
            .iter()
            .map(|(key, label)| {
                let sel = if key == current { " aria-current=\"true\"" } else { "" };
                let (c, k) = if name == "clues" { (*key, cells.as_str()) } else { (clues.as_str(), *key) };
                let href = format!("?c=4&p=5&o=0&seed=3&failure=warning&clues={c}&cells={k}");
                format!("<a href=\"{href}\"{sel}>{label}</a>")
            })
            .collect();
        make(&document, "nav", &format!("proto-bar proto-{name}"), &links);
    }

}
