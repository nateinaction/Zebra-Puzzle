# Benchmarks

The benchmark suite combines four complementary views of performance:

1. **Wall-clock microbenchmarks** ([criterion](https://docs.rs/criterion)) for local before/after timing.
2. **Generation seed-spread percentiles** (`generate_spread`) for p50/p95/max latency across larger boards and seed corpora.
3. **Deterministic heap allocation counts** ([dhat](https://docs.rs/dhat)) for exact allocation blocks, total bytes, and peak bytes.
4. **Deterministic instruction and cache counts** ([gungraun](https://docs.rs/gungraun)) under Valgrind Callgrind on Linux.
5. **Browser WASM end-to-end timings** (`e2e/perf.mjs`) using Playwright and the browser User Timing API (`performance.mark` / `performance.measure`).

Every native input is built from a fixed seed, so two runs measure the exact same puzzles.

| Bench | File | Kind | Covers |
|---|---|---|---|
| `hot_paths` | `crates/core/benches/hot_paths.rs` | Criterion | generation (up to `8x8`), 32-seed `generate_seeds`, deduction, solver, play, set-up |
| `generate_spread` | `crates/core/benches/generate_spread.rs` | Percentile runner | per-seed min/p50/p95/max/mean across `5x6`, `6x6`, `6x8`, `8x8`, `12x8`, `16x9`, `24x9`, `41x9` at `open = 0` and `open = cap` |
| `allocations` | `crates/{core,text,data}/benches/allocations.rs` | `dhat::Alloc` | deterministic alloc blocks, total bytes, peak blocks, peak bytes |
| `callgrind` | `crates/{core,text,data}/benches/callgrind.rs` | `gungraun` | deterministic Callgrind instruction and cache counts (Linux + Valgrind) |
| `wording` | `crates/text/benches/wording.rs` | Criterion | loading each language, wording a puzzle's clues |
| `storage` | `crates/data/benches/storage.rs` | Criterion | the player's data to and from JSON |
| `e2e/perf.mjs` | `e2e/perf.mjs` | Playwright | browser WASM boot, locale switching, URL/in-app generation, move render, replay reload |

## Running native benchmarks

### Criterion microbenchmarks

```sh
cargo bench -p zebra-core --bench hot_paths                        # one bench, a few minutes
cargo bench -p zebra-core --bench hot_paths -- generate            # one group
cargo bench -p zebra-core --bench hot_paths -- --save-baseline before   # then, after a change:
cargo bench -p zebra-core --bench hot_paths -- --baseline before
cargo bench -p zebra-text --bench wording
cargo bench -p zebra-data --bench storage
```

Name the bench with `--bench` whenever you pass criterion's own flags
(`--save-baseline`, `--warm-up-time`, ...). Without it cargo also runs the
crate's unit tests and non-criterion bench binaries, whose harnesses refuse
criterion flags.

### Seed-spread percentiles (`generate_spread`)

```sh
cargo bench -p zebra-core --bench generate_spread                  # 32 seeds per (size, open)
cargo bench -p zebra-core --bench generate_spread -- --seeds 64    # 64 seeds per (size, open)
cargo bench -p zebra-core --bench generate_spread -- --json        # structured JSON output
```

`generate_spread` runs the same deterministic seed corpus as `hot_paths::generate_seeds`
across `5x6`, `6x6`, `6x8`, `8x8`, `12x8`, `16x9`, `24x9`, and `41x9` at both `open = 0` (`open_0`) and
`open = recommended_open_cap(c, p)` (`open_cap`), reporting `min`, `p50`, `p95`,
`max`, and `mean` in milliseconds.

### Heap allocation tracking (`allocations`)

```sh
cargo bench -p zebra-core --bench allocations
cargo bench -p zebra-text --bench allocations
cargo bench -p zebra-data --bench allocations
cargo bench -p zebra-core --bench allocations -- --json
```

Each `allocations` binary sets `dhat::Alloc` as its global allocator (no `unsafe`
in workspace code and zero impact on library or Criterion binaries). Each hot path
runs inside an isolated `dhat::Profiler` scope so setup and harness allocations
are excluded, reporting deterministic `total_blocks`, `total_bytes`, `max_blocks`,
and `max_bytes`.

### Deterministic instruction and cache counts (`callgrind`)

```sh
# Linux only: requires valgrind (included in `nix develop` on Linux) and gungraun-runner:
cargo install --locked gungraun-runner --version 0.20.2

cargo bench -p zebra-core --bench callgrind
cargo bench -p zebra-text --bench callgrind
cargo bench -p zebra-data --bench callgrind
```

`gungraun` (the successor to `iai-callgrind`) runs each benchmark once under
Valgrind Callgrind for deterministic instruction and L1/LL cache counts, immune
to CPU frequency scaling and noisy CI runners.

When invoked via `cargo test -p zebra-core -p zebra-text -p zebra-data --benches`
(without `--bench` or `--gungraun-run`), each `callgrind` binary automatically
runs a fast untimed smoke test of every benchmark function so CI and macOS
environments without Valgrind still verify that all targets compile and execute.

## CI smoke checks

CI runs `cargo test -p zebra-core -p zebra-text -p zebra-data --benches`, which
executes every Criterion bench once untimed, runs all three `allocations`
benches, runs `generate_spread` in 2-seed smoke mode, and runs all three
`callgrind` smoke tests. Wall-clock timing on a shared runner is too noisy to
gate on; compare two runs on one machine or use `allocations` and `callgrind`
for deterministic regressions.

## Browser WASM performance harness

Native benches measure native machine code, while the shipped site runs `wasm32`
at `opt-level = "z"` plus `wasm-opt -Oz` inside a browser DOM. Use the Playwright
harness in `e2e/perf.mjs` to measure real browser WASM latency against the built
site (`result/`):

```sh
nix build .#site
cd e2e
npm run perf                             # 5 runs per scenario, writes e2e/out/perf-report.json
node perf.mjs --runs 3                   # faster check
node perf.mjs --cpu-throttle 4           # 4x CPU slowdown via CDP (mobile CPU class)
node perf.mjs --network slow4g           # Slow 4G network via CDP (none|4g|slow4g|slow3g)
node perf.mjs --mobile                   # 4x CPU + Slow 4G + 390x844 portrait viewport
node perf.mjs --json                     # print structured JSON to stdout
BASE_URL=http://127.0.0.1:8080 npm run perf
```

### What `e2e/perf.mjs` measures

| Metric | What it covers |
|---|---|
| `boot/module-load`, `boot/wasm-init`, `boot/boot`, `boot/setup-e2e` | `site/start.js` module import, `zebra-web_bg.wasm` instantiation, and first painted setup heading on a cold context (service workers blocked) |
| `locale/switch`, `locale/switch-cold`, `locale/switch-warm` | Switching across all six languages (`es`, `de`, `ru`, `fr`, `pt`, `en`) on a `5x6` board through Settings, split into first-time lazy-parsed switches (`cold`) and cached switches (`warm`) |
| `generate/url/{5x6,6x6,6x8,8x8}` | Cold page navigation with puzzle URL parameters through `[role=grid]` paint |
| `generate/in-app/{5x6,6x6,6x8,8x8}` | Filling the setup form on an already-booted page and clicking Start through `[role=grid]` paint (isolates WASM generation + board mount from WASM boot) |
| `play/move-render` | Eight real candidate-hide moves via the cell popover through paint |
| `play/replay-reload` | Reloading that `5x6` URL with the eight saved moves in `localStorage` (`zebra.moves`) so `Session::hydrate` replays and renders them |

`site/start.js` emits lightweight `performance.mark` / `performance.measure`
entries (`zebra:module-load`, `zebra:wasm-init`, `zebra:boot`). For finer
WASM-internal spans (`zebra:texts-load`, `zebra:locale-load`, `zebra:generate`,
`zebra:hydrate`), build `zebra-web` with `--features perf-marks`; the feature is
disabled in default release builds so shipped WASM and JS carry zero extra bytes.

### Mobile latency budgets

Target mobile latency budgets (4x CPU slowdown and Slow 4G network), lazy locale
loading measurements, and the Web Worker / Service Worker evaluation are defined
in [docs/research/mobile-responsiveness.md](research/mobile-responsiveness.md).
In brief: repeat-visit cold boot `<= 250 ms` p95, `6x6` pure WASM `generate()`
`<= 25 ms` p99, `8x8` pure WASM `generate()` `<= 50 ms` p99 (with `100 ms` p99
as the threshold to revisit a Web Worker), and `6x6` in-app Start-to-paint
`<= 200 ms` p95 on 4x CPU.

## What is measured in native benches

### `hot_paths` and `generate_spread` (core)

| Group | Why it matters |
|---|---|
| `generate/<C>x<P>` | "New puzzle" for `3x4`, `4x5`, `5x6`, `6x6`, `6x8`, and `8x8` at half of `recommended_open_cap`. The site runs it on the main thread, so this is the pause the player sees. |
| `generate_seeds/<C>x<P>/{open_0,open_cap}` | Fixed 32-seed corpus per `(size, open)` across `5x6`, `6x6`, `6x8`, and `8x8` at `open = 0` and `open = recommended_open_cap(c, p)`. Pair with `generate_spread` for per-seed `p50`/`p95`/`max` percentiles. |
| `deduce/deduce`, `deduce/solves` | The rules the generator runs for every candidate clue, and the hint runs. |
| `count_solutions/<C>x<P>` | The independent brute-force solver, with the limit of 2 that means "unique or not". Small boards only: it tries every arrangement. |
| `play/step`, `forced`, `view`, `check` | The work behind each move, the hint, and each redraw. |
| `play/wrong/<failure>` | A wrong move under each failure setting. Checked in setup: Quiet takes it, Warning answers it, Loss ends the game. |
| `play/replay` | A whole game replayed move by move, as a reload of saved progress does. |
| `setup/draw_families`, `params_encode`, `params_decode` | The set-up form's validation and the puzzle code in the address. |

### `wording` (text)

| Group | Why it matters |
|---|---|
| `text_new/<lang>` | Parsing a single language's message file. Boot loads only the active language lazily (`crates/web/src/i18n.rs`), while `texts_load/all` in `allocations` tracks the six-language upper bound. |
| `clue_all/<lang>[/turned]` | Every clue of a 5x6 puzzle worded once: what each redraw, language change, and board rotation repeats. |

### `storage` (data)

| Group | Why it matters |
|---|---|
| `data/to_json/{fresh,used}`, `from_json/...` | Written on every finished puzzle and setting change; read at start and on import. `used` has a result for every size and failure setting. |
| `data/record`, `preview`, `default_open` | Updating the totals and the adaptive default after a puzzle, and reading them for the set-up form. |

## Reading the numbers

Native numbers are for comparing two changes on one machine, not for predicting
browser latency directly. Pair native benchmarks with `e2e/perf.mjs` whenever a
change affects bundle size, startup locale parsing, generation, or DOM updates.

Generation time depends heavily on both seed and requested open-clue count:
higher `open` counts trigger more pruning retries. Across 64 seeds on native
release builds, `8x8` at `open = 0` stays tight (around 1.5 ms p50 / 2.0 ms
max), while `8x8` at `open = 24` (`recommended_open_cap`) has a much wider tail
(around 2.8 ms p50 / 9.5 ms p95 / 19.7 ms max). Judge generation changes using
`generate_spread` percentiles and `generate_seeds`, never a single seed.
