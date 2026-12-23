//! Deterministic Callgrind instruction and cache-count benchmarks for
//! `zebra-text` hot paths (`text_new`, `clue_all`), powered by `gungraun`.
//!
//! Run under Linux with `valgrind` and `gungraun-runner` installed:
//! `cargo bench -p zebra-text --bench callgrind`
//!
//! Under `cargo test -p zebra-text --benches` (no `--bench` or `--gungraun-run`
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

use zebra_core::generate::generate;
use zebra_core::grid::Tile;
use zebra_core::language::Language;
use zebra_core::params::{recommended_open_cap, Params};
use zebra_core::puzzle::Puzzle;
use zebra_core::tiles::{builtin, draw_families, Family, Name};
use zebra_text::Text;

const CATEGORIES: u8 = 5;
const POSITIONS: u8 = 6;

struct ClueAllInput {
    language: Language,
    turned: bool,
    text: Text,
    puzzle: Puzzle,
    families: Vec<Family>,
}

fn setup_clue_all(language: Language, turned: bool) -> ClueAllInput {
    let seed = std::array::from_fn(|i| u8::try_from(i).unwrap().wrapping_mul(31).wrapping_add(7));
    let open = recommended_open_cap(CATEGORIES, POSITIONS) / 2;
    let puzzle = generate(&Params::new(CATEGORIES, POSITIONS, open, seed).unwrap()).unwrap();
    let sets = builtin();
    let ids: Vec<&str> = sets.iter().map(|s| s.id.as_str()).collect();
    let families = draw_families(&sets, &ids, CATEGORIES, 0)
        .unwrap()
        .into_iter()
        .map(|drawn| drawn.family.clone())
        .collect();
    let text = Text::new(language).unwrap();
    ClueAllInput {
        language,
        turned,
        text,
        puzzle,
        families,
    }
}

fn run_text_new(language: Language) -> Text {
    Text::new(black_box(language)).unwrap()
}

fn run_clue_all(input: &ClueAllInput) -> Vec<String> {
    let name = |t: Tile| -> Option<Name> {
        Some(
            input
                .families
                .get(usize::from(t.category))?
                .tiles
                .get(usize::from(t.index))?
                .names
                .get(input.language)
                .clone(),
        )
    };
    input
        .puzzle
        .clues()
        .iter()
        .map(|clue| {
            input
                .text
                .clue_turned(black_box(clue), input.turned, name)
                .unwrap()
        })
        .collect()
}

mod gungraun_bench {
    use std::hint::black_box;

    use gungraun::{library_benchmark, library_benchmark_group, main};
    use zebra_core::language::Language;
    use zebra_text::Text;

    use super::{run_clue_all, run_text_new, setup_clue_all, ClueAllInput};

    #[library_benchmark]
    #[bench::en(Language::English)]
    #[bench::es(Language::Spanish)]
    #[bench::ru(Language::Russian)]
    fn bench_text_new(language: Language) -> Text {
        black_box(run_text_new(language))
    }

    #[library_benchmark]
    #[bench::en_upright(setup_clue_all(Language::English, false))]
    #[bench::en_turned(setup_clue_all(Language::English, true))]
    #[bench::es_upright(setup_clue_all(Language::Spanish, false))]
    #[bench::de_upright(setup_clue_all(Language::German, false))]
    #[bench::ru_upright(setup_clue_all(Language::Russian, false))]
    fn bench_clue_all(input: ClueAllInput) -> Vec<String> {
        black_box(run_clue_all(&input))
    }

    library_benchmark_group!(
        name = text_hot_paths;
        benchmarks = bench_text_new, bench_clue_all
    );

    main!(library_benchmark_groups = text_hot_paths);

    pub fn run() {
        main();
    }
}

fn smoke_test() {
    for language in [Language::English, Language::Spanish, Language::Russian] {
        let _ = black_box(run_text_new(language));
    }
    for (language, turned) in [
        (Language::English, false),
        (Language::English, true),
        (Language::Spanish, false),
        (Language::German, false),
        (Language::Russian, false),
    ] {
        let input = setup_clue_all(language, turned);
        let worded = run_clue_all(&input);
        assert_eq!(worded.len(), input.puzzle.clues().len());
    }
    println!("callgrind smoke test (zebra-text): ok");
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
