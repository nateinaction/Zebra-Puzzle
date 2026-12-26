//! Seed-spread latency runner (min, p50, p95, max, mean) for `generate` across
//! `5x6`, `6x6`, `6x8`, `8x8`, `12x8`, `16x9`, `24x9`, and `41x9` boards at `open = 0` and
//! `open = recommended_open_cap(c, p)`.
//!
//! Run full 32-seed spread in release mode:
//! `cargo bench -p zebra-core --bench generate_spread`
//! `cargo bench -p zebra-core --bench generate_spread -- --seeds 64`
//! `cargo bench -p zebra-core --bench generate_spread -- --json`
//!
//! Under `cargo test -p zebra-core --benches` (no `--bench` flag and no
//! explicit `--seeds`), runs a fast 2-seed smoke check per configuration so CI
//! stays quick in debug builds.

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::hint::black_box;
use std::time::Instant;

use zebra_core::generate::generate;
use zebra_core::params::{recommended_open_cap, Params};

/// Board sizes covered by the spread corpus: medium up to the largest supported (`41x9`).
const SPREAD_SIZES: [(u8, u8); 8] = [
    (5, 6),
    (6, 6),
    (6, 8),
    (8, 8),
    (12, 8),
    (16, 9),
    (24, 9),
    (41, 9),
];
/// Default seed count for `cargo bench` runs.
const DEFAULT_BENCH_SEEDS: usize = 32;
/// Small seed count for untimed `cargo test --benches` smoke checks in debug mode.
const SMOKE_SEEDS: usize = 2;
/// Upper bound on seeds accepted by `--seeds` to keep runs bounded.
const MAX_SEEDS: usize = 128;

struct SpreadRow {
    size: String,
    open_label: &'static str,
    open: u8,
    seeds: usize,
    succeeded: usize,
    min_us: u128,
    p50_us: u128,
    p95_us: u128,
    max_us: u128,
    mean_us: u128,
}

fn corpus_seed(index: usize) -> [u8; 32] {
    let tag = u8::try_from(index & 0xff).unwrap();
    let high = u8::try_from((index >> 8) & 0xff).unwrap();
    std::array::from_fn(|i| {
        u8::try_from(i)
            .unwrap()
            .wrapping_add(tag.wrapping_mul(53))
            .wrapping_add(high.wrapping_mul(17))
    })
}

/// Nearest-rank percentile on a non-empty sorted slice, using integer math only.
fn percentile_us(sorted: &[u128], pct: usize) -> u128 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (sorted.len() * pct).div_ceil(100);
    let idx = rank.saturating_sub(1).min(sorted.len() - 1);
    sorted.get(idx).copied().unwrap_or(0)
}

fn format_ms(us: u128) -> String {
    let hundredths = (us + 5) / 10;
    let whole = hundredths / 100;
    let frac = hundredths % 100;
    format!("{whole}.{frac:02}")
}

fn measure_config(
    categories: u8,
    positions: u8,
    open_label: &'static str,
    open: u8,
    seed_count: usize,
) -> SpreadRow {
    let mut times_us = Vec::with_capacity(seed_count);
    let mut succeeded = 0usize;
    let cell_count = usize::from(categories) * usize::from(positions);
    assert!(
        usize::from(open) <= cell_count,
        "open count {open} exceeds board cells {cell_count} for {categories}x{positions}"
    );

    for idx in 0..seed_count {
        let params = Params::new(categories, positions, open, corpus_seed(idx)).unwrap();
        let start = Instant::now();
        let outcome = black_box(generate(black_box(&params)));
        let elapsed_us = start.elapsed().as_micros();
        if outcome.is_ok() {
            succeeded += 1;
            times_us.push(elapsed_us);
        }
    }

    times_us.sort_unstable();
    let min_us = times_us.first().copied().unwrap_or(0);
    let max_us = times_us.last().copied().unwrap_or(0);
    let p50_us = percentile_us(&times_us, 50);
    let p95_us = percentile_us(&times_us, 95);
    let total_us: u128 = times_us.iter().copied().sum();
    let mean_us = total_us.checked_div(times_us.len() as u128).unwrap_or(0);

    SpreadRow {
        size: format!("{categories}x{positions}"),
        open_label,
        open,
        seeds: seed_count,
        succeeded,
        min_us,
        p50_us,
        p95_us,
        max_us,
        mean_us,
    }
}

fn parse_seeds(args: &[String], is_bench: bool) -> usize {
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        if let Some(value) = arg.strip_prefix("--seeds=") {
            return value
                .parse::<usize>()
                .unwrap_or(DEFAULT_BENCH_SEEDS)
                .clamp(1, MAX_SEEDS);
        }
        if arg == "--seeds" {
            if let Some(value) = iter.next() {
                return value
                    .parse::<usize>()
                    .unwrap_or(DEFAULT_BENCH_SEEDS)
                    .clamp(1, MAX_SEEDS);
            }
        }
    }
    if is_bench {
        DEFAULT_BENCH_SEEDS
    } else {
        SMOKE_SEEDS
    }
}

fn print_report(rows: &[SpreadRow], json: bool) {
    if json {
        println!("[");
        for (i, row) in rows.iter().enumerate() {
            let comma = if i + 1 == rows.len() { "" } else { "," };
            println!(
                "  {{\"size\":\"{}\",\"open_mode\":\"{}\",\"open\":{},\"seeds\":{},\"succeeded\":{},\"min_us\":{},\"p50_us\":{},\"p95_us\":{},\"max_us\":{},\"mean_us\":{}}}{comma}",
                row.size,
                row.open_label,
                row.open,
                row.seeds,
                row.succeeded,
                row.min_us,
                row.p50_us,
                row.p95_us,
                row.max_us,
                row.mean_us,
            );
        }
        println!("]");
        return;
    }

    println!(
        "{:<6} {:<8} {:>4} {:>7} {:>9} {:>9} {:>9} {:>9} {:>9}",
        "size",
        "open_cfg",
        "open",
        "ok/all",
        "min(ms)",
        "p50(ms)",
        "p95(ms)",
        "max(ms)",
        "mean(ms)"
    );
    for row in rows {
        println!(
            "{:<6} {:<8} {:>4} {:>3}/{:<3} {:>9} {:>9} {:>9} {:>9} {:>9}",
            row.size,
            row.open_label,
            row.open,
            row.succeeded,
            row.seeds,
            format_ms(row.min_us),
            format_ms(row.p50_us),
            format_ms(row.p95_us),
            format_ms(row.max_us),
            format_ms(row.mean_us),
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let is_bench = args.iter().skip(1).any(|arg| arg == "--bench");
    let json = args.iter().skip(1).any(|arg| arg == "--json");
    let seed_count = parse_seeds(&args, is_bench);

    let mut rows = Vec::with_capacity(SPREAD_SIZES.len() * 2);
    for (categories, positions) in SPREAD_SIZES {
        let cap = recommended_open_cap(categories, positions);
        rows.push(measure_config(
            categories, positions, "open_0", 0, seed_count,
        ));
        rows.push(measure_config(
            categories, positions, "open_cap", cap, seed_count,
        ));
    }

    assert!(
        rows.iter().all(|row| row.succeeded > 0),
        "every (size, open) configuration must generate at least one valid puzzle"
    );

    print_report(&rows, json);
}
