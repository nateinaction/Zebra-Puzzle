# Visual regression

`e2e/visual.mjs` loads the built site in Chromium at fixed settings, takes
full-page screenshots, and compares them with the images committed in
`e2e/visual/baseline/<platform>/`. It covers a phone and a desktop width, light
and dark, a 6x6 board, an open tile popover, an open clue popup, a lit and a crossed-out clue, the hamburger menu, the settings page, and the words view.
A run fails when more than 0.1% of a shot's pixels differ, or a baseline is
missing. The design reference is the phone-layout prototype (v5, on branch
`prototype/phone-layout`).

## Run it

```sh
nix build .#site
cd e2e && npm ci
node visual.mjs             # compare
UPDATE=1 node visual.mjs    # write baselines for this platform
```

Actual images and diffs land in `e2e/visual/out/` (ignored by git). Open the
`.diff.png` next to a failing shot to see what moved.

## Changing the look on purpose

Rebuild, run with `UPDATE=1`, **look at every changed image**, and commit the new
baselines in the same change as the CSS or markup. A reviewer reads the image
diff in the pull request.

## Baselines are per platform

Text and emoji are drawn by the operating system's fonts, so a Mac and a Linux
runner never match pixel for pixel. Local runs use `baseline/darwin`; CI uses
`baseline/linux`. To make or refresh the Linux set, take the `visual-linux`
artifact from a CI run, look at the images, and commit them as
`e2e/visual/baseline/linux/`. Until that directory exists the CI step fails with
"no baseline", on purpose: nothing passes without a reference image.
