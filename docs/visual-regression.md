# Visual regression

`e2e/visual.mjs` loads the built site in Chromium at fixed settings, takes
full-page screenshots, and compares them with the images committed in
`e2e/visual/baseline/<platform>/`. It covers a phone upright and on its side, a desktop width,
light and dark, a 6x6 board, an open tile popover, an open clue popup, a lit and a
crossed-out clue, the hamburger menu, the settings page, the stats page, the words view, and the optional
timer.
A run fails when dimensions change, more than 0.1% of a shot's pixels differ,
or a baseline is missing. The design reference is the phone-layout prototype
(v5, on branch `prototype/phone-layout`).

## Run it

```sh
nix build .#site
cd e2e && npm ci
npm run visual             # compare
npm run visual:update      # write baselines for this platform
```

Actual images, diffs, failing baselines, and `report.json` land in
`e2e/visual/out/` (ignored by git). Open the `.diff.png` next to a failing shot
to see what moved. Even when dimensions change, `visual.mjs` pads both images
and writes a `.diff.png`.

## Changing the look on purpose

Rebuild, run `npm run visual:update`, **look at every changed image**, and
commit the new local baselines in the same change as the CSS or markup. Push
your branch and let CI run on Linux.

## Baselines are per platform

Text and emoji are drawn by the operating system's fonts, so a Mac and a Linux
runner never match pixel for pixel. Local runs on macOS use `baseline/darwin`;
CI uses `baseline/linux`.

On pull requests, CI posts a sticky comment with inline Baseline, Actual, and
Diff images for every failing or changed Linux shot (hosted on the rolling
`ci-assets` prerelease and cleaned up automatically when the PR closes).

To update the Linux baselines after reviewing the PR comment:

- Comment `/update-baselines` on the PR, and the `update-baselines` workflow
  commits the CI-generated `e2e/visual/baseline/linux/*.png` files onto your PR
  branch.
- Or download the `visual-linux` artifact from the CI run (`gh run download
  <run-id> -n visual-linux`), inspect the images, and commit the scenario PNG
  files listed in `report.json` into `e2e/visual/baseline/linux/`.
