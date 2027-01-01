# State inventory

ADR 0001: no feedback channel carries meaning alone. Every state the player can
be in is listed here with the channels that carry it. A state needs at least two,
and at least one of them must be text or a name a screen reader reads. A pull
request that adds a state adds a row; a row with one channel is a defect.

Channels: **Text** (words on screen or in an accessible name), **Shape** (border
style, a marker or a mark, not a color), **Color** or tone (never the only one),
**Announcement** (the live region), **Sound**.

## Tiles

| State | Channels |
|---|---|
| Colored-shape tile (distinguishing shape families on the same board) | Text (accessible name carries both color and shape, e.g. "red circle"), Shape (9 unique silhouettes within each family, plus 6 distinct graphic treatments across families: checkerboard, solid, diagonal stripes, half-split, horizontal stripes, and hollow ring; rendered in `CanvasText` and `Canvas` under `forced-colors: active`), Color (6 high-contrast, CVD-separated hues, with separation-aware draw ordering when fewer than 6 shape families are drawn) |

## Cells

| State | Channels |
|---|---|
| Open cell | Text (accessible name "…: N candidates"), Shape (thin solid border, candidates shown), Announcement on detail request (`i`) |
| Answered cell | Text (name "…: tile."), Shape (thick border, the tile shown; its name is in the accessible name, not on screen), Color (light blue fill), Announcement when chosen |
| Open clue (given) cell | Text (name "…: tile, open clue."), Shape (double border), Color (grey fill) |
| Tried answer (in Try a path) | Text (name "…: tile, tried."), Shape (dashed border), Color (violet tint), Announcement when chosen |
| Locked answered cell (pre-checkpoint in Try a path) | Text (name "…: tile, locked while trying."), `aria-disabled="true"`, Shape (solid thick border, distinct from dashed tried answers) |
| Popup open (answered cell) | Text (the popup is a dialog named by the tile), Shape (a ring round the cell and rails along its row and column), focus moves to the popup |

## Candidates inside an open cell

