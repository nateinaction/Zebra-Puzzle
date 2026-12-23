# Hosting

The game is a static site: `nix build .#site` produces a directory of files
(`index.html`, `start.js`, `sw.js`, the stylesheet, the wasm and its glue, and a
`_headers` file). Nothing runs on a server.

## Requirements

- Static files only; no server code, no analytics, and as little logging as the
  host allows.
- Nothing leaves the page except requests to the site's own files. The page
  enforces this with a Content Security Policy (`default-src 'none'`, scripts,
  styles, fonts of the site's own origin only, `connect-src 'self'`). A test
  loads the real build, plays, and fails on any policy violation or foreign
  request.
- Works offline after one visit, through a versioned service worker. The version
  is a hash of the built files, so a new build replaces the old cache.
- The build is reproducible. CI builds twice (`nix build --rebuild`) and fails if
  the bytes differ.

## Host: GitHub Pages

The `deploy` job in `.github/workflows/ci.yml` publishes the verified site
archive to GitHub Pages after every CI check passes on `master` (and
`.github/workflows/deploy.yml` lets you trigger a manual build and deploy by
hand). Pages must be set to the "GitHub Actions" source for the repository. The
site lives under the repository's sub-path, so every URL in it is relative
(`./sw.js`, `./zebra-web.js`, ...); keep it that way. Any other static host
fits too. GitHub Pages cannot set response headers, so the policy is also
carried in a `<meta>` tag; hosts that read the `_headers` file (Cloudflare Pages,
Netlify) also get it as real headers, with `frame-ancestors` and the other
headers a meta tag cannot set.

## Size budget

`size-budget.txt` holds the maximum gzip size of each built file. It was set from
the first measurement of the finished game plus about 10%. CI prints the sizes
(`scripts/size-report.sh`) and fails when a file goes over. Raise a number only in
a change that says why.
