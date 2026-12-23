//! Deterministic Callgrind instruction and cache-count benchmarks for
//! `zebra-data` hot paths (`to_json`, `from_json`), powered by `gungraun`.
//!
//! Run under Linux with `valgrind` and `gungraun-runner` installed:
//! `cargo bench -p zebra-data --bench callgrind`
//!
//! Under `cargo test -p zebra-data --benches` (no `--bench` or `--gungraun-run`
//! flag), each benchmark target runs once as an untimed smoke test so CI and
//! macOS environments without Valgrind still verify every benchmark compiles
//! and executes.

#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::hint::black_box;

use zebra_core::play::Failure;
use zebra_data::{from_json, record, to_json, GameResult, PlayerData};

fn well_used() -> PlayerData {
    (3..=6)
        .flat_map(|categories| (4..=6).map(move |positions| (categories, positions)))
        .flat_map(|size| Failure::ALL.map(|failure| (size, failure)))
        .fold(
            PlayerData::default(),
            |data, ((categories, positions), failure)| {
                let won = record(
                    &data,
                    categories,
                    positions,
                    failure,
                    GameResult::Win { unaided: true },
                )
                .unwrap();
                record(&won, categories, positions, failure, GameResult::Loss).unwrap()
            },
        )
}

fn setup_json(used: bool) -> String {
    let data = if used {
        well_used()
    } else {
        PlayerData::default()
    };
    to_json(&data).unwrap()
}

fn run_to_json(data: &PlayerData) -> String {
    to_json(black_box(data)).unwrap()
}

fn run_from_json(json: &str) -> PlayerData {
    from_json(black_box(json)).unwrap()
}

mod gungraun_bench {
    use std::hint::black_box;

    use gungraun::{library_benchmark, library_benchmark_group, main};
    use zebra_data::PlayerData;

    use super::{run_from_json, run_to_json, setup_json, well_used};

    #[library_benchmark]
    #[bench::fresh(PlayerData::default())]
    #[bench::used(well_used())]
    fn bench_to_json(data: PlayerData) -> String {
        black_box(run_to_json(&data))
    }

    #[library_benchmark]
    #[bench::fresh(setup_json(false))]
    #[bench::used(setup_json(true))]
    fn bench_from_json(json: String) -> PlayerData {
        black_box(run_from_json(&json))
    }

    library_benchmark_group!(
        name = data_hot_paths;
        benchmarks = bench_to_json, bench_from_json
    );

    main!(library_benchmark_groups = data_hot_paths);

    pub fn run() {
        main();
    }
}

fn smoke_test() {
    for data in [PlayerData::default(), well_used()] {
        let json = run_to_json(&data);
        let decoded = run_from_json(&json);
        assert_eq!(decoded, data);
    }
    println!("callgrind smoke test (zebra-data): ok");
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
