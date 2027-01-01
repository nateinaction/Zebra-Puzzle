---
status: accepted
---

# Player data is strict per-section JSON; live progress is an ephemeral replay log

**Durable player data is one JSON document with per-section version numbers, strict all-or-nothing validation, and replace-not-merge import. In-progress puzzle state is kept separate as an unexported replay log.**

Everything durable about a player (`settings`, `tile_sets`, `totals`, `tips`, and optional `times`, `details` and `stats`) lives in a single JSON shape documented in `docs/data-format.md` and parsed by `crates/data`. Each section carries its own `version` so one section can evolve without bumping the others. Import treats files as untrusted input: unknown fields, unknown versions, non-canonical keys, or out-of-range values reject the entire file without changing stored data. Ticked sections replace current values rather than merging totals (merging would invent counts).

Reload-survival progress (`zebra.marks`, `zebra.moves`, `zebra.trial`, `zebra.time`) is stored in separate `localStorage` keys outside the export format. On reload, `zebra.moves` is replayed step by step through `zebra-core`; any invalid or mismatched move drops the progress cleanly and starts the puzzle fresh (#23, PRs #68, #98, #106, #122). If `zebra.trial` is present on an in-progress puzzle, it replays on top of a Try-a-path checkpoint; an invalid trial drops only `zebra.trial` while keeping committed progress.

## Considered Options

- **Compact binary formats (CBOR, MessagePack, postcard, bincode):** player data is only a few kilobytes, so binary size saves nothing while hurting human readability, browser-native parsing, and third-party portability (ADR 0004). Rust-specific formats are also fragile across long-lived versions.
- **Lenient forward-compatible parsing (ignoring unknown fields):** risks silently dropping player data or masking corruption on untrusted imports. Strict rejection fails closed instead (with the known trade-off that enabling a newer optional section like `times` makes an export unreadable by an older build).
- **Serialize live board state inside the player export:** bloats exports with ephemeral state, couples exports to internal `Play` representation, and encourages storing past puzzle seeds (which ADR 0005 minimizes).

## Consequences

- **Golden export immutability:** every released format version gets a checked-in export in `crates/data/tests/golden/` that is never edited and must always import into future versions.
- **Older builds reject newer sections:** introducing an optional section (such as `times`) is backwards compatible for old exports, but exports containing the new section are refused by older builds.
- **Retiring a section takes two releases:** a build that no longer needs a required section reads past it and keeps writing it empty, so an older build still open in another tab, or restored by a rollback, can read the player's data. `difficulty` is the first section retired this way.
- **Complete local erasure:** "Erase all my data" clears durable player data, ephemeral progress keys, setup choices, and feedback notes together (ADR 0005).

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Strict parsing, canonical keys, and all-or-nothing import.** Test plus Fuzz. `crates/data` unit tests, `fuzz/fuzz_targets/data_from_json.rs`, and `e2e/tests/setup-and-data.spec.mjs`.
- **Old exports remain readable.** Test. `crates/data/tests/golden.rs` imports every file in `crates/data/tests/golden/`.
- **Corrupt progress logs recover safely.** Test. `crates/web` and `e2e/tests/gameplay.spec.mjs` verify invalid replay logs drop cleanly without crashing or double-counting totals.
