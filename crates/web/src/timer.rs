//! The optional timer: how long the puzzle in play has been on screen.
//!
//! It is an engagement feature (ADR 0003), so it is off until the player turns
//! it on, and while it is off nothing is counted, shown or saved. It counts
//! seconds only while the puzzle is open, showing, unobstructed by a modal,
//! and unfinished.

use std::time::Duration;

use leptos::prelude::*;
use leptos::wasm_bindgen::closure::Closure;
use leptos::wasm_bindgen::JsCast;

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

/// What the timer shows at one moment: a time, and how far round its dial is.
///
/// [`track`] counts and saves seconds played, whatever is on show; a reading is
/// worked out from that count. A timer that shows something else, such as the
/// time left of a limit, needs only another constructor here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The time in figures, in seconds.
    pub seconds: u64,
    /// How much of the dial is filled, out of [`Reading::of`].
    pub filled: u32,
    /// The whole dial. Never zero.
    pub of: u32,
}

impl Reading {
    /// The time played so far. The dial goes round once a minute.
    #[must_use]
    pub fn played(elapsed: u32) -> Self {
        Self {
            seconds: u64::from(elapsed),
            filled: elapsed % 60,
            of: 60,
        }
    }
}

/// The count to carry on from when the timer is on: what was saved for this
/// puzzle, or zero for one not begun. A puzzle begun without the timer is not
/// timed (`None`), since its time would be too short and spoil the average.
#[must_use]
pub fn starting(saved: Option<u32>, begun: bool) -> Option<u32> {
    resume_or_start(saved, None, begun)
}

/// The count to carry on from when the timer is turned on: saved storage time
/// first, then any elapsed seconds paused earlier in this same session before
/// toggling off, or zero if no move has been made yet.
#[must_use]
pub fn resume_or_start(saved: Option<u32>, paused: Option<u32>, begun: bool) -> Option<u32> {
    saved.or(paused).or((!begun).then_some(0))
}

/// Whether `seconds` should be written to `localStorage`: skips writing zero
/// before move 1 so opening a puzzle never writes storage until time advances
/// or play begins.
#[must_use]
pub const fn should_persist_time(seconds: u32, begun: bool) -> bool {
    seconds > 0 || begun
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
/// puzzle is on screen, unobstructed by overlays/modals, and unfinished.
pub fn track(
    puzzle: String,
    enabled: Memo<bool>,
    begun: impl Fn() -> bool + Copy + 'static,
    in_play: Memo<bool>,
) -> RwSignal<Option<u32>> {
    let puzzle = StoredValue::new(puzzle);
    let elapsed = RwSignal::new(None::<u32>);
    // Elapsed seconds remembered in memory only if the player toggles the timer
    // off mid-puzzle, so toggling back on resumes rather than permanently
    // disabling timing for the rest of this puzzle. While off, nothing is
    // counted, shown, or kept in localStorage (ADR 0003).
    let paused = StoredValue::new(None::<u32>);
    Effect::new(move |_| {
        if enabled.get() {
            let saved = puzzle.with_value(|id| storage::load_time(id));
            let already_begun = begun();
            let next = resume_or_start(saved, paused.get_value(), already_begun);
            paused.set_value(None);
            elapsed.set(next);
            if let Some(seconds) = next.filter(|&s| should_persist_time(s, already_begun)) {
                if saved.is_none() {
                    puzzle.with_value(|id| storage::save_time(id, seconds));
                }
            }
        } else {
            if let Some(current) = elapsed.get_untracked() {
                paused.set_value(Some(current));
            }
            elapsed.set(None);
            storage::forget_time();
        }
    });

    let hidden = RwSignal::new(tab_hidden());
    let visibility_listener = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|doc| {
            let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
                let _ = hidden.try_set(tab_hidden());
            });
            match doc
                .add_event_listener_with_callback("visibilitychange", cb.as_ref().unchecked_ref())
            {
                Ok(()) => Some((doc, cb)),
                Err(e) => {
                    tracing::warn!(error = ?e, "could not listen for tab visibility");
                    None
                }
            }
        });
    let visibility_slot = StoredValue::new_local(visibility_listener);
    on_cleanup(move || {
        if let Some((doc, cb)) = visibility_slot.try_update_value(Option::take).flatten() {
            if let Err(e) = doc.remove_event_listener_with_callback(
                "visibilitychange",
                cb.as_ref().unchecked_ref(),
            ) {
                tracing::warn!(error = ?e, "could not remove tab visibility listener");
            }
        }
    });

    let running =
        Memo::new(move |_| in_play.get() && !hidden.get() && elapsed.with(Option::is_some));
    let tick = move || {
        if running.try_get_untracked() != Some(true) {
            return;
        }
        let _ = elapsed.try_update(|count| *count = count.map(|n| n.saturating_add(1)));
        if let Some(seconds) = elapsed
            .try_get_untracked()
            .flatten()
            .filter(|&s| should_persist_time(s, begun()))
        {
            let _ = puzzle.try_with_value(|id| storage::save_time(id, seconds));
        }
    };
    let stop = move |handle: Option<IntervalHandle>| {
        if let Some(handle) = handle {
            handle.clear();
        }
    };
    let interval = StoredValue::new(None::<IntervalHandle>);
    // Generation guard ensures stale intervals can never double-count if a
    // browser or fake timer clock returns a handle id outside `i32`.
    let interval_gen = StoredValue::new(0u32);
    Effect::new(move |_| {
        stop(interval.try_get_value().flatten());
        let gen = interval_gen.try_get_value().unwrap_or(0).wrapping_add(1);
        let _ = interval_gen.try_set_value(gen);
        let next = if running.get() {
            // Without an interval the count stands still; play is not affected.
            set_interval_with_handle(
                move || {
                    if interval_gen.try_get_value() == Some(gen) {
                        tick();
                    }
                },
                Duration::from_secs(1),
            )
            .map_err(|e| tracing::warn!(error = ?e, "could not start the timer"))
            .ok()
        } else {
            None
        };
        let _ = interval.try_set_value(next);
    });
    on_cleanup(move || {
        let _ = interval_gen.try_update_value(|g| *g = g.wrapping_add(1));
        stop(interval.try_get_value().flatten());
    });
    elapsed
}

