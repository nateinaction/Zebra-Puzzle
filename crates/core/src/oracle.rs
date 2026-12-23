//! A test-only exact search for the fewest clues that the deduction rules can
//! solve from, and the measurements built on it.
//!
//! The search is exponential. It carries a node budget and says so when the
//! budget runs out, which is itself a measurement: it marks how large a board
//! the exact oracle can handle.
//!
//! The measuring tests are `#[ignore]`d: run them with
//! `cargo test --release -p zebra-core oracle -- --ignored --nocapture`.

use crate::clue::Clue;
use crate::deduce::{deduce, narrow, Candidates};
use crate::grid::Board;

/// The search ran out of its node budget.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Exhausted;

/// What the search established.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Minimum {
    /// The fewest clues the rules can solve from.
    Exact(usize),
    /// No set of this many clues or fewer works; the search then ran out of
    /// budget (or reached `upper`) before finding one.
    AtLeastAbove(usize),
}

/// Searches sizes `1..=upper` of clue sets from `pool`, within `node_limit`
/// nodes in total.
pub(crate) fn min_clues(board: Board, pool: &[Clue], upper: usize, node_limit: u64) -> Minimum {
    let mut nodes = 0;
    for k in 1..=upper {
        let start = deduce(board, &[]);
        match search(pool, 0, &start, &[], k, &mut nodes, node_limit) {
            Ok(true) => return Minimum::Exact(k),
            Ok(false) => {}
            Err(Exhausted) => return Minimum::AtLeastAbove(k - 1),
        }
    }
    Minimum::AtLeastAbove(upper)
}

