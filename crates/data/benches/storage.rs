//! What saving and loading the player's data costs: the JSON written on every
//! finished puzzle and setting change, and read back at start and on import.
//!
//! Native numbers only; see `docs/benchmarks.md`.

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

use criterion::{criterion_group, criterion_main, Criterion};
use zebra_core::play::Failure;
use zebra_data::{default_open, from_json, preview, record, to_json, GameResult, PlayerData};

/// A player with a result recorded for every size and failure setting the
/// game offers, which is as full as the totals get.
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

fn storage(c: &mut Criterion) {
    let fresh = PlayerData::default();
    let used = well_used();
    let fresh_json = to_json(&fresh).unwrap();
    let used_json = to_json(&used).unwrap();

    let mut group = c.benchmark_group("data");
    for (id, data, json) in [("fresh", &fresh, &fresh_json), ("used", &used, &used_json)] {
        group.bench_function(format!("to_json/{id}"), |b| {
            b.iter(|| to_json(black_box(data)));
        });
        group.bench_function(format!("from_json/{id}"), |b| {
            b.iter(|| from_json(black_box(json)));
        });
    }
    group.bench_function("record", |b| {
        b.iter(|| {
            record(
                black_box(&used),
                4,
                5,
                Failure::WarningOnly,
                GameResult::Win { unaided: false },
            )
        });
    });
    group.bench_function("preview", |b| b.iter(|| preview(black_box(&used))));
    group.bench_function("default_open", |b| {
        b.iter(|| default_open(black_box(&used), 4, 5));
    });
    group.finish();
}

criterion_group!(benches, storage);
criterion_main!(benches);
