---
status: accepted
---

# Sentences are made outside the core, from compiled-in Fluent files

**`zebra-core` stays language-free and emits structured clues; `crates/text` turns them into player-facing sentences using Project Fluent (`.ftl`) bundles compiled into the binary.**

Each supported language (English, Spanish, French, German, Portuguese, and Russian) owns its own word order, plurals (CLDR rules), and grammatical agreement in its `.ftl` file, paired with per-language grammatical forms on tile definitions (gender, elision, German dative, Russian genitive and instrumental). Because `.ftl` files are embedded via `include_str!`, switching languages requires zero network requests, works offline, and works identically in `zebra-web` and `zebra-terminal`.

This resolves ADR 0002's open "mechanism is still to be chosen" item (#31, PRs #64, #81, #113).

## Considered Options

- **Runtime-fetched locale JSON files:** keeps initial WASM smaller, but adds runtime `fetch` calls and cache coordination that complicate offline play and ADR 0005's strict zero-network checks.
- **Framework-coupled i18n (such as `leptos_i18n`):** couples wording to the web framework, breaking reuse by `zebra-terminal` (ADR 0007).
- **Plain string templates or grammar logic in Rust:** cannot cleanly express grammatical gender, elision, or case inflections across inflected languages (and future RTL/CJK support in #80) without leaking language-specific branching into Rust code.

## Consequences

- **Bundle size cost:** embedding `fluent-bundle` and six `.ftl` bundles adds measurable weight to the WASM binary (~66 KB gzipped when first measured with two languages), accepted in exchange for grammatical accuracy and offline simplicity.
- **Strict completeness and meaning checks:** adding a tile, clue kind, or UI message requires updating all six locales with valid grammatical forms; missing or orphan keys fail tests immediately.
- **Language tags:** the page `lang` attribute tracks the active language so screen readers pronounce clues and announcements correctly (ADR 0001, ADR 0002).

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Every message and tile exists and formats in every language.** Test. `crates/text` verifies key parity (no missing or orphan keys), argument formatting, CLDR pluralization, and golden sentences for every clue kind across all six languages.
- **No hard-coded text or glossary-avoided words.** Lint. `crates/policy/tests/policy.rs` fails on literal player-facing text in views and glossary-avoided words in `en.ftl`.
- **Fluent-speaker sign-off.** Checklist. Native/fluent reader review per language is tracked in `docs/release-checklist.md`.

### Not automated yet

- Fluent-speaker sign-off for non-English translations (`docs/release-checklist.md`).