| State | Channels |
|---|---|
| Candidate | Text (name "tile, candidate"), Shape (solid border, full strength) |
| Marked to hide (guided puzzle and clue drills) | Text (accessible name adds "marked to hide"; the coach's text names the tile and position), Shape (✕ badge in corner; uninvolved tiles dimmed), Color (red badge) |
| Hidden | Text (name "tile, hidden"), Shape (dashed border, struck through), Color (dimmed) |
| Tried hidden (in Try a path) | Text (name "tile, hidden while trying"), Shape (dashed border, struck through), Color (violet tint) |
| Locked hidden (pre-checkpoint in Try a path) | Text (name "tile, hidden before trying"), `aria-disabled="true"`, Shape (dashed border, struck through), Color (dimmed) |
| Used elsewhere (ruled out) | Text (name "tile, used elsewhere in this category"), Shape (dotted border and a × mark), `aria-disabled`, Color (dimmed) |
| Tried ruled out (ruled out by a tried placement) | Text (name "tile, ruled out while trying"), Shape (dotted border and a × mark), `aria-disabled`, Color (violet tint) |
| Popup open | Text (the popup is a dialog named by the tile), Shape (a ring on the tile and round its cell, and rails along its row and column), focus moves to the popup |

## Clues

| State | Channels |
|---|---|
| Normal | Text (sentence as the name), Shape (picture with arrows), the kind's name in the group heading, Color (tint per kind) |
| Crossed out | Text (the word "hidden"; the clue popup button reads "Show"), Shape (a line through), Color (dimmed) |
| Tried crossed out (in Try a path) | Text (the words "hidden while trying"; the clue popup button reads "Show"), Shape (dashed border, a line through, and a ✎ badge; stays visible in the list until kept), Color (violet tint) |
| Branch crossed out (Either clues) | Text (the sentence says only what is left, then "Crossed out:" and the tile; the popup button reads "Bring back"), Shape (the fork becomes an equals sign and the tile sits apart, small, with a line through), Color (the tint of a same-position clue; the tile is gray) |
| Branch crossed out or brought back while trying (in Try a path) | Text ("Crossed out while trying:" or "Brought back while trying:" and the tile), Shape (dashed border round the picture or the words and a ✎ badge), Color (violet) |
| Highlighted (from opening the clue until Escape or a click on nothing; closing its popup and moving on to the board keep it) | Text (the word "highlighted" on the clue; its tiles on the board are named "in the highlighted clue", or for a left-of clue "the left tile of the highlighted clue" and "the right tile…", upper and lower on a turned board, and the clue's sentence says how they relate), Shape (a ring on the card, and a border on each of its tiles there and on the board: corners on the tile the others relate to, solid and double on the pair, and for a left-of clue a point on the side the tile is on), Color (gold, teal and orange) |
| Popup open | Text (the popup is a dialog named by the clue's sentence), `aria-expanded` on the card, Shape (a ring round the card; held upright, the popup is a bordered panel over the dock, which on a phone covers the card and its ring, and shows the clue's picture again), focus moves to the popup |
| Changed by the latest undo (also a candidate or an answered cell) | Text (a notification says what was undone), Announcement (the same words), Shape (a dashed ring and a ↶ mark in the corner), Color (purple) |

## Outcomes and feedback

| State | Channels |
|---|---|
| Warning (wrong move refused) | Text (a generic notification), Announcement (the same generic notification), Shape (a ⚠ mark on the notification), Sound (wrong cue), Color (red border on the notification) |
| Win | Text ("You solved it."), Announcement, Sound (win cue), Color (green text) |
| Loss | Text ("The puzzle is lost.", on a banner above the board and on a notification that stays and offers a new puzzle), Announcement, Shape (a ✖ mark on the banner; the failing cell is ringed with a dashed border and a ✖ mark, and for a hide the failing candidate is outlined; no clue is marked), Sound (loss cue), Color (red border and text) |
| Storage notice | Text (a status paragraph), Color (red) |
| Tile sets cannot fill the board | Text (a title, how many families are needed and fit, the sets that share a tile, and the shared tile names in accessible text, on the new-puzzle form and in settings; a line on the card of each such set), Announcement (an alert on the form, a status in settings), Shape (a ⚠ mark, a thick border on the panel, a dashed border on the card), Color (red border and text) |
| Making a large puzzle | Text (the Start button label changes to "Making your puzzle…"), `aria-disabled="true"`, Shape (dimmed button), Announcement (a status live region reading the same text) |
| First-sight tip | Text, Shape (bordered note with a "Got it" button) |
| Play-by-play notification | Text (it drops in from the top for two seconds, and can be swiped away), Announcement (the same words go to the live region, which is the copy assistive technology reads), Shape (a ⚠ mark on a warning) |
| Coach move feedback (guided puzzle and clue drills) | Text (explains why a right move follows or why a refused tile still fits), Announcement (`role="status"` live region), Shape (✓ for right, ✖ for refused, plus left accent bar), Color (green for right, red for refused) |
| "New here?" tutorial offer | Text (title, description, start button, and dismiss button label), Shape (bordered card with ✕ close button above the new-puzzle form) |

## Controls

| State | Channels |
|---|---|
| Focus | Shape (a 3 px outline), the browser's own focus order, Announcement where the page moves focus |
| Pressed toggle (clue view, setup presets) | Text (the label), `aria-pressed`, Shape/Color (filled and outlined when on) |
| Switch and tile-set card (sound, statistics switches, tile sets) | Text (the label), native checkbox `checked` state (with `role="switch"` on switches), Shape (thumb position on switches; ticked checkbox on tile sets), Color (filled when on) |
| Settings under a switch (volume under sound, each count under "Keep stats") | Text (their labels, grouped under the switch's name), Shape (indented on a line below the switch); not shown while the switch is off, and each keeps its value |
| Clue filter | Text (the label beside the word "Filters"; on upright phones, in the accessible name while the clue's sign is shown on screen), `aria-pressed`, Shape (a checkbox, ticked when on; dashed border when off on upright phones), Color (clue tint when on) |
| Asking before data is removed | Text (a question as the title of a dialog, and what will be gone), Shape (the dialog over a dimmed page), focus moves to Cancel |
| Page arrow of the clues | Text (accessible name), Shape (an arrow; it is there only when there is a page that way) |
| Disabled | `disabled` or `aria-disabled`, Shape (dimmed with the same label) |
| Try a path active (`Trying`) | Text (button label "Finish path", change count in `aria-describedby` and rail caption, live announcement on start), Shape (dashed violet outline around board and dock, fork icon, numeric badge when changes > 0), Color (violet) |
| Trying a branch of an Either clue | Text ("Trying:" and the sentence with only that branch; its Try button reads "Trying:" and has `aria-current`), Shape (a dashed box with the two tiles and an equals sign), Color (violet tint), Announcement when it starts |
| Try a path deciding (`Deciding`) | Text (button label "Back to path", group with "Discard", "Keep", and "?" buttons), `aria-expanded="true"`, Shape (in-place dock action group replacing Undo), Color (violet) |

## Sound cues

| Cue | Paired with |
|---|---|
| Correct | The "chosen for" or "hidden" message and its announcement |
| Wrong | The warning message and its announcement |
| Win / Loss | The status line, its announcement |

Under the Quiet failure setting no cue marks a single move, since that would
reveal whether the move was right.

## Reviewing

This inventory is a human judgment, not a measurement. It is read at release (see
`release-checklist.md`) and whenever a state is added. The automated accessibility
audit in the end-to-end suite and the tests listed in ADR 0001 catch what a tool
can see.
