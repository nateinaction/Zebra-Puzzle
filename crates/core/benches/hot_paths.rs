//! What a player waits for: making a puzzle, the deduction the generator and
//! the hint run, and the work behind each move. Every input is built from a
//! fixed seed, so a run times the same puzzles every time.
//!
//! Native numbers only: the site runs the same code as wasm at `opt-level = "z"`,
//! so compare one native run against another, not against the browser.

// Criterion's `criterion_group!` expands to an undocumented `pub fn`, which the
// workspace's `missing_docs` and `unreachable_pub` lints refuse. Bench setup
// builds fixed inputs, so a failed unwrap is a failed bench, like a failed test.
#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use zebra_core::deduce::{deduce, solves};
use zebra_core::generate::generate;
use zebra_core::grid::Tile;
use zebra_core::params::{recommended_open_cap, Params};
use zebra_core::play::{Action, CellId, Failure, Outcome, Play};
use zebra_core::puzzle::Puzzle;
use zebra_core::solver::count_solutions;
use zebra_core::tiles::{builtin, draw_families};

/// Board sizes (categories, positions) from the smallest offered up to a large one.
const SIZES: [(u8, u8); 4] = [(3, 4), (4, 5), (5, 6), (6, 6)];
/// Board sizes covered by single-seed `generate` (including the largest supported boards).
const GENERATE_SIZES: [(u8, u8); 6] = [(3, 4), (4, 5), (5, 6), (6, 6), (6, 8), (8, 8)];
/// Board sizes covered by the multi-seed spread corpus.
const SPREAD_SIZES: [(u8, u8); 4] = [(5, 6), (6, 6), (6, 8), (8, 8)];
/// The sizes small enough for the brute-force solver to answer in a bench.
const SOLVER_SIZES: [(u8, u8); 2] = [(3, 4), (4, 4)];

fn name(categories: u8, positions: u8) -> String {
    format!("{categories}x{positions}")
}

fn seed() -> [u8; 32] {
    std::array::from_fn(|i| u8::try_from(i).unwrap().wrapping_mul(31).wrapping_add(7))
}

/// Half the most Open clues offered, which every size measured can reach.
fn params(categories: u8, positions: u8) -> Params {
    let open = recommended_open_cap(categories, positions) / 2;
    Params::new(categories, positions, open, seed()).unwrap()
}

fn puzzle(categories: u8, positions: u8) -> Puzzle {
    generate(&params(categories, positions)).unwrap()
}

/// A move that applies: the first tile of the first category that the board accepts.
fn applying_move(play: &Play, puzzle: &Puzzle) -> Action {
    let board = puzzle.board();
    (0..board.positions())
        .filter_map(|index| {
            let tile = Tile { category: 0, index };
            let position = puzzle.solution().position_of(tile)?;
            Some(Action::Choose {
                cell: CellId {
                    category: 0,
                    position,
                },
                tile: index,
            })
        })
        .find(|action| matches!(play.step(*action).1, Outcome::Applied | Outcome::Won))
        .unwrap()
}

fn generation(c: &mut Criterion) {
    let mut group = c.benchmark_group("generate");
    for (categories, positions) in GENERATE_SIZES {
        let params = params(categories, positions);
        group.bench_with_input(
            BenchmarkId::from_parameter(name(categories, positions)),
            &params,
            |b, params| b.iter(|| generate(black_box(params))),
        );
    }
    group.finish();
}

fn deduction(c: &mut Criterion) {
    let mut group = c.benchmark_group("deduce");
    for (categories, positions) in SIZES {
        let puzzle = puzzle(categories, positions);
        let id = name(categories, positions);
        group.bench_with_input(BenchmarkId::new("deduce", &id), &puzzle, |b, p| {
            b.iter(|| deduce(black_box(p.board()), black_box(p.clues())));
        });
        group.bench_with_input(BenchmarkId::new("solves", &id), &puzzle, |b, p| {
            b.iter(|| solves(black_box(p.board()), black_box(p.clues())));
        });
    }
    group.finish();
}

