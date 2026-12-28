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
use crate::deduce::{
    deduce, filter_clue_dirty, narrow_dirty_in_place, narrow_from_dirty_tiles, Candidates, NoStats,
};
use crate::grid::{Board, Tile, MAX_POSITIONS};
use crate::tile_mask::TileMask;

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

/// Number of distinct tiles referenced by `clue` (at most 3).
#[inline]
const fn clue_arity(clue: Clue) -> usize {
    match clue {
        Clue::Open { .. } => 1,
        Clue::Near(..) | Clue::Vertical(..) | Clue::Directional { .. } => 2,
        Clue::Between { .. } | Clue::Either { .. } => 3,
    }
}

/// True when every tile referenced by `clue` is already pinned to a single
/// position in `state`. Combined with `filter_clue_dirty.is_empty()`, such a clue is
/// already satisfied and can never narrow any stricter descendant state.
#[inline]
fn all_tiles_pinned(state: &Candidates, clue: Clue) -> bool {
    let pinned = |t: Tile| state.mask(t).is_power_of_two();
    match clue {
        Clue::Open { tile, .. } => pinned(tile),
        Clue::Near(a, b) | Clue::Vertical(a, b) | Clue::Directional { left: a, right: b } => {
            pinned(a) && pinned(b)
        }
        Clue::Between { middle, a, b }
        | Clue::Either {
            tile: middle,
            first: a,
            second: b,
        } => pinned(middle) && pinned(a) && pinned(b),
    }
}

/// Sound lower bound on the number of distinct tiles the remaining clues must
/// mention to solve `board` from `state`.
///
/// Within any category, any group of `cnt >= 2` tiles that have not been
/// mentioned by `chosen` and currently share the exact same candidate mask are
/// symmetric under `chosen` and `apply_singles`. At most one tile in each such
/// equivalence class can remain unmentioned in a solving clue set, so the
/// remaining clues must mention at least `cnt - 1` tiles from every class.
fn required_new_tile_mentions(board: Board, state: &Candidates, mentioned: &TileMask) -> usize {
    let mut need = 0usize;
    for category in 0..board.categories() {
        let mut seen = [0u16; MAX_POSITIONS as usize];
        let mut seen_len = 0usize;
        for index in 0..board.positions() {
            let tile = Tile { category, index };
            if mentioned.contains(tile) {
                continue;
            }
            let m = state.mask(tile);
            let duplicate = seen.get(..seen_len).is_some_and(|slice| slice.contains(&m));
            if duplicate {
                need += 1;
            } else if let Some(slot) = seen.get_mut(seen_len) {
                *slot = m;
                seen_len += 1;
            }
        }
    }
    need
}

/// Fixed search parameters shared across recursive calls.
struct SearchCtx {
    board: Board,
    k: usize,
    node_limit: u64,
}

/// Reusable scratch buffers shared across the entire oracle search so zero
/// heap allocations occur inside `search`.
struct OracleScratch {
    chosen: Vec<Clue>,
    avail_arena: Vec<Clue>,
    bound_buf: Vec<Clue>,
}

/// Searches sizes `1..=upper` of clue sets from `pool`, within `node_limit`
/// nodes in total.
pub(crate) fn min_clues(board: Board, pool: &[Clue], upper: usize, node_limit: u64) -> Minimum {
    let mut nodes = 0u64;
    let start = deduce(board, &[]);
    if start.is_solved() {
        return Minimum::Exact(0);
    }
    let mut scratch = OracleScratch {
        chosen: Vec::with_capacity(upper),
        avail_arena: Vec::with_capacity(pool.len() * (upper.min(8) + 1)),
        bound_buf: Vec::with_capacity(pool.len() + upper),
    };
    for k in 1..=upper {
        scratch.chosen.clear();
        scratch.avail_arena.clear();
        scratch.avail_arena.extend_from_slice(pool);
        let ctx = SearchCtx {
            board,
            k,
            node_limit,
        };
        match search(
            &ctx,
            &start,
            &TileMask::empty(board),
            0..pool.len(),
            &mut nodes,
            &mut scratch,
        ) {
            Ok(true) => return Minimum::Exact(k),
            Ok(false) => {}
            Err(Exhausted) => return Minimum::AtLeastAbove(k - 1),
        }
    }
    Minimum::AtLeastAbove(upper)
}

/// Monotone upper-bound check: returns true if `chosen ∪ avail` can still
/// solve `state`.
fn can_still_solve(
    board: Board,
    state: &Candidates,
    chosen: &[Clue],
    avail: &[Clue],
    bound_buf: &mut Vec<Clue>,
) -> bool {
    let mut trial = state.clone();
    let mut dirty = TileMask::empty(board);
    for &clue in avail {
        dirty.insert_many(filter_clue_dirty(&mut trial, clue));
    }
    if dirty.is_empty() {
        return false;
    }
    bound_buf.clear();
    bound_buf.extend_from_slice(chosen);
    bound_buf.extend_from_slice(avail);
    narrow_dirty_in_place(&mut trial, bound_buf, &dirty, false, &mut NoStats);
    trial.is_solved()
}

