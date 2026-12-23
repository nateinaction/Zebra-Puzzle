---
status: accepted
---

# We port the original's design, never its code or art

**Einstein Puzzle's rules and gameplay are reproduced in our own words and code. Its source code, bitmaps, fonts, and sounds are never reused.**

This project began as a port of the classic Einstein Puzzle (`lksj/einstein-puzzle`). Investigation of upstream (#7) found that its `LICENSE` is plain GPLv2 text, 67 of 68 source files have no license header, its bundled fonts are third-party non-GPL fonts, and its WAV audio files have no provenance. Rather than carry ambiguous IP or mixed-provenance assets, the Rust/WebAssembly rewrite is a clean-room, design-only port: deduction rules are specified by outcomes in our own words (#34), tiles use system emoji and generated shapes (ADR 0013), and sound cues are synthesized via the Web Audio API (#30). The legacy 2011 jQuery prototype and its assets have been removed from the repository tree.

Workspace crates are licensed under `GPL-3.0-or-later`, with a root `LICENSE` file and permissive-only crate dependencies enforced by `deny.toml`.

## Considered Options

- **Keep `GPL-2.0-only` on workspace crates:** `deny.toml` permits `Apache-2.0` dependencies (including `Apache-2.0`-only crates), which the FSF considers incompatible with GPLv2. Moving to `GPL-3.0-or-later` resolves that incompatibility cleanly, and because no upstream GPLv2 code or assets are reused, nothing binds the rewrite to GPLv2-only.
- **Reuse upstream C++ logic, bitmaps, fonts, or WAVs:** faster initially, but introduces unclear provenance and license risk, and forces shipping static media assets.

## Consequences

- No file, algorithm copy, image, font, or audio sample from `lksj/einstein-puzzle` may be copied into this repository.
- Workspace manifests (`Cargo.toml`), `deny.toml` comments, `README.md`, and the root `LICENSE` file align on `GPL-3.0-or-later` (follow-up implementation work updates `Cargo.toml`, `deny.toml`, and adds `LICENSE`).
- All runtime dependencies stay on the permissive allowlist in `deny.toml`.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Dependency licenses stay permissive and compatible.** Lint. `cargo deny check licenses bans sources` runs on every pull request in CI.
- **No copied upstream code or assets.** Checklist in pull request review.
