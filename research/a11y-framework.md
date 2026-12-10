# Accessibility on Leptos 0.8.x and plain DOM

Research for issue #35. Findings only; the framework decision comes after.
Sources are W3C WAI-ARIA APG, MDN, the Leptos book and the Leptos source
(checked out at commit `4dc094c`, 2026-12-09, which is `0.9.0-rc2`). crates.io
lists `0.8.23` as latest stable (2026-10-31) and `0.9.0-rc2` as newest
(2026-12-04).

## Short answer

Leptos has no accessibility layer. It gives typed `aria_*` and `role`
attribute helpers, reactive attributes, keyed lists that keep DOM nodes, and
`NodeRef` for calling `focus()`. Everything else (grid semantics, roving focus,
announcements, focus return) is the platform's or ours. That is the same
position plain DOM via wasm-bindgen is in. Leptos adds one trap: boolean
attribute values (below).

## What the platform gives (applies to Leptos and plain DOM alike)

| Need (ticket #16) | Platform answer | Source |
|---|---|---|
| Board as a keyboard grid | `role="grid"` > `row` > `gridcell`. One cell in the tab sequence; arrows move one cell, Home/End row ends, Ctrl+Home/End grid ends. Data grids should not wrap. | [APG grid](https://www.w3.org/WAI/ARIA/apg/patterns/grid/) |
| Grid need not look tabular | "using the grid role on an element does not necessarily imply that its visual presentation is tabular". | APG grid |
| Screen reader reads cells | In application reading mode only focusable cells (or cells holding a focusable widget) are reliably reached, so every cell must be focusable. | APG grid |
| Enter into a cell's content | Enter or F2 switches off grid navigation, Escape restores it. Only needed if cells contain widgets. | APG grid |
| Large grids | `aria-rowcount`/`aria-colcount` plus `aria-rowindex`/`aria-colindex` only when rows or columns are absent from the DOM. | APG grid |
| Selected/read-only state | `aria-selected="true"` on selected; `aria-readonly` where editing is off. | APG grid |
| One tab stop | Roving tabindex: active element `tabindex="0"`, others `-1`, call `focus()` on move; the browser scrolls it into view. | [APG keyboard interface](https://www.w3.org/WAI/ARIA/apg/practices/keyboard-interface/) |
| Alternative | `aria-activedescendant`: focus stays on the container, we draw the indicator and scroll manually. | APG keyboard interface |
| Focus must stay visible and never fall to `body`; selection must look different from focus; pointer clicks must update the roving index too. | | APG keyboard interface |
| Announcements | `role="status"` (polite) for results; `role="alert"` or `aria-live="assertive"` sparingly. `aria-atomic="true"` to read the whole message. Live-region text is plain text; links and buttons in it are not conveyed. | [MDN live regions](https://developer.mozilla.org/en-US/docs/Web/Accessibility/ARIA/Guides/Live_regions) |
| Live region timing | The region must exist before its content changes; "the most reliable way ... is to include them in the initial markup". If created by script, defer the first update to a later task. Behaviour varies by browser and AT. | MDN live regions |
| Do not stack `role="alert"` and `aria-live` | Causes double speaking in VoiceOver on iOS. | MDN live regions |
| Modal dialog | Focus moves inside on open, Tab is trapped, Escape closes, focus returns to the invoker, `aria-labelledby` points at a visible title. | [APG modal dialog](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) |
| Native `<dialog>` | `showModal()` makes the rest of the page inert, exposes `aria-modal="true"`, focuses the first focusable child, and closes on Escape. `autofocus` picks the initial target. MDN's page does not describe focus return. | [MDN dialog](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/dialog) |
| Popover | `popovertarget` gives the invoker implicit `aria-details`/`aria-expanded`; the popover is next in tab order; Escape closes and returns focus to the invoker. It does not say focus moves into the popover on show. Auto popovers light-dismiss. | [MDN Popover API](https://developer.mozilla.org/en-US/docs/Web/API/Popover_API/Using) |

## What Leptos gives

- **ARIA and role attributes are first-class.** Typed methods exist for the
  ARIA set, for example `aria_live`, `aria_selected`, `aria_modal`,
  `aria_rowcount`, `aria_activedescendant`, plus `role`
  (`tachys/src/html/attribute/aria.rs`, `global.rs`). The book's attributes page does not cover
  `aria-*` or `prop:` vs `attr:`. Passing a function or signal to an attribute
  updates it reactively ([book: dynamic attributes](https://book.leptos.dev/view/02_dynamic_attributes.html)).
- **Keyed lists keep nodes.** `<For each key>` re-renders only new items when
  keys are stable ([book: iteration](https://book.leptos.dev/view/04_iteration.html)).
  The book does not mention focus; that a stable key keeps focus is our
  inference (unproven, see below).
- **Focus is plain `web_sys`.** `NodeRef::<html::Div>::new()` with `node_ref=`,
  read with `.get()` in an effect, returns `Option<web_sys element>`. The
  book says effects run a tick after the component, so the element usually
  exists ([book: web_sys](https://book.leptos.dev/web_sys.html)). The book's
  example reads a value; it does not show `focus()`. `HtmlElement::focus` is
  the standard DOM call.
- **Static and reactive markup from `View` fields.** Strings are escaped text
  nodes; only signals and closures are reactive
  ([book: components](https://book.leptos.dev/view/01_basic_component.html)).
  A `View` field therefore becomes markup by being rendered in a component
  that we write, one attribute per field.

## What we must build (in either approach)

1. The grid: `role` structure, one-tab-stop roving index, arrow/Home/End/Ctrl
   handlers, and a visible focus style distinct from the selected style.
2. Keeping the roving index in step with pointer clicks and with `View`
   changes (a re-render must not drop focus to `body`).
3. A single, initially-present live region fed with the announcement strings
   the core's `View` carries (ADR 0007: front-ends hold no puzzle logic, so the
   text comes from the core, not from the component).
4. The result heading: on win or loss, move focus to a heading with
   `tabindex="-1"` (ticket #16 resolution). Platform has no behavior for this.
5. Focus return after the dialog or popover closes, if we do not verify that
   the browser does it (MDN dialog page is silent).
6. Visible-text clue sentences, 44 px targets, contrast, reduced motion: CSS
   and `View` content, independent of the framework.

## Leptos-specific hazards (verified in source)

- **A `bool` attribute value is presence-only.** In `tachys/src/html/attribute/value.rs`
  the `bool` impl writes the bare attribute (`key=""`) when true and removes it
  when false. `aria-selected=true` would render `aria-selected=""` and
  `false` would remove it. ARIA states need the strings `"true"`/`"false"`,
  so pass `if selected {"true"} else {"false"}` (or a `&'static str`).
  `Option<V>` removes the attribute on `None`, which is right for optional
  ARIA state (for example `aria-readonly`).
- **Live-region timing.** A live region rendered inside a component that
  mounts later breaks the MDN rule that it exist beforehand. Put it in the
  static shell, outside any reactive branch, and update only its text.
- **No built-in announcer, focus trap, roving-focus or dialog helper** in the
  `leptos` crate (a search of the source finds none). Do not expect the
  framework to carry this.

## Unproven (needs a spike with a real screen reader)

- Whether `<For>` with stable keys keeps `document.activeElement` when the
  focused cell's markup updates. Inferred from the book, not stated.
- Reliability of a polite `role="status"` region for rapid successive cell
  changes (announcements can be dropped or coalesced; MDN warns behavior
  varies by browser and AT pairing).
- Whether `grid` cells that carry only text (no inner widget) are read well in
  NVDA, JAWS and VoiceOver browse mode versus a `table` with a single button
  per cell. The APG says cells must be focusable; it does not compare
  screen readers.
- Native `<dialog>` and `popover` focus return in Safari, Firefox, Chrome;
  MDN does not document it.
- Leptos 0.8.x versus 0.9: 0.9 is at `rc2`. We found no a11y changes in the
  source, but did not read a changelog, so this is open.
- No a11y feature exists in Leptos docs reviewed; anything not listed above
  was not found, not proven absent.

## Reading for #35's questions

- **Grid or table:** APG supports `grid` with one tab stop; a plain `table`
  puts every focusable child in the tab order. Choice is ours, not Leptos's.
- **Roving focus:** Leptos reduces to `NodeRef` plus `focus()` plus a signal
  holding the active index. `aria-activedescendant` is also available as a
  typed attribute.
- **Live region:** plain markup, identical in both approaches.
- **Popover/dialog:** native elements work in both; Leptos only toggles via
  `NodeRef` (`show_modal()`).
- **`View` to markup:** one attribute per field; booleans must be converted to
  ARIA strings.
- **Net:** Leptos does not improve or worsen the a11y work. It adds typed
  attributes and one boolean pitfall.
