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
