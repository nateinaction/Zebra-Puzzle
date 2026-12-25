---
status: accepted
---

# Everyone decides what is shared: privacy by default is a design constraint

**Nothing leaves the player's device unless the player chooses to send it.**

Sharing is opt-in, per feature, and the default is the most private choice. Consent is never buried or pre-ticked, consistent with ADR 0003. If a privacy setting is missing or can't be read, the game assumes the most private option.

## Consequences

- **Minimization.** Local storage keeps only what play and the player's own on-device stats review need, and nothing leaves the device. There are no accounts and no personal information by default. Local storage holds settings, adaptive difficulty, enabled tile sets, dismissed tips, statistics preferences, win/loss totals, wrong-move and flawless-win counts (each can be switched off, and all stats cleared on their own without erasing settings), and optional play times including best and lost times (only once the player turns the timer on, never per puzzle, seed, or date), plus unexported local-only setup choices, feedback notes, and current-puzzle reload progress (see `docs/data-format.md` and ADR 0014), and nothing else. Turning a count off stops recording and hides it while keeping past local history until the player clears stats or erases all data. "Erase all my data" removes all of it.
- **Telemetry is opt-in only.** The player can see exactly what would be sent before turning it on. It is aggregate, carries no identifiers, and turning it off stops collection.
- **No third-party requests.** Fonts, scripts and art are self-hosted, with no CDNs or analytics, because third-party loads leak a player's IP address and browsing to others. A strict Content Security Policy enforces this.
- **Encryption in transit.** All network traffic uses TLS, and nothing is sent in plaintext.
- **Encryption of what leaves the device.** Exports, sync and shared records are encrypted with keys the player holds. A file the player saves to their own device is their own copy and is not covered; an optional passphrase for it can come later.
- **Encryption at rest, where it means something.** Local data is encrypted where that protects against a real threat, for example an optional passphrase with non-extractable Web Crypto keys. A key stored beside the data it protects only stops casual copying, so we don't claim more than we deliver.
- **Pseudonymous identity.** No real name, email or other personal detail is required. A player can use separate keys for separate scopes, so one key doesn't link everything they do.
- **Public records are public.** Signed leaderboard records (#5) can't be reliably deleted from a federation. Nothing is published without informed opt-in, and the player is told plainly that publishing is effectively permanent. The default is private.
- **Honest deletion.** "Delete everything" removes all local data, and tells the player what it can't reach, such as copies others already hold.
- **No fingerprinting or cross-site tracking.** The game reads no device details beyond what play needs.
- **Verifiable.** The code is open source, so these claims can be checked.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Nothing leaves the device.** Test. A browser test records every network request in a full play session and fails on anything but same-origin loads of the app. A lint bans network APIs (`fetch`, XHR, WebSocket, beacons) outside one named module, which has no callers in the first release.
- **No third-party requests.** Test. CI asserts a strict Content Security Policy and that no built file references an external origin.
- **Unreadable settings mean the most private choice.** Test. Corrupt or missing settings produce the private defaults.
- **Honest deletion.** Test that "delete everything" empties stored data. Checklist that the screen says what it can't reach.
- **No fingerprinting.** Lint bans reading device details beyond what layout needs. Anything else is Checklist.
- **Verifiable by reading the code.** Holds by being open source, with no separate check.
- **Encryption, pseudonymous identity, opt-in telemetry and public records.** Intent, not applicable yet: nothing in the first release uses them. Real checks are added with the feature.

### Where these checks live

- **Nothing leaves the device, no third-party requests:** the Content Security Policy in `site/index.html` (`default-src 'none'`, `connect-src 'self'`), `e2e/tests/security-offline-a11y.spec.mjs` (records every request in a play session and fails on any policy violation or foreign origin), and `crates/policy/tests/policy.rs` (no network API outside the service worker's cache fallback, and no external origin named in the site files).
- **Unreadable settings mean the private defaults:** `e2e/tests/setup-and-data.spec.mjs` stores corrupt data and checks the defaults and the notice.
- **Honest deletion:** `e2e/tests/setup-and-data.spec.mjs` checks erase empties storage, and the screen says it cannot reach exported files or other copies.
- **No fingerprinting:** `crates/policy/tests/policy.rs` scans `crates/web/src` and `site/` for banned device-fingerprinting APIs (`userAgent`, `hardwareConcurrency`, `deviceMemory`, `colorDepth`, `pixelDepth`, `toDataURL`, WebGL, `getBattery`, `OfflineAudioContext`, `createDynamicsCompressor`, `navigator.plugins`, `navigator.mimeTypes`).

### Not automated yet

- Encryption, pseudonymous identity, telemetry and public records: not applicable in the first release.
