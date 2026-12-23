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
- **Text (ADR 0002)** All player-facing text is a message in all six supported languages (English, Spanish, French, German, Portuguese, Russian), using glossary words.
- **Network and data (ADR 0004, 0005)** Nothing new leaves the device; stored data changes are versioned and covered by a golden export.
- **Puzzles (ADR 0006)**, only if generation changed: one solution (independent solver), solvable by deduction, no removable clue, fails closed, golden vectors match on native and wasm32, and the generator version was bumped if the output changed on purpose.
- **Front end (ADR 0007)** No puzzle logic in the front end.