#[cfg(test)]
mod tests {
    use super::{clock, resume_or_start, should_persist_time, starting, Reading};

    #[test]
    fn seconds_read_as_a_clock() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(9), "0:09");
        assert_eq!(clock(754), "12:34");
        assert_eq!(clock(3600), "1:00:00");
        assert_eq!(clock(3_725), "1:02:05");
    }

    #[test]
    fn the_dial_goes_round_once_a_minute() {
        let dial = |elapsed| {
            let reading = Reading::played(elapsed);
            (reading.seconds, reading.filled, reading.of)
        };
        assert_eq!(dial(0), (0, 0, 60));
        assert_eq!(dial(45), (45, 45, 60));
        assert_eq!(dial(60), (60, 0, 60));
        assert_eq!(dial(3_725), (3_725, 5, 60));
    }

    #[test]
    fn only_a_puzzle_timed_from_its_first_move_is_timed() {
        assert_eq!(starting(None, false), Some(0));
        assert_eq!(starting(Some(40), true), Some(40));
        assert_eq!(starting(None, true), None);
    }

    #[test]
    fn toggling_off_and_back_on_resumes_paused_elapsed_time() {
        // Mid-puzzle toggle off -> on preserves elapsed seconds even after move 1.
        assert_eq!(resume_or_start(None, Some(27), true), Some(27));
        // Before move 1, toggling off -> on preserves elapsed seconds instead of resetting to 0.
        assert_eq!(resume_or_start(None, Some(12), false), Some(12));
        // Saved storage takes precedence over paused memory if both exist.
        assert_eq!(resume_or_start(Some(50), Some(12), true), Some(50));
        // A puzzle started without the timer and already begun still stays untimed.
        assert_eq!(resume_or_start(None, None, true), None);
    }

    #[test]
    fn zero_before_move_one_is_not_persisted_to_storage() {
        assert!(!should_persist_time(0, false));
        assert!(should_persist_time(1, false));
        assert!(should_persist_time(0, true));
        assert!(should_persist_time(42, true));
    }
}
