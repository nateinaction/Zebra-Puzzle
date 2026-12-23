# Generator Pareto Frontier, Honest Difficulty Calibration, and Version-Bump Policy

This report documents the empirical investigation for GitHub issue #141 (part of #130, coordinated with #20 and ADR 0006 / ADR 0008):

1. Mapping the 4-axis Pareto frontier between **clue minimality**, **clue-kind diversity**, **open-clue ceiling reliability**, and **generation latency** across a fixed 200-seed corpus.
2. Evaluating pure deduction metrics (`DeduceStats` + `GenerateStats`, #133) for **honest, player-facing difficulty calibration** under ADR 0006.
3. Defining quantitative go/no-go criteria for bumping `GENERATOR_VERSION` from `v2` to `v3` (coordinated with #20).

All measurements were gathered on `epic/130-wave2` (`57e1467`, post-#133, #134, and #139) with production `crates/core/src/generate.rs`, `deduce.rs`, and `v2` golden vectors completely untouched.

## Executive Summary

1. **Shipped `v2` (`KIND_WEIGHTS = [2, 2, 2, 1]`, single pass) already sits on the fast, reliable knee of the Pareto frontier.** Across all 12 `(size, open)` configurations (`3x4` through `8x8` at `open = 0` and `open = recommended_open_cap`, 200 seeds each), `v2` achieves **100.0% (`200/200`) reliability**, high relational clue diversity (normalized Shannon entropy `H = 0.918` to `0.944` at `open = 0`, `0/200` kind-collapse puzzles on `6x6` to `8x8`), and sub-millisecond native median latency (`0.06` to `0.53 ms` p50; `1.34 ms` p95 on `8x8 open = 24`).
2. **Goodhart's Law is empirically severe: chasing fewer clues via higher `Between` share breaks BOTH variety AND `recommended_open_cap` reliability.** Historical `v1` (`v1_flat`) cuts `8x8 open = 0` clues by `19.1%` (`41.92 -> 33.93`), but `Between` explodes to `72.3%` (`200/200` puzzles exceed 50% one kind, `H = 0.515`). Worse, at `recommended_open_cap`, `v1_flat` **fails 1.5% to 5.0% of seeds** (`190/200` on `8x8 open = 24`) and runs **2.2x slower at p95** (`3.00 ms` vs `1.34 ms`) because high-arity `Between` clues make `Open` clues redundant during pruning.
3. **Half of `v2`'s gap to unconstrained minimum clues is an irreducible variety tax.** On `3x4` (`open = 0`, 200/200 exact oracle solutions in `2.61 s`), the exact minimum is `4.00` clues vs `6.84` for `v2` (`+2.84`) and `5.96` for `v1`. On `6x6` and `6x8` (`open = 0`), same-solution 64-restart decomposition splits `v2`'s gap to `best64_v1` evenly between **greedy single-pass overhead (`44%` to `51%`)** and the **variety tax (`49%` to `56%`)** of preventing `Between` dominance.
4. **Honest difficulty (ADR 0006): board size + open clues drive 79% to 98% of variance; `clue_interaction_depth` captures real (~20%) within-size variance; `hidden_ratio` should NOT be used for difficulty.** Across 4,800 puzzles (8 sizes x 3 open levels x 200 seeds), `sweeps` and `clue_interaction_depth` are 99.5% redundant (`Spearman = 0.998` globally, `0.987` to `0.995` within size), `clue_applications` is 92% to 96% redundant with `depth` within size, and `hidden_ratio` actually **decreases** on larger boards (`29.4%` on `3x4` down to `21.5%` on `8x8`) while carrying 26% to 50% seed noise. Under ADR 0006, keep **board size (`C x P`) and open clues (`open`)** as the primary transparent controls, optionally expose factual per-puzzle `clue_interaction_depth` (or within-config chain bands), and do **not** ship an unvalidated composite score or Easy/Medium/Hard label.
5. **Do NOT bump `GENERATOR_VERSION` from `v2` to `v3` today.** No explored heuristic clears the quantitative `v3` threshold (`>= 10%` clue reduction at equal or better variety, 100% `open_cap` reliability, and bounded mobile latency) to justify breaking `v2` shared URLs under the initial no-support-window generator policy (#20, ADR 0008). Keep **`prune_bal_kind`** (~1% fewer clues + higher entropy at `1.0x` cost) and **`best4_pareto`** (`5%` to `7%` fewer clues + zero collapses at `3x` to `4x` latency) on the shelf as experimental candidates if a future major feature already requires `v3`.

---

## Reproducing All Measurements

All experiments live in the test-only module [`crates/core/src/pareto_research.rs`](../../crates/core/src/pareto_research.rs) (`#[cfg(all(test, not(target_arch = "wasm32")))]`), leaving production builds and default `cargo test` runtime unaffected.

Run the full release-mode 200-seed suite (single-threaded for clean latency percentiles; ~24 s execution on Apple Silicon macOS after release build):

```sh
cargo test --release -p zebra-core --lib pareto_research::tests::report_ \
  -- --ignored --nocapture --test-threads=1
```

Individual reports can be run independently:
- `report_pareto_frontier_200_seeds` (Part 1A: 12 to 15 variants x 12 configs x 200 seeds)
- `report_oracle_and_restart_decomposition_200_seeds` (Part 1B: exact `3x4` oracle + 64-restart same-solution decomposition)
- `report_open_ceiling_headroom` (Part 1C: `cap+0` to `cap+4` open-clue headroom probe across 50 seeds)
- `report_difficulty_calibration_200_seeds` (Part 2: 4,800-puzzle calibration + correlations + `5x6` open sweep)

Corpus seed generator: deterministic 32-byte seeds `corpus_seed(0..200)` matching [`crates/core/benches/generate_spread.rs`](../../crates/core/benches/generate_spread.rs). All statistical calculations (normalized Shannon entropy, Spearman tie-corrected midranks, Pearson `r`, ANOVA `eta^2`, percentiles) use exact integer / fixed-point arithmetic (zero `float_arithmetic`).

---

## 1. Multi-Objective Pareto Frontier

### Candidate Heuristics Evaluated

All non-shipped variants reuse the exact same incremental deduction (`filter_clue_dirty` + `narrow_dirty_with_sink`) and divide-and-conquer `prune_range` engine as shipped `v2`, ensuring apples-to-apples latency comparisons:

| Variant | Pool strategy (`[V, N, D, B]`) | Prune visit order (non-Open) | Restarts (same solution) | Selection rule |
|---|---|---|---|---|
| `v1_flat` | Single flat shuffled `true_clues` (historical v1) | Random | 1 | Single |
| `v2_shipped` | Shipped `generate_with_stats` (`[2, 2, 2, 1]`) | Random | 1 | Single |
| `w_1_1_1_1` | Uniform round-robin `[1, 1, 1, 1]` | Random | 1 | Single |
| `w_1_1_1_2` | Between-favored `[1, 1, 1, 2]` | Random | 1 | Single |
| `w_3_2_2_1` | Vertical-favored `[3, 2, 2, 1]` | Random | 1 | Single |
| `w_2_3_2_1` | Near-favored `[2, 3, 2, 1]` | Random | 1 | Single |
| `prune_arity_asc` | `[2, 2, 2, 1]` | 2-tile first, `Between` last (keeps `Between`) | 1 | Single |
| `prune_arity_desc` | `[2, 2, 2, 1]` | `Between` first, 2-tile last (keeps 2-tile) | 1 | Single |
| `prune_fwd_grow` | `[2, 2, 2, 1]` | Growth insertion order (drops early clues first) | 1 | Single |
| `prune_bal_kind` | `[2, 2, 2, 1]` | Over-represented kind first (equalizes balance) | 1 | Single |
| `best2_pareto` | `[2, 2, 2, 1]` | Random | 2 | Variety-guarded min clues* |
| `best4_min` | `[2, 2, 2, 1]` | Random | 4 | Pure min clues |
| `best4_pareto` | `[2, 2, 2, 1]` | Random | 4 | Variety-guarded min clues* |
| `best4_w1111_par` | `[1, 1, 1, 1]` | Random | 4 | Variety-guarded min clues* |
| `best8_min` | `[2, 2, 2, 1]` | Random | 8 | Pure min clues |

*\*Variety-guarded selection (`ParetoGuarded`): prefers candidates whose largest single relational kind share is `<= 45%` (when `relational >= 4`), then minimizes total clues, then maximizes normalized kind entropy `H`.*

### Diversity Metrics

- **`V%`, `N%`, `D%`, `B%`**: Aggregate share of `Vertical`, `Near`, `Directional`, and `Between` across all relational clues in the 200-seed corpus.
- **`H` (Normalized Shannon Entropy)**: Per-puzzle mean of `(-sum_k p_k log2(p_k)) / log2(4)` in `[0.000, 1.000]`, where `1.000` is an exact `25/25/25/25` split and `0.000` is 100% one kind.
- **`maxK%`**: Per-puzzle mean of `max(V, N, D, B) / relational`.
- **`col50`**: Count of puzzles (out of 200) where a single relational kind exceeds `50%` of relational clues (kind-collapse indicator).
- **`miss`**: Count of puzzles (out of 200, with `relational >= 4`) missing at least one relational clue kind completely.

### 1A. Exact `3x4` Oracle and Same-Solution Gap Decomposition (`open = 0`, 200 Seeds)

Using `oracle::min_clues` (budget `500,000` nodes per seed) on `3x4` and `best_of_restarts(64)` on the exact same random solutions produced by `v2_shipped` across `3x4` to `6x8`:

| Board (`open = 0`) | Exact min (`oracle`) | `best64_v1` (unconstrained) | `v1` (1-pass) | `best64_v2` (balanced) | `v2` (1-pass) | Greedy gap (`v2 - best64_v2`) | Variety tax (`best64_v2 - best64_v1`) | Total gap (`v2 - best64_v1`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `3x4` | **4.00** (200/200) | 4.67 | 5.96 | 5.11 | 6.84 | 1.73 (80%*) | 0.44 (20%*) | 2.17 (`2.84` vs exact) |
| `4x5` | n/a | 8.45 (`H=0.424`) | 10.24 | 9.83 (`H=0.823`) | 12.16 | 2.33 (63%) | 1.38 (37%) | 3.71 |
| `5x6` | n/a | 13.04 (`H=0.411`) | 16.02 | 15.76 (`H=0.875`) | 19.13 | 3.37 (55%) | 2.72 (45%) | 6.09 |
| `6x6` | n/a | 15.33 (`H=0.406`) | 18.60 | 18.92 (`H=0.889`) | 22.59 | 3.67 (51%) | 3.59 (49%) | 7.26 |
| `6x8` | n/a | 22.53 (`H=0.459`) | 27.18 | 27.81 (`H=0.898`) | 31.98 | 4.17 (44%) | 5.28 (56%) | 9.45 |

*\*Share of the `v2 - best64_v1` gap. On `3x4`, the exact oracle solved 200/200 seeds in `2.61 s`, finding `exact_min = 4` on every seed; `v2_shipped` gap to exact has mean `+2.84`, p50 `+3`, p95 `+4` (`0/200` exact hits for both `v1` and `v2`).*

Two key conclusions emerge from this decomposition:

1. **As boards grow, the variety tax overtakes greedy overhead.** On `3x4`, single-pass greediness dominates (`1.73` vs `0.44` clues). By `6x6` and `6x8`, roughly half (`49%` to `56%`) of the gap between `v2` and unconstrained `best64_v1` is the structural cost of keeping `H ~ 0.89` instead of collapsing to `H ~ 0.41` to `0.46` (`Between`-heavy 3-tile clues pack more constraints per clue than 2-tile clues).
2. **Even 64 balanced restarts (`best64_v2`, ~64x work) can only trim `13%` to `18%` off `v2` on `5x6` to `6x8` (`3.37` to `4.17` clues).** Realistic `2x` to `4x` restart budgets capture roughly a third to half of that greedy gap (`~5%` to `7%`).

### 1B. Full 4-Axis Pareto Results (`open = 0` and `open = recommended_open_cap`, 200 Seeds)

#### Medium Board: `5x6` (`open = 0`, 200 seeds)

| Variant | `ok/200` | Mean clues | `V% / N% / D% / B%` | Entropy `H` | `maxK%` | `col50` | `miss` | `p50` (ms) | `p95` (ms) | `max` (ms) |
|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|
| `v1_flat` | 200 | 15.83 | 4.1 / 3.3 / 27.5 / **65.1** | 0.569 | 65.5% | 184 | 161 | 0.05 | 0.07 | 0.08 |
| `w_1_1_1_2` | 200 | 16.48 | 15.9 / 6.0 / 19.8 / **58.3** | 0.738 | 58.7% | 160 | 69 | 0.06 | 0.07 | 0.09 |
| `best8_min` | 200 | 17.10 | 30.3 / 8.8 / 27.0 / 33.9 | 0.897 | 37.4% | 1 | 34 | 0.52 | 0.56 | 0.57 |
| `best4_w1111_par` | 200 | 17.34 | 26.4 / 8.8 / 25.3 / 39.5 | 0.892 | 39.8% | 2 | 28 | 0.24 | 0.26 | 0.28 |
| `w_1_1_1_1` | 200 | 17.62 | 23.6 / 8.7 / 25.0 / 42.8 | 0.867 | 43.7% | 27 | 34 | 0.06 | 0.08 | 0.09 |
| `best4_min` | 200 | 17.65 | 29.6 / 10.1 / 27.7 / 32.5 | 0.911 | 36.6% | 1 | 21 | 0.26 | 0.29 | 0.30 |
| **`best4_pareto`** | **200** | **17.74** | **29.3 / 11.5 / 27.5 / 31.7** | **0.927** | **35.4%** | **0** | **12** | **0.27** | **0.29** | **0.31** |
| `best2_pareto` | 200 | 18.37 | 29.6 / 11.6 / 28.2 / 30.5 | 0.926 | 35.3% | 0 | 14 | 0.14 | 0.15 | 0.17 |
| `prune_arity_asc` | 200 | 18.85 | 30.9 / 10.5 / 27.6 / 31.0 | 0.914 | 36.7% | 2 | 25 | 0.07 | 0.08 | 0.09 |
| **`prune_bal_kind`** | **200** | **18.91** | **31.4 / 12.2 / 27.2 / 29.2** | **0.930** | **36.0%** | **1** | **13** | **0.07** | **0.08** | **0.09** |
| `prune_fwd_grow` | 200 | 19.05 | 34.2 / 11.3 / 27.0 / 27.6 | 0.919 | 37.3% | 2 | 15 | 0.07 | 0.08 | 0.09 |
| **`v2_shipped`** | **200** | **19.13** | **31.7 / 10.9 / 29.4 / 28.0** | **0.918** | **36.8%** | **1** | **19** | **0.06** | **0.08** | **0.10** |
| **`w_2_3_2_1`** | **200** | **19.29** | **29.7 / 14.7 / 28.9 / 26.7** | **0.944** | **35.3%** | **2** | **6** | **0.07** | **0.09** | **0.10** |
| `w_3_2_2_1` | 200 | 19.47 | 40.0 / 8.8 / 26.7 / 24.4 | 0.889 | 41.3% | 11 | 24 | 0.07 | 0.08 | 0.09 |
| `prune_arity_desc` | 200 | 19.62 | 33.7 / 11.5 / 31.7 / 23.1 | 0.916 | 37.7% | 3 | 15 | 0.08 | 0.09 | 0.10 |

#### Large Board: `6x8` (`open = 0` and `open = 18`, 200 seeds)

| Config & Variant | `ok/200` | Total (Rel) | `V% / N% / D% / B%` | Entropy `H` | `maxK%` | `col50` | `miss` | Mean rounds (max) | `p50` (ms) | `p95` (ms) | `max` (ms) |
|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `6x8 o=0` `v1_flat` | 200 | 26.98 (26.98) | 3.3 / 3.2 / 26.7 / **66.9** | 0.568 | 67.0% | 198 | 134 | 1.00 (1) | 0.16 | 0.20 | 0.27 |
| `6x8 o=0` `w_1_1_1_1` | 200 | 29.92 (29.92) | 25.5 / 8.4 / 22.7 / 43.3 | 0.882 | 43.8% | 22 | 10 | 1.00 (1) | 0.19 | 0.22 | 0.25 |
| `6x8 o=0` `best4_w1111_par` | 200 | 29.41 (29.41) | 26.1 / 9.6 / 23.4 / 40.9 | 0.904 | 41.1% | 5 | 10 | 4.00 (4) | 0.69 | 0.77 | 0.83 |
| `6x8 o=0` `best8_min` | 200 | 29.49 (29.49) | 33.6 / 9.7 / 24.2 / 32.5 | 0.917 | 37.2% | 0 | 5 | 8.00 (8) | 1.49 | 1.58 | 1.68 |
| `6x8 o=0` **`best4_pareto`** | **200** | **30.41 (30.41)** | **32.1 / 11.4 / 25.4 / 31.1** | **0.935** | **35.3%** | **0** | **3** | **4.00 (4)** | **0.77** | **0.84** | **0.88** |
| `6x8 o=0` `best2_pareto` | 200 | 31.26 (31.26) | 33.1 / 11.8 / 25.6 / 29.6 | 0.938 | 35.5% | 0 | 2 | 2.00 (2) | 0.38 | 0.44 | 0.50 |
| `6x8 o=0` **`prune_bal_kind`** | **200** | **31.95 (31.95)** | **33.1 / 13.6 / 23.3 / 30.0** | **0.947** | **35.0%** | **0** | **2** | **1.00 (1)** | **0.19** | **0.23** | **0.27** |
| `6x8 o=0` **`v2_shipped`** | **200** | **31.98 (31.98)** | **33.2 / 11.9 / 26.4 / 28.4** | **0.937** | **35.6%** | **0** | **5** | **1.00 (1)** | **0.20** | **0.24** | **0.26** |
| `6x8 o=0` **`w_2_3_2_1`** | **200** | **32.58 (32.58)** | **31.8 / 16.2 / 25.4 / 26.6** | **0.959** | **34.1%** | **0** | **1** | **1.00 (1)** | **0.20** | **0.25** | **0.29** |
| `6x8 o=18` `v1_flat` | **197** | 28.48 (10.48) | 4.4 / 6.3 / 10.3 / **79.0** | 0.391 | 80.0% | 192 | 177 | 15.20 (70) | 0.47 | **1.86** | 2.98 |
| `6x8 o=18` `w_1_1_1_2` | **199** | 28.92 (10.92) | 19.1 / 11.6 / 5.3 / **64.1** | 0.609 | 65.1% | 159 | 136 | 14.53 (77) | 0.50 | **2.00** | 3.45 |
| `6x8 o=18` `w_1_1_1_1` | 200 | 30.21 (12.21) | 27.7 / 18.6 / 8.9 / 44.9 | 0.811 | 47.4% | 60 | 72 | 9.10 (52) | 0.36 | 1.22 | 2.26 |
| `6x8 o=18` `best8_min` | 200 | 29.64 (11.64) | 35.2 / 18.8 / 6.4 / 39.6 | 0.809 | 44.4% | 35 | 98 | 50.75 (85) | 2.63 | 3.69 | 4.12 |
| `6x8 o=18` **`best4_pareto`** | **200** | **30.75 (12.75)** | **32.1 / 24.1 / 12.0 / 31.8** | **0.908** | **37.2%** | **0** | **31** | **25.34 (55)** | **1.29** | **2.14** | **2.74** |
| `6x8 o=18` `best2_pareto` | 200 | 31.15 (13.15) | 34.0 / 25.1 / 11.5 / 29.4 | 0.896 | 38.9% | 8 | 37 | 12.72 (43) | 0.64 | 1.21 | 1.91 |
| `6x8 o=18` **`prune_bal_kind`** | **200** | **31.40 (13.40)** | **35.1 / 24.5 / 10.8 / 29.6** | **0.876** | **41.1%** | **15** | **45** | **6.56 (49)** | **0.29** | **0.69** | **2.38** |
| `6x8 o=18` **`v2_shipped`** | **200** | **31.53 (13.53)** | **36.4 / 25.7 / 10.6 / 27.3** | **0.872** | **42.0%** | **24** | **45** | **6.58 (29)** | **0.29** | **0.76** | **1.42** |
| `6x8 o=18` **`w_2_3_2_1`** | **200** | **31.84 (13.84)** | **31.3 / 34.0 / 9.5 / 25.1** | **0.868** | **42.0%** | **19** | **52** | **6.04 (27)** | **0.31** | **0.65** | **1.27** |

#### Maximum Board: `8x8` (`open = 0` and `open = 24`, 200 seeds)

| Config & Variant | `ok/200` | Total (Rel) | `V% / N% / D% / B%` | Entropy `H` | `maxK%` | `col50` | `miss` | Mean rounds (max) | `p50` (ms) | `p95` (ms) | `max` (ms) |
|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `8x8 o=0` `v1_flat` | 200 | 33.93 (33.93) | 3.0 / 2.5 / 22.3 / **72.3** | 0.515 | 72.4% | 200 | 139 | 1.00 (1) | 0.26 | 0.31 | 0.38 |
| `8x8 o=0` `w_1_1_1_1` | 200 | 38.39 (38.39) | 25.2 / 8.9 / 22.3 / 43.6 | 0.889 | 43.8% | 22 | 2 | 1.00 (1) | 0.31 | 0.37 | 0.44 |
| `8x8 o=0` **`best4_pareto`** | **200** | **39.47 (39.47)** | **33.0 / 12.2 / 23.8 / 31.0** | **0.943** | **35.3%** | **0** | **0** | **4.00 (4)** | **1.27** | **1.36** | **1.45** |
| `8x8 o=0` **`prune_bal_kind`** | **200** | **41.35 (41.35)** | **32.7 / 13.7 / 23.0 / 30.6** | **0.951** | **35.0%** | **0** | **0** | **1.00 (1)** | **0.34** | **0.40** | **0.45** |
| `8x8 o=0` **`v2_shipped`** | **200** | **41.92 (41.92)** | **32.7 / 12.2 / 26.2 / 28.8** | **0.944** | **34.9%** | **0** | **2** | **1.00 (1)** | **0.33** | **0.40** | **0.42** |
| `8x8 o=0` **`w_2_3_2_1`** | **200** | **42.11 (42.11)** | **30.8 / 16.6 / 24.9 / 27.6** | **0.967** | **32.8%** | **0** | **0** | **1.00 (1)** | **0.34** | **0.40** | **0.44** |
| `8x8 o=24` `v1_flat` | **190** | 37.38 (13.38) | 3.7 / 4.5 / 8.1 / **83.6** | 0.349 | 84.0% | 189 | 166 | 18.43 (69) | 0.89 | **3.00** | 4.26 |
| `8x8 o=24` `w_1_1_1_2` | **199** | 38.24 (14.24) | 18.8 / 11.4 / 4.4 / **65.3** | 0.624 | 65.9% | 175 | 130 | 15.84 (71) | 0.95 | **3.12** | 5.37 |
| `8x8 o=24` `w_1_1_1_1` | 200 | 39.65 (15.65) | 27.6 / 19.0 / 7.3 / 46.0 | 0.810 | 48.1% | 65 | 67 | 10.88 (65) | 0.71 | 1.96 | 4.76 |
| `8x8 o=24` `best4_min` | 200 | 40.07 (16.07) | 33.4 / 22.4 / 7.9 / 36.3 | 0.857 | 41.3% | 13 | 55 | 29.80 (57) | 2.46 | 3.94 | 4.53 |
| `8x8 o=24` **`best4_pareto`** | **200** | **40.63 (16.63)** | **32.3 / 24.3 / 10.1 / 33.2** | **0.900** | **37.5%** | **0** | **31** | **29.80 (57)** | **2.48** | **3.88** | **4.67** |
| `8x8 o=24` **`prune_bal_kind`** | **200** | **41.52 (17.52)** | **34.7 / 24.4 / 11.4 / 29.6** | **0.902** | **39.8%** | **10** | **19** | **7.37 (35)** | **0.58** | **1.18** | **2.58** |
| `8x8 o=24` **`v2_shipped`** | **200** | **41.59 (17.59)** | **36.7 / 24.4 / 10.6 / 28.3** | **0.887** | **40.4%** | **17** | **29** | **7.53 (42)** | **0.53** | **1.34** | **3.16** |
| `8x8 o=24` **`w_2_3_2_1`** | **200** | **42.08 (18.08)** | **31.9 / 33.8 / 8.9 / 25.4** | **0.887** | **40.6%** | **12** | **28** | **7.11 (32)** | **0.56** | **1.31** | **2.54** |

*(Full 200-seed tables for `3x4`, `4x5`, and `6x6` follow the identical pattern: `v2` is 200/200 everywhere; `v1_flat` fails on `4x5 open=7` at `196/200`, `5x6 open=11` at `197/200`, `6x6 open=13` at `195/200`; `best4_pareto` trims `5.8%` to `7.0%` clues at `open=0` with `0/200` collapses.)*

### 1C. Open-Clue Ceiling Reliability & Headroom (`cap+0` to `cap+4`, 50 Seeds)

Probing beyond `recommended_open_cap(c, p)` confirms why `Between`-heavy strategies are structurally fragile under high open-clue requests:

| Board & Open | `v1_flat` | `v2_shipped` | `w_1_1_1_1` | `prune_bal_kind` | `best4_pareto` |
|---|---:|---:|---:|---:|---:|
| `4x5 open = 7 (cap+0)` | 50/50 | 50/50 | 50/50 | 50/50 | 50/50 |
| `4x5 open = 10 (cap+3)` | 48/50 | 49/50 | 49/50 | 50/50 | 50/50 |
| `5x6 open = 11 (cap+0)` | 50/50 | 50/50 | 50/50 | 50/50 | 50/50 |
| `5x6 open = 14 (cap+3)` | 46/50 | 50/50 | 48/50 | 49/50 | 50/50 |
| `5x6 open = 15 (cap+4)` | 45/50 | 50/50 | 50/50 | 50/50 | 50/50 |
| `6x6 open = 13 (cap+0)` | 49/50 | 50/50 | 50/50 | 50/50 | 50/50 |
| `6x6 open = 17 (cap+4)` | 42/50 | 50/50 | 49/50 | 50/50 | 50/50 |
| `6x8 open = 18 (cap+0)` | 50/50 | 50/50 | 50/50 | 50/50 | 50/50 |
| `6x8 open = 22 (cap+4)` | 41/50 | 50/50 | 50/50 | 50/50 | 50/50 |

**Mechanism:** Each 3-tile `Between` clue couples three tiles simultaneously, making it much more likely that a subset of relational clues already pins one of the requested `Open` tiles. When `prune` drops that redundant `Open` clue, the generator must top up with fresh `Open` clues and re-prune. `v2`'s `[2, 2, 2, 1]` balance keeps `Between` around `27%` to `29%`, which simultaneously yields **higher variety**, **100% `open_cap` reliability (with +4 headroom)**, and **2x faster `open_cap` tail latency** than `v1`.

### 1D. Summary of the Empirical Pareto Frontier

Only four variants lie meaningfully on the non-dominated 4-axis frontier:

1. **`v2_shipped` (fast, zero-risk baseline):** Optimal simplicity, `100%` reliability, `H = 0.92` to `0.94`, `0.33 ms` (`open = 0`) / `1.34 ms` p95 (`open = 24`) on `8x8`.
2. **`prune_bal_kind` (1x-latency Pareto micro-improvement):** Slightly dominates `v2_shipped` on almost every axis (`-0.1%` to `-1.4%` clues, `+0.007` to `+0.015` entropy, lower `col50`, `1.18 ms` vs `1.34 ms` p95 on `8x8 open = 24`), but the gain is too small (~0.2 to 0.6 clues) to justify a version bump on its own.
3. **`w_2_3_2_1` (1x-latency maximum diversity):** Raises `Near` from `11%` to `16%` (`H = 0.944` to `0.967`) at a `+0.5%` to `+1.9%` clue cost and slightly tighter `open_cap` p95.
4. **`best4_pareto` (multi-restart Pareto point):** Cuts clues by **`4.9%` to `7.3%`** (`-1.4` to `-2.5` clues on `5x6` to `8x8` `open = 0`), eliminates `>50%` kind collapse (`0/200` across every board and open setting except `4/200` on `4x5 open = 7`), and guarantees `att = 1.00`, at a **`3x` to `4x` latency cost** (`p95 = 3.88 ms` native on `8x8 open = 24`).

All other tested variants are dominated or violate a guardrail: `w_1_1_1_1` pushes `Between` to `43%` to `46%` with `22` to `65/200` collapses and `+46%` `open_cap` tail latency; `best4_min` and `best8_min` exhibit Goodhart drift toward `Between` at `open_cap`; `w_3_2_2_1` inflates `Vertical` to `40%` to `49%` while adding clues; `prune_arity_asc`, `prune_arity_desc`, and `prune_fwd_grow` shift clues by less than `1.5%`.

---

## 2. Honest Difficulty Metrics Analysis (ADR 0006)

Using `generate_with_stats` and `deduce_with_stats` on shipped `v2`, we collected **4,800 puzzles** spanning 8 board sizes (`3x4`, `4x4`, `4x5`, `5x5`, `5x6`, `6x6`, `6x8`, `8x8`) x 3 open-clue levels (`0`, `cap/2`, `cap`) x 200 seeds, plus a **2,400-puzzle** fine-grained `5x6` open-clue sweep (`open = 0..=11`, 200 seeds each).

### 2A. Distribution Summary Across Sizes and Open-Clue Levels (200 Seeds Each)

| Board | `open` | `rel_clues` mean (SD) | `sweeps` mean (p10-p90) | `depth` mean (p10-p90) | `apps` mean | `narrow` mean | `naked` mean | `hidden` mean | `hid_ratio` mean |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `3x4` | 0 | 6.84 (0.83) | 4.95 (4-7) | 3.86 (3-5) | 33.89 | 12.50 | 6.04 | 2.48 | 29.4% |
| `3x4` | 4 | 3.05 (0.70) | 3.77 (3-5) | 2.66 (2-3) | 26.56 | 8.98 | 7.71 | 1.21 | 13.6% |
| `4x4` | 0 | 8.69 (0.95) | 5.51 (4-7) | 4.47 (3-6) | 47.93 | 16.34 | 8.12 | 3.32 | 29.3% |
| `4x5` | 0 | 12.16 (1.05) | 7.33 (6-9) | 6.29 (4-8) | 89.05 | 28.86 | 10.86 | 4.32 | 28.6% |
| `4x5` | 7 | 5.50 (0.92) | 4.63 (4-6) | 3.59 (3-4) | 57.74 | 16.98 | 13.50 | 2.20 | 14.1% |
| `5x5` | 0 | 14.65 (1.20) | 8.15 (6-10) | 7.09 (5-9) | 119.24 | 35.13 | 14.02 | 5.11 | 26.8% |
| `5x6` | 0 | 19.13 (1.46) | 9.87 (8-12) | 8.80 (6-11) | 189.15 | 53.08 | 17.60 | 6.07 | 25.8% |
| `5x6` | 5 | 13.31 (1.37) | 7.62 (6-10) | 6.54 (5-9) | 139.20 | 37.04 | 19.70 | 4.66 | 19.2% |
| `5x6` | 11 | 8.18 (1.07) | 5.68 (4-7) | 4.68 (3-6) | 108.75 | 27.70 | 21.17 | 3.45 | 14.0% |
| `6x6` | 0 | 22.59 (1.53) | 10.71 (8-14) | 9.60 (7-12) | 242.02 | 63.89 | 21.53 | 7.18 | 25.1% |
| `6x6` | 13 | 9.73 (1.27) | 6.29 (5-8) | 5.26 (4-7) | 142.63 | 34.02 | 25.16 | 4.43 | 15.0% |
| `6x8` | 0 | 31.98 (1.98) | 14.74 (11-18) | 13.66 (10-17) | 472.78 | 113.54 | 31.48 | 8.76 | 21.9% |
| `6x8` | 18 | 13.53 (1.46) | 7.96 (6-10) | 6.88 (5-9) | 250.47 | 51.23 | 35.32 | 5.92 | 14.4% |
| `8x8` | 0 | 41.92 (2.42) | 16.78 (13-21) | 15.69 (12-20) | 704.71 | 153.81 | 42.36 | 11.54 | 21.5% |
| `8x8` | 24 | 17.59 (1.73) | 9.09 (7-12) | 8.03 (6-11) | 377.53 | 69.17 | 47.05 | 8.04 | 14.6% |

### 2B. Variance Decomposition (`eta^2`) and Within-Size Separation

One-way variance decomposition (`eta^2 = SS_between / SS_total`) answers how much of each metric's total variance is determined by `(size, open)` alone versus seed-to-seed variation within a fixed configuration:

| Metric | `eta^2` across all 24 `(size, open)` configs | `eta^2` across 8 sizes (`open = 0`) | Within-`5x6` (`open = 0`) range & CV | Interpretation |
|---|---:|---:|---|---|
| `total_clues` | **98.6%** | **98.2%** | `16` to `24` (`CV = 8%`) | Almost purely board size |
| `rel_clues` | **98.1%** | **98.2%** | `16` to `24` (`CV = 8%`) | Almost purely `(size, open)` |
| `naked_singles` | **97.2%** | **95.8%** | tightly bounded by `C*(P-1)` | Mechanical consequence of board size + opens |
| `clue_narrowings` | **96.5%** | **95.1%** | `33` to `71` (`CV = 13%`) | Dominated by `(size, open)`, modest seed spread |
| `clue_applications` | **91.3%** | **90.6%** | `95` to `304` (`CV = 21%`) | Exact product `sweeps * total_clues` |
| `clue_interaction_depth` | **79.6%** | **77.6%** | **`4` to `15` (`CV = 21%`, IQR `8-10`)** | **Substantial (~20%) within-size variance** |
| `sweeps` | **79.1%** | **77.2%** | `5` to `16` (`CV = 19%`, IQR `9-11`) | Redundant with `depth` (`sweeps = depth + 1`) |
| `narrow_per_rel_clue` | **69.9%** | **79.4%** | `CV ~ 13%` | Re-firing density per clue |
| `hidden_singles` | **70.3%** | **67.4%** | wide seed noise | Scales with size, noisy within size |
| `hidden_ratio` | **29.8%** | **8.5%** | **`4.0%` to `47.8%` (`CV = 31%`)** | **Weakly size-inverted; mostly open-clue & seed noise** |

**Can two `5x6` puzzles have genuinely different deduction structure?** Yes, in **chain depth**, though board size + open count remain the dominant factor overall:
- Within `5x6 (open = 0)`, `clue_interaction_depth` varies nearly **4x** (`min = 4`, `p10 = 6`, `p50 = 9`, `p90 = 11`, `max = 15`). Within `6x8 (open = 0)`, `depth` spans **`8` to `27`** (`p10 = 10`, `p50 = 13`, `p90 = 17`).
- **Positions drive chain depth far more than categories.** Comparing adjacent sizes at `open = 0`:
  - `5x6` vs `6x6` (adding 1 category, same 6 positions): `rel_clues` separates cleanly (`4/200` overlap), yet **`depth` has identical medians (`9` vs `9`)**, with **56% (`112/200`)** of `5x6` puzzles matching or exceeding `6x6`'s median depth.
  - `6x6` vs `6x8` (adding 2 positions, same 6 categories): `depth` jumps from median `9` to `13` (only `10%` overlap).
  - `4x5` vs `5x6`: `5.5%` (`11/200`) of `4x5` puzzles reach `5x6`'s median depth (`9`).
- **Open clues reduce every deduction metric smoothly and monotonically.** On the 200-seed `5x6` sweep (`open = 0..=11`):
  - `rel_clues`: `19.13 -> 17.54 -> 16.43 -> 15.44 -> 14.35 -> 13.31 -> 12.37 -> 11.32 -> 10.37 -> 9.59 -> 8.88 -> 8.18`
  - `depth`: `8.80 -> 8.34 -> 7.78 -> 7.31 -> 6.94 -> 6.54 -> 6.19 -> 5.95 -> 5.53 -> 5.33 -> 4.98 -> 4.68`
  - `narrowings`: `53.08 -> 47.88 -> 44.82 -> 42.32 -> 39.41 -> 37.04 -> 35.30 -> 33.20 -> 31.17 -> 29.99 -> 28.60 -> 27.70`
  - `hidden_ratio`: `25.8% -> 24.1% -> 22.1% -> 20.5% -> 20.7% -> 19.2% -> 18.6% -> 17.5% -> 16.7% -> 16.9% -> 15.5% -> 14.0%`

### 2C. Correlation and Redundancy Structure (Global vs. Within-Size)

Evaluating correlations globally (`n = 4,800`) hides massive board-size confounding (`cells` correlates at `0.77` to `0.99` with almost every count). Stripping out size confounding by computing **within-size Spearman rank correlations** (`open = 0`, `n = 200` per board) reveals the true independence structure:

| Metric pair | Global (`n=4800`) | Within `4x5 o=0` | Within `5x6 o=0` | Within `6x6 o=0` | Within `6x8 o=0` | Takeaway |
|---|---:|---:|---:|---:|---:|---|
| `sweeps` vs `depth` | **+0.998** | **+0.993** | **+0.987** | **+0.992** | **+0.995** | **Completely redundant**: pick `depth`, drop `sweeps`. |
| `apps` vs `depth` | +0.915 | **+0.914** | **+0.916** | **+0.945** | **+0.958** | **Redundant**: `apps = sweeps * total_clues`. |
| `rel_clues` vs `depth` | +0.874 | **+0.018** | **+0.118** | **+0.054** | **+0.215** | **Nearly orthogonal within size!** Global correlation is pure size confounding. |
| `narrow` vs `depth` | +0.892 | +0.434 | +0.532 | +0.443 | +0.568 | Moderate coupling (deeper chains re-fire clues more often). |
| `nar_p_rel` vs `depth` | +0.384 | +0.508 | +0.564 | +0.452 | +0.600 | Moderate coupling: deeper puzzles re-use each clue more rounds. |
| `naked` vs `hidden` | +0.631 | **-0.878** | **-0.846** | **-0.873** | **-0.902** | **Zero-sum within size!** Total singles are pinned by cell count. |
| `hid_ratio` vs `hidden` | +0.525 | **+0.983** | **+0.979** | **+0.984** | **+0.991** | Completely redundant within size. |
| `hid_ratio` vs `depth` | +0.211 | **-0.002** | **+0.118** | **+0.203** | **+0.207** | Essentially independent of chain depth. |
| `hid_ratio` vs `cells` | **-0.076** | n/a | n/a | n/a | n/a | **Inverted with board size** (`29.4%` on `3x4` -> `21.5%` on `8x8`). |
| `B%` share vs `depth` | n/a | -0.083 | -0.210 | -0.131 | -0.142 | Higher `Between` share slightly shortens chains (stronger single-step pruning). |

**Why `hidden_ratio` is a trap for difficulty labeling:**
1. It **falls** as board size increases (`29.4% -> 21.5%` from `3x4` to `8x8` at `open = 0`), contradicting actual human difficulty.
2. Within a fixed board, `naked + hidden` is nearly constant, so `naked` and `hidden` are `-0.85` to `-0.90` anti-correlated; `hidden_ratio` mostly reflects whether a category's last few placements fell out via a naked-single sweep or a hidden-single sweep under simultaneous parallel propagation.
3. Its within-size CV is `26%` to `50%` with almost no coupling to chain depth (`0.00` to `0.21`).

### 2D. Concrete Recommendation for Honest Difficulty Under ADR 0006

ADR 0006 states: *"A puzzle's difficulty label describes the puzzle, so it can't be overclaimed (#5)"* and notes that *"Honest difficulty holds by construction while no label is recorded; Intent / Player test if labels are ever added."*

Based on our 4,800-puzzle empirical study, `DeduceStats` captures **parallel fixed-point propagation length** and **volume**, NOT human visual-scan difficulty or working-memory load (because `deduce` applies all clues simultaneously without backtracking). Therefore:

1. **Do NOT ship a single composite difficulty score or opaque Easy / Medium / Hard / Expert badge.** Combining `cells`, `open`, `depth`, and `hidden_ratio` into one score without human solve-time validation would directly violate ADR 0006 by presenting an uncalibrated proxy as ground-truth human difficulty.
2. **Keep Board Size (`C x P`) + Starting Open Clues (`open`) as the primary honest difficulty controls.** They are completely factual, directly controlled by the player, and already account for **79% to 98%** of all deduction work.
3. **If per-puzzle difficulty metadata is surfaced in the future (e.g., in setup preview or post-solve stats), show transparent factual dimensions instead of composite grades:**
   - **Board & Open Clues:** e.g., `5x6, 0 open` (primary scale).
   - **Relational Clues (`rel_clues`):** factual reading volume.
   - **Deduction Depth (`clue_interaction_depth`):** the single cleanest, non-redundant within-size signal (`CV ~20%`, orthogonal to `rel_clues` within a board). If humanized into a relative tag, scope it explicitly to the same `(C x P, open)` configuration using empirical quartiles (for example, on `5x6 open = 0`: `<= 7` short chain, `8` to `10` typical chain, `>= 11` deep chain), never implying a deep `4x5` is "harder" than a `6x8`.
4. **What NOT to show as difficulty:**
   - Do not show `hidden_ratio` (size-inverted and noisy).
   - Do not show both `sweeps` and `clue_interaction_depth` (`0.995` redundant), or `clue_applications` (`sweeps * total_clues`).
5. **Prerequisite before any subjective difficulty labels:** If subjective labels ("Easy / Medium / Hard") are ever desired, collect opt-in player solve-time / hint-usage telemetry (or run structured player tests per ADR 0001 / ADR 0006) to validate whether `clue_interaction_depth` and clue-kind mix predict real human solve time beyond `(C x P, open)`.

---

## 3. `GENERATOR_VERSION` Bump Threshold (Coordinated with #20 and ADR 0008)

### Cost of a `v2 -> v3` Version Bump

Under ADR 0008, every `GENERATOR_VERSION` names one frozen deterministic algorithm, and `Params::decode` / puzzle URLs (`?v=`) reject unknown versions clearly rather than silently generating a different puzzle. Under the initial longevity policy settled in #20 (no support window for superseded generator versions initially, subject to change in the future; released player-data formats remain readable under ADRs 0004 and 0014), every version bump is still a high-leverage commitment:

- **Option 1 (Replace `v2` with `v3`):** Breaks every shared `?v=2&...` link, bookmark, and saved puzzle replay unless migrated or archived.
- **Option 2 (Support both `v2` and `v3`):** Permanently duplicates generator code paths, expands WASM binary size (working against #140), doubles golden-vector matrices across native and `wasm32`, and complicates Kani/fuzz maintenance.

### Quantitative Go / No-Go Criteria for `GENERATOR_VERSION = 3`

A generator change warrants bumping `GENERATOR_VERSION` from `v2` to `v3` **only if it passes all five gates simultaneously** across the 200-seed corpus (`3x4` to `8x8`, `open = 0` and `open = recommended_open_cap`):

1. **Primary player-visible win (at least one):**
   - **Minimality gate:** `>= 10%` mean clue-count reduction on medium-to-large boards (`5x6`, `6x6`, `6x8`, `8x8` at `open = 0`) **without** regressing clue variety (`H >= 0.90`, `B <= 40%`, `N >= 10%`, `col50 <= 1%` at `open = 0`), **OR**
   - **Structural capability gate:** A user-facing game change (e.g., new clue kind, deduction rule set v2, or elimination of a severe player-facing flaw comparable to v1's `72%` `Between` collapse).
2. **Reliability gate:** `200/200` (`100.0%`) success rate at `recommended_open_cap(c, p)` across all board sizes `3x4` to `8x8`, with no loss of `cap+2` headroom relative to `v2`.
3. **Mobile latency gate (aligned with [`docs/research/mobile-responsiveness.md`](./mobile-responsiveness.md)):** Native `8x8 open = 24` p95 stays `<= 2.5 ms` (keeping 4x-CPU mobile WASM p99 well below the `50 ms` target and `100 ms` Web Worker revisit ceiling), limiting overhead to `<= ~2x` `v2` unless paired with a `>= 15%` clue reduction.
4. **Anti-Goodhart balance gate:** All four relational kinds stay balanced at `open = 0` (`V >= 15%`, `N >= 10%`, `D >= 15%`, `B <= 40%`), with no increase in missing-kind puzzles.
5. **Longevity gate (#20):** Under the initial no-support-window policy (ADR 0008), shipping `v3` replaces `v2` cleanly with explicit `?v=2` rejection; if a future public release or #5 verifiable solve records introduce a multi-version support window, re-evaluate dual-generator maintenance cost before bumping.

### Candidate Evaluation Against the `v3` Gate

| Candidate | Clue delta (`5x6..8x8`, `o=0`) | Variety (`H`, `B%`, `col50`) | `open_cap` reliability | Native `8x8 o=24` p95 | Gate verdict |
|---|---:|---|---:|---:|---|
| `v2_shipped` | baseline | `H=0.92-0.94`, `B=28-29%`, `col50=0-1` | 200/200 | 1.34 ms | **Keep as current `v2`** |
| `prune_bal_kind` | `-0.1%` to `-1.4%` | Pass (`H +0.01`, lower `col50`) | 200/200 | 1.18 ms | **NO-GO (fails Gate 1):** ~1% gain is far below 10%. Worth bundling *only* if a future change already triggers `v3`. |
| `w_2_3_2_1` | `+0.5%` to `+1.9%` | Pass (`H=0.94-0.97`, `N=15-17%`) | 200/200 | 1.31 ms | **NO-GO (fails Gate 1):** tiny entropy bump with slightly more clues. |
| `w_1_1_1_1` | `-6.4%` to `-8.5%` | **Fail** (`B=43-46%`, `N=8-9%`, `col50=22-34`) | 200/200 | 1.96 ms | **NO-GO (fails Gates 1 & 4):** Goodhart drift toward `Between`, `+46%` tail latency. |
| `best2_pareto` | `-2.3%` to `-4.0%` (`5x6..6x8`) | Pass (`H=0.93-0.94`, `col50=0`) | 200/200 | `1.21 ms` (`6x8 o=18`, `1.6x`) | **NO-GO (fails Gate 1):** `2%` to `4%` fewer clues is not worth a version bump. |
| `best4_pareto` | `-4.9%` to `-7.3%` | Pass (`H=0.92-0.94`, `col50=0`) | 200/200 | **3.88 ms (`2.9x`)** | **NO-GO today (fails Gates 1 & 3):** best experimental tradeoff, but `-5%` to `-7%` clues does not clear 10% and triples `open_cap` tail latency. |
| `best8_min` | `-7.8%` to `-10.6%` (`5x6..6x8`) | **Fail at `open_cap`** (`B=40-43%`, `col50=35-50`) | 200/200 | `3.69 ms` (`6x8 o=18`, `4.9x`) | **NO-GO (fails Gates 3 & 4):** excessive latency and Goodhart drift at `open_cap`. |
| `v1_flat` / `w_1_1_1_2` | `-12%` to `-19%` | **Severe fail** (`B=58-84%`) | **Fail** (190-199/200) | 3.00-5.37 ms | **REJECTED (fails Gates 2, 3, 4).** |

### Final Decision

**Keep `GENERATOR_VERSION = 2` unchanged.** `v2` is already well-balanced, fast, and 100% reliable at `recommended_open_cap`. None of the explored heuristic variations clear the bar for a `v3` version bump today. Retain `prune_bal_kind` and `best4_pareto` in this research note (and the reproducible `#[ignore]` harness) as vetted building blocks if a future milestone (such as a new clue kind, deduction rule set v2, or a later change to #20's support-window policy) already motivates `GENERATOR_VERSION = 3`.
