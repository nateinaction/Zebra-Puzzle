## Summary

<!-- A diagram, diff sketch or tree: the smallest view that makes the point. -->

## Evidence

- **Before:**
  **After:**

## Merge Danger

**Door:** one-way or two-way

**Blast Radius:**

## Conformance

- **How is this taught? (ADR 0002)** Every feature answers this. A blank answer blocks the merge.
- **States and channels (ADR 0001)** Does this add or change a state? If so, `docs/state-inventory.md` has the row, with at least two channels.
- **Text and localization (ADR 0002, 0012)** All player-facing text lives in compiled-in Fluent files across all six supported languages (English, Spanish, French, German, Portuguese, Russian), uses glossary words, and keeps key parity and grammatical forms intact.
- **Network and player data (ADR 0004, 0005, 0014)** Nothing new leaves the device and no fingerprinting APIs are added; durable player data stays strict per-section JSON with versioned schemas and an immutable golden export, while live progress stays in the ephemeral replay log.
- **Puzzles and identity (ADR 0006, 0008)**, only if generation or puzzle URLs changed: one solution (independent solver), solvable by deduction, no removable clue, fails closed, canonical 36-byte/URL identity (`v=`) is preserved, golden vectors match on native and wasm32, and `GENERATOR_VERSION` was bumped if the output changed on purpose.
- **Feedback (ADR 0009)** Wrong-move and loss feedback does not spoil the solution; Quiet mode stays reversible until full with auto-cascading off.
- **Front end and art (ADR 0007, 0010, 0011, 0013)** No puzzle logic in the front end; Leptos components render over the real DOM, tile art stays closed and data-only, and any third-party code or assets respect clean-room and licensing rules.