fn solver(c: &mut Criterion) {
    let mut group = c.benchmark_group("count_solutions");
    for (categories, positions) in SOLVER_SIZES {
        let puzzle = puzzle(categories, positions);
        // Two is all the generator and the tests ever ask for: unique or not.
        group.bench_with_input(
            BenchmarkId::from_parameter(name(categories, positions)),
            &puzzle,
            |b, p| b.iter(|| count_solutions(black_box(p.board()), black_box(p.clues()), 2)),
        );
    }
    group.finish();
}

fn playing(c: &mut Criterion) {
    let mut group = c.benchmark_group("play");
    for (categories, positions) in SIZES {
        let puzzle = puzzle(categories, positions);
        let id = name(categories, positions);
        let play = Play::new(puzzle.clone(), Failure::WarningOnly);
        let action = applying_move(&play, &puzzle);
        group.bench_with_input(BenchmarkId::new("step", &id), &play, |b, play| {
            b.iter(|| play.step(black_box(action)));
        });
        group.bench_with_input(BenchmarkId::new("forced", &id), &play, |b, play| {
            b.iter(|| black_box(play).forced());
        });
        group.bench_with_input(BenchmarkId::new("view", &id), &play, |b, play| {
            b.iter(|| black_box(play).view());
        });
        group.bench_with_input(BenchmarkId::new("check", &id), &puzzle, |b, p| {
            b.iter(|| p.check(black_box(p.solution().cells())));
        });
    }
    group.finish();
}

/// How many fixed seeds each `(size, open)` configuration in `generate_seeds` runs.
const SPREAD_SEEDS: usize = 32;

fn spread_seed(index: usize) -> [u8; 32] {
    let tag = u8::try_from(index & 0xff).unwrap();
    let high = u8::try_from((index >> 8) & 0xff).unwrap();
    std::array::from_fn(|i| {
        u8::try_from(i)
            .unwrap()
            .wrapping_add(tag.wrapping_mul(53))
            .wrapping_add(high.wrapping_mul(17))
    })
}

/// Fixed 32-seed corpus per `(size, open)` across `5x6`, `6x6`, `6x8`, and `8x8`
/// at `open = 0` and `open = recommended_open_cap(c, p)`.
///
/// Generation retries failed attempts so per-seed time varies widely; timing the
/// full corpus amortizes seed variance in Criterion, while `generate_spread`
/// reports per-seed min/p50/p95/max percentiles over the same corpus.
fn generation_spread(c: &mut Criterion) {
    let mut group = c.benchmark_group("generate_seeds");
    group.sample_size(20);
    group.throughput(Throughput::Elements(SPREAD_SEEDS as u64));
    for (categories, positions) in SPREAD_SIZES {
        let cap = recommended_open_cap(categories, positions);
        let cell_count = usize::from(categories) * usize::from(positions);
        assert!(
            usize::from(cap) <= cell_count,
            "recommended_open_cap({categories}, {positions}) = {cap} exceeds {cell_count} cells"
        );
        for (open_label, open) in [("open_0", 0_u8), ("open_cap", cap)] {
            let corpus: Vec<Params> = (0..SPREAD_SEEDS)
                .map(|n| Params::new(categories, positions, open, spread_seed(n)).unwrap())
                .collect();
            group.bench_with_input(
                BenchmarkId::new(name(categories, positions), open_label),
                &corpus,
                |b, corpus| {
                    b.iter(|| {
                        let mut solved = 0usize;
                        for params in corpus {
                            if generate(black_box(params)).is_ok() {
                                solved += 1;
                            }
                        }
                        assert_eq!(solved, corpus.len());
                        solved
                    });
                },
            );
        }
    }
    group.finish();
}

