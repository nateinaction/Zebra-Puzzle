# State inventory

ADR 0001: no feedback channel carries meaning alone. Every state the player can
be in is listed here with the channels that carry it. A state needs at least two,
and at least one of them must be text or a name a screen reader reads. A pull
request that adds a state adds a row; a row with one channel is a defect.

Channels: **Text** (words on screen or in an accessible name), **Shape** (border
style, a marker or a mark, not a color), **Color** or tone (never the only one),
**Announcement** (the live region), **Sound**.

## Cells

| State | Channels |
|---|---|
| Open cell | Text (accessible name "…: N candidates"), Shape (thin solid border, candidates shown), Announcement on detail request (`i`) |
| Answered cell | Text (name "…: tile."), Shape (thick border, the tile and its name shown), Color (light blue fill), Announcement when chosen |
| Open clue (given) cell | Text (name "…: tile, open clue."), Shape (double border), Color (grey fill) |

## Candidates inside an open cell

| State | Channels |
|---|---|
| Candidate | Text (name "tile, candidate"), Shape (solid border, full strength) |
| Hidden | Text (name "tile, hidden"), Shape (dashed border, struck through), Color (dimmed) |
| Used elsewhere (ruled out) | Text (name "tile, used elsewhere in this category"), Shape (dotted border and a × mark), `aria-disabled`, Color (dimmed) |

## Clues

| State | Channels |
|---|---|
| Normal | Text (sentence as the name), Shape (picture with arrows), the kind's name as a tag, Color (tint per kind) |
| Marked as used | Text (the word "used", button reads "Unmark"), Shape (a ✓ and a line through), `aria-pressed`, Color (dimmed) |
| Named by a warning or a loss | Text (the word "broken"), Shape (thick dashed border and a ⚠), Announcement (the warning names the clue), Color (red outline) |

## Outcomes and feedback

| State | Channels |
|---|---|
| Warning (wrong move refused) | Text (message names the clue), Announcement, Sound (wrong cue), Color (red text), clue marked |
| Win | Text ("You solved it."), Announcement, Sound (win cue), Color (green text) |
| Loss | Text ("The puzzle is lost.", with the broken clue), Shape (the solution table appears), Announcement, Sound (loss cue), Color (red text) |
| Storage notice | Text (a status paragraph), Color (red) |
| First-sight tip | Text, Shape (bordered note with a "Got it" button) |

## Controls

| State | Channels |
|---|---|
| Focus | Shape (a 3 px outline), the browser's own focus order, Announcement where the page moves focus |
| Pressed toggle (language, clue view, sound, used) | Text (the label), `aria-pressed` or `aria-checked`, Shape/Color (filled when on) |
| Disabled | `disabled` or `aria-disabled`, Shape (dimmed with the same label) |

## Sound cues

| Cue | Paired with |
|---|---|
| Correct | The "chosen for" or "hidden" message and its announcement |
| Wrong | The warning message, its announcement and the marked clue |
| Win / Loss | The status line, its announcement, and for a loss the revealed solution |

Under the Quiet failure setting no cue marks a single move, since that would
reveal whether the move was right.

## Reviewing

This inventory is a human judgment, not a measurement. It is read at release (see
`release-checklist.md`) and whenever a state is added. The automated accessibility
audit in the end-to-end suite and the tests listed in ADR 0001 catch what a tool
can see.
