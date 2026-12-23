# CI diagnostics and visual baselines

CI runs all Rust, policy, size-budget, browser E2E, and Linux visual regression checks without short-circuiting, then posts one sticky PR comment (`<!-- zebra-ci-report -->`) and uploads structured artifacts.

## Reading CI failures on a PR

1. Read the sticky PR comment first (visual diff tables, E2E failures, Rust/policy diagnostics, size table, and a compact JSON digest):
   ```sh
   gh pr view <number> --comments
   ```
2. For full structured output across every job (full clippy diagnostics, test outputs, ARIA snapshots, console errors, and visual metrics), download the unified JSON bundle:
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

After reviewing the inline Baseline / Actual / Diff table on the PR:

- **On GitHub (recommended):** comment `/update-baselines` on the PR. The `update-baselines` workflow downloads the `visual-linux` artifact for the PR's head commit and commits the updated `e2e/visual/baseline/linux/*.png` files onto the PR branch.
- **Locally:** download `visual-linux`, inspect the changed PNG files, copy the scenario `.png` files listed in `report.json` into `e2e/visual/baseline/linux/`, and commit.

## Running browser and visual checks locally

Build the site once, then run Playwright Test or visual regression from `e2e/`:

```sh
nix build .#site
cd e2e && npm ci
npm test                           # all specs in parallel (serves ../result automatically)
npx playwright test clues          # run a single spec file
npm run visual                     # compare against e2e/visual/baseline/<platform>/
npm run visual:update              # write baselines for this platform
```

Set `BASE_URL=http://127.0.0.1:8080` to run Playwright Test against `trunk serve` instead of `../result`.
