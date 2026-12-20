# Logging

The web crate logs with [`tracing`](https://docs.rs/tracing) to the browser
console, through a small subscriber in `crates/web/src/log.rs`. Nothing leaves
the page (ADR 0005).

## Where it logs

Only at the edge. `zebra-core` and `zebra-data` return errors as values and
stay free of logging (a policy test keeps `println!` and the clock out of the
core). `zebra-web` is where an error gets its meaning, so it records an outcome
once, where it handles it:

| Place | Level | Event |
|---|---|---|
| `storage::keep` | warn | progress could not be remembered (the player is not told) |
| `storage::load` | warn | stored data unreadable, or storage refused a read |
| `storage::save`, `erase` | warn / error | storage refused a write or remove; the data could not be serialised (a bug) |
| `app::setup` | warn / error | no puzzle fits the settings; a generated puzzle failed its own check (a bug) |
| `sound::play` | debug | the browser refused a cue |

## Rules

- **Never log what the player typed, chose or saved.** Log the kind of failure
  (`reason = "malformed"`), the storage key and the board settings. A
  `DataError` carries text from the document, so `storage::reason` reduces it to
  a name first.
- **One event per outcome, logged where it is handled**, not where it is
  detected and not again by the caller.
- Fields are key-value (`tracing::warn!(key, error = ?e, "...")`), and the
  message is a plain sentence.

## Levels in the build

`tracing` is built with `release_max_level_warn`, so the shipped wasm contains
warnings and errors only; `debug!` and `trace!` calls are compiled out. Run
`trunk serve` (a debug build) to see them.

Spans are ignored: the page has no work that needs one.
