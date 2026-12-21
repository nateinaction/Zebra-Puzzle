//! PROTOTYPE, throwaway: a pager that keeps the clues in view.
//!
//! The clues sit in a dock at the bottom of the screen. It shows as many as
//! fit, a page at a time, and is as tall as the clues it shows. Chips filter by
//! kind of clue and bring back crossed-out clues. The arrow at the left folds
//! the dock away, leaving one thin bar.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::set_interval;
use leptos::wasm_bindgen::closure::Closure;
use leptos::wasm_bindgen::convert::FromWasmAbi;
use leptos::wasm_bindgen::JsCast;
use web_sys::{Document, Element, HtmlElement};

/// Which clues show, and where the pager is.
#[derive(Default)]
struct State {
    /// Kinds of clue switched off, by their `data-kind`.
    off_kinds: Vec<String>,
    /// Crossed-out clues are tucked away unless this is set.
    show_hidden: bool,
    collapsed: bool,
    start: usize,
    size: usize,
    history: Vec<usize>,
}

type Shared = Rc<RefCell<State>>;

fn on<E: JsCast + FromWasmAbi + 'static>(
    target: &Element,
    event: &str,
    f: impl FnMut(E) + 'static,
) {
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

fn set_var(document: &Document, name: &str, px: i32) {
    if let Some(root) = document
        .document_element()
        .and_then(|r| r.dyn_into::<HtmlElement>().ok())
    {
        let _ = root.style().set_property(name, &format!("{px}px"));
    }
}

fn height(document: &Document, selector: &str) -> i32 {
    document
        .query_selector(selector)
        .ok()
        .flatten()
        .and_then(|e| e.dyn_into::<HtmlElement>().ok())
        .map_or(0, |e| e.offset_height())
}

/// Hides the clues the filters rule out and shows the current page.
fn apply(document: &Document, state: &Shared) {
    let all = clues(document);
    let mut s = state.borrow_mut();
    if let Some(root) = document.document_element() {
        let _ = root.set_attribute("data-collapsed", if s.collapsed { "true" } else { "false" });
        let _ = root.set_attribute(
            "data-noclues",
            if all.is_empty() || all[0].closest("[hidden]").ok().flatten().is_some() {
                "true"
            } else {
                "false"
            },
        );
    }
    let passing: Vec<&Element> = all
        .iter()
        .filter(|el| {
            let kind = el.get_attribute("data-kind").unwrap_or_default();
            let used = el.get_attribute("data-used").as_deref() == Some("true");
            !s.off_kinds.contains(&kind) && (s.show_hidden || !used)
        })
        .collect();
    for el in &all {
        let _ = el.remove_attribute("data-cur");
        if passing.iter().any(|p| *p == el) {
            let _ = el.remove_attribute("data-hide");
        } else {
            let _ = el.set_attribute("data-hide", "1");
        }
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
        // The panel is as tall as its clues up to a limit; past it, they overflow.
        let overflow = panel
            .as_ref()
            .is_some_and(|p| p.scroll_height() > p.client_height());
        if overflow && shown > 1 {
            let _ = el.remove_attribute("data-cur");
            shown -= 1;
            break;
        }
    }
    s.size = shown.max(1);
    // Say so when the filters leave nothing to show.
    if let Ok(Some(note)) = document.query_selector(".proto-empty") {
        let text = if !passing.is_empty() || all.is_empty() {
            ""
        } else if all
            .iter()
            .all(|el| el.get_attribute("data-used").as_deref() == Some("true"))
            && !s.show_hidden
        {
            "Every clue is crossed out. Turn on \"show hidden\" to see them."
        } else {
            "No clues match these filters. Turn a filter back on to see more."
        };
        note.set_text_content(Some(text));
    }
    // An arrow is off when there is nothing further that way, or the clues are folded.
    let at_start = s.start == 0;
    let at_end = s.start + shown >= passing.len();
    let folded = s.collapsed;
    let flag = |name: &str| {
        document
            .document_element()
            .and_then(|r| r.get_attribute(name))
            .as_deref()
            == Some("true")
    };
    for (sel, off) in [
        (".undo", !flag("data-undo")),
        (".prev", folded || at_start),
        (".next", folded || at_end),
    ] {
        if let Ok(Some(button)) = document.query_selector(sel) {
            let _ = if off {
                button.set_attribute("disabled", "")
            } else {
                button.remove_attribute("disabled")
            };
        }
    }
    if let Ok(Some(fold)) = document.query_selector(".proto-fold") {
        fold.set_text_content(Some(if s.collapsed {
            "show clues \u{25B4}"
        } else {
            "hide clues \u{25BE}"
        }));
    }
    drop(s);
    // The page leaves room for the dock and the clues above it.
    set_var(document, "--dock-h", height(document, ".proto-dock"));
    let panel_h = height(document, ".clue-panel");
    set_var(
        document,
        "--pad",
        height(document, ".proto-dock") + panel_h + 12,
    );
}

fn chip(
    document: &Document,
    bar: &Element,
    label: &str,
    pressed: bool,
    state: &Shared,
    toggle: impl Fn(&mut State) + 'static,
) {
    let Ok(button) = document.create_element("button") else {
        return;
    };
    button.set_text_content(Some(label));
    let _ = button.set_attribute("aria-pressed", if pressed { "true" } else { "false" });
    let (doc, st, b) = (document.clone(), state.clone(), button.clone());
    on::<web_sys::Event>(&button, "click", move |_| {
        {
            let mut s = st.borrow_mut();
            toggle(&mut s);
            s.start = 0;
            s.history.clear();
        }
        let now = b.get_attribute("aria-pressed").as_deref() != Some("true");
        let _ = b.set_attribute("aria-pressed", if now { "true" } else { "false" });
        apply(&doc, &st);
    });
    let _ = bar.append_child(&button);
}

/// The words the page uses for a clue's kind, from its group heading.
fn kind_label(el: &Element, kind: &str) -> String {
    el.closest(".clue-group")
        .ok()
        .flatten()
        .and_then(|g| g.query_selector("h3").ok().flatten())
        .and_then(|h| h.first_child())
        .and_then(|t| t.text_content())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| kind.to_string())
}

