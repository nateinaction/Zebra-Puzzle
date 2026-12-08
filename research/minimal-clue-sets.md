# Minimal vs minimum clue sets: methods and practical limits

Research for issue #8 (context: #4 requires "the fewest clues necessary", #5 requires deterministic generation).

Source legend: [S] read directly in a primary source this session; [K] background knowledge not re-verified this session (check before relying on it); [E] my own estimate or derivation.

## Short answer

- Greedy removal gives an **irredundant** set (no clue can be dropped), not the **minimum** set. That is what #4's "removing any one makes the puzzle ambiguous" test actually checks. It is cheap: one solve per clue.
- The true **minimum** is a minimum hitting-set problem, which is NP-hard [K: Karp 1972]. It is practical on small boards using lazy constraint generation with a SAT/ILP/CP solver, and not practical to prove optimal on large ones.
- The original game does greedy removal only, and under a weaker notion of "solvable" than uniqueness (see below).
- Recommendation: ship greedy removal (with a seeded, shuffled order) as the generator; treat exact search as a test-only oracle on small boards, as #4 already proposes.

## Definitions

Let U be the set of candidate clues: every clue of an allowed type that is true of the hidden solution X.

- **Sufficient**: S is a subset of U and X is the only solution satisfying all of S.
- **Irredundant (minimal)**: S is sufficient and no proper subset is. Because sufficiency is monotone (more clues never un-solve a puzzle), this is equivalent to: no single clue can be removed.
- **Minimum**: S is sufficient and no sufficient set is smaller. Every minimum set is irredundant, but irredundant sets differ in size.

Open clues are ordinary members of U (one per tile: "tile t is at position p").

## How the original does it

Source: `~/code/github.com/lksj/einstein-puzzle`, `puzgen.cpp` and `rules.cpp` [S].

1. `genPuzzle`: shuffle each category into a random permutation, then `genRules`, then `removeRules`.
2. `genRules`: draw random clues with `genRule` (weighted draw over 14 slots: near 4, open 1, vertical/"under" 2, direction 4, between 3), reject exact text duplicates, append, and run `canSolve` after each addition until it returns true. Clues are drawn from true ones only (each constructor reads the solution).
3. `removeRules`: for each clue, copy the list without it and call `canSolve`. On the first clue whose removal still solves, delete it and restart the scan. Stop when a full scan removes nothing. This is plain greedy removal with a restart after each deletion, O(k^2) solves for k clues.
4. `canSolve` is **not** a uniqueness check. It starts from the all-candidates table, applies each rule's `apply` repeatedly until nothing changes (constraint propagation to a fixpoint), and returns whether the table is fully determined. A puzzle with a unique solution that needs guessing or look-ahead counts as "unsolvable" to it. So the original's output is irredundant with respect to **propagation-solvability**, which is stronger than uniqueness: the kept clues are those a human can use without trial and error. It also throws if propagation ever contradicts the known solution (a rule self-check).
5. The result is order-dependent (list order is random insertion order). No attempt is made at minimum.

Implication: #4's verification ("an independent brute-force solver confirms uniqueness") checks a different property than the original's generator ensures. We must pick which solver defines "sufficient" during removal: propagation (human-solvable, matches the game's feel, larger sets) or full uniqueness (smaller sets, may need guessing). This is also a natural difficulty knob for #4's open difficulty question.

## Method 1: greedy removal

Start from any sufficient set, visit clues in a seeded shuffled order, drop a clue if the rest is still sufficient. Because sufficiency is monotone, **one pass in any fixed order reaches an irredundant set**: a clue found necessary stays necessary as the set shrinks. The original's restart is unnecessary [E, follows from monotonicity].

