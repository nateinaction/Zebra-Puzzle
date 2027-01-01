# Player data format

The game keeps everything it stores about a player in one JSON document. The
same document is what sits in the browser's storage and what **Download your
data** exports, and **Replace my data with this file** imports exactly the same
shape. Nothing about a game in progress and nothing about past puzzle seeds is in
it, and nothing in it ever goes into a puzzle's parameters.

```json
{
  "format": "zebra-player-data",
  "sections": {
    "settings":   { "version": 1, "data": { "clue_view": "pictures", "theme": "system", "language": null, "sound_on": true, "volume": 60 } },
    "difficulty": { "version": 1, "data": { "open_by_size": {}, "frozen": false } },
    "tile_sets":  { "version": 1, "data": { "enabled": ["emoji", "shapes"] } },
    "totals":     { "version": 1, "data": { "by_kind": { "4x5/warning": { "wins": 1, "losses": 0 } } } },
    "tips":       { "version": 1, "data": { "dismissed": ["first-board"] } }
  }
}
```

| Section | Holds | Allowed values |
|---|---|---|
| `settings` | clue view, theme, language, sound | `clue_view`: `pictures` or `words`; `theme`: `system`, `light`, `dark`; `language`: `english`, `spanish`, `french`, `german`, `portuguese`, `russian` or `null` (follow the browser); `volume`: 0 to 100 |
| `difficulty` | nothing; retired | written empty; older files have a starting number of open clues per board size and a `frozen` flag here, which are read past and dropped |
| `tile_sets` | the enabled tile sets | identifiers of built-in sets |
| `totals` | wins and losses | keys `"<size>/<failure>"` where failure is `warning`, `loss` or `quiet` |
| `tips` | tips the player dismissed | tip identifiers |
| `times` (optional) | whether the timer is on, and for each kind of puzzle how many were solved with it and the seconds they took in all | `{ "enabled": true, "by_kind": { "4x5/3/warning": { "solved": 2, "seconds": 500 } } }`; keys `"<size>/<open clues>/<failure>"` |
| `details` (optional) | for each kind of puzzle: warnings met, wins without one, the shortest timed win and the seconds spent on timed losses | `{ "by_kind": { "4x5/warning": { "warnings": 4, "unaided_wins": 1, "best_seconds": 180, "lost_seconds": 0 } } }`; keys as in `totals`; `best_seconds` is `null` when no win was timed |
| `stats` (optional) | what the player lets the game count: anything at all, wins and losses, wrong moves | `{ "enabled": true, "results": true, "wrong_moves": false }` |

## Rules

- Every section has its own `version`, so a section can change without touching
  the others. Version 1 is the only version so far.
- Import is strict and all-or-nothing: an unknown field, an unknown version, a
  missing section (other than `difficulty`, `times`, `details` or `stats`), a wrong `format` or an out-of-range value refuses the whole
  file, and nothing is changed.
- `difficulty` is retired. It is still written, empty, because a build from before
  it was retired treats stored data without it as unreadable, falls back to the
  defaults and then saves over the player's stats. This build also reads a file
  without it, so a later version can stop writing it.
- `times` was added after the first release. It is written only once the player
  has turned the timer on, and a file without it means the timer is off and
  nothing has been timed.
- `details` was added later still. It is written once there is something in it.
  `warnings` and `unaided_wins` are counted under the `warning` setting only: under
  `loss` every loss is one wrong move, and `quiet` checks none. The two times are
  kept only while the timer is on. Puzzles finished before the section existed
  are in `totals` but leave nothing here. Each count can be off while another is
  on, so the details need not agree with `totals`.
- `stats` came with `details`. It is written once the player has switched
  something off, and a file without it means all three are on (the timer still
  follows `times`). While `enabled` is false nothing is counted, times included.
  What was counted before is kept but not shown.
- A file the game wrote must import into any later version of the game. The
  checked-in files in `crates/data/tests/golden/` are real exports of each released
  version, and a test imports every one of them. Add a file there when a new
  version is released, and never edit an existing one.
- A machine-readable JSON Schema (Draft 2020-12) lives alongside this document
  at [`docs/data-format.schema.json`](data-format.schema.json). `crates/data/tests/golden.rs`
  validates every golden export and fresh export against that schema during
  `cargo test`.
- The importer is the executable form of this description; the tests in
  `crates/data` cover each rule above.

## Progress and other browser storage (not part of the format above)

Alongside `zebra.player`, the page keeps up to six more `localStorage` entries.
They are not player data: they are not exported or imported, and "erase my data"
removes them all. The four progress entries hold only the latest puzzle (each
write replaces the last) so that a reload does not lose the puzzle in front of
the player:

- `zebra.marks`: `<puzzle id>|<one digit per clue>`: 0 for a clue as it started
  or 1 for a hidden one, plus 2 if its first branch is crossed out or 4 if its
  second is (Either clues only).
- `zebra.moves`: `<puzzle id>|[![<count>]]<steps>`, with an optional leading `!`
  when a warning has been shown during the puzzle (so reloading cannot turn an
  aided win into an unaided win) and the number of warnings after it when there
  was more than one, followed by `;`-terminated decimal steps. A move is a kind
  (`C` choose, `H` hide, `R` restore) followed by `<category>.<position>.<tile>;`,
  or `X<category>.<position>;` for a clear. A clue hidden (`K`) or shown again
  (`S`) is `<K|S><index>;`. A change of an Either clue's crossed-out branch is
  `B<index>.<from><to>;`, each 0 for none, 1 for the first or 2 for the second.
  Undo needs these in order with the moves. Legacy
  4-character saves without `;` are still accepted on read.
- `zebra.trial`: `<puzzle id>|[@<clue>.<1|2>;]<steps>`, the active Try-a-path
  scratchpad steps (using the same step tokens as `zebra.moves`), with an
  optional leading `@<clue>.<1|2>;` when trying a branch of an Either clue.
  Cleared when the path is kept or discarded.
- `zebra.time`: `<puzzle id>|<seconds>`, the time spent so far. It exists only
  while the timer is on.

Two more entries hold local page state:

- `zebra.feedback`: plain text of the notes typed into the feedback form.
- `zebra.setup`: `<categories>|<positions>|<open>|<failure>`, the new-puzzle
  form values used last (`open` is empty when the player left the default;
  `failure` is `warning`, `loss` or `quiet`).

The puzzle id is `<categories>x<positions>/<open>/<failure>/v<version>/<seed>`:
the board size, open clues, failure setting, generator version and seed, so
progress saved under one failure setting never replays under another. On load
the moves are replayed through the core. If it refuses any move, a step names a
clue that does not exist, or the record is damaged, all four progress entries
(`zebra.moves`, `zebra.marks`, `zebra.trial` and `zebra.time`) for that puzzle
are cleared and the puzzle starts fresh. If committed progress is valid and
`zebra.trial` is present, its steps are replayed on top of a Try-a-path
checkpoint; if `zebra.trial` is damaged or cannot be replayed, only
`zebra.trial` is cleared and committed progress stays intact. A puzzle that was
won or lost comes back won or lost, and is not recorded a second time.
