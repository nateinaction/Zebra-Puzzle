//! What the page pays for words: loading each language once at start, and
//! wording every clue of a puzzle, which the page repeats on each redraw and
//! each change of language or board orientation.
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

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use zebra_core::generate::generate;
use zebra_core::grid::Tile;
use zebra_core::language::Language;
use zebra_core::params::{recommended_open_cap, Params};
use zebra_core::tiles::{builtin, draw_families, Name};
use zebra_text::Text;

const CATEGORIES: u8 = 5;
const POSITIONS: u8 = 6;

/// Loading a language parses its message file. The page does all six at start.
fn loading(c: &mut Criterion) {
    let mut group = c.benchmark_group("text_new");
    for language in Language::ALL {
        group.bench_with_input(
            BenchmarkId::from_parameter(language.tag()),
            &language,
            |b, language| b.iter(|| Text::new(black_box(*language))),
        );
    }
    group.finish();
}

/// Every clue of one fixed puzzle, worded in each language, upright and turned.
fn clues(c: &mut Criterion) {
    let seed = std::array::from_fn(|i| u8::try_from(i).unwrap().wrapping_mul(31).wrapping_add(7));
    let open = recommended_open_cap(CATEGORIES, POSITIONS) / 2;
    let puzzle = generate(&Params::new(CATEGORIES, POSITIONS, open, seed).unwrap()).unwrap();
    let sets = builtin();
    let ids: Vec<&str> = sets.iter().map(|s| s.id.as_str()).collect();
    let families = draw_families(&sets, &ids, CATEGORIES, 0).unwrap();

    let mut group = c.benchmark_group("clue_all");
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
            let id = format!("{}{}", language.tag(), if turned { "/turned" } else { "" });
            group.bench_function(id, |b| {
                b.iter(|| {
                    puzzle
                        .clues()
                        .iter()
                        .map(|clue| text.clue_turned(black_box(clue), turned, name))
                        .collect::<Vec<_>>()
                });
            });
        }
    }
    group.finish();
}

criterion_group!(benches, loading, clues);
criterion_main!(benches);
