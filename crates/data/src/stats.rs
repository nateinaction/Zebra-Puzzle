//! What the stats page shows: sums over finished puzzles, worked out from the
//! stored player data each time and never stored themselves.

use zebra_core::play::Failure;

use crate::{parse_size_key, parse_totals_key, totals_key, Detail, PlayerData, Tally};

/// Finished puzzles of one kind, or of every kind together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sums {
    /// Puzzles won.
    pub wins: u32,
    /// Puzzles lost.
    pub losses: u32,
    /// Wrong moves, or `None` where the failure setting checks no moves.
    pub wrong_moves: Option<u32>,
    /// Wins without a wrong move, or `None` where no moves are checked.
    pub flawless: Option<u32>,
    /// Seconds spent on timed puzzles, won or lost.
    pub seconds: u64,
    /// Average seconds of a timed win.
    pub average: Option<u64>,
    /// Seconds of the shortest timed win, if it is known.
    pub best: Option<u32>,
}

impl Sums {
    /// Puzzles finished.
    #[must_use]
    pub const fn played(&self) -> u32 {
        self.wins.saturating_add(self.losses)
    }

    /// Wins as a whole percentage of puzzles finished, rounded down, so that
    /// 100 means every one.
    #[must_use]
    pub fn win_percent(&self) -> Option<u8> {
        let played = u64::from(self.wins) + u64::from(self.losses);
        (u64::from(self.wins) * 100)
            .checked_div(played)
            .and_then(|share| u8::try_from(share).ok())
    }
}

/// The sums for one board size and failure setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindSums {
    /// Number of categories.
    pub categories: u8,
    /// Number of positions.
    pub positions: u8,
    /// The failure setting.
    pub failure: Failure,
    /// The sums.
    pub sums: Sums,
}

/// Timed wins of one kind, over every number of open clues.
#[derive(Clone, Copy, Debug, Default)]
struct Timed {
    solved: u64,
    seconds: u64,
    /// The lowest average of any one number of open clues. The shortest win can
    /// be no longer than this.
    ceiling: Option<u64>,
}

fn timed(data: &PlayerData, kind: (u8, u8, Failure)) -> Timed {
    data.times
        .by_kind
        .iter()
        .filter(|(key, _)| {
            let mut parts = key.split('/');
            let size = parts.next().and_then(parse_size_key);
            let failure = parts.nth(1).and_then(Failure::from_token);
            size == Some((kind.0, kind.1)) && failure == Some(kind.2)
        })
        .fold(Timed::default(), |sum, (_, tally)| Timed {
            solved: sum.solved.saturating_add(u64::from(tally.solved)),
            seconds: sum.seconds.saturating_add(tally.seconds),
            ceiling: match (sum.ceiling, tally.average()) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            },
        })
}

/// The shortest timed win. Wins timed before best times were kept left only
/// their sum: with one win that is the best, and otherwise a stored best longer
/// than an average cannot be the shortest, so it is not claimed to be.
fn best(detail: &Detail, timed: &Timed) -> Option<u32> {
    if timed.solved == 1 {
        return u32::try_from(timed.seconds).ok();
    }
    detail
        .best_seconds
        .filter(|&b| timed.ceiling.is_none_or(|ceiling| u64::from(b) <= ceiling))
}

fn sums(tally: Tally, detail: &Detail, timed: &Timed, failure: Failure) -> Sums {
    let (wrong_moves, flawless) = match failure {
        Failure::WarningOnly => (Some(detail.warnings), Some(detail.unaided_wins)),
        // The first wrong move is the loss, so no win has one.
        Failure::LossOnFail => (Some(tally.losses), Some(tally.wins)),
        Failure::Quiet => (None, None),
    };
    Sums {
        wins: tally.wins,
        losses: tally.losses,
        wrong_moves,
        flawless,
        seconds: timed.seconds.saturating_add(detail.lost_seconds),
        average: timed.seconds.checked_div(timed.solved),
        best: best(detail, timed),
    }
}

/// The sums for each kind of puzzle finished, smallest boards first.
#[must_use]
pub fn by_kind(data: &PlayerData) -> Vec<KindSums> {
    data.totals
        .by_kind
        .iter()
        .filter(|(_, tally)| tally.wins > 0 || tally.losses > 0)
        .filter_map(|(key, &tally)| {
            let (categories, positions, failure) = parse_totals_key(key)?;
            let detail = data
                .details
                .by_kind
                .get(&totals_key(categories, positions, failure))
                .copied()
                .unwrap_or_default();
            let timed = timed(data, (categories, positions, failure));
            Some(KindSums {
                categories,
                positions,
                failure,
                sums: sums(tally, &detail, &timed, failure),
            })
        })
        .collect()
}

