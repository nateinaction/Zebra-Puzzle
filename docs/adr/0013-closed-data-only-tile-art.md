---
status: accepted
---

# Tile art is closed, data-only system emoji and fixed shapes

**Every tile's art is either a single system emoji (text) or a shape from a fixed in-game list plus a color. No images, custom SVGs, URLs, or bundled emoji fonts are permitted, including in future custom tile sets.**

Built-in sets consist of 41 selectable emoji themes (each with at least 9 distinct emoji, avoiding bleeding-edge Unicode code points that render as tofu) plus 6 colored-shape families whose shapes are unique within each family so tiles remain distinguishable without color (ADR 0001). When starting a puzzle, `draw_families` runs a bounded search over enabled sets so two families that share an emoji can never appear on the same board (#15, PRs #63, #83, #112).

## Considered Options

- **Bundle a custom SVG icon pack or emoji font (such as Twemoji):** guarantees pixel-identical rendering across macOS, Linux, and Windows, but adds large static assets, introduces third-party art licensing/provenance overhead (ADR 0010), and creates a sanitization/XSS surface if custom user tile sets are ever imported.
- **Allow arbitrary image URLs or inline SVG in custom tile sets:** violates ADR 0005 (third-party requests / strict CSP) and turns tile-set import into an untrusted-markup parser.

## Consequences

- **Cross-OS visual differences are accepted:** system emoji fonts differ across platforms, so visual regression maintains separate `darwin` and `linux` baselines (`docs/visual-regression.md`).
- **Safe future custom sets:** because tile art is a closed data enum with strict validation and size caps, importing a custom tile set later requires no HTML/SVG sanitization and cannot trigger network requests.
- **Board-size availability depends on enabled sets:** if a player enables too few non-overlapping families for a chosen category count, the new-puzzle form says so before Start is pressed: how many families fit, and which enabled sets share which emoji (visually and in accessible text). Both the most categories and most positions a board can have are derived dynamically from the enabled sets as they change, with no hardcoded tile-set ceiling in the engine; adding new non-clashing sets or larger families automatically raises the available board sizes.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Unique shapes, unique names, and overlap-free family draws.** Test. `crates/core/src/tiles.rs` verifies every shape family has distinct shapes, built-in sets have at least 9 tiles per emoji family, cross-family name collisions do not occur on shared boards, and `draw_families` never places duplicate emoji on one board.
- **No external origins or bundled third-party art.** Lint. `crates/policy/tests/policy.rs` and `e2e/tests/security-offline-a11y.spec.mjs`.
