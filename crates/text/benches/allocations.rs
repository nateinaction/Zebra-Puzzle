//! Deterministic heap allocation counts (blocks, total bytes, peak bytes) for
//! `zebra-text` hot paths: loading all six languages (matching `Texts::load` in
//! `zebra-web`) and wording every clue of a 5x6 puzzle.
//!
//! Run with:
//! `cargo bench -p zebra-text --bench allocations`
//! `cargo bench -p zebra-text --bench allocations -- --json`

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::hint::black_box;

use zebra_core::generate::generate;
use zebra_core::grid::Tile;
use zebra_core::language::Language;
use zebra_core::params::{recommended_open_cap, Params};
use zebra_core::tiles::{builtin, draw_families, Name};
use zebra_text::Text;

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

const CATEGORIES: u8 = 5;
const POSITIONS: u8 = 6;

struct AllocRow {
    name: String,
    total_blocks: u64,
    total_bytes: u64,
    max_blocks: usize,
    max_bytes: usize,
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

    rows.push(measure("texts_load/all".to_string(), || {
        Language::ALL
            .into_iter()
            .map(|language| Text::new(black_box(language)).unwrap())
            .collect::<Vec<_>>()
    }));

    for language in Language::ALL {
        rows.push(measure(format!("text_new/{}", language.tag()), || {
            Text::new(black_box(language)).unwrap()
        }));
    }

    let seed = std::array::from_fn(|i| u8::try_from(i).unwrap().wrapping_mul(31).wrapping_add(7));
    let open = recommended_open_cap(CATEGORIES, POSITIONS) / 2;
    let puzzle = generate(&Params::new(CATEGORIES, POSITIONS, open, seed).unwrap()).unwrap();
    let sets = builtin();
    let ids: Vec<&str> = sets.iter().map(|s| s.id.as_str()).collect();
    let families = draw_families(&sets, &ids, CATEGORIES, 0).unwrap();

    for language in Language::ALL {
        let text = Text::new(language).unwrap();
        let name = |t: Tile| -> Option<Name> {
            Some(
                families
                    .get(usize::from(t.category))?
                    .family
                    .tiles
                    .get(usize::from(t.index))?
                    .names
                    .get(language)
                    .clone(),
            )
        };
        for turned in [false, true] {
            let suffix = if turned { "/turned" } else { "" };
            rows.push(measure(
                format!("clue_all/{}{suffix}", language.tag()),
                || {
                    puzzle
                        .clues()
                        .iter()
                        .map(|clue| text.clue_turned(black_box(clue), turned, name).unwrap())
                        .collect::<Vec<_>>()
                },
            ));
        }
    }

    assert!(
        rows.iter()
            .all(|row| row.total_blocks > 0 && row.total_bytes > 0),
        "dhat recorded zero allocations for a text hot path"
    );

    print_report(&rows, json);
}
