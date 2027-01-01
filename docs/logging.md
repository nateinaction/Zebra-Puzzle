# Logging

The web crate logs with [`tracing`](https://docs.rs/tracing) to the browser
console, through a small subscriber in `crates/web/src/log.rs`. Nothing leaves
the page (ADR 0005).

The subscriber also keeps the last 50 sanitized `WARN` and `ERROR` events in a
bounded in-memory ring buffer (`RING_CAPACITY = 50`). `INFO`, `DEBUG`, and
`TRACE` events are excluded. Players can inspect this buffer only through an
explicit, collapsed-by-default diagnostic summary inside the Feedback dialog.

## Where it logs

Only at the edge. `zebra-core` and `zebra-data` return errors as values and
stay free of logging (a policy test keeps `println!` and the clock out of the
core). `zebra-web` is where an error gets its meaning, so it records an outcome
once, where it handles it:

| Module | Levels | What it logs |
|---|---|---|
| `zebra_web::storage` | warn / error | storage read/write/remove/clear refusals, unreadable `zebra.player` (via `reason`), malformed `zebra.moves` / `zebra.marks` / `zebra.trial` / `zebra.time` / `zebra.setup`, serialization failure (via `reason`) |
| `zebra_web::data_panel` | error | export serialization failure (via `storage::reason`) |
| `zebra_web::session` | warn / error | unreplayable saved progress or saved trial cleared in `load_or_fresh`; stat and play-time recording `DataError` (via `storage::reason`) |
| `zebra_web::setup_screen` | warn / error | `random_seed` failure, puzzle generation failures (`NoPuzzleFound` warn, `Unverified` error), history/navigation failures |
| `zebra_web::app` | warn / error | URL puzzle generation failures (`NoPuzzleFound` warn, `Unverified` error), history reset and `popstate` listener failures, clue index overflow |
| `zebra_web::theme` | warn | theme, lang, and theme-color attribute writes |
| `zebra_web::toolbar` | warn | path read and new-puzzle navigation failures |
| `zebra_web::clue_dock` | warn | clue DOM flag attribute failures |
| `zebra_web::dom` | warn | media query listener, focus move, and popover placement/shift failures |
| `zebra_web::timer` | warn | tab visibility listener attach/remove and interval start failures |
| `zebra_web::i18n` | error | clue wording and message formatting failures (message id only, never arguments) |
| `zebra_web::sound` | debug | Web Audio context, resume, and scheduling refusals |
| `zebra_web::log` | debug | duplicate subscriber initialization |

The plain JavaScript boot and service-worker scripts (`site/start.js` and
`site/sw.js`) log directly to `console`:

| Script | Levels | What it logs |
|---|---|---|
| `site/start.js` | error / warn | WASM boot failure (`error`); `localStorage` theme read/parse failure and service-worker registration failure (`warn`, error name only) |
| `site/sw.js` | warn / debug | 5xx fallback and cache lookup/write failures (`warn`, status or error name only); network timeout/offline fallback (`debug`, error name only) |

## Rules

- **Never log what the player typed, chose, saved, or the puzzle seed.** Log
  the kind of failure (`reason = "malformed"`), the storage key, and the board
  settings. Never log raw `localStorage` strings, `puzzle_id` (which embeds the
  seed), or full request URLs (which carry query parameters). A `DataError`
  carries text from the document, so `storage::reason` reduces it to a static
  name at every call site (`storage.rs`, `data_panel.rs`, `session.rs`).
- **In JavaScript, log `error?.name ?? 'Error'` rather than raw parse errors.**
  `JSON.parse` error messages can quote fragments of stored player data.
- **One event per outcome, logged where it is handled**, not where it is
  detected and not again by the caller.
- Fields are key-value (`tracing::warn!(key, error = ?e, "...")`), and the
  message is a plain sentence. The subscriber implements `Visit::record_str` so
  string fields print without escaped quotes.

## In-memory ring buffer and opt-in diagnostic summary

`crates/web/src/log.rs` stores at most `RING_CAPACITY` (50) structured
`LogEntry` items (`level`, `target`, `message`, sanitized `fields`) in memory.
When the buffer is full, the oldest entry is evicted. Nothing in the ring
buffer is written to `localStorage` or sent over the network.

As defense in depth alongside call-site hygiene, `sanitize_entry` enforces:

- **Level filter:** only `WARN` and `ERROR` are stored.
- **Sensitive field redaction:** fields named `seed`, `puzzle_id`, `puzzle`,
  `notes`, `feedback`, `text`, `raw`, `data`, `json`, `url`, `query`, `search`,
  `path`, `href`, `value`, `input`, `payload`, or `entry` are replaced with
  `[redacted]`.
- **Pattern redaction:** values or messages containing `seed=`, `puzzle_id=`,
  `://`, or 16+ contiguous ASCII hex characters are replaced with `[redacted]`.
- **Resource bounds:** control characters become spaces, each entry keeps at
  most 16 fields, target/message/field-name/field-value lengths are capped.

The Feedback dialog (`crates/web/src/feedback.rs`) offers a collapsed
"Diagnostic summary" disclosure showing the exact plain-text summary before the
player chooses to copy it or download it as `zebra-puzzle-diagnostics.txt` via
a `data:text/plain` link. The summary includes:

- App version (`CARGO_PKG_VERSION`) and generator version (`GENERATOR_VERSION`),
  with no device-fingerprinting attributes.
- Active board settings (`categories`, `positions`, `open`, `failure`). The
  puzzle seed is omitted unless the player explicitly checks "Include puzzle
  seed (off by default)", which resets to unchecked whenever the dialog closes.
- The recent sanitized `WARN`/`ERROR` ring-buffer entries (or a note when none
  were recorded in this session).

## Levels in the build

`tracing` is built with `release_max_level_warn`, so the shipped wasm contains
warnings and errors only; `debug!` and `trace!` calls are compiled out. Run
`trunk serve` (a debug build) to see them.

Spans are ignored: the page has no work that needs one.
