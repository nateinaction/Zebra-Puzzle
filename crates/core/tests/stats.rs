//! Integration tests for the pure `zebra_core` statistics API.

use zebra_core::clue::Clue;
use zebra_core::deduce::{deduce, narrow, Candidates};
use zebra_core::generate::{generate, GenerateError};
use zebra_core::grid::{Board, Tile};
use zebra_core::params::{recommended_open_cap, Params};
use zebra_core::{
    deduce_with_stats, generate_with_stats, narrow_with_stats, ClueCounts, DeduceStats,
    GenerateStats,
};

fn seed(n: u8) -> [u8; 32] {
    std::array::from_fn(|i| {
        let offset = u8::try_from(i).unwrap_or(0);
        n.wrapping_mul(31).wrapping_add(offset)
    })
}

fn assert_copy_eq_default<T: Copy + Clone + std::fmt::Debug + Default + PartialEq + Eq>() {
    let a = T::default();
    let b = a;
    assert_eq!(a, b);
}

#[test]
fn stats_types_are_re_exported_and_implement_value_traits() {
    assert_copy_eq_default::<ClueCounts>();
    assert_copy_eq_default::<DeduceStats>();
    assert_copy_eq_default::<GenerateStats>();
}

#[test]
fn generate_with_stats_agrees_with_generate_across_sizes_and_open_counts() {
    for (categories, positions, seed_n) in [(3u8, 4u8, 1u8), (4, 5, 2), (5, 5, 3), (6, 6, 4)] {
        let cap = recommended_open_cap(categories, positions);
        for open in [0, cap / 2, cap] {
            let Ok(params) = Params::new(categories, positions, open, seed(seed_n)) else {
                panic!("valid params");
            };
            let plain = generate(&params);
            let with_stats = generate_with_stats(&params);
            match (plain, with_stats) {
                (Ok(puz_plain), Ok((puz_stats, stats))) => {
                    assert_eq!(puz_stats, puz_plain);
                    let len = u32::try_from(puz_stats.clues().len()).unwrap_or(u32::MAX);
                    assert_eq!(stats.final_len, len);
                    assert_eq!(stats.clue_counts.total(), len);
                    assert_eq!(stats.clue_counts.open, u32::from(open));
                    assert!(stats.grown_len >= stats.final_len);
                    assert!(stats.attempts >= 1);
                    assert!(stats.rounds >= 1);
                    assert!(stats.pool_len > 0);
                    assert!(stats.deduce_calls >= 1);
                    assert!(stats.deduce_sweeps >= stats.deduce_calls);

                    let (cand, dstats) = deduce_with_stats(puz_stats.board(), puz_stats.clues());
                    assert_eq!(cand, deduce(puz_stats.board(), puz_stats.clues()));
                    assert_eq!(cand.to_grid().as_ref(), Some(puz_stats.solution()));
                    assert!(dstats.sweeps >= 1);
                    assert_eq!(dstats.clue_applications, dstats.sweeps.saturating_mul(len));
                    assert!(dstats.clue_narrowings <= dstats.clue_applications);
                    assert!(dstats.clue_interaction_depth <= dstats.sweeps);

                    let (narrowed, narrowed_stats) =
                        narrow_with_stats(Candidates::new(puz_stats.board()), puz_stats.clues());
                    assert_eq!(
                        narrowed,
                        narrow(Candidates::new(puz_stats.board()), puz_stats.clues())
                    );
                    assert_eq!((narrowed, narrowed_stats), (cand, dstats));
                }
                (Err(e1), Err(e2)) => assert_eq!(e1, e2),
                (left, right) => panic!("mismatch: {left:?} vs {right:?}"),
            }
        }
    }
}

#[test]
fn generate_with_stats_propagates_no_puzzle_found() {
    let Ok(params) = Params::new(3, 4, 12, seed(1)) else {
        panic!("valid params");
    };
    assert_eq!(
        generate_with_stats(&params),
        Err(GenerateError::NoPuzzleFound)
    );
}

#[test]
fn deduce_with_stats_handles_open_only_and_contradictions() {
    let Ok(board) = Board::new(3, 4) else {
        panic!("valid board");
    };
    let open_only = [
        Clue::Open {
            tile: Tile {
                category: 0,
                index: 0,
            },
            position: 0,
        },
        Clue::Open {
            tile: Tile {
                category: 0,
                index: 1,
            },
            position: 1,
        },
    ];
    let (cand, stats) = deduce_with_stats(board, &open_only);
    assert_eq!(cand, deduce(board, &open_only));
    assert_eq!(stats.clue_interaction_depth, 0);
    assert_eq!(stats.naked_singles, 2);
    assert_eq!(stats.hidden_singles, 0);

    let contradictory = [
        Clue::Open {
            tile: Tile {
                category: 0,
                index: 0,
            },
            position: 0,
        },
        Clue::Open {
            tile: Tile {
                category: 0,
                index: 0,
            },
            position: 1,
        },
    ];
    let (broken, broken_stats) = deduce_with_stats(board, &contradictory);
    assert_eq!(broken, deduce(board, &contradictory));
    assert!(broken.is_contradiction());
    assert!(broken_stats.sweeps >= 1);
    assert_eq!(broken_stats.clue_interaction_depth, 0);
}
