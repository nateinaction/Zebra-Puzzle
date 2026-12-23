---
status: proposed
---

# The browser front end is Leptos over real DOM, compiled to WebAssembly

**The shipped browser interface is client-side rendered Leptos (`0.8.x`) compiled to WebAssembly, rendering real, focusable DOM elements that update in place.**

The board uses semantic HTML and ARIA (`role="grid"`, roving `tabindex`, live-region announcements, native `<dialog>`/popover focus management) over real DOM nodes whose document order never changes, even when CSS rotates the board for portrait phones. Moving DOM nodes loses keyboard focus and scrambles screen-reader reading order, so orientation changes are CSS-only with arrow-key remapping and orientation-aware clue wording.

Compiling the front end in Rust lets `crates/web` call `zebra-core`, `zebra-text`, and `zebra-data` directly with shared types and zero JavaScript serialization glue. This ADR stays `proposed` until the real screen-reader pass (`grid` versus `table`, #45) in `docs/release-checklist.md` is signed off.

## Considered Options

- **Canvas-drawn Rust UI (such as GPUI):** fits the ADR 0007 boundary in theory, but browser support existed only in forks/snapshots and canvas UIs must rebuild an entire screen-reader accessibility tree from scratch, conflicting with ADR 0001 (#22).
- **Yew:** weaker maintenance and i18n story, and lacked capturing listeners (#9).
- **Hand-written `web-sys` DOM:** avoids framework overhead, kept as the fallback if screen-reader testing finds focus or live-region issues in Leptos (#9, #35).
- **Plain JavaScript front end (or non-WASM core):** smaller bundle and works under iOS Lockdown Mode (#77), but splits the codebase across two languages or requires compiling/porting core logic to JS.

## Consequences

- **No iOS Lockdown Mode support today (#77):** iOS Lockdown Mode disables WebAssembly, so the current build cannot run there. Supporting Lockdown Mode later requires a JS-compiled or non-WASM fallback.
- **Bundle size and CSP:** shipping Rust + Leptos + Fluent yields a ~350+ KB gzipped WASM binary guarded by `size-budget.txt`, and the Content Security Policy requires `'wasm-unsafe-eval'` (while still forbidding `'unsafe-inline'` and `'unsafe-eval'`).
- **Accessibility is ours to build:** Leptos adds no accessibility layer (#35); ARIA states must be passed as explicit `"true"`/`"false"` strings, and focus order, roving tabindex, and announcements are implemented and tested in `crates/web` and `e2e/tests/`.
- **Tooling lockstep:** `wasm-bindgen` crate versions must match nixpkgs's `wasm-bindgen-cli`, so Renovate holds `wasm-bindgen` updates for manual dashboard approval alongside `flake.lock`.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Accessible DOM, focus, and keyboard navigation.** Test plus Checklist. Playwright + axe-core WCAG 2.2 A/AA checks run on the built site in CI (`e2e/tests/`); real screen-reader verification (`#45`) is in `docs/release-checklist.md`.
- **Bundle size stays bounded.** Test. `scripts/size-report.sh` enforces `size-budget.txt` on every pull request.
- **No JS-only or WASM-only drift in clippy.** Lint. CI runs `cargo clippy --target wasm32-unknown-unknown -- -D warnings` on `zebra-web` as well as core crates.

### Not automated yet

- Real screen-reader pass comparing `role="grid"` against a table fallback in VoiceOver, NVDA/JAWS, and TalkBack (`#45`, `docs/release-checklist.md`).
