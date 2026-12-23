---
status: accepted
---

# Front-ends are replaceable: the rules live in a pure core

**The game's rules live in a pure core behind a typed interface, and a front-end contains no puzzle logic.**

The core takes an `Action` and returns the new state and an `Outcome`, and a separate pure function turns state into a semantic `View` for rendering. The browser is the only shipped front-end. A terminal harness proves the boundary in CI. Small devices are not a goal.

## Why

The boundary keeps rules out of the UI framework, makes non-visual play (ADR 0001) a matter of rendering the same `View` differently, keeps a required server out of the design (ADR 0004), and keeps the core usable by the leaderboard exploration's verifier (#5).

## Alternatives

- Browser-only, with rules inside UI components: faster to start, but the rules become untestable without a browser and hard to move.
- A `no_std` core for microcontrollers: not a goal, and deferred at a low retrofit cost because generation already bans floats, clocks and unordered iteration.

## Consequences

- A terminal harness crate runs in CI.
- The web UI renders only from `View`.
- Failure settings (`crates/core/src/play.rs`) and undo/redo/forced-move cascading (`crates/core/src/session.rs`) live in the pure core so both `zebra-web` and `zebra-terminal` share them; totals, sound, storage and DOM rendering live in the thin game layer above the core.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **The boundary is real.** Test. The terminal harness plays a puzzle through the interface only.
- **The core stays pure.** Lint. A dependency check shows the core crate depends on nothing web-related, and a lint bans I/O, clocks and floats in it.
- **Framework code holds no puzzle logic.** Checklist in pull request review. It can't be reliably automated.

### Where these checks live

- **The boundary is real:** `crates/terminal/tests/play.rs`.
- **The core stays pure:** `crates/core` has no web dependency and `crates/policy/tests/policy.rs` fails if it names I/O, clocks, environment or printing; floats are denied by the workspace lint.
- **No puzzle logic in the front end:** `crates/policy/tests/policy.rs` fails if the web crate computes clue geometry or runs a solver. The rest is the pull request review ("Front end" in the template).
