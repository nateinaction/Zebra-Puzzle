//! Deterministic Callgrind instruction and cache-count benchmarks for
//! `zebra-core` hot paths (`deduce`, `solves`, `generate_seeds`,
//! `count_solutions`), powered by `gungraun`.
//!
//! Run under Linux with `valgrind` and `gungraun-runner` installed:
//! `cargo bench -p zebra-core --bench callgrind`
//!
//! Under `cargo test -p zebra-core --benches` (no `--bench` or `--gungraun-run`
//! flag), each benchmark target runs once as an untimed smoke test so CI and
//! macOS environments without Valgrind still verify every benchmark compiles
//! and executes.

// Gungraun's macros expand to undocumented public items and slice indexing
// inside the generated dispatch table; bench setup builds fixed inputs where
// an unwrap failure is a failed bench.
#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::hint::black_box;

use zebra_core::deduce::{deduce, solves, Candidates};
use zebra_core::generate::generate;
use zebra_core::grid::Grid;
use zebra_core::params::{recommended_open_cap, Params};
use zebra_core::puzzle::Puzzle;
use zebra_core::solver::count_solutions;

fn fixed_seed(index: u8) -> [u8; 32] {
    std::array::from_fn(|i| {
        u8::try_from(i)
            .unwrap()
            .wrapping_add(index.wrapping_mul(53))
    })
}

fn setup_params(categories: u8, positions: u8, open: u8, seed_index: u8) -> Params {
    Params::new(categories, positions, open, fixed_seed(seed_index)).unwrap()
}

fn setup_puzzle(categories: u8, positions: u8) -> Puzzle {
    let open = recommended_open_cap(categories, positions) / 2;
    let seed = std::array::from_fn(|i| u8::try_from(i).unwrap().wrapping_mul(31).wrapping_add(7));
    generate(&Params::new(categories, positions, open, seed).unwrap()).unwrap()
}

fn run_deduce(puzzle: &Puzzle) -> Candidates {
    deduce(black_box(puzzle.board()), black_box(puzzle.clues()))
}

fn run_solves(puzzle: &Puzzle) -> Option<Grid> {
    solves(black_box(puzzle.board()), black_box(puzzle.clues()))
}

fn run_generate(params: &Params) -> Puzzle {
    generate(black_box(params)).unwrap()
}

fn run_count_solutions(puzzle: &Puzzle) -> u64 {
    count_solutions(black_box(puzzle.board()), black_box(puzzle.clues()), 2).unwrap()
}

mod gungraun_bench {
    use std::hint::black_box;

    use gungraun::{library_benchmark, library_benchmark_group, main};
    use zebra_core::deduce::Candidates;
    use zebra_core::grid::Grid;
    use zebra_core::params::{recommended_open_cap, Params};
    use zebra_core::puzzle::Puzzle;

    use super::{
        run_count_solutions, run_deduce, run_generate, run_solves, setup_params, setup_puzzle,
    };

    #[library_benchmark]
    #[bench::board_4x5(setup_puzzle(4, 5))]
    #[bench::board_5x6(setup_puzzle(5, 6))]
    #[bench::board_6x6(setup_puzzle(6, 6))]
    fn bench_deduce(puzzle: Puzzle) -> Candidates {
        black_box(run_deduce(&puzzle))
    }

    #[library_benchmark]
    #[bench::board_5x6(setup_puzzle(5, 6))]
    #[bench::board_6x6(setup_puzzle(6, 6))]
    fn bench_solves(puzzle: Puzzle) -> Option<Grid> {
        black_box(run_solves(&puzzle))
    }

    #[library_benchmark]
    #[bench::seed_5x6_open_0_s0(setup_params(5, 6, 0, 0))]
    #[bench::seed_5x6_open_cap_s0(setup_params(5, 6, recommended_open_cap(5, 6), 0))]
    #[bench::seed_5x6_open_half_s1(setup_params(5, 6, recommended_open_cap(5, 6) / 2, 1))]
    #[bench::seed_6x6_open_0_s0(setup_params(6, 6, 0, 0))]
    #[bench::seed_6x6_open_cap_s0(setup_params(6, 6, recommended_open_cap(6, 6), 0))]
    fn bench_generate_seeds(params: Params) -> Puzzle {
        black_box(run_generate(&params))
    }

    #[library_benchmark]
    #[bench::board_3x4(setup_puzzle(3, 4))]
    #[bench::board_4x4(setup_puzzle(4, 4))]
    fn bench_count_solutions(puzzle: Puzzle) -> u64 {
        black_box(run_count_solutions(&puzzle))
    }

    library_benchmark_group!(
        name = core_hot_paths;
        benchmarks = bench_deduce, bench_solves, bench_generate_seeds, bench_count_solutions
    );

    main!(library_benchmark_groups = core_hot_paths);

    pub fn run() {
        main();
    }
}

fn smoke_test() {
    for (c, p) in [(4, 5), (5, 6), (6, 6)] {
        let puzzle = setup_puzzle(c, p);
        assert!(run_deduce(&puzzle).is_solved());
        if c >= 5 {
            assert!(run_solves(&puzzle).is_some());
        }
    }
    for (c, p, o, s) in [
        (5, 6, 0, 0),
        (5, 6, recommended_open_cap(5, 6), 0),
        (5, 6, recommended_open_cap(5, 6) / 2, 1),
        (6, 6, 0, 0),
        (6, 6, recommended_open_cap(6, 6), 0),
    ] {
        let params = setup_params(c, p, o, s);
        let _ = black_box(run_generate(&params));
    }
    for (c, p) in [(3, 4), (4, 4)] {
        let puzzle = setup_puzzle(c, p);
        assert_eq!(run_count_solutions(&puzzle), 1);
    }
    println!("callgrind smoke test (zebra-core): ok");
}

fn main() {
    let use_gungraun = std::env::args()
        .skip(1)
        .any(|arg| arg == "--bench" || arg == "--gungraun-run");
    if use_gungraun {
        gungraun_bench::run();
    } else {
        smoke_test();
    }
}
