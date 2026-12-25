# CI diagnostics and visual baselines

CI runs all Rust (`clippy`, `rustdoc`, `cargo-machete`, native `nextest` and `wasm-bindgen-test`, `crates/policy` ADR tests, benches), `hooks`, `deny`, `fuzz`, `reproducible`, size-budget, advisory `mutants-diff`, browser E2E, mobile Lighthouse audits, and Linux visual regression checks without short-circuiting, then posts one sticky PR comment (`<!-- zebra-ci-report -->`) and uploads structured artifacts. Docs-only PRs (files under `docs/` or `*.md` other than `GLOSSARY.md`) skip the heavy build/test/browser jobs and still run `hooks` (lint, format, `zizmor`, and commit-range `gitleaks`). Pull request titles are checked by `pr-title.yml` (`cog verify`), and pushes to `main` cut semantic releases via `semantic-release` with the reproducible `zebra-site.tar.gz` archive attached.

Nightly CI (`.github/workflows/nightly.yml`) runs heavier verification outside the PR critical path: the exact-minimum oracle, Kani formal proofs, dependency advisories, a 10-minute fuzz run, full mutation testing, and test coverage. The `mutants` job fails when the share of mutants the tests catch drops below `MIN_CATCH_RATE` in that workflow, not on every missed mutant; its `mutants-report` artifact lists the missed ones.

## Single-command local verification

Run `scripts/check.sh` inside the dev shell to match CI checks 1:1:

```sh
scripts/check.sh --fast    # format, clippy, rustdoc, machete, native nextest, policy ADR tests
scripts/check.sh --wasm    # wasm32 compile + wasm-bindgen-test
scripts/check.sh --site    # nix build .#site, size budget, Playwright E2E, visual regression, mobile Lighthouse
scripts/check.sh --all     # --fast + --wasm + --site
scripts/check.sh --ci      # full CI parity (adds hooks, deny, fuzz, reproducible checks)
```

## Fast dev-build Playwright loop

For rapid frontend iteration without waiting on `nix build .#site`, run Playwright directly against a dev build (`npm run test:dev` auto-starts and stops `trunk serve`):

```sh
cd e2e && npm ci
npm run test:dev -- clues          # run a single spec against trunk serve
```

To test the production Nix bundle locally (same assets as CI):

```sh
nix build .#site
cd e2e && npm ci
npm test                           # all specs in parallel (serves ../result automatically)
npx playwright test clues          # run a single spec file against ../result
npm run visual                     # compare against e2e/visual/baseline/<platform>/
npm run visual:update              # write baselines for this platform
```

Set `BASE_URL=http://127.0.0.1:8080` to point Playwright Test at an already-running server instead of `../result`.

## Reading CI failures on a PR

1. Read the sticky PR comment first:
   ```sh
   gh pr view <number> --comments
   ```
   The sticky comment and unified `ci-report.json` bundle include:
   - **Job statuses:** `hooks`, `deny`, `fuzz`, `reproducible`, advisory `mutants-diff`, Rust/policy, browser E2E, visual regression, and site size budget.
   - **Rust and policy checks:** full Rust diagnostics across `clippy`, `rustdoc`, `cargo-machete`, compile errors, `nextest`, `wasm-bindgen-test`, and `crates/policy` ADR tests (glossary terms, view hard-coded text, Fluent message key existence, ADR 0005 network and fingerprinting bans, reduced-motion CSS, core purity).
   - **Browser E2E failures:** failing test error, console errors, ARIA snapshot, failure screenshot, `localStorage` snapshot, `domState`, and exact single-test repro commands.
   - **Visual regression:** inline Baseline / Actual / Diff table, pixel diff counts and `diffBBox` bounds, and layout overflow metrics.
   - **Site size and `twiggy` attribution:** raw and gzip bytes against `size-budget.txt`, gzip deltas against the latest `main` baseline (`baseline-size-report.json` on the `ci-assets` prerelease), and a collapsible `twiggy` top-10 breakdown (plus `twiggy diff` when `baseline-zebra-web-pre-opt.wasm.gz` is present) whenever `zebra-web_bg.wasm` grows by more than 2048 B gzip (`TWIGGY_DELTA_THRESHOLD`). Because `wasm-opt -Oz` strips the `name` section from `result/zebra-web_bg.wasm`, `flake.nix` exposes a secondary `site.profile` output containing the pre-`wasm-opt` `zebra-web.wasm` with Rust symbol names without affecting the shipped `$out` bytes.
   - **Compact Agent JSON digest** embedded at the bottom of the comment.
2. For the full un-truncated structured report across every job, download the unified JSON bundle:
   ```sh
   gh run download <run-id> -n ci-diagnostics -D /tmp/ci-diagnostics
   ```
   Read `/tmp/ci-diagnostics/ci-report.json`.
3. To inspect failing screenshots, visual diffs, or Playwright traces directly:
   ```sh
   gh run download <run-id> -n visual-linux -D /tmp/visual-linux
   gh run download <run-id> -n e2e-artifacts -D /tmp/e2e-artifacts
   ```

## Updating Linux visual baselines

After reviewing the inline Baseline / Actual / Diff table (and `diffBBox` / layout overflow metrics) on the PR:

- **PR comment (recommended):**
  - Comment `/update-baselines` on the PR to accept all changed Linux baselines from the PR head commit's completed CI run.
  - Comment `/update-baselines <scenario>...` (space-separated scenario names) to selectively update only specific scenarios.
- **Manual workflow dispatch:**
  ```sh
  gh workflow run update-baselines.yml -f pr_number=<N>
  gh workflow run update-baselines.yml -f pr_number=<N> -f scenarios="scenario-a scenario-b"
  ```
- **Re-triggering CI after baseline push:** `update-baselines.yml` pushes with `CI_BOT_TOKEN` if configured; when falling back to the default `GITHUB_TOKEN`, GitHub does not automatically trigger CI on the bot's commit, so push a follow-up commit or close and reopen the PR to re-run CI.
- **Locally:** download `visual-linux`, inspect the changed PNG files, copy the scenario `.png` files listed in `report.json` into `e2e/visual/baseline/linux/`, and commit.
