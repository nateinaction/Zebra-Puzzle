//! Deterministic heap allocation counts (blocks, total bytes, peak bytes) for
//! `zebra-core` hot paths, measured via `dhat::Alloc`.
//!
//! Run with:
//! `cargo bench -p zebra-core --bench allocations`
//! `cargo bench -p zebra-core --bench allocations -- --json`

// Bench setup builds fixed inputs, so a failed unwrap is a failed bench.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::hint::black_box;

use zebra_core::deduce::{deduce, solves};
use zebra_core::generate::generate;
use zebra_core::params::{recommended_open_cap, Params};
use zebra_core::puzzle::Puzzle;
use zebra_core::solver::count_solutions;

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const SIZES: [(u8, u8); 6] = [(3, 4), (4, 5), (5, 6), (6, 6), (6, 8), (8, 8)];
const SOLVER_SIZES: [(u8, u8); 2] = [(3, 4), (4, 4)];

struct AllocRow {
    name: String,
    total_blocks: u64,
    total_bytes: u64,
    max_blocks: usize,
    max_bytes: usize,
}

fn seed() -> [u8; 32] {
    std::array::from_fn(|i| u8::try_from(i).unwrap().wrapping_mul(31).wrapping_add(7))
}

fn params(categories: u8, positions: u8) -> Params {
    let open = recommended_open_cap(categories, positions) / 2;
    Params::new(categories, positions, open, seed()).unwrap()
}

fn puzzle(categories: u8, positions: u8) -> Puzzle {
    generate(&params(categories, positions)).unwrap()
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
    let mut rows = Vec::new();

    for (categories, positions) in SIZES {
        let p = params(categories, positions);
        rows.push(measure(
            format!("generate/{categories}x{positions}"),
            || generate(black_box(&p)).unwrap(),
        ));
    }

    for (categories, positions) in SIZES {
        let puz = puzzle(categories, positions);
        rows.push(measure(format!("deduce/{categories}x{positions}"), || {
            deduce(black_box(puz.board()), black_box(puz.clues()))
        }));
        rows.push(measure(format!("solves/{categories}x{positions}"), || {
            solves(black_box(puz.board()), black_box(puz.clues()))
        }));
    }

    for (categories, positions) in SOLVER_SIZES {
        let puz = puzzle(categories, positions);
        rows.push(measure(
            format!("count_solutions/{categories}x{positions}"),
            || count_solutions(black_box(puz.board()), black_box(puz.clues()), 2),
        ));
    }

    // Smoke-check that allocation tracking actually observed heap activity.
    assert!(
        rows.iter()
            .any(|row| row.total_blocks > 0 && row.total_bytes > 0),
        "dhat recorded zero allocations across all core hot paths"
    );

    print_report(&rows, json);
}
