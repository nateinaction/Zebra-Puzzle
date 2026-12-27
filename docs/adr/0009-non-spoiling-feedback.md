---
status: accepted
---

# The game says a move was wrong, not what the answer was

**Feedback never gives away the solution.**

During and after play, the interface reports that a move was wrong without spoiling the rest of the puzzle, so a player can retry or think through what they missed:

- **Warning only:** a wrong move is refused and a generic warning tells the player the move is not right, without marking, naming, or navigating to a broken clue in the web UI, and play continues.
- **Loss on fail:** a wrong move ends the puzzle and marks the failing cell, without highlighting which clue broke or revealing the full solution in the web UI.
- **Quiet:** nothing is checked while moves remain reversible. Wrong placements stay on the board until the player changes them, forced-move auto-cascading is off so one slip cannot snowball into a loss, and the puzzle ends as a loss only when every cell is filled and wrong.
- **Forced-move cascading (Warning only and Loss on fail):** the game fills in a cell automatically only when the player's own choices and hides leave a single candidate in a cell or a single remaining cell for a tile in its category.

This deliberately revises the original decision in #14 (which revealed the full solution on loss and highlighted the broken clue on loss) and the earlier Warning-only behavior (which marked and navigated to the broken clue) based on playtesting feedback (PRs #89, #95, #105 / #122, and follow-up UX review). It narrows ADR 0002's promise that a player can always tell why a guess was wrong: in `zebra-web`, all three failure settings prioritize not spoiling the deduction step over pointing at a specific clue.

## Considered Options

- **Always reveal the solution and broken clue on loss (original #14):** helpful for immediate post-mortem, but early playtesting showed it spoiled the puzzle for players who wanted to retry from scratch or deduce their mistake.
- **Highlight and navigate to the broken clue on Warning only:** helped players see which clue a wrong guess contradicted, but pointing straight at that clue spoiled the deduction step and unexpectedly flipped clue filters or pages.
- **End Quiet mode immediately on any empty-candidate cell (PR #78) and keep auto-cascading on:** caused a single accidental hide or wrong placement in Quiet mode to cascade into an unrecoverable loss, contradicting Quiet mode's documented promise that nothing is checked until the board is full (#105).

## Consequences

- `zebra-core` still carries the solution on `View` for finished puzzles and `broken: Option<usize>` on `Outcome::Warning` and `Outcome::Lost` via `Play::conflicting_clue` (which `zebra-terminal` can inspect), while `zebra-web` omits the solution reveal and broken-clue marker on both warnings and losses.
- `Play::conflicting_clue` still checks relational clues before Open clues for callers such as `zebra-terminal` (#104).
- ADR 0002 is narrowed to match this non-spoiling behavior across all failure settings in `zebra-web`.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Warning refuses the wrong move without marking a broken clue or changing clue filters/pages.** Test. `e2e/tests/gameplay.spec.mjs` and `e2e/tests/clues.spec.mjs` (`crates/core/src/play.rs` still verifies `Play::conflicting_clue` blames relational clues first).
- **Loss marks the cell without marking a broken clue or revealing the solution.** Test. `e2e/tests/gameplay.spec.mjs`.
- **Quiet mode stays reversible until full and does not auto-cascade.** Test. `crates/core/src/play.rs`, `crates/core/src/session.rs`, and `e2e/tests/gameplay.spec.mjs`.
