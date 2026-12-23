---
status: accepted
---

# Everyone has agency over their attention: opt-in engagement is a design constraint

**Nothing that can make the game compulsive is on until the player turns it on.**

The game starts in a calm, offline zen mode: no timer, no score, no streaks, and only a win or a loss. Anything that can make the game compulsive (streaks above all, but also notifications, daily-return pressure and social comparison) is off by default, and the player chooses to turn each feature on. Turning a feature off means the game doesn't compute or show it. It is not merely hidden. We chose this because a puzzle game can respect a player's attention, and because opt-in is far easier to keep than opt-out is to retrofit.

Features like leaderboards (see #5) are built as derived views over facts, never as part of the puzzle or its records, so they can be added later without changing the default experience.

Two non-compulsive helpers are on by default and stay consistent with this rule: short synthesized confirmation sounds (#30), which reinforce visual and text feedback for accessibility (ADR 0001) and can be switched off at any time; and the adaptive starting open-clue count (#12), which only moves the free-play default (never rewards, ranks, or recommends a climb) and can be changed or frozen by hand.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Everything engagement-related is off by default.** Test. The game layer keeps a registry of engagement features (timer, score, streak, notification and so on), and a test asserts every entry is off in the default settings. A lint fails if a new engagement setting isn't in the registry. The timer is the first entry.
- **Off means not computed.** Test. A play-through with default settings asserts that `View` and the exported player data hold no timer, score or streak.
- **Features are derived views over facts, not part of puzzle records.** Checklist.
- **The game feels calm.** Intent.

### Where these checks live

- **The registry:** `ENGAGEMENT` in `crates/data/src/lib.rs`. A test beside it asserts every entry is off in the default data. `crates/policy/tests/policy.rs` fails if the player data mention a timer, score, streak, notification, leaderboard, reminder or daily feature that is not registered, or if the core mentions any at all.
- **Off means not computed:** the same data test asserts that with the timer off no time is recorded or written out, and `e2e/tests/gameplay.spec.mjs` checks that a default play-through shows and stores none.

### Not automated yet

- That the game feels calm (Intent).
