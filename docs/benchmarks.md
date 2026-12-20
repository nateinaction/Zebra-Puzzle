# Benchmarks

Microbenchmarks using [criterion](https://docs.rs/criterion). Every input is
built from a fixed seed, so two runs time the same puzzles.

| Bench | File | Covers |
|---|---|---|
| `hot_paths` | `crates/core/benches/hot_paths.rs` | generation, deduction, the solver, play, set-up |
| `wording` | `crates/text/benches/wording.rs` | loading each language, wording a puzzle's clues |
| `storage` | `crates/data/benches/storage.rs` | the player's data to and from JSON |

```sh
cargo bench -p zebra-core --bench hot_paths                        # one bench, a few minutes
cargo bench -p zebra-core --bench hot_paths -- generate            # one group
cargo bench -p zebra-core --bench hot_paths -- --save-baseline before   # then, after a change:
cargo bench -p zebra-core --bench hot_paths -- --baseline before
```

Name the bench with `--bench` whenever you pass criterion's own flags
(`--save-baseline`, `--warm-up-time`, ...). Without it cargo also runs the
crate's unit tests as a bench, and their harness refuses those flags.

CI only runs each bench once, untimed
(`cargo test -p zebra-core -p zebra-text -p zebra-data --benches`), so a bench
that stopped working fails the build. Timing on a shared runner is too noisy to
gate on; compare two runs on one machine.

## What is measured

### `hot_paths` (core)

| Group | Why it matters |
|---|---|
| `generate/<C>x<P>` | "New puzzle". The site runs it on the main thread, so this is the pause the player sees. |
| `generate_seeds/5x6/<n>` | The same size over eight seeds: generation retries failed attempts, so one seed is a sample and this is the spread. |
| `deduce/deduce`, `deduce/solves` | The rules the generator runs for every candidate clue, and the hint runs. |
| `count_solutions/<C>x<P>` | The independent brute-force solver, with the limit of 2 that means "unique or not". Small boards only: it tries every arrangement. |
| `play/step`, `forced`, `view`, `check` | The work behind each move, the hint, and each redraw. |
| `play/wrong/<failure>` | A wrong move under each failure setting. Checked in setup: Quiet takes it, Warning answers it, Loss ends the game. |
| `play/replay` | A whole game replayed move by move, as a reload of saved progress does. |
| `setup/draw_families`, `params_encode`, `params_decode` | The set-up form's validation and the puzzle code in the address. |

Sizes are 3x4, 4x5, 5x6 and 6x6 categories by positions, each with half the
most Open clues offered (`recommended_open_cap`).

### `wording` (text)

| Group | Why it matters |
|---|---|
| `text_new/<lang>` | Parsing a language's message file. The page loads all six at start. |
| `clue_all/<lang>[/turned]` | Every clue of a 5x6 puzzle worded once: what each redraw, language change and board rotation repeats. |

### `storage` (data)

| Group | Why it matters |
|---|---|
| `data/to_json/{fresh,used}`, `from_json/...` | Written on every finished puzzle and setting change; read at start and on import. `used` has a result for every size and failure setting. |
| `data/record`, `preview`, `default_open` | Updating the totals and the adaptive default after a puzzle, and reading them for the set-up form. |

## Reading the numbers

These are native; the site is the same code as wasm at `opt-level = "z"`, which
is slower by a factor that depends on the browser. Use them to compare changes,
not to predict the browser.

Generation time depends far more on the seed than on the size. Over eight seeds
at 5x6, `generate_seeds` ranged from about 4 ms to about 47 ms, a spread of
twelve. That is why the single seed behind `generate/5x6` (about 18 ms) can read
slower than `generate/6x6` (about 6 ms): the two are different samples, not a
trend with size. Judge a change to generation across `generate_seeds`, not on
one seed.
