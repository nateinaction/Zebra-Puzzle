---
status: accepted
---

# A puzzle is its parameters, and a generator version never changes

**A puzzle is identified by `(generator_version, categories, positions, open_clues, seed)` and nothing else. Each generator version names one frozen algorithm.**

Tile sets, language, theme, and failure setting stay outside puzzle identity: a puzzle is abstract (tiles are indices), and presentation maps indices to art and words at the edge. The canonical encoding is a fixed 36-byte sequence (`generator_version`, `categories`, `positions`, `open_clues`, and the 32-byte seed) with no free-form fields.

To guarantee identical puzzles across native and `wasm32`, generation pins `ChaCha8` from the raw 32-byte seed, uses custom Fisher-Yates and bounded sampling over raw integer output, bans floating-point math workspace-wide, and avoids unordered `HashMap` iteration. Any change to the puzzle produced for the same `(params, seed)` requires bumping `GENERATOR_VERSION` and updating the native and `wasm32` golden vectors.

Starting with generator versions after v2 (which landed in PR #122), puzzle page addresses carry the generator version (`v=`). An unsupported generator version fails clearly rather than silently generating a different puzzle.

## Considered Options

- **Store whole generated puzzles or include tile sets in puzzle identity:** couples sharing and future verifiable solve records (#5) to presentation choices, fragmenting boards by language or tile set.
- **Use `StdRng`, `rand` shuffling helpers, or floats:** `StdRng` and `rand` sampling helpers are not guaranteed stable across crate versions or targets, and floating-point behavior varies across platforms.
- **Keep every past generator version playable forever:** rejected for the initial support window (#20). The initial support window for superseded generator versions is **none**: `Params::decode` and puzzle `?v=` addresses reject unsupported versions clearly rather than maintaining old generators. This initial policy can change in the future (for example, once public solve records under #5 require multi-version replay).

## Consequences

- `float_arithmetic = "deny"` is enforced across the workspace.
- Changing clue generation or deduction rules bumps `GENERATOR_VERSION` (a one-way door for shared seeds under the initial no-support-window policy from #20; this policy can be revisited in the future).
- Puzzle URLs carry `v=` (`crates/data/src/browser.rs`, `crates/web/src/config.rs`, `crates/web/src/setup.rs`, PR #127) so future generator bumps never silently change an existing link's puzzle.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Identical output on native and `wasm32`.** Test. Golden vectors in `crates/core/src/generate.rs` run on both native and `wasm32` in CI.
- **Canonical 36-byte encoding and version rejection.** Test plus Kani proof. Unit tests, the `decoding_is_canonical` Kani harness in `crates/core/src/params.rs`, and URL query tests/fuzzing (`crates/data/src/browser.rs`, `fuzz/fuzz_targets/web_parse_query.rs`) verify round-trip canonical encoding and clear refusal of unsupported `v=` versions.
- **No floating-point math in generation.** Lint. Workspace Clippy denies `float_arithmetic`.
