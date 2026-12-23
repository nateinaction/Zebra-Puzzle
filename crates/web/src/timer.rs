//! The optional timer: how long the puzzle in play has been on screen.
//!
//! It is an engagement feature (ADR 0003), so it is off until the player turns
//! it on, and while it is off nothing is counted, shown or saved. It counts
//! seconds only while the puzzle is open, showing and unfinished.

use std::time::Duration;

use leptos::prelude::*;

use crate::storage;

/// Seconds as a clock reads: `m:ss`, or `h:mm:ss` from an hour on.
#[must_use]
pub fn clock(seconds: u64) -> String {
    let (hours, minutes, rest) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{rest:02}")
    } else {
        format!("{minutes}:{rest:02}")
    }
}

/// The count to carry on from when the timer is on: what was saved for this
/// puzzle, or zero for one not begun. A puzzle begun without the timer is not
/// timed (`None`), since its time would be too short and spoil the average.
#[must_use]
pub fn starting(saved: Option<u32>, begun: bool) -> Option<u32> {
    saved.or((!begun).then_some(0))
}

/// Whether the browser tab is out of sight.
fn tab_hidden() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .is_some_and(|d| d.hidden())
}

/// Counts the seconds spent on a puzzle, or holds `None` while it is not timed.
///
/// `begun` says whether any move has been made, and `in_play` whether the
/// puzzle is on screen and unfinished.
pub fn track(
    puzzle: String,
    enabled: Memo<bool>,
    begun: impl Fn() -> bool + 'static,
    in_play: Memo<bool>,
) -> RwSignal<Option<u32>> {
    let puzzle = StoredValue::new(puzzle);
    let elapsed = RwSignal::new(None::<u32>);
    Effect::new(move |_| {
        if enabled.get() {
            let saved = puzzle.with_value(|id| storage::load_time(id));
            elapsed.set(starting(saved, begun()));
        } else {
            elapsed.set(None);
            storage::forget_time();
        }
    });

    let hidden = RwSignal::new(tab_hidden());
    let on_visibility =
        window_event_listener_untyped("visibilitychange", move |_| hidden.set(tab_hidden()));
    on_cleanup(move || on_visibility.remove());

    let running =
        Memo::new(move |_| in_play.get() && !hidden.get() && elapsed.with(Option::is_some));
    let tick = move || {
        elapsed.update(|count| *count = count.map(|n| n.saturating_add(1)));
        if let Some(seconds) = elapsed.get_untracked() {
            puzzle.with_value(|id| storage::save_time(id, seconds));
        }
    };
    let stop = move |handle: Option<IntervalHandle>| {
        if let Some(handle) = handle {
            handle.clear();
        }
    };
    let interval = StoredValue::new(None::<IntervalHandle>);
    Effect::new(move |_| {
        stop(interval.get_value());
        interval.set_value(if running.get() {
            // Without an interval the count stands still; play is not affected.
            set_interval_with_handle(tick, Duration::from_secs(1))
                .map_err(|e| tracing::warn!(error = ?e, "could not start the timer"))
                .ok()
        } else {
            None
        });
    });
    on_cleanup(move || stop(interval.try_get_value().flatten()));
    elapsed
}

#[cfg(test)]
mod tests {
    use super::{clock, starting};

    #[test]
    fn seconds_read_as_a_clock() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(9), "0:09");
        assert_eq!(clock(754), "12:34");
        assert_eq!(clock(3600), "1:00:00");
        assert_eq!(clock(3_725), "1:02:05");
    }

    #[test]
    fn only_a_puzzle_timed_from_its_first_move_is_timed() {
        assert_eq!(starting(None, false), Some(0));
        assert_eq!(starting(Some(40), true), Some(40));
        assert_eq!(starting(None, true), None);
    }
}