fn search(
    pool: &[Clue],
    from: usize,
    state: &Candidates,
    chosen: &[Clue],
    k: usize,
    nodes: &mut u64,
    node_limit: u64,
) -> Result<bool, Exhausted> {
    if state.is_solved() {
        return Ok(true);
    }
    if chosen.len() == k {
        return Ok(false);
    }
    *nodes += 1;
    if *nodes > node_limit {
        return Err(Exhausted);
    }
    let tail = pool.get(from..).unwrap_or_default();
    // Monotone: if even every remaining clue cannot finish, no choice can.
    let all: Vec<Clue> = chosen.iter().chain(tail).copied().collect();
    if !narrow(*state, &all).is_solved() {
        return Ok(false);
    }
    for (i, clue) in tail.iter().enumerate() {
        let mut next_chosen = chosen.to_vec();
        next_chosen.push(*clue);
        let next = narrow(*state, &next_chosen);
        if search(
            pool,
            from + i + 1,
            &next,
            &next_chosen,
            k,
            nodes,
            node_limit,
        )? {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::{min_clues, Minimum};
    use crate::clue::Clue;
    use crate::deduce::solves;
    use crate::generate::{build_clues, generate, true_clues, Rng};
    use crate::params::Params;
    use crate::testing::{board, tile};
    use std::time::Instant;

    fn seed(n: u8) -> [u8; 32] {
        std::array::from_fn(|i| {
            n.wrapping_mul(37)
                .wrapping_add(u8::try_from(i).expect("small"))
        })
    }

    #[test]
    fn the_oracle_finds_a_known_minimum() {
        // A pool of true clues, as the generator supplies.
        let b = board(1, 2);
        let pool = [
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
            Clue::Open {
                tile: tile(0, 1),
                position: 1,
            },
        ];
        // One Open is enough: the other tile falls out by a single.
        assert_eq!(min_clues(b, &pool, 3, 1_000), Minimum::Exact(1));
        assert!(solves(b, &pool[..1]).is_some());
    }

    #[test]
    fn the_oracle_reports_an_exhausted_budget_as_a_lower_bound() {
        let params = Params::new(3, 4, 0, seed(1)).expect("valid");
        let puz = generate(&params).expect("a puzzle");
        let pool = true_clues(puz.board(), puz.solution());
        assert_eq!(
            min_clues(puz.board(), &pool, 20, 3),
            Minimum::AtLeastAbove(1)
        );
    }

    #[test]
    fn the_oracle_never_beats_the_generator_on_a_small_board() {
        let params = Params::new(3, 4, 0, seed(2)).expect("valid");
        let puz = generate(&params).expect("a puzzle");
        let pool = true_clues(puz.board(), puz.solution());
        match min_clues(puz.board(), &pool, puz.clues().len(), 2_000) {
            Minimum::Exact(k) => assert!(k <= puz.clues().len()),
            Minimum::AtLeastAbove(l) => assert!(l < puz.clues().len()),
        }
    }

    /// Smallest clue set found over `restarts` differently shuffled greedy
    /// runs on the same solution: an upper bound on the true minimum.
    fn best_of_restarts(puz: &crate::puzzle::Puzzle, restarts: u8) -> usize {
        (0..restarts)
            .filter_map(|r| {
                let mut rng = Rng::seeded(seed(r.wrapping_add(100)));
                build_clues(puz.board(), puz.solution(), 0, &mut rng).map(|c| c.len())
            })
            .min()
            .unwrap_or(usize::MAX)
    }

    #[test]
    #[ignore = "measurement: run by hand or nightly"]
    fn report_greedy_against_the_true_minimum() {
        // 3x4 resolves exactly; 4x4 and 4x5 only get a short budget, since
        // the exact search cannot finish there (see the PR for numbers).
        for (c, p, budget) in [(3u8, 4u8, 200_000u64), (4, 4, 20_000), (4, 5, 20_000)] {
            for n in 1..=3u8 {
                let params = Params::new(c, p, 0, seed(n)).expect("valid");
                let puz = generate(&params).expect("a puzzle");
                let pool = true_clues(puz.board(), puz.solution());
                let started = Instant::now();
                let found = min_clues(puz.board(), &pool, puz.clues().len(), budget);
                std::println!(
                    "MIN {c}x{p} seed {n}: greedy {} best-of-200-restarts {} pool {} oracle {:?} in {:?}",
                    puz.clues().len(),
                    best_of_restarts(&puz, 200),
                    pool.len(),
                    found,
                    started.elapsed()
                );
            }
        }
    }

    #[test]
    #[ignore = "measurement: run by hand or nightly"]
    fn report_generation_time_and_open_clue_ceiling() {
        for (c, p) in [(3u8, 4u8), (4, 4), (4, 5), (5, 5), (6, 6), (6, 8), (8, 8)] {
            let mut ceiling = 0;
            for open in 0..=c * p {
                let params = Params::new(c, p, open, seed(7)).expect("valid");
                let started = Instant::now();
                let made = generate(&params);
                let took = started.elapsed();
                if open == 0 || open == 3 {
                    std::println!(
                        "TIME {c}x{p} open {open}: {:?} clues in {took:?}",
                        made.as_ref().map(|m| m.clues().len())
                    );
                }
                if made.is_ok() {
                    ceiling = open;
                } else {
                    break;
                }
            }
            std::println!("CAP {c}x{p}: first failure after open={ceiling}");
        }
    }

    #[test]
    #[ignore = "measurement: run by hand or nightly"]
    fn report_clue_balance() {
        use crate::params::recommended_open_cap;
        for (c, p) in [(3u8, 4u8), (4, 5), (5, 5), (5, 6), (6, 6), (6, 8), (8, 8)] {
            for open in [0, recommended_open_cap(c, p)] {
                let mut counts = [0usize; 4]; // V, N, D, B
                let mut ok = 0usize;
                let mut total_rel = 0usize;
                let mut v_lt = 0usize;
                let mut n_lt = 0usize;
                let mut b_lt = 0usize;
                let started = Instant::now();
                for n in 1..=20u8 {
                    let params = Params::new(c, p, open, seed(n)).expect("valid");
                    if let Ok(puz) = generate(&params) {
                        ok += 1;
                        for clue in puz.clues() {
                            match *clue {
                                Clue::Vertical(a, b) => {
                                    counts[0] += 1;
                                    total_rel += 1;
                                    if a.category < b.category {
                                        v_lt += 1;
                                    }
                                }
                                Clue::Near(a, b) => {
                                    counts[1] += 1;
                                    total_rel += 1;
                                    if puz.solution().position_of(a) < puz.solution().position_of(b)
                                    {
                                        n_lt += 1;
                                    }
                                }
                                Clue::Directional { .. } => {
                                    counts[2] += 1;
                                    total_rel += 1;
                                }
                                Clue::Between { a, b, .. } => {
                                    counts[3] += 1;
                                    total_rel += 1;
                                    if puz.solution().position_of(a) < puz.solution().position_of(b)
                                    {
                                        b_lt += 1;
                                    }
                                }
                                Clue::Open { .. } => {}
                            }
                        }
                    }
                }
                let elapsed = started.elapsed();
                let pct = |x: usize| {
                    if total_rel == 0 {
                        0
                    } else {
                        x * 100 / total_rel
                    }
                };
                std::println!(
                    "BAL {c}x{p} open={open:2}: ok={ok:2}/20 rel={total_rel:4} V={:2}%({}) N={:2}%({}) D={:2}%({}) B={:2}%({}) ord(V:{v_lt}/{} N:{n_lt}/{} B:{b_lt}/{}) in {elapsed:?}",
                    pct(counts[0]),
                    counts[0],
                    pct(counts[1]),
                    counts[1],
                    pct(counts[2]),
                    counts[2],
                    pct(counts[3]),
                    counts[3],
                    counts[0],
                    counts[1],
                    counts[3],
                );
            }
        }
    }
}