- Cost: k solves, k = starting set size.
- Guarantee: irredundant. No bound on the gap to minimum.
- Determinism (#5): the order must come from the seeded PRNG; iterate a Vec, never a hash map.
- Cheap quality improvements: run several seeds and keep the smallest; try removing weak clue kinds (e.g. between) first so strong ones survive; a swap local search (remove two, add one).

## Method 2: exact minimum

Counterexample-guided hitting set:

- Variable x_c in {0,1} per clue c in U. Minimise the sum of x_c.
- For every wrong full assignment Y != X, S must contain at least one clue that Y violates: the sum of x_c over clues violated by Y is at least 1.
- The number of such constraints is the number of alternative assignments, about (m!)^(n-1) for n categories and m positions, e.g. 720^5 ≈ 1.9e14 at 6x6 [E]. Do not enumerate them.
- **Lazy loop**: keep a working list W of counterexamples. Solve min hitting set over W to get a candidate S. Check S for uniqueness with the puzzle solver. If unique, S is a proven minimum (optimal for a relaxation and feasible). Otherwise the solver returns another solution Y; add its violated-clue set to W and repeat. The loop carries an iteration and wall-clock ceiling.
- The same structure underlies the McGuire et al. proof that no 16-clue Sudoku exists: exhaustive enumeration of hitting sets, with a dedicated algorithm because plain backtracking was too slow [S: arXiv:1201.0749 abstract page; the full paper and its runtimes were not read].
- The MUS/MCS literature (MARCO, Liffiton et al.) treats the same duality: minimal sets of constraints causing infeasibility vs minimal sets whose removal restores feasibility [S: via search summaries; papers not read in full]. A sufficient clue set is a minimal unsatisfiable subset of "clues plus solution differs from X", so Method 1 is deletion-based MUS extraction, and Method 2 is minimum-cardinality MUS, the hard variant [K].
- Rust tooling (not verified here): an ILP solver such as HiGHS or CBC for the hitting set, a SAT or CP solver for the uniqueness check. The brute-force oracle from #4 can serve as the uniqueness check on small boards.

## Where exact search stops being practical

I found no published benchmark for this game, so this is an estimate [E] to replace with a measurement.

- |U|: with T = n*m tiles, pairwise clues (near, direction, vertical) scale about T^2 per type; between clues are triples, about T^3. At 6x6 (T=36) that is roughly 10^3 to 10^4 candidates.
- The lazy loop's cost is dominated by how many counterexamples are needed before the relaxation is tight, and that grows quickly with board size.
- Expectation: comfortable up to about 3x4 to 4x5, uncertain at 5x5, not worth attempting to prove at 6x6 and above except with a time cap that returns the best known set. #4's "limited to small boards" is the right default; set the cutoff by running the oracle at increasing sizes and recording time to proof.
- The exact search must report "best found, optimality not proven" when it hits its ceiling.

## What the five clue types and open clues do to the search

- Open clues are single-tile facts, the strongest clue per unit early on, so a minimum set often contains several. If the reveal count is fixed by the difficulty setting (#4), those clues are mandatory members of S, and minimality is over the remaining clues only.
- Between clues (triples) dominate |U| but propagate weakly; greedy removal usually keeps few. Near and direction clues are pairwise and plentiful.
- Restricting `clueKinds` (#5) shrinks U and can leave no sufficient set. The generator must treat "U itself is not unique" as a normal failure value, checked up front, not as a loop condition.
- Because #5 requires determinism per `(params, seed)`, any exact search used in generation must be deterministic too (fixed solver, fixed tie-breaking), or be kept to tests only.

## Recommendation for #4

1. Generator: random true clues until sufficient, then one seeded greedy removal pass (optionally best of N seeds). Decide whether "sufficient" means propagation-solvable (original behaviour) or unique, and record it in an ADR since it changes puzzle feel.
2. Tests: brute-force uniqueness, per-clue necessity (irredundancy), and on small boards the exact lazy hitting-set search as an oracle that reports the greedy-to-minimum gap.
3. Do not promise "fewest clues possible" for large boards. "No clue is redundant" is what is actually guaranteed.
4. Measurement to schedule: greedy size vs minimum size on 3x4, 4x4, 4x5, and time-to-proof at each.

## Sources

- lksj/einstein-puzzle: `puzgen.cpp` (`canSolve`, `removeRules`, `genRules`, `genPuzzle`), `rules.cpp` (`genRule`, `OpenRule`). Relevant functions read in full.
- McGuire, Tugemann, Civario, "There is no 16-Clue Sudoku: Solving the Sudoku Minimum Number of Clues Problem", https://arxiv.org/abs/1201.0749 (abstract page read).
- Liffiton et al., MARCO, CP-AI-OR 2013, https://sun.iwu.edu/~mliffito/publications/cpaior13_liffiton_MARCO.pdf (located via search; not read in full).
- Karp, "Reducibility among combinatorial problems", 1972 [K, not re-read].