/// Every kind together. There is no average or best here: times for boards of
/// different sizes do not compare.
#[must_use]
pub fn overall(kinds: &[KindSums]) -> Sums {
    let add = |a: Option<u32>, b: Option<u32>| match (a, b) {
        (Some(a), Some(b)) => Some(a.saturating_add(b)),
        (a, b) => a.or(b),
    };
    kinds.iter().fold(Sums::default(), |sum, kind| Sums {
        wins: sum.wins.saturating_add(kind.sums.wins),
        losses: sum.losses.saturating_add(kind.sums.losses),
        wrong_moves: add(sum.wrong_moves, kind.sums.wrong_moves),
        flawless: add(sum.flawless, kind.sums.flawless),
        seconds: sum.seconds.saturating_add(kind.sums.seconds),
        average: None,
        best: None,
    })
}

#[cfg(test)]
mod tests {
    use zebra_core::play::Failure;

    use super::{by_kind, overall, Sums};
    use crate::{record, record_details, record_time, GameResult, PlayerData, TimeTally};

    const UNAIDED: GameResult = GameResult::Win { unaided: true };
    const AIDED: GameResult = GameResult::Win { unaided: false };

    /// Finishes a 4x5 puzzle the way the front end records one.
    fn finish(
        data: &PlayerData,
        open: u8,
        failure: Failure,
        result: GameResult,
        warnings: u32,
        seconds: u32,
    ) -> PlayerData {
        let next = record(data, 4, 5, failure, result).expect("valid");
        let next = match result {
            GameResult::Win { .. } => {
                record_time(&next, 4, 5, open, failure, seconds).expect("valid")
            }
            GameResult::Loss => next,
        };
        record_details(&next, 4, 5, failure, result, warnings, Some(seconds)).expect("valid")
    }

    fn timing() -> PlayerData {
        let mut data = PlayerData::default();
        data.times.enabled = true;
        data
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_kind_sums_its_puzzles_over_every_number_of_open_clues() {
        let data = finish(&timing(), 3, Failure::WarningOnly, UNAIDED, 0, 100);
        let data = finish(&data, 1, Failure::WarningOnly, AIDED, 4, 301);
        let kinds = by_kind(&data);
        assert_eq!(kinds.len(), 1);
        assert_eq!(
            kinds[0].sums,
            Sums {
                wins: 2,
                losses: 0,
                wrong_moves: Some(4),
                flawless: Some(1),
                seconds: 401,
                average: Some(200),
                best: Some(100),
            }
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn each_failure_setting_says_only_what_it_can_know_of_wrong_moves() {
        let data = finish(&timing(), 3, Failure::LossOnFail, UNAIDED, 0, 60);
        let data = finish(&data, 3, Failure::LossOnFail, GameResult::Loss, 0, 20);
        let data = finish(&data, 3, Failure::Quiet, UNAIDED, 0, 50);
        let kinds = by_kind(&data);
        let of = |failure| {
            kinds
                .iter()
                .find(|k| k.failure == failure)
                .expect("a kind")
                .sums
        };
        let loss = of(Failure::LossOnFail);
        assert_eq!((loss.wrong_moves, loss.flawless), (Some(1), Some(1)));
        // Time played counts the loss; the average and the best do not.
        assert_eq!(
            (loss.seconds, loss.average, loss.best),
            (80, Some(60), Some(60))
        );
        let quiet = of(Failure::Quiet);
        assert_eq!((quiet.wrong_moves, quiet.flawless), (None, None));

        let all = overall(&kinds);
        assert_eq!((all.played(), all.wins, all.losses), (3, 2, 1));
        assert_eq!((all.wrong_moves, all.flawless), (Some(1), Some(1)));
        assert_eq!((all.seconds, all.win_percent()), (130, Some(66)));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_best_time_is_not_claimed_when_older_wins_must_have_been_shorter() {
        let mut old = timing();
        old = record(&old, 4, 5, Failure::Quiet, UNAIDED).expect("valid");
        old.times.by_kind.insert(
            "4x5/3/quiet".into(),
            TimeTally {
                solved: 1,
                seconds: 90,
            },
        );
        // One old win is its own best.
        assert_eq!(by_kind(&old)[0].sums.best, Some(90));
        // A slower one since leaves the old one best, but its time is gone.
        let slower = finish(&old, 3, Failure::Quiet, UNAIDED, 0, 500);
        assert_eq!(by_kind(&slower)[0].sums.best, None);
        let faster = finish(&slower, 3, Failure::Quiet, UNAIDED, 0, 40);
        assert_eq!(by_kind(&faster)[0].sums.best, Some(40));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn nothing_finished_sums_to_nothing() {
        let kinds = by_kind(&PlayerData::default());
        assert!(kinds.is_empty());
        assert_eq!(overall(&kinds), Sums::default());
        assert_eq!(overall(&kinds).win_percent(), None);
    }
}
