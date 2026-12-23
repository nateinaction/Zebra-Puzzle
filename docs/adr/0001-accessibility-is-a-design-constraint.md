---
status: proposed
---

# Everyone can play: accessibility is a design constraint

**No feedback channel carries meaning alone.**

Every game state must be perceivable without sight, color or sound. A player who uses a screen reader, is color blind, is deaf, or is blind must be able to learn the same facts as any other player: which tiles are candidates, which clues apply, whether a guess was right, and whether the game is won or lost. In practice this means every signal is carried by at least two channels, for example color plus shape plus text, or a sound plus a visual and a text announcement. A signal that exists in only one channel is a defect.

We treat this as a constraint on every other decision (tile sets, feedback, clue presentation, UI framework, later sound), not as a feature to add near the end. Retrofitting it into a visual puzzle means redesigning the interaction model, and checking a change against a stated rule is cheaper than auditing the finished game. The release is not done until the rule holds.

The concrete requirements for each group of players are settled in the accessibility ticket on the map, not here.

Language tagging and translated announcements, which screen-reader players depend on, are covered by ADR 0002.

## Sensory safety

Nothing flashes more than three times in any one second (the WCAG 2.3.1 threshold, which protects players with photosensitive epilepsy), and the game honors the system's reduced-motion setting. Motion and animation never carry meaning alone.

## How we check

Methods: **Test** (automated, in CI), **Lint** (static analysis or dependency check), **Checklist** (a human reviews, in a pull request or before release), **Player test** (real players), **Intent** (stated, not measured).

- **Every state has at least two channels.** Checklist. A state inventory (cell, candidate, clue, outcome, warning, sound cue) lists the channels of each state, and any pull request that adds a state updates it. The checklist is a human judgment, and we say so.
- **A non-visual path exists for every puzzle.** Test. The terminal harness finishes generated puzzles using only the text of `View`.
- **Keyboard and screen reader on every board size.** Test plus Checklist. An automated accessibility audit of the built page runs in CI. A release checklist adds a real screen-reader pass and a keyboard-only pass.
- **Tiles are distinguishable without color.** Test. Every tile in every built-in tile set differs from the others by shape or name, not color alone.
- **No flashing, reduced motion honored.** Test for animation rate and the reduced-motion setting, Checklist for anything the test can't see.
- **Works for real blind, deaf and color-blind players.** Intent. We don't promise a player test before release.

### Where these checks live

- **Two channels per state:** `docs/state-inventory.md`, read at release (`docs/release-checklist.md`).
- **Non-visual path:** `crates/terminal/tests/play.rs` plays whole puzzles from the text of `View`.
- **Keyboard and screen reader:** the automated audit (axe, WCAG 2.2 A and AA, both themes and across the six supported languages: English, Spanish, French, German, Portuguese, and Russian, with four audited in CI, popover and explanation open) and the keyboard-only play in `e2e/tests/` (`security-offline-a11y.spec.mjs`, `gameplay.spec.mjs`), run against the built site in CI. The screen-reader and keyboard passes are in the release checklist.
- **Tiles without colour:** `crates/core/src/tiles.rs` tests that shape is unique in a family and that names are unique in each language.
- **No flashing, reduced motion:** `crates/policy/tests/policy.rs` (the style sheet defines no animation) and the reduced-motion check in `e2e/tests/gameplay.spec.mjs`.

### Not automated yet

- A real screen-reader pass (the checklist).
- That announcements are spoken in order when moves come quickly: the audit and a browser test see the live region, not the speech.
