# Benchmarks

Microbenchmarks for the core, in `crates/core/benches/hot_paths.rs`, using
[criterion](https://docs.rs/criterion). Every input is built from a fixed seed,
so two runs time the same puzzles.

```sh
cargo bench -p zebra-core                       # all, a few minutes
cargo bench -p zebra-core -- generate           # one group
cargo bench -p zebra-core -- --save-baseline before   # then, after a change:
cargo bench -p zebra-core -- --baseline before
```

CI only runs each bench once, untimed (`cargo test -p zebra-core --benches`), so
a bench that stopped working fails the build. Timing on a shared runner is too
noisy to gate on; compare two runs on one machine.

## What is measured

| Group | Why it matters |
|---|---|
| `generate/<C>x<P>` | "New puzzle". The site runs it on the main thread, so this is the pause the player sees. |
| `deduce/deduce`, `deduce/solves` | The rules the generator runs for every candidate clue, and the hint runs. |
| `count_solutions/<C>x<P>` | The independent brute-force solver, with the limit of 2 that means "unique or not". Small boards only: it tries every arrangement. |
| `play/step`, `forced`, `view`, `check` | The work behind each move, the hint, and each redraw. |

Sizes are 3x4, 4x5, 5x6 and 6x6 categories by positions, each with half the
most Open clues offered (`recommended_open_cap`).

## Reading the numbers

These are native; the site is the same code as wasm at `opt-level = "z"`, which
is slower by a factor that depends on the browser. Use them to compare changes,
not to predict the browser.

One reading worth knowing: with these seeds `generate/5x6` (about 18 ms) is
slower than `generate/6x6` (about 6 ms). Generation time varies with the seed
(a failed attempt is retried, up to `MAX_ATTEMPTS`), so one seed per size is a
sample, not a rate. The cause of this gap has not been investigated.