/// Partitions `avail_arena[avail_range]` into dormant clues followed by active
/// clues (sorted by ascending arity so popping from the back tries the highest
/// arity active clues first), dropping already-subsumed clues.
///
/// Returns `(dormant_end, active_count, max_arity)`.
fn partition_avail(
    state: &Candidates,
    avail_range: std::ops::Range<usize>,
    scratch: &mut OracleScratch,
) -> (usize, usize, usize) {
    let child_start = scratch.avail_arena.len();
    let mut max_arity = 0usize;
    let mut dormant_count = 0usize;
    scratch.bound_buf.clear();
    for idx in avail_range {
        let Some(&clue) = scratch.avail_arena.get(idx) else {
            break;
        };
        let mut probe = state.clone();
        let dirty = filter_clue_dirty(&mut probe, clue);
        if !dirty.is_empty() {
            max_arity = max_arity.max(clue_arity(clue));
            scratch.bound_buf.push(clue);
        } else if !all_tiles_pinned(state, clue) {
            max_arity = max_arity.max(clue_arity(clue));
            scratch.avail_arena.push(clue);
            dormant_count += 1;
        }
    }
    let active_count = scratch.bound_buf.len();
    let dormant_end = child_start + dormant_count;
    scratch.bound_buf.sort_unstable_by_key(|c| clue_arity(*c));
    scratch.avail_arena.extend_from_slice(&scratch.bound_buf);
    (dormant_end, active_count, max_arity)
}

/// Fast path when only one clue pick remains: tests active clues directly
/// without recursing.
fn finish_last_pick(
    state: &Candidates,
    mentioned: &TileMask,
    need_tiles: usize,
    dormant_end: usize,
    scratch: &mut OracleScratch,
) -> bool {
    while scratch.avail_arena.len() > dormant_end {
        let Some(clue) = scratch.avail_arena.pop() else {
            break;
        };
        let new_mentions = mentioned.count_new_in_clue(clue);
        if new_mentions < need_tiles {
            continue;
        }
        let mut next = state.clone();
        let dirty = filter_clue_dirty(&mut next, clue);
        if dirty.is_empty() {
            continue;
        }
        scratch.chosen.push(clue);
        narrow_from_dirty_tiles(&mut next, &scratch.chosen, dirty, false, &mut NoStats);
        let done = next.is_solved();
        let _ = scratch.chosen.pop();
        if done {
            return true;
        }
    }
    false
}