/// A move the puzzle's solution contradicts: a tile into a non-given cell
/// whose answer is another tile. `None` if the board has no such cell.
fn wrong_move(puzzle: &Puzzle) -> Option<Action> {
    let play = Play::new(puzzle.clone(), Failure::Quiet);
    let board = puzzle.board();
    (0..board.categories()).find_map(|category| {
        (0..board.positions()).find_map(|index| {
            let tile = Tile { category, index };
            let answer = puzzle.solution().position_of(tile)?;
            let position = (answer + 1) % board.positions();
            let action = Action::Choose {
                cell: CellId { category, position },
                tile: index,
            };
            matches!(play.step(action).1, Outcome::Applied).then_some(action)
        })
    })
}

/// Every answer in the solution, as the moves a player makes to finish.
fn winning_moves(puzzle: &Puzzle) -> Vec<Action> {
    let board = puzzle.board();
    (0..board.categories())
        .flat_map(|category| (0..board.positions()).map(move |index| Tile { category, index }))
        .filter_map(|tile| {
            let position = puzzle.solution().position_of(tile)?;
            Some(Action::Choose {
                cell: CellId {
                    category: tile.category,
                    position,
                },
                tile: tile.index,
            })
        })
        .collect()
}

/// The paths `play` does not cover: a wrong move under each failure setting,
/// and a whole game replayed move by move, which is what a reload of a saved
/// game does.
fn playing_more(c: &mut Criterion) {
    let mut group = c.benchmark_group("play");
    for (categories, positions) in SIZES {
        let puzzle = puzzle(categories, positions);
        let id = name(categories, positions);
        if let Some(wrong) = wrong_move(&puzzle) {
            for failure in Failure::ALL {
                let play = Play::new(puzzle.clone(), failure);
                // The bench must time the path it names: Quiet takes a wrong
                // move without a check; the others answer it.
                let outcome = play.step(wrong).1;
                let expected = match failure {
                    Failure::Quiet => matches!(outcome, Outcome::Applied),
                    Failure::WarningOnly => matches!(outcome, Outcome::Warning { .. }),
                    Failure::LossOnFail => matches!(outcome, Outcome::Lost { .. }),
                };
                assert!(
                    expected,
                    "{} {id}: unexpected outcome for a wrong move: {outcome:?}",
                    failure.token()
                );
                group.bench_with_input(
                    BenchmarkId::new(format!("wrong/{}", failure.token()), &id),
                    &play,
                    |b, play| b.iter(|| play.step(black_box(wrong))),
                );
            }
        }
        let moves = winning_moves(&puzzle);
        let start = Play::new(puzzle, Failure::WarningOnly);
        group.bench_with_input(BenchmarkId::new("replay", &id), &moves, |b, moves| {
            b.iter(|| {
                moves.iter().fold(start.clone(), |play, action| {
                    play.step(black_box(*action)).0
                })
            });
        });
    }
    group.finish();
}

/// The set-up form validates its settings on every keystroke, and the page
/// reads the puzzle code from the address on load.
fn setup(c: &mut Criterion) {
    let mut group = c.benchmark_group("setup");
    let sets = builtin();
    let ids: Vec<&str> = sets.iter().map(|s| s.id.as_str()).collect();
    for (categories, positions) in SIZES {
        group.bench_with_input(
            BenchmarkId::new("draw_families", name(categories, positions)),
            &categories,
            |b, categories| b.iter(|| draw_families(black_box(&sets), &ids, *categories, 0)),
        );
    }
    let params = params(5, 6);
    let bytes = params.encode();
    group.bench_function("params_encode", |b| b.iter(|| black_box(&params).encode()));
    group.bench_function("params_decode", |b| {
        b.iter(|| Params::decode(black_box(&bytes)));
    });
    group.finish();
}

criterion_group!(
    benches,
    generation,
    generation_spread,
    deduction,
    solver,
    playing,
    playing_more,
    setup
);
criterion_main!(benches);
