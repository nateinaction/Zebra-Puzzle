---
status: proposed
---

# Everyone gets a fair puzzle: solvability by deduction is a design constraint

**Every puzzle has exactly one solution and can be solved by deduction, never by guessing.**

This is a logic game. A puzzle that has two solutions, or that can only be finished by guessing, is a defect and not a hard puzzle. Difficulty comes from how much deduction a puzzle needs, never from missing information. The generator never shows a player a puzzle it hasn't verified.

## Consequences

- **Unique solution.** Each puzzle is checked by a solver that is independent of the generator, as in #4.
- **Deducible.** A player can reach the solution by logical steps from the clues alone. "Deducible" means solvable by the deduction rule set, which is constraint propagation as in the original game, with no guessing or look-ahead (decided in #11).
- **Fail closed.** If generation can't produce a verified puzzle for the chosen settings, for example a restricted clue type leaves no unique puzzle, the generator returns a failure and the game says so. It never ships an unverified puzzle.
- **Honest difficulty.** A puzzle's difficulty label describes the puzzle, so it can't be overclaimed (#5).
- **Clues are never contradictory or redundant by accident.** The generator guarantees the fewest clues necessary (#4), so every clue the player sees is needed. "Needed" means technically necessary: no clue can be removed without breaking deduction. The generator guarantees that. It does not guarantee the true minimum, which is practical to prove only on small boards, so how close we get is measured and reported.