fn search(
    ctx: &SearchCtx,
    state: &Candidates,
    mentioned: &TileMask,
    avail_range: std::ops::Range<usize>,
    nodes: &mut u64,
    scratch: &mut OracleScratch,
) -> Result<bool, Exhausted> {
    if state.is_solved() {
        return Ok(true);
    }
    let rem_k = ctx.k.saturating_sub(scratch.chosen.len());
    if rem_k == 0 {
        return Ok(false);
    }
    // Sound symmetry lower bound before spending a node or narrowing.
    let need_tiles = required_new_tile_mentions(ctx.board, state, mentioned);
    if rem_k * 3 < need_tiles {
        return Ok(false);
    }

    *nodes += 1;
    if *nodes > ctx.node_limit {
        return Err(Exhausted);
    }

    let child_start = scratch.avail_arena.len();
    let (dormant_end, active_count, max_arity) = partition_avail(state, avail_range, scratch);
    if active_count == 0 || rem_k * max_arity < need_tiles {
        scratch.avail_arena.truncate(child_start);
        return Ok(false);
    }

    if rem_k == 1 {
        let solved = finish_last_pick(state, mentioned, need_tiles, dormant_end, scratch);
        scratch.avail_arena.truncate(child_start);
        return Ok(solved);
    }

    // Monotone upper-bound check: if even all remaining non-subsumed clues
    // cannot solve from `state`, no subset can.
    let can_solve = scratch.avail_arena.get(child_start..).is_some_and(|avail| {
        can_still_solve(
            ctx.board,
            state,
            &scratch.chosen,
            avail,
            &mut scratch.bound_buf,
        )
    });
    if !can_solve {
        scratch.avail_arena.truncate(child_start);
        return Ok(false);
    }

    // Exact active-first branching: every solving subset must include at least
    // one currently active clue. Popping active clues one by one partitions all
    // solving subsets by their first chosen active clue while keeping all
    // dormant clues available for deeper levels.
    let next_max_cover = (rem_k - 1) * max_arity;
    while scratch.avail_arena.len() > dormant_end {
        let Some(clue) = scratch.avail_arena.pop() else {
            break;
        };
        let new_mentions = mentioned.count_new_in_clue(clue);
        if new_mentions + next_max_cover < need_tiles {
            continue;
        }
        let mut next = state.clone();
        let dirty = filter_clue_dirty(&mut next, clue);
        if !dirty.is_empty() {
            scratch.chosen.push(clue);
            narrow_from_dirty_tiles(&mut next, &scratch.chosen, dirty, false, &mut NoStats);
            let mut next_mentioned = mentioned.clone();
            next_mentioned.insert_clue(clue);
            let next_avail_end = scratch.avail_arena.len();
            let res = search(
                ctx,
                &next,
                &next_mentioned,
                child_start..next_avail_end,
                nodes,
                scratch,
            );
            let _ = scratch.chosen.pop();
            match res {
                Ok(true) => {
                    scratch.avail_arena.truncate(child_start);
                    return Ok(true);
                }
                Ok(false) => {}
                Err(Exhausted) => {
                    scratch.avail_arena.truncate(child_start);
                    return Err(Exhausted);
                }
            }
        }
    }

    scratch.avail_arena.truncate(child_start);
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
        // On a 3x4 board, at least 9 distinct tile mentions are required
        // (3 per category), so k <= 2 is ruled out immediately by the 3-tile
        // arity bound and the tiny budget exhausts at k = 3.
        assert_eq!(
            min_clues(puz.board(), &pool, 20, 3),
            Minimum::AtLeastAbove(2)
        );
    }

    #[test]
    fn optimized_oracle_matches_brute_force_reference_on_small_boards() {
        fn ref_exists(
            board: crate::grid::Board,
            pool: &[Clue],
            from: usize,
            chosen: &mut Vec<Clue>,
            k: usize,
        ) -> bool {
            if chosen.len() == k {
                return solves(board, chosen).is_some();
            }
            for i in from..pool.len() {
                if let Some(&c) = pool.get(i) {
                    chosen.push(c);
                    if ref_exists(board, pool, i + 1, chosen, k) {
                        let _ = chosen.pop();
                        return true;
                    }
                    let _ = chosen.pop();
                }
            }
            false
        }

        fn ref_min(board: crate::grid::Board, pool: &[Clue], upper: usize) -> Minimum {
            let mut chosen = Vec::new();
            for k in 1..=upper {
                if ref_exists(board, pool, 0, &mut chosen, k) {
                    return Minimum::Exact(k);
                }
            }
            Minimum::AtLeastAbove(upper)
        }

        // Small pools where exhaustive brute-force finishes in milliseconds.
        let b23 = board(2, 3);
        let sol23 = crate::grid::Grid::new(b23, vec![vec![0, 1, 2], vec![2, 0, 1]]).expect("valid");
        let pool23 = true_clues(b23, &sol23);
        // Test full pool and several subsets (including unsolvable subsets).
        assert_eq!(
            min_clues(b23, &pool23, 5, 100_000),
            ref_min(b23, &pool23, 5)
        );
        for len in [4usize, 8, 12, 16] {
            let sub = pool23.get(..len.min(pool23.len())).unwrap_or(&pool23);
            assert_eq!(
                min_clues(b23, sub, 4, 100_000),
                ref_min(b23, sub, 4),
                "2x3 prefix {len}"
            );
        }
        // Also test a pool containing Open + Vertical + Near + Directional + Between.
        let mut mixed = vec![
            Clue::Open {
                tile: tile(0, 0),
                position: 0,
            },
            Clue::Vertical(tile(0, 0), tile(1, 2)),
            Clue::Near(tile(1, 2), tile(1, 0)),
            Clue::Directional {
                left: tile(0, 1),
                right: tile(0, 2),
            },
            Clue::Between {
                middle: tile(0, 1),
                a: tile(0, 0),
                b: tile(0, 2),
            },
        ];
        assert_eq!(min_clues(b23, &mixed, 5, 100_000), ref_min(b23, &mixed, 5));
        mixed.reverse();
        assert_eq!(min_clues(b23, &mixed, 5, 100_000), ref_min(b23, &mixed, 5));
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
                let mut counts = [0usize; 5]; // V, E, N, D, B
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
                                Clue::Either { .. } => {
                                    counts[1] += 1;
                                    total_rel += 1;
                                }
                                Clue::Near(a, b) => {
                                    counts[2] += 1;
                                    total_rel += 1;
                                    if puz.solution().position_of(a) < puz.solution().position_of(b)
                                    {
                                        n_lt += 1;
                                    }
                                }
                                Clue::Directional { .. } => {
                                    counts[3] += 1;
                                    total_rel += 1;
                                }
                                Clue::Between { a, b, .. } => {
                                    counts[4] += 1;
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
                    "BAL {c}x{p} open={open:2}: ok={ok:2}/20 rel={total_rel:4} V={:2}%({}) E={:2}%({}) N={:2}%({}) D={:2}%({}) B={:2}%({}) ord(V:{v_lt}/{} N:{n_lt}/{} B:{b_lt}/{}) in {elapsed:?}",
                    pct(counts[0]),
                    counts[0],
                    pct(counts[1]),
                    counts[1],
                    pct(counts[2]),
                    counts[2],
                    pct(counts[3]),
                    counts[3],
                    pct(counts[4]),
                    counts[4],
                    counts[0],
                    counts[2],
                    counts[4],
                );
            }
        }
    }
}
