---
status: accepted
---

# Everyone owns their data: custody and portability are design constraints

**No single party, including us, is the only place a player's data lives, and a player can always take it elsewhere.**

A player's browser storage can be cleared, a device can be lost, and a server can shut down or change its terms. If any one of those is the only home of a player's data, the player depends on it. We design so that no single browser, device, server or company, including the developer, is the sole holder or gatekeeper of a player's data. The test: if our servers disappeared tomorrow, the player could carry on with what they already have.

## Consequences

- **The game works with no service.** It is fully playable without an account or any server, with data held on the player's own device.
- **Open, documented format.** Anything the game can export it can also import, in a format other software could read.
- **Sync is the player's choice.** If the game ever syncs, it uses endpoints the player picks, can replace and can self-host. No sync service is required.
- **Servers hold nothing the player can't take.** Any server we run stores nothing the player couldn't move elsewhere (see #5, where federation and player-held keys mean no central authority).
- **Loss is recoverable only with a copy.** Clearing browser storage doesn't have to mean losing everything if the player has exported. The game makes exporting easy and mentions it at sensible points, without nagging (ADR 0003). Data protected by a player-held key (ADR 0005) can't be recovered without that key, because we hold no spare. The game says so plainly when the player sets it up.
- **Versioned formats.** Stored data and exports carry an explicit format version, so released player-data exports stay readable (ADR 0014, checked by `crates/data/tests/golden.rs`). Puzzles are versioned by their generator version (#5, ADR 0008), with an initial support window of none for superseded generator versions (subject to change in the future; #20).
- **Identity belongs to the player.** Keys and any future identity are created and held by the player. Backup and recovery for players who don't want to manage keys is an open question for #5.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Works with no service.** Test. A browser test blocks all network access after load, then plays a puzzle and exports.
- **Anything exported can be imported.** Test. A round trip, and a test that wipes storage and imports the export.
- **Old data stays readable.** Test. Golden export files for every released format version must still import.
- **Open, documented format.** Test plus Checklist. The format is documented in the repository, and a test validates the golden files against its schema.
- **Sync is the player's choice, servers hold nothing the player can't take, identity belongs to the player.** Intent, not applicable yet: the first release has no server, sync or keys. Real checks are added when one exists.

### Where these checks live

- **Works with no service:** `e2e/tests/security-offline-a11y.spec.mjs` loads the built site, switches the network off, and plays and exports.
- **Export round trip and import after a wipe:** `e2e/tests/setup-and-data.spec.mjs` (export, erase, import) and `crates/data` unit tests.
- **Old data stays readable:** `crates/data/tests/golden.rs` imports every file in `crates/data/tests/golden/`. Add a file for each released format version and never edit one.
- **Open, documented format:** `docs/data-format.md` and `docs/data-format.schema.json` (JSON Schema Draft 2020-12). `crates/data/tests/golden.rs` validates every golden file and fresh export against the schema during `cargo test`, and the strict importer tests cover each cross-field rule.

### Not automated yet

- Sync, servers and identity: not applicable in the first release.
