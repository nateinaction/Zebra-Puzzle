//! Deterministic algorithmic work-count regression gate for `zebra_core`.
//!
//! Tracks aggregate `generate_with_stats` counters (`attempts`, `rounds`,
//! `deduce_calls`, `deduce_sweeps`) across a fixed multi-seed corpus spanning
//! small through large boards. Using pure work counts instead of wall-clock
//! timings keeps the gate zero-flake across CI hardware while immediately
//! catching generator and deduction regressions.

use zebra_core::generate_with_stats;
use zebra_core::params::{recommended_open_cap, Params};

#[derive(Clone, Copy, Debug)]
struct CorpusSpec {
    categories: u8,
    positions: u8,
    open_clues: fn(u8, u8) -> u8,
    seeds: &'static [u8],
    baseline: WorkTotals,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct WorkTotals {
    attempts: u32,
    rounds: u32,
    deduce_calls: u32,
    deduce_sweeps: u32,
}

impl WorkTotals {
    fn add(&mut self, attempts: u32, rounds: u32, deduce_calls: u32, deduce_sweeps: u32) {
        self.attempts = self.attempts.saturating_add(attempts);
        self.rounds = self.rounds.saturating_add(rounds);
        self.deduce_calls = self.deduce_calls.saturating_add(deduce_calls);
        self.deduce_sweeps = self.deduce_sweeps.saturating_add(deduce_sweeps);
    }
}

fn zero_open(_categories: u8, _positions: u8) -> u8 {
    0
}

fn half_open_cap(categories: u8, positions: u8) -> u8 {
    recommended_open_cap(categories, positions) / 2
}

fn full_open_cap(categories: u8, positions: u8) -> u8 {
    recommended_open_cap(categories, positions)
}

fn seed_bytes(n: u8) -> [u8; 32] {
    std::array::from_fn(|i| {
        let offset = u8::try_from(i).unwrap_or(0);
        n.wrapping_mul(31).wrapping_add(offset)
    })
}

/// Applies explicit percentage headroom (rounded up) to a deterministic baseline.
fn ceiling(baseline: u32, headroom_pct: u32) -> u32 {
    let extra = (u64::from(baseline) * u64::from(headroom_pct)).div_ceil(100);
    let total = u64::from(baseline).saturating_add(extra);
    u32::try_from(total).unwrap_or(u32::MAX)
}

const HEADROOM_PCT: u32 = 10;

// Measured baseline from `cargo test -p zebra-core --test work_counts -- --nocapture`
// for GENERATOR_VERSION = 3 (5-bucket pool with `Either`, stall-preferring
// kind-balanced prune under GAC + 6-sweep `Either` branch refutation, bounded
// retry for guaranteed branching deduction, and 50%-capped post-prune relaxation).
// Update these numbers only after verifying an intentional generator or
// deduction change.
const CORPUS: &[CorpusSpec] = &[
    CorpusSpec {
        categories: 3,
        positions: 4,
        open_clues: zero_open,
        seeds: &[1, 2, 3, 4, 5],
        baseline: WorkTotals {
            attempts: 18,
            rounds: 18,
            deduce_calls: 630,
            deduce_sweeps: 2237,
        },
    },
    CorpusSpec {
        categories: 3,
        positions: 4,
        open_clues: full_open_cap,
        seeds: &[1, 2, 3, 4, 5],
        baseline: WorkTotals {
            attempts: 118,
            rounds: 350,
            deduce_calls: 7424,
            deduce_sweeps: 20540,
        },
    },
    CorpusSpec {
        categories: 4,
        positions: 5,
        open_clues: zero_open,
        seeds: &[1, 2, 3, 4],
        baseline: WorkTotals {
            attempts: 6,
            rounds: 6,
            deduce_calls: 382,
            deduce_sweeps: 1789,
        },
    },
    CorpusSpec {
        categories: 4,
        positions: 5,
        open_clues: half_open_cap,
        seeds: &[1, 2, 3, 4],
        baseline: WorkTotals {
            attempts: 25,
            rounds: 45,
            deduce_calls: 2537,
            deduce_sweeps: 11752,
        },
    },
    CorpusSpec {
        categories: 5,
        positions: 6,
        open_clues: zero_open,
        seeds: &[1, 2, 3],
        baseline: WorkTotals {
            attempts: 3,
            rounds: 3,
            deduce_calls: 350,
            deduce_sweeps: 2431,
        },
    },
    CorpusSpec {
        categories: 5,
        positions: 6,
        open_clues: half_open_cap,
        seeds: &[1, 2, 3],
        baseline: WorkTotals {
            attempts: 7,
            rounds: 21,
            deduce_calls: 1658,
            deduce_sweeps: 10166,
        },
    },
    CorpusSpec {
        categories: 6,
        positions: 6,
        open_clues: zero_open,
        seeds: &[1, 2, 3],
        baseline: WorkTotals {
            attempts: 3,
            rounds: 3,
            deduce_calls: 430,
            deduce_sweeps: 2319,
        },
    },
    CorpusSpec {
        categories: 6,
        positions: 6,
        open_clues: full_open_cap,
        seeds: &[1, 2, 3],
        baseline: WorkTotals {
            attempts: 18,
            rounds: 112,
            deduce_calls: 8868,
            deduce_sweeps: 43213,
        },
    },
    CorpusSpec {
        categories: 6,
        positions: 8,
        open_clues: zero_open,
        seeds: &[1, 2],
        baseline: WorkTotals {
            attempts: 3,
            rounds: 3,
            deduce_calls: 669,
            deduce_sweeps: 4914,
        },
    },
    CorpusSpec {
        categories: 6,
        positions: 8,
        open_clues: full_open_cap,
        seeds: &[1, 2],
        baseline: WorkTotals {
            attempts: 7,
            rounds: 36,
            deduce_calls: 4347,
            deduce_sweeps: 23101,
        },
    },
];

fn check_metric(
    failures: &mut Vec<String>,
    scope: &str,
    metric: &str,
    actual: u32,
    baseline: u32,
    headroom_pct: u32,
) {
    let limit = ceiling(baseline, headroom_pct);
    if actual > limit {
        failures.push(format!(
            "{scope} {metric}: actual={actual} > limit={limit} (baseline={baseline}, +{headroom_pct}% headroom)"
        ));
    }
}

fn check_totals(failures: &mut Vec<String>, scope: &str, actual: WorkTotals, baseline: WorkTotals) {
    for (metric, actual_val, baseline_val) in [
        ("attempts", actual.attempts, baseline.attempts),
        ("rounds", actual.rounds, baseline.rounds),
        ("deduce_calls", actual.deduce_calls, baseline.deduce_calls),
        (
            "deduce_sweeps",
            actual.deduce_sweeps,
            baseline.deduce_sweeps,
        ),
    ] {
        check_metric(
            failures,
            scope,
            metric,
            actual_val,
            baseline_val,
            HEADROOM_PCT,
        );
    }
}

fn measure_spec(spec: &CorpusSpec, open: u8, scope: &str) -> Result<WorkTotals, String> {
    let mut actual = WorkTotals::default();
    for &seed_n in spec.seeds {
        let params = Params::new(spec.categories, spec.positions, open, seed_bytes(seed_n))
            .map_err(|err| format!("invalid corpus params for {scope} seed={seed_n}: {err:?}"))?;
        let (_puzzle, stats) = generate_with_stats(&params).map_err(|err| {
            format!("corpus puzzle generation failed for {scope} seed={seed_n}: {err:?}")
        })?;
        actual.add(
            stats.attempts,
            stats.rounds,
            stats.deduce_calls,
            stats.deduce_sweeps,
        );
    }
    Ok(actual)
}

#[test]
fn generator_work_counts_stay_within_baseline_bounds() {
    let mut aggregate = WorkTotals::default();
    let mut aggregate_baseline = WorkTotals::default();
    let mut failures = Vec::new();

    for spec in CORPUS {
        let open = (spec.open_clues)(spec.categories, spec.positions);
        let scope = format!("{}x{} open={open}", spec.categories, spec.positions);
        let actual = match measure_spec(spec, open, &scope) {
            Ok(totals) => totals,
            Err(err) => {
                failures.push(err);
                continue;
            }
        };

        eprintln!(
            "WORK_COUNT {scope} seeds={} attempts={} rounds={} deduce_calls={} deduce_sweeps={}",
            spec.seeds.len(),
            actual.attempts,
            actual.rounds,
            actual.deduce_calls,
            actual.deduce_sweeps,
        );

        check_totals(&mut failures, &scope, actual, spec.baseline);
        aggregate.add(
            actual.attempts,
            actual.rounds,
            actual.deduce_calls,
            actual.deduce_sweeps,
        );
        aggregate_baseline.add(
            spec.baseline.attempts,
            spec.baseline.rounds,
            spec.baseline.deduce_calls,
            spec.baseline.deduce_sweeps,
        );
    }

    eprintln!(
        "WORK_COUNT aggregate attempts={} rounds={} deduce_calls={} deduce_sweeps={}",
        aggregate.attempts, aggregate.rounds, aggregate.deduce_calls, aggregate.deduce_sweeps,
    );

    check_totals(&mut failures, "aggregate", aggregate, aggregate_baseline);
    assert!(
        failures.is_empty(),
        "generator work-count regression(s):\n{}",
        failures.join("\n")
    );
}
