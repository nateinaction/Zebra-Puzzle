# Zebra Puzzle

A logic-deduction game (also known as Einstein's Puzzle) built in Rust and
compiled to WebAssembly. Players use clues (near, directional, between,
vertical, either, and open) to deduce which tile belongs in every cell of a board.

## Design Principles

The game is built around a set of architecture decision records in
[`docs/adr/`](docs/adr/), anchored by seven design constraints:

- **Fair puzzles and versioned determinism** ([ADR 0006](docs/adr/0006-fair-puzzles-are-a-design-constraint.md), [ADR 0008](docs/adr/0008-deterministic-versioned-puzzle-identity.md)):
  deterministic seeded generation backed by an independent solver and a fixed
  deduction rule set. Every generated puzzle has exactly one solution, is
  solvable without guessing, and contains no redundant clues.
- **Accessible by design** ([ADR 0001](docs/adr/0001-accessibility-is-a-design-constraint.md)):
  every state uses at least two channels (shape and name alongside color,
  visual plus text plus optional synthesized sound). Full keyboard navigation,
  screen-reader announcements, light and dark themes, and no flashing or forced
  motion.
- **Built-in comprehension and six languages** ([ADR 0002](docs/adr/0002-comprehension-is-a-design-constraint.md), [ADR 0009](docs/adr/0009-non-spoiling-feedback.md), [ADR 0012](docs/adr/0012-compiled-in-fluent-localization.md)):
  contextual help, non-spoiling wrong-guess feedback, and compiled-in Fluent
  translations in English, Spanish, French, German, Portuguese, and Russian.
- **Calm and opt-in** ([ADR 0003](docs/adr/0003-opt-in-engagement-is-a-design-constraint.md)):
  starts in zen mode with no timer, score, or streaks. The timer is off until
  the player turns it on.
- **Offline, private, and portable** ([ADR 0004](docs/adr/0004-custody-and-portability-are-design-constraints.md), [ADR 0005](docs/adr/0005-privacy-by-default-is-a-design-constraint.md), [ADR 0014](docs/adr/0014-strict-versioned-player-data.md)):
  static files only, strict Content Security Policy (`default-src 'none'`), no
  third-party requests or analytics, offline service worker, and strict
  per-section JSON export and import for player data.
- **Replaceable front ends** ([ADR 0007](docs/adr/0007-front-ends-are-replaceable.md), [ADR 0011](docs/adr/0011-leptos-over-real-dom-in-wasm.md), [ADR 0013](docs/adr/0013-closed-data-only-tile-art.md)):
  all puzzle rules live in a pure Rust core (`zebra-core`) behind a typed
  `Action` / `View` boundary, with closed data-only tile art and a Leptos
  WebAssembly front end over real DOM.

## Browser Support

The web front end needs Chrome or Edge 123+, Firefox 120+, or Safari 17.5+
(iOS and iPadOS 17.5+). Every theme color in `crates/web/style.css` uses CSS
`light-dark()`, with no fallback: older browsers lose the colors, which makes
colored shapes impossible to tell apart.

## Workspace Layout

| Path | Role |
|---|---|
| `crates/core` | Pure Rust puzzle generator, deduction rule set, independent solver, play state, and built-in tile sets (`zebra-core`). |
| `crates/text` | Fluent localization bundles (`en`, `es`, `fr`, `de`, `pt`, `ru`) and clue wording (`zebra-text`). |
| `crates/data` | Versioned player data serialization and strict all-or-nothing import/export (`zebra-data`). |
| `crates/web` | Leptos client-side WebAssembly front end (`zebra-web`). |
| `crates/terminal` | Text-only CLI harness that plays puzzles through the core boundary (`zebra-terminal`). |
| `crates/policy` | Automated tests enforcing ADR constraints across the repository (`zebra-policy`). |
| `site/` | Static shell (`index.html`, `start.js`, `sw.js`, `_headers`) packaged with the compiled WebAssembly. |
| `e2e/` | Playwright end-to-end, accessibility (axe WCAG 2.2), CSP, offline, and visual regression checks. |

## Development

The development environment is defined in `flake.nix` with the pinned Rust
toolchain in `rust-toolchain.toml`:

```sh
# Enter the dev shell (or run `direnv allow` to load it and install git hooks)
nix develop

# Run a live dev server for the web front end
trunk serve crates/web/index.html

# Build the reproducible static site (outputs to ./result)
nix build .#site

# Serve the built static site locally
python3 -m http.server 8765 --bind 127.0.0.1 --directory result

# Play a puzzle in the terminal (<categories> <positions> <open> <warning|loss|quiet> <seed>)
cargo run -p zebra-terminal -- 4 5 2 warning 1
```

## Checks and Tests

```sh
# Formatting, lints, and native tests
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# WebAssembly checks and tests
cargo clippy -p zebra-core -p zebra-text -p zebra-data --target wasm32-unknown-unknown -- -D warnings
cargo test -p zebra-core -p zebra-text -p zebra-data --target wasm32-unknown-unknown

# Repository lint and format hooks (typos, nixfmt, statix, deadnix, shellcheck, actionlint, rustfmt)
nix flake check

# Dependency licenses, advisories, and bans
cargo deny check

# Browser and visual regression checks against ./result
cd e2e && npm ci
npm test
npm run visual
```

## Documentation

- [`GLOSSARY.md`](GLOSSARY.md): shared domain terminology.
- [`docs/adr/`](docs/adr/): architecture decision records and how each constraint is checked.
- [`docs/hosting.md`](docs/hosting.md): static site build, CSP, offline caching, and size budget.
- [`docs/data-format.md`](docs/data-format.md): versioned player data JSON format and storage rules.
- [`docs/hooks.md`](docs/hooks.md): pre-commit and CI lint hooks.
- [`docs/benchmarks.md`](docs/benchmarks.md): Criterion microbenchmarks.
- [`docs/visual-regression.md`](docs/visual-regression.md): cross-platform screenshot baselines.
- [`docs/release-checklist.md`](docs/release-checklist.md): automated and manual release gate.

## History and License

Zebra Puzzle began in 2011 as an HTML and jQuery web prototype (preserved in
git history) before being rebuilt in Rust and WebAssembly.

Licensed under `GPL-3.0-or-later` (see [`LICENSE`](LICENSE) and [`Cargo.toml`](Cargo.toml)).