/// Builds the chips once the clues are on the page: one per kind of clue
/// (pressed means shown), then "show hidden" for the crossed-out ones.
fn build_chips(document: &Document, bar: &Element, state: &Shared) {
    if bar.child_element_count() > 0 {
        return;
    }
    let mut kinds: Vec<(String, String)> = Vec::new();
    for el in clues(document) {
        let k = el.get_attribute("data-kind").unwrap_or_default();
        if !kinds.iter().any(|(x, _)| *x == k) {
            let label = kind_label(&el, &k);
            kinds.push((k, label));
        }
    }
    if kinds.is_empty() {
        return;
    }
    for (k, label) in kinds {
        chip(document, bar, &label, true, state, move |s| {
            if let Some(i) = s.off_kinds.iter().position(|x| *x == k) {
                s.off_kinds.remove(i);
            } else {
                s.off_kinds.push(k.clone());
            }
        });
    }
    chip(document, bar, "show hidden", false, state, |s| {
        s.show_hidden = !s.show_hidden
    });
}

fn fire(name: &str) {
    if let (Some(w), Ok(e)) = (web_sys::window(), web_sys::Event::new(name)) {
        let _ = w.dispatch_event(&e);
    }
}

fn page(document: &Document, state: &Shared, forward: bool) {
    {
        let mut s = state.borrow_mut();
        if forward {
            let here = s.start;
            let next = here + s.size;
            s.history.push(here);
            s.start = next;
        } else if let Some(back) = s.history.pop() {
            s.start = back;
        }
    }
    apply(document, state);
}

/// Puts the dock on the page and keeps it up to date.
pub fn install() {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(body) = document.body() else {
        return;
    };
    let Ok(dock) = document.create_element("div") else {
        return;
    };
    let _ = dock.set_attribute("class", "proto-dock");
    dock.set_inner_html(
        "<div class=\"proto-empty\" role=\"status\"></div>\
         <div class=\"proto-top\"><div class=\"proto-filters\"></div>\
         <button class=\"proto-help\" aria-label=\"How to play: the kinds of clue\">?</button></div>\
         <div class=\"proto-pager\">\
         <button class=\"undo\" aria-label=\"Undo the last move\">&#x21B6; undo</button>\
         <button class=\"prev\" aria-label=\"Previous clues\">&larr;</button>\
         <button class=\"proto-fold\" aria-label=\"Fold the clues away or bring them back\"></button>\
         <button class=\"next\" aria-label=\"Next clues\">&rarr;</button>\
         </div>",
    );
    let _ = body.append_child(&dock);
    let state: Shared = Rc::new(RefCell::new(State::default()));
    for (sel, forward) in [(".prev", false), (".next", true)] {
        if let Ok(Some(button)) = dock.query_selector(sel) {
            let (doc, st) = (document.clone(), state.clone());
            on::<web_sys::Event>(&button, "click", move |_| page(&doc, &st, forward));
        }
    }
    if let Ok(Some(fold)) = dock.query_selector(".proto-fold") {
        let (doc, st) = (document.clone(), state.clone());
        on::<web_sys::Event>(&fold, "click", move |_| {
            let collapsed = st.borrow().collapsed;
            st.borrow_mut().collapsed = !collapsed;
            apply(&doc, &st);
        });
    }
    let Ok(Some(bar)) = dock.query_selector(".proto-filters") else {
        return;
    };
    if let Ok(Some(help)) = dock.query_selector(".proto-help") {
        on::<web_sys::Event>(&help, "click", |_| fire("proto-help"));
    }
    if let Ok(Some(undo)) = dock.query_selector(".undo") {
        on::<web_sys::Event>(&undo, "click", |_| fire("proto-undo"));
    }
    // Crossing a clue out redraws the list, so the filters are applied again.
    let _ = set_interval(
        move || {
            build_chips(&document, &bar, &state);
            apply(&document, &state);
        },
        Duration::from_millis(250),
    );
}
