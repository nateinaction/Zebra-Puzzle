# Mobile Responsiveness, Lazy Locale Loading, and Web Worker Evaluation

This note records the measurements and architectural evaluation for GitHub issue #138: reducing cold-start work via lazy locale loading, evaluating whether puzzle generation should move into a Web Worker, reviewing the offline Service Worker timeout on slow mobile networks, and defining target mobile latency budgets.

All browser timings were measured in headless Chromium via `e2e/perf.mjs` against the reproducible Nix production site (`nix build .#site`, `opt-level = "z"` + `wasm-opt -Oz`), paired with a `--features perf-marks` profiling build for WASM-internal User Timing spans and `dhat` for deterministic heap allocation counts.

## Executive Summary

1. **Lazy locale loading is implemented and ships now.** `Texts::load(initial)` in `crates/web/src/i18n.rs` now parses only the active starting language at boot and caches the other five languages on demand in `OnceCell<Box<Text>>` slots. Boot-time Fluent allocations drop by **83% to 84%** (`3,212` blocks / `1.59 MB` total / `1.19 MB` peak down to `517` to `548` blocks / `257` to `275 KB` total / `200` to `216 KB` peak), cutting 4x-CPU `boot/wasm-init` p50 by **13.1%** (`57.4 ms` -> `49.9 ms`) and `boot/setup-e2e` p50 by **10.0%** (`144.5 ms` -> `130.1 ms`) at a cost of **+384 B** gzipped WASM. First-time language switches add only `0.9` to `1.4 ms` of WASM parse work on 4x CPU.
2. **Do not move `generate()` to a Web Worker right now.** Real browser WASM profiling under 4x CPU throttling shows pure `zebra:generate` taking **1.4 ms p50 / 6.7 ms max** on worst-case `6x6` (`open = 13`) and **4.5 ms p50 / 15.8 ms max** on worst-case `8x8` (`open = 24`) across 16 seeds. On `generate/in-app/8x8` (`208 ms` on 4x CPU), `generate()` accounts for only **4.0%** (`8.3 ms`); the remaining **96%** is main-thread Leptos DOM construction and browser layout/paint of 64 cells (512 candidate buttons) and the clue dock. A Web Worker cannot move DOM work off the main thread, would add a second WASM linear memory (~1.5 to 3 MB RAM) plus Worker startup/serialization latency, and would complicate Nix bundling and async UI state for a sub-16 ms computation. Revisit a Web Worker only if future features push 4x-CPU `zebra:generate` p99 above **100 ms**.
3. **WASM transfer size (#140) and `site/sw.js` network-first timeouts are the true mobile cold-start bottlenecks.** First-visit Slow 4G boot is dominated by transferring `zebra-web_bg.wasm` (`445 KB` gzipped, ~2.2 s on 1.6 Mbps Slow 4G). On repeat visits over Slow 3G or flaky cell connections, `site/sw.js`'s network-first strategy with a `4000 ms` timeout can stall for 4 to 12 seconds before falling back to the already-cached versioned assets. Switching precached versioned assets to cache-first (relying on the existing content-hashed `zebra-${VERSION}` Service Worker lifecycle) is recommended as a focused follow-up.

---

## 1. Lazy Locale Loading (Implemented)

### Design

Previously, `Texts::load()` in `crates/web/src/i18n.rs` eagerly called `Text::new(lang)` for all six compiled-in Fluent bundles (`en`, `es`, `fr`, `de`, `pt`, `ru`, `85,044 B` raw FTL source) during `App()` startup before the first frame painted.

`Texts` now takes the resolved initial language (`initial_language(&loaded, &browser)`):

- `Texts::load(initial: Language)` parses only `initial` eagerly and stores it directly as `initial: Box<Text>` (so the starting language is always initialized and acts as a panic-free fallback).
- Each of the six language slots holds a `std::cell::OnceCell<Box<Text>>` (zero `unsafe`, zero `RefCell` borrow-panic risk, and 4-byte niche-optimized unloaded slots on `wasm32`).
- `Texts::get_or_load(language)` returns `&self.initial` immediately when `language == self.initial_language`, checks `cell.get()` on already-cached switches, and parses + caches `Text::new(language)` once on first switch (wrapped in a zero-cost `perf-marks` span `zebra:locale-load`).
- All `.ftl` files remain compiled in (ADR 0012), preserving zero-network offline language switching and `zebra-terminal` parity.

### Deterministic Heap Allocation Impact (`dhat`)

Measured via `cargo bench -p zebra-text --bench allocations`:

| Workload | Total blocks | Total bytes | Peak blocks | Peak bytes | Savings vs eager all-6 |
|---|---:|---:|---:|---:|---|
| Eager `texts_load/all` (before) | 3,212 | 1,590,932 B (1.59 MB) | 3,006 | 1,186,152 B (1.19 MB) | baseline |
| Lazy boot: `en` | 517 | 256,634 B (257 KB) | 483 | 199,967 B (200 KB) | **-83.9% total / -83.1% peak** |
| Lazy boot: `es` | 535 | 264,010 B (264 KB) | 501 | 207,343 B (207 KB) | **-83.3% total / -82.5% peak** |
| Lazy boot: `de` | 535 | 264,089 B (264 KB) | 498 | 207,185 B (207 KB) | **-83.3% total / -82.5% peak** |
| Lazy boot: `pt` | 535 | 264,141 B (264 KB) | 501 | 207,474 B (207 KB) | **-83.3% total / -82.5% peak** |
| Lazy boot: `fr` | 541 | 266,344 B (266 KB) | 504 | 209,341 B (209 KB) | **-83.2% total / -82.4% peak** |
| Lazy boot: `ru` | 548 | 274,610 B (275 KB) | 502 | 216,090 B (216 KB) | **-82.9% total / -81.8% peak** |

Every single-language session avoids **~1.32 MB of startup heap allocations** and keeps **~0.98 MB less retained Fluent AST data** in WASM linear memory.

### Browser Before vs After (`e2e/perf.mjs`, 5-run quiet A/B)

Back-to-back A/B against the pre-change and post-change Nix `result` builds on Apple Silicon macOS (Chromium headless, service workers blocked, `1280x800`):

| Metric | Profile | Before p50 (mean) | After p50 (mean) | Delta (p50) |
|---|---|---:|---:|---:|
| `boot/wasm-init` | 1x CPU | 13.80 ms (14.36 ms) | 14.60 ms (14.06 ms) | +0.80 ms (-2.1% mean) |
| `boot/boot` | 1x CPU | 20.90 ms (20.90 ms) | 20.10 ms (19.54 ms) | -0.80 ms (-3.8%) |
| `boot/setup-e2e` | 1x CPU | 61.40 ms (57.08 ms) | 60.00 ms (57.46 ms) | -1.40 ms (-2.3%) |
| `boot/wasm-init` | **4x CPU** | **57.40 ms (58.62 ms)** | **49.90 ms (52.80 ms)** | **-7.50 ms (-13.1%)** |
| `boot/boot` | **4x CPU** | **80.30 ms (81.44 ms)** | **75.60 ms (76.50 ms)** | **-4.70 ms (-5.9%)** |
| `boot/setup-e2e` | **4x CPU** | **144.50 ms (146.80 ms)** | **130.10 ms (130.04 ms)** | **-14.40 ms (-10.0%)** |
| `locale/switch-cold` | 1x CPU | 33.00 ms (31.86 ms) | 32.50 ms (31.92 ms) | -0.50 ms |
| `locale/switch-warm` | 1x CPU | 33.00 ms (32.52 ms) | 32.70 ms (32.02 ms) | -0.30 ms |
| `locale/switch-cold` | **4x CPU** | 33.30 ms (34.70 ms) | 33.30 ms (38.02 ms) | 0.00 ms (+3.3 ms mean) |
| `locale/switch-warm` | **4x CPU** | 32.90 ms (33.58 ms) | 32.90 ms (33.75 ms) | 0.00 ms |

### WASM-Internal Locale Spans (`--features perf-marks`)

| Span | 1x CPU | 4x CPU | Notes |
|---|---:|---:|---|
| `zebra:texts-load` (boot, 1 locale) | 0.6 to 0.7 ms | 3.0 to 3.1 ms | Down from ~4 ms (1x) / ~18 ms (4x) for all 6 locales |
| `zebra:locale-load` (first switch per locale) | 0.2 to 0.3 ms | 0.9 to 1.4 ms | Fires once per newly selected language; 0 ms on cached revisits |

Bundle size impact on `nix build .#site`:
- `zebra-web_bg.wasm`: `1,148,348 B` -> `1,150,146 B` raw, `445,095 B` -> `445,479 B` gzip (**+384 B**, 44.5 KB below the `490,000 B` budget).
- `zebra-web.js`: `8,785 B` -> `8,786 B` gzip (**+1 B**).

---

## 2. Web Worker Puzzle Generation Evaluation

### Empirical Latency Breakdown

#### Native seed-spread baseline (`cargo bench -p zebra-core --bench generate_spread -- --seeds 32`)

| Size | Open config | `open` | `min(ms)` | `p50(ms)` | `p95(ms)` | `max(ms)` | `mean(ms)` |
|---|---|---:|---:|---:|---:|---:|---:|
| `5x6` | `open_0` | 0 | 0.19 | 0.23 | 0.29 | 0.30 | 0.24 |
| `5x6` | `open_cap` | 11 | 0.13 | 0.39 | 0.84 | 1.01 | 0.42 |
| `6x6` | `open_0` | 0 | 0.18 | 0.29 | 0.32 | 0.32 | 0.28 |
| `6x6` | `open_cap` | 13 | 0.19 | 0.44 | 1.40 | 2.17 | 0.54 |
| `6x8` | `open_0` | 0 | 0.40 | 0.50 | 0.60 | 0.65 | 0.51 |
| `6x8` | `open_cap` | 18 | 0.42 | 0.76 | 1.98 | 2.59 | 0.94 |
| `8x8` | `open_0` | 0 | 0.60 | 0.91 | 1.07 | 1.12 | 0.92 |
| `8x8` | `open_cap` | 24 | 0.89 | 1.51 | 5.84 | 10.43 | 2.22 |

#### Real browser WASM `zebra:generate` (16 deterministic seeds, `--features perf-marks`)

| Size & `open` | Profile | `min(ms)` | `p50(ms)` | `p95(ms)` | `max(ms)` | `mean(ms)` |
|---|---|---:|---:|---:|---:|---:|
| `6x6`, `open = 13` (`open_cap`) | 1x CPU | 0.20 | 0.30 | 2.00 | 2.00 | 0.50 |
| `8x8`, `open = 0` | 1x CPU | 0.50 | 0.60 | 0.70 | 0.70 | 0.61 |
| `8x8`, `open = 24` (`open_cap`) | 1x CPU | 0.80 | 1.20 | 3.80 | 3.80 | 1.66 |
| `6x6`, `open = 13` (`open_cap`) | **4x CPU** | **0.40** | **1.40** | **6.70** | **6.70** | **1.89** |
| `8x8`, `open = 0` | **4x CPU** | **1.90** | **2.50** | **3.10** | **3.10** | **2.50** |
| `8x8`, `open = 24` (`open_cap`) | **4x CPU** | **1.40** | **4.50** | **15.80** | **15.80** | **6.52** |

#### Pure `generate()` vs full in-app board transition (`perf-marks`, 4x CPU)

| Board (`o = floor(cap/2)`) | `generate/wasm/*` p50 | `generate/in-app/*` p50 | `generate()` share of total |
|---|---:|---:|---:|
| `5x6` (`o = 5`) | 4.2 ms | 128.2 ms | **3.3%** |
| `6x6` (`o = 6`) | 4.6 ms | 128.5 ms | **3.6%** |
| `6x8` (`o = 9`) | 7.3 ms | 160.7 ms | **4.5%** |
| `8x8` (`o = 12`) | 8.3 ms | 208.2 ms | **4.0%** |

The key finding is unambiguous: **even at 4x CPU throttling on the largest board (`8x8`) at maximum `open_cap = 24`, WASM `generate()` finishes in 4.5 ms p50 and 15.8 ms max (under a single 16.6 ms animation frame).** The ~200 ms end-to-end Start-to-paint latency on an `8x8` board under 4x CPU comes overwhelmingly (~96%) from Leptos DOM creation and browser layout/paint of 64 cells (512 candidate buttons) plus the clue dock, which must run on the main thread regardless of where `generate()` runs.

### Architecture, CSP, Service Worker, and Nix Tradeoffs

If generation were moved off the main thread, there are two realistic architectures:

| Dimension | Option A: Same WASM in a module Worker | Option B: Dedicated `crates/worker` WASM | Option C: Stay on main thread (recommended) |
|---|---|---|---|
| **CSP (`site/index.html`, `site/_headers`)** | Compatible as-is (`worker-src 'self'`, `script-src 'self' 'wasm-unsafe-eval'`). Must use static `./worker.js`, not `blob:` URLs. | Same (`worker-src 'self'`). | No changes. |
| **Offline Service Worker (`site/sw.js`)** | Add `./worker.js` to `FILES` and `flake.nix` version hash; update `security-offline-a11y.spec.mjs` file count check. | Add `./worker.js`, `./zebra-worker.js`, and `./zebra-worker_bg.wasm` to `FILES` and `flake.nix` hash. | No changes. |
| **Reproducible Nix build (`flake.nix`)** | Needs careful `wasm-bindgen` glue handling because `zebra-web` expects DOM globals; must export a worker-safe init path without breaking deterministic `_WASM_SPLIT_MARKER_` scrubbing. | Second `cargo build --target wasm32-unknown-unknown`, second `wasm-bindgen`, second `wasm-opt -Oz`, and a new budget row in `size-budget.txt`. | No changes. |
| **Transfer & RAM cost** | ~0 extra download bytes, but instantiates a **second WASM linear memory** (~1.5 to 3 MB extra mobile RAM) plus `postMessage` serialization of `Params`/`Puzzle`. | Adds **~40 to 60 KB gzipped** duplicate `zebra-core` WASM download + second linear memory. | Zero extra bytes, zero extra RAM, zero serialization. |
| **Latency impact on 4x CPU** | Cold Worker spawn + WASM init (~30 to 100 ms) + `postMessage` (~1 to 5 ms) is **slower than running `generate()` directly** (1.4 to 15.8 ms). | Same startup/IPC overhead, plus extra network download on cold boot. | Fastest wall-clock latency (`1.4` to `15.8 ms` worst case). |
| **UI complexity** | Requires async `SetupScreen::submit` and `app::setup`, loading/busy states, request cancellation on `popstate` or double-click, and worker crash recovery. | Same async state complexity. | Synchronous, deterministic, simple state machine. |

### Interaction with Core Speedups (#139)

Core generator optimizations in #139 reduce deduction and pruning work directly inside `zebra-core`, improving both native and WASM execution with zero Worker overhead, zero extra RAM, and zero build complexity. Given that `8x8` `open_cap` already sits at `4.5 ms` p50 / `15.8 ms` max on 4x CPU before #139 lands, core speedups easily keep even extreme seeds well below any human-perceptible jank threshold.

### Decision & Revisit Trigger

**Keep `generate()` synchronous on the main thread.** Revisit a Web Worker only if a future feature (such as `10x10+` boards, deep hint search, or multi-step difficulty grading) pushes 4x-CPU `zebra:generate` p99 above **100 ms** on mobile-class hardware.

---

## 3. Slow Network & Service Worker (`site/sw.js`) Analysis

### Mobile Slow 4G Measurements (`e2e/perf.mjs --mobile`)

Measured with `cpu = 4x`, `network = slow4g` (`1.6 Mbps` down, `750 Kbps` up, `150 ms` RTT), and `390x844` portrait viewport against local `e2e/serve.mjs` (3 runs):

| Metric | Local `serve.mjs` (raw 1,148 KB WASM) | Production estimate (gzip 445 KB WASM) |
|---|---:|---:|
| `boot/module-load` (`zebra-web.js`) | 400.2 ms p50 | ~200 ms (8.8 KB gzip + RTT) |
| `boot/wasm-init` (fetch + compile + mount) | 5,677.2 ms p50 | ~2,300 ms (~2.2 s transfer + ~50 ms init) |
| `boot/boot` | 6,077.4 ms p50 | ~2,500 ms |
| `boot/setup-e2e` (full first paint) | 6,919.2 ms p50 | ~2,600 to 2,800 ms |
| `generate/in-app/6x6` (no network) | 181.6 ms p50 | ~150 to 180 ms |
| `generate/in-app/8x8` (no network) | 212.7 ms p50 | ~205 to 220 ms |
| `play/move-render` | 132.3 ms p50 | ~100 to 140 ms |

*(Note: `e2e/serve.mjs` serves uncompressed files without `Content-Encoding: gzip`, so Slow 4G runs against local `serve.mjs` transfer `1,148 KB` instead of the `445 KB` gzipped or ~380 KB Brotli payload served by GitHub Pages / Cloudflare Pages. This makes WASM size reduction in #140 directly valuable: every 100 KB gzip shaved saves ~500 ms on Slow 4G and ~2,000 ms on Slow 3G.)*

### Impact of `site/sw.js` `NETWORK_TIMEOUT_MS = 4000` on Flaky Mobile Networks

`site/sw.js` currently uses a **network-first** fetch handler with `NETWORK_TIMEOUT_MS = 4000` and `{ cache: 'no-cache' }`:

1. **Slow 3G (`400 Kbps`, `400 ms` RTT):** Downloading `445 KB` gzipped `zebra-web_bg.wasm` takes **~8.9 seconds**. On every repeat visit over Slow 3G, the Service Worker waits a full **4.0 seconds**, aborts the fetch, and then serves the copy it already had in `zebra-${VERSION}`.
2. **Lie-fi / flaky cellular handoffs:** Because `index.html`, `start.js` / `style.css`, `zebra-web.js`, and `zebra-web_bg.wasm` load in a sequential waterfall, stalled packets can trigger **2 to 3 sequential 4-second timeouts (8 to 12 seconds of blank/loading screen)** even when the entire app is already cached locally.
3. **Subtle mixed-version risk under partial timeout:** Because assets use unhashed filenames, network-first can fetch a newly deployed `index.html` or `zebra-web.js` from the network while a timed-out `zebra-web_bg.wasm` falls back to the older `zebra-${VERSION}` cache.

### Recommendation for `site/sw.js` (Follow-Up)

`site/sw.js` already precaches all 8 site files atomically into `CACHE = zebra-${VERSION}` (where `VERSION` is the SHA-256 hash of all built assets) and intentionally omits `skipWaiting()` so an active tab never mixes asset versions. Because of that invariant, **cache-first for precached assets in `zebra-${VERSION}`** (letting the browser's standard Service Worker update check revalidate `sw.js`, which `site/_headers` already marks `Cache-Control: no-cache`) is both faster and safer:

- **Repeat-visit cold boot** drops from `2.5 to 12 s` on Slow 4G / Slow 3G / lie-fi down to **~130 ms** (pure local cache + WASM init).
- **Atomic version consistency** is guaranteed across all 8 files because a tab always reads from its controlling worker's single `zebra-${VERSION}` cache.
- **Updates** install in the background and activate cleanly on the next fresh visit once existing tabs release (the exact model `site/sw.js` already documents in its `install` listener).

We intentionally leave `site/sw.js` unchanged in this PR so offline cache-lifecycle tests (`e2e/tests/security-offline-a11y.spec.mjs`) and update-rollout verification can be reviewed in a dedicated, focused change.

---

## 4. Mobile Latency Budgets

These budgets define the performance targets and stopping line for #139 (core throughput), #140 (WASM size), and future UI work. Budgets are evaluated at **4x CPU throttling** (mid-tier mobile phone class) via `e2e/perf.mjs`.

| Category | Metric | Measured (Post-#138, 4x CPU) | Target Budget | Hard Ceiling (Action Required) |
|---|---|---:|---:|---:|
| **First-visit boot** | `boot/setup-e2e` (Slow 4G, gzipped prod est.) | ~2,600 to 2,800 ms | **<= 3,000 ms (p50)** | 4,000 ms (cut WASM gzip in #140) |
| **Repeat-visit boot** | `boot/setup-e2e` (cached / local, 4x CPU) | 130.1 ms p50 / 134.1 ms max | **<= 250 ms (p95)** | 400 ms |
| **Boot WASM init** | `boot/wasm-init` (local, 4x CPU) | 49.9 ms p50 / 60.8 ms max | **<= 80 ms (p95)** | 120 ms |
| **Boot locale parse** | `boot/texts-load` (`perf-marks`, 4x CPU) | 3.0 ms p50 / 3.1 ms max | **<= 10 ms (p95)** | 20 ms |
| **Cold locale switch** | `locale/switch-cold` (4x CPU) | 33.3 ms p50 / 48.5 ms max | **<= 100 ms (p95)** | 150 ms |
| **`6x6` pure generate** | `zebra:generate` (`open_cap = 13`, 4x CPU) | 1.4 ms p50 / 6.7 ms max | **<= 25 ms (p99)** | 50 ms |
| **`8x8` pure generate** | `zebra:generate` (`open_cap = 24`, 4x CPU) | 4.5 ms p50 / 15.8 ms max | **<= 50 ms (p99)** | **100 ms (revisit Web Worker)** |
| **`6x6` in-app start** | `generate/in-app/6x6` (Start -> paint, 4x CPU) | 149.4 ms p50 / 154.0 ms max | **<= 200 ms (p95)** | 300 ms (Web Vitals Good INP) |
| **`8x8` in-app start** | `generate/in-app/8x8` (Start -> paint, 4x CPU) | 206.1 ms p50 / 218.3 ms max | **<= 300 ms (p95)** | 500 ms (DOM mount optimization) |
| **Move interaction** | `play/move-render` (4x CPU) | 99.2 ms p50 / 149.2 ms p95 | **<= 150 ms (p95)** | 200 ms |
| **Saved-move replay** | `play/wasm-hydrate` (`perf-marks`, 4x CPU) | 0.7 ms p50 / 1.1 ms max | **<= 10 ms (p95)** | 25 ms |

### How to Re-Verify Locally

```sh
nix build .#site
cd e2e
npm run perf -- --runs 5                        # Desktop baseline (1x CPU)
npm run perf -- --runs 5 --cpu-throttle 4       # Mid-tier mobile CPU (4x slowdown)
npm run perf -- --runs 3 --mobile               # 4x CPU + Slow 4G + 390x844 mobile viewport
```
