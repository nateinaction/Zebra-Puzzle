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
    "difficulty": { "version": 1, "data": { "open_by_size": { "4x5": 2 }, "frozen": false } },
    "tile_sets":  { "version": 1, "data": { "enabled": ["emoji", "shapes"] } },
    "totals":     { "version": 1, "data": { "by_kind": { "4x5/warning": { "wins": 1, "losses": 0 } } } },
    "tips":       { "version": 1, "data": { "dismissed": ["first-board"] } }
  }
}
```

| Section | Holds | Allowed values |
|---|---|---|
| `settings` | clue view, theme, language, sound | `clue_view`: `pictures` or `words`; `theme`: `system`, `light`, `dark`; `language`: `english`, `spanish`, `french`, `german`, `portuguese`, `russian` or `null` (follow the browser); `volume`: 0 to 100 |
| `difficulty` | the starting number of open clues per board size, and whether it is frozen | keys `"<categories>x<positions>"` with sizes in range; the value is at most three eighths of the board's cells |
| `tile_sets` | the enabled tile sets | identifiers of built-in sets |
| `totals` | wins and losses | keys `"<size>/<failure>"` where failure is `warning`, `loss` or `quiet` |
| `tips` | tips the player dismissed | tip identifiers |

## Rules

- Every section has its own `version`, so a section can change without touching
  the others. Version 1 is the only version so far.
- Import is strict and all-or-nothing: an unknown field, an unknown version, a
  missing section, a wrong `format` or an out-of-range value refuses the whole
  file, and nothing is changed.
- A file the game wrote must import into any later version of the game. The
  checked-in files in `crates/data/tests/golden/` are real exports of each released
  version, and a test imports every one of them. Add a file there when a new
  version is released, and never edit an existing one.
- The importer is the executable form of this description; the tests in
  `crates/data` cover each rule above.

## Progress in the current puzzle (not part of the format above)

So that a reload does not lose the puzzle in front of the player, the page
keeps two more `localStorage` entries. They are not player data: they are not
exported or imported, they hold only the latest puzzle (each write replaces the
last), and "erase my data" removes them.

- `zebra.marks`: `<puzzle id>|<one 0 or 1 per clue>`, the clues crossed out.
- `zebra.moves`: `<puzzle id>|<moves>`, each move four characters: a kind
  (`C` choose, `H` hide, `R` restore, `X` clear), then category, position and
  tile in base 36.

The puzzle id is the board size, open clues, generator version and seed. On load
the moves are replayed through the core. If it refuses any move, the whole
record is dropped and the puzzle starts fresh. A puzzle that was won or lost
comes back won or lost, and is not recorded a second time.
