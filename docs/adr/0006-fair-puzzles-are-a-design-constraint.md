---
status: accepted
---

# Everyone gets a fair puzzle: solvability by deduction is a design constraint

**Every puzzle has exactly one solution and can be solved by deduction, never by guessing.**

This is a logic game. A puzzle that has two solutions, or that can only be finished by guessing, is a defect and not a hard puzzle. Difficulty comes from how much deduction a puzzle needs, never from missing information. The generator never shows a player a puzzle it hasn't verified.

## Consequences

- **Unique solution.** Each puzzle is checked by a solver that is independent of the generator, as in #4.
- **Deducible.** A player can reach the solution by logical steps from the clues alone. "Deducible" means solvable by the deduction rule set: local constraint propagation (clue consistency, naked singles, hidden singles) plus, from `GENERATOR_VERSION = 3` onward (#163), 1-ply bounded `Either` branch refutation (testing each branch of a live `Either` clue for at most 6 propagation sweeps and committing the other branch when one contradicts), with no guessing or arbitrary backtracking.
- **Fail closed.** If generation can't produce a verified puzzle for the chosen settings, for example a restricted clue type leaves no unique puzzle, the generator returns a failure and the game says so. It never ships an unverified puzzle.
- **Honest difficulty.** A puzzle's difficulty label describes the puzzle, so it can't be overclaimed (#5).
- **Clues are never contradictory or redundant by accident.** The generator guarantees the fewest clues necessary (#4), so every clue the player sees is needed. "Needed" means technically necessary: no clue can be removed without breaking deduction. The generator guarantees that. It does not guarantee the true minimum, which is practical to prove only on small boards, so how close we get is measured and reported.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Exactly one solution.** Test. An independent brute-force solver confirms it for generated puzzles.
- **Solvable by deduction.** Test. The deduction rule set (local propagation plus 6-sweep 1-ply `Either` branch refutation) solves every generated puzzle.
- **Every clue is necessary.** Test. Removing any one clue leaves a puzzle the rule set can't solve.
- **Fails closed.** Test. When no puzzle exists the generator returns a typed error, never an unverified puzzle.
- **Identical output on native and wasm.** Test. Golden vectors run on both in CI.
- **Close to the true minimum.** Measured and reported on small boards, not a pass/fail gate, as the ADR says.
- **Honest difficulty.** Holds by construction while no label is recorded (see the difficulty ticket). Intent if labels are ever added.

### Where these checks live

- **One solution, solvable by deduction, no removable clue, fails closed:** `crates/core/src/generate.rs` tests and property tests, using the independent solver in `solver.rs` and the rules in `deduce.rs`.
- **Identical on native and wasm32:** the golden vectors in `generate.rs` (currently `GENERATOR_VERSION = 3`; see ADR 0008), run in CI on both targets.
- **Close to the true minimum:** `crates/core/src/oracle.rs`, nightly. Measured: the exact search finishes on 3x4 only; see the measurements comment on the map.
- **Bounded proofs:** Kani proofs in `crates/core/src/{params,deduce,generate,play,session}.rs`, pinned in `flake.nix` and run in the nightly job (`cargo kani --package zebra-core`).

### Not automated yet

- None for the core invariants above; the exact-minimum gap on boards larger than 3x4 remains an inherent computational limit rather than an automated gate.
