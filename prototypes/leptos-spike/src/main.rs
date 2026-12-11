//! Spike: a role=grid board with roving focus, a live-region announcer, focus
//! return after a popover, keyed updates, and explicit aria true/false strings.

use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::web_sys;
use std::time::Duration;

const N: usize = 4;

fn focus_id(id: &str) {
    let found = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(el) = found {
        let _ = el.focus();
    }
}

#[component]
fn App() -> impl IntoView {
    let cursor = RwSignal::new((0usize, 0usize));
    let selected = RwSignal::new(None::<(usize, usize)>);
    let popover = RwSignal::new(None::<(usize, usize)>);
    let contents = RwSignal::new((0..N * N).collect::<Vec<usize>>());
    let order = RwSignal::new((0..N).collect::<Vec<usize>>());
    let log = RwSignal::new(Vec::<(u32, String)>::new());
    let next_id = RwSignal::new(0u32);

    // Each message is its own element, so a burst is not collapsed into one
    // replaced string; each is removed after two seconds.
    let announce = move |msg: String| {
        let id = next_id.get_untracked();
        next_id.set(id + 1);
        log.update(|l| l.push((id, msg)));
        set_timeout(
            move || log.update(|l| l.retain(|(i, _)| *i != id)),
            Duration::from_secs(2),
        );
    };

    let cell = move |r: usize, c: usize| {
        let on_key = move |ev: web_sys::KeyboardEvent| {
            let (mut nr, mut nc) = (r, c);
            match ev.key().as_str() {
                "ArrowRight" => nc = (c + 1).min(N - 1),
                "ArrowLeft" => nc = c.saturating_sub(1),
                "ArrowDown" => nr = (r + 1).min(N - 1),
                "ArrowUp" => nr = r.saturating_sub(1),
                "Home" => nc = 0,
                "End" => nc = N - 1,
                " " => {
                    ev.prevent_default();
                    selected.update(|s| {
                        *s = if *s == Some((r, c)) { None } else { Some((r, c)) }
                    });
                    announce(format!("Row {} column {} toggled", r + 1, c + 1));
                    return;
                }
                "Enter" => {
                    ev.prevent_default();
                    popover.set(Some((r, c)));
                    set_timeout(|| focus_id("pop-choose"), Duration::from_millis(0));
                    return;
                }
                "u" => {
                    contents.update(|v| v.iter_mut().for_each(|x| *x += 100));
                    announce("Contents updated".to_string());
                    return;
                }
                "r" => {
                    order.update(|o| o.rotate_left(1));
                    announce("Rows reordered".to_string());
                    return;
                }
                "b" => {
                    for i in 1..=5 {
                        announce(format!("Burst message {i}"));
                    }
                    return;
                }
                _ => return,
            }
            ev.prevent_default();
            cursor.set((nr, nc));
            focus_id(&format!("cell-{nr}-{nc}"));
        };
        view! {
            <div
                id=format!("cell-{r}-{c}")
                role="gridcell"
                tabindex=move || if cursor.get() == (r, c) { "0" } else { "-1" }
                aria-selected=move || if selected.get() == Some((r, c)) { "true" } else { "false" }
                on:focus=move |_| cursor.set((r, c))
                on:keydown=on_key
            >
                {move || contents.get().get(r * N + c).copied().unwrap_or(0)}
            </div>
        }
    };

    view! {
        <h1>"Leptos accessibility spike"</h1>
        <div role="grid" aria-label="Board" aria-rowcount=N.to_string() aria-colcount=N.to_string()>
            <For
                each=move || order.get()
                key=|r| *r
                children=move |r| view! {
                    <div role="row" aria-rowindex=(r + 1).to_string()>
                        {(0..N).map(|c| cell(r, c)).collect_view()}
                    </div>
                }
            />
        </div>
        <Show when=move || popover.get().is_some()>
            <div
                role="dialog"
                aria-label="Cell actions"
                on:keydown=move |ev: web_sys::KeyboardEvent| {
                    if ev.key() == "Escape" {
                        let (r, c) = popover.get_untracked().unwrap_or((0, 0));
                        popover.set(None);
                        focus_id(&format!("cell-{r}-{c}"));
                    }
                }
            >
                <button id="pop-choose" type="button">"Choose"</button>
                <button id="pop-hide" type="button">"Hide"</button>
            </div>
        </Show>
        <div id="announcer" role="log" aria-live="polite" aria-relevant="additions">
            <For
                each=move || log.get()
                key=|(i, _)| *i
                children=|(_, m)| view! { <p>{m}</p> }
            />
        </div>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
