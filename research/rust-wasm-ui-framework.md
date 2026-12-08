# Rust/wasm UI framework options (issue #9)

Question: compare plain DOM via wasm-bindgen/web-sys, Leptos and Yew for this game on pointer-event touch/mouse support, accessibility (ARIA, focus, live regions), i18n, bundle size and maturity, then recommend one.

Research date: 2026-12-08. Version and date facts come from the crates.io API and the projects' GitHub release pages. Behavior facts come from the official docs cited inline. Where a primary source was silent, this file says so rather than guessing.

## Context

- ADR 0001 makes accessibility a first-release requirement and says every decision, "UI framework" included, is judged against it. No feedback may rely on color alone or sound alone.
- ADR 0002 says the default is calm and offline, with no timer, score or streak. That favors a small, client-only app with no server component.
- The repo today is a plain HTML/JS page (`index.html`, `js/`, `styles/`).

## Versions and maintenance (as of 2026-12-08)

| Option | Latest stable | Notes | Source |
|---|---|---|---|
| web-sys / wasm-bindgen | web-sys 0.3.107 (2026-10-30) | Auto-generated bindings to Web IDL. About 520M downloads. | [crates.io web-sys](https://crates.io/crates/web-sys) |
| Leptos | 0.8.23 (2026-10-31); 0.9.0-rc2 (2026-12-04) | Roughly monthly releases through 2026. 0.9 is at release-candidate stage with listed breaking changes. Pre-1.0. | [crates.io leptos](https://crates.io/crates/leptos), [releases](https://github.com/leptos-rs/leptos/releases) |
| Yew | 0.23.0 (2026-03-10) | Pre-1.0, breaking between minors. Releases page gives no roadmap or next-release date. 0.22.1 was yanked. About nine months since the last release. | [crates.io yew](https://crates.io/crates/yew), [releases](https://github.com/yewstack/yew/releases) |

## Pointer-event touch/mouse support

- Plain DOM: `web_sys::PointerEvent` exists behind the `PointerEvent` cargo feature. The docs.rs page says "This API requires the following crate features to be activated: `PointerEvent`". Only some inherited `MouseEvent` coordinate methods need `--cfg=web_sys_unstable_apis`. Source: [docs.rs PointerEvent](https://docs.rs/web-sys/latest/web_sys/struct.PointerEvent.html).
- Yew: the events page lists `onpointerdown`, `onpointerup`, `onpointermove`, `onpointerenter` and `onpointerleave`, typed as `PointerEvent`. Events are delegated from the app's subtree root. "Currently, capturing listeners is not supported by Yew." The page says nothing about passive listeners. Source: [Yew events](https://yew.rs/docs/concepts/html/events).
- Leptos: the book documents `on:` bindings with typed events. The page read did not show `on:pointerdown` explicitly, so that is unconfirmed from the book. Leptos event types come from web-sys, so `PointerEvent` is expected, but verify in a spike. Source: [Leptos book, forms](https://book.leptos.dev/view/05_forms.html).

Assessment: all three can use unified pointer events, so one `pointerdown/up` path covers mouse, touch and pen. Plain DOM gives the most control. Yew is the most limited (no capture listeners). A grid puzzle needs no drag, so this is not decisive.

## Accessibility (ARIA, focus, live regions)

Neither framework provides an accessibility layer. They render ordinary DOM, so the work matches the current JS: semantic elements, ARIA attributes, focus management and a live region.

- ARIA attributes and roles are plain attributes in each option. I found no framework docs page on ARIA, and the Leptos forms page has no accessibility guidance, so there is no framework-specific support to rely on.
- Focus: Leptos `NodeRef` yields an element that derefs to the web-sys element, so `.focus()` is callable ([Leptos book](https://book.leptos.dev/view/05_forms.html)). Yew attaches a `NodeRef` via the `ref` attribute ([Yew node refs](https://yew.rs/docs/concepts/function-components/node-refs)); its page shows no `focus()` example. Plain DOM calls `HtmlElement::focus` directly.
- Live regions: an element with `aria-live` whose text is updated, in all three.
- Framework-specific risk: re-rendering can drop focus or re-announce regions if keyed lists are mishandled. Leptos 0.8.21 notes include `<For/>` key-handling fixes ([releases](https://github.com/leptos-rs/leptos/releases)). Plain DOM has no such hazard but needs hand-written update logic.

Assessment: a wash on capability. Plain DOM has the least indirection from the accessibility tree. Frameworks need an explicit screen-reader pass for focus retention on re-render.

## i18n

- Plain DOM: no library. Hand-rolled string table or `fluent-bundle`.
- Leptos: third-party `leptos_i18n` 0.6.4 (updated 2026-11-23, about 255k downloads) and `leptos-fluent` 0.3.1 (updated 2025-12-29, about 146k downloads). Sources: [leptos_i18n](https://crates.io/crates/leptos_i18n), [leptos-fluent](https://crates.io/crates/leptos-fluent).
- Yew: `yew-i18n` 0.1.3, last updated 2024-12-30, about 11k downloads ([crates.io](https://crates.io/crates/yew-i18n)). Stale and small; treat as DIY.

Assessment: Leptos has the clear edge.

## Bundle size

No build of this game was made in each option, so there are no measured numbers for it. Primary-source reference points only:

- Yew's optimization page reports its minimal example at 158 KB (wasm-bindgen only), 116 KB with `wasm-opt -Os` and 99 KB with wasm-pack. Advice: `opt-level = 'z'`, `lto = true`, `codegen-units = 1`, `panic = 'abort'`. Source: [Yew optimizations](https://yew.rs/docs/advanced-topics/optimizations). This is a minimal example, not a full app.
- Leptos's book gives no per-app sizes. It says compressed wasm is typically under 50% of raw size, warns `regex` with default features adds about 500 KB, and points to the same profile settings plus code splitting. Source: [Leptos binary size](https://book.leptos.dev/deployment/binary_size.html).
- Plain web-sys: size scales with enabled web-sys features ([wasm-bindgen guide](https://rustwasm.github.io/docs/wasm-bindgen/examples/dom.html)). It should be smallest, but the sources give no figure.

Assessment: plain DOM is smallest in principle. For a static offline puzzle all three are probably acceptable. A spike build would give real numbers.

## Maturity summary

- Leptos: active, frequent releases, 0.9 RC underway, larger ecosystem. Oriented to full-stack SSR and hydration, which this offline game does not need. Client-side rendering is supported.
- Yew: older (2017), slower cadence, thin i18n. Last stable release March 2026.
- Plain DOM: most stable foundation, but rendering, state-to-DOM updates and listener lifetimes are hand-written.

## Recommendation

Leptos, client-side rendered, pinned to 0.8.x now and moved to 0.9 once stable.

Why:

- Active maintenance and the best i18n options.
- Fine-grained reactivity updates only changed nodes, which should limit focus loss and spurious live-region announcements compared with a virtual-DOM diff. This is a design property, not verified here, so it needs a spike.
- Pointer events and `NodeRef` focus control are available, with direct web-sys access when needed.

Trade-offs:

- Pre-1.0 with breaking changes between minors (0.9 already lists several).
- Larger wasm than plain DOM, and docs lean toward SSR.
- Accessibility is still entirely the author's job, so ADR 0001 screen-reader testing is required regardless.

When to choose otherwise:

- Plain DOM via web-sys if size and direct control of the accessibility tree outweigh authoring cost. It is the fallback if the Leptos spike shows focus or announcement problems.
- Yew only if the team already knows it. Slower cadence, no capturing listeners and a stale i18n crate make it the weakest fit.

## Suggested spike (not done)

Build one grid with pointer-event selection, roving-focus keyboard handling and an `aria-live` status region in Leptos 0.8 and in plain web-sys. Compare release wasm size (before and after `wasm-opt`) and test with VoiceOver and NVDA.
