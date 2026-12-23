//! Deterministic heap allocation counts (blocks, total bytes, peak bytes) for
//! `zebra-data` JSON serialization, parsing, and player stats updates.
//!
//! Run with:
//! `cargo bench -p zebra-data --bench allocations`
//! `cargo bench -p zebra-data --bench allocations -- --json`

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::hint::black_box;

use zebra_core::play::Failure;
use zebra_data::{default_open, from_json, preview, record, to_json, GameResult, PlayerData};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

struct AllocRow {
    name: String,
    total_blocks: u64,
    total_bytes: u64,
    max_blocks: usize,
    max_bytes: usize,
}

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

fn measure<T>(name: String, f: impl FnOnce() -> T) -> AllocRow {
    let stats = {
        let _profiler = dhat::Profiler::builder().testing().build();
        let value = black_box(f());
        let stats = dhat::HeapStats::get();
        drop(value);
        stats
    };
    AllocRow {
        name,
        total_blocks: stats.total_blocks,
        total_bytes: stats.total_bytes,
        max_blocks: stats.max_blocks,
        max_bytes: stats.max_bytes,
    }
}

fn print_report(rows: &[AllocRow], json: bool) {
    if json {
        println!("[");
        for (i, row) in rows.iter().enumerate() {
            let comma = if i + 1 == rows.len() { "" } else { "," };
            println!(
                "  {{\"name\":\"{}\",\"total_blocks\":{},\"total_bytes\":{},\"max_blocks\":{},\"max_bytes\":{}}}{comma}",
                row.name, row.total_blocks, row.total_bytes, row.max_blocks, row.max_bytes
            );
        }
        println!("]");
        return;
    }

    println!(
        "{:<28} {:>12} {:>14} {:>12} {:>14}",
        "benchmark", "total_blocks", "total_bytes", "max_blocks", "max_bytes"
    );
    for row in rows {
        println!(
            "{:<28} {:>12} {:>14} {:>12} {:>14}",
            row.name, row.total_blocks, row.total_bytes, row.max_blocks, row.max_bytes
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let json = args.iter().any(|arg| arg == "--json");

    let fresh = PlayerData::default();
    let used = well_used();
    let fresh_json = to_json(&fresh).unwrap();
    let used_json = to_json(&used).unwrap();

    let mut rows = Vec::new();
    for (id, data, json_text) in [("fresh", &fresh, &fresh_json), ("used", &used, &used_json)] {
        rows.push(measure(format!("data/to_json/{id}"), || {
            to_json(black_box(data)).unwrap()
        }));
        rows.push(measure(format!("data/from_json/{id}"), || {
            from_json(black_box(json_text)).unwrap()
        }));
    }
    rows.push(measure("data/record".to_string(), || {
        record(
            black_box(&used),
            4,
            5,
            Failure::WarningOnly,
            GameResult::Win { unaided: false },
        )
        .unwrap()
    }));
    rows.push(measure("data/preview".to_string(), || {
        preview(black_box(&used))
    }));
    rows.push(measure("data/default_open".to_string(), || {
        default_open(black_box(&used), 4, 5)
    }));

    assert!(
        rows.iter()
            .any(|row| row.total_blocks > 0 && row.total_bytes > 0),
        "dhat recorded zero allocations across all data hot paths"
    );

    print_report(&rows, json);
}
