//! How the optional timer looks: a small dial, the time, and after a win the
//! average for that kind of puzzle.
//!
//! It draws a [`Reading`] and knows nothing of how the time is counted.

use leptos::prelude::*;
use zebra_core::play::Status;
use zebra_text::Arg;

use crate::i18n::I18n;
use crate::timer::{clock, Reading};
use crate::ui::boxed_fn;

/// The words before and after `value` in a translated line, so the value can
/// be set in its own type while each language keeps its own word order. A line
/// that lacks the value is all label.
#[must_use]
pub fn around(line: &str, value: &str) -> (String, String) {
    let (before, after) = line.split_once(value).unwrap_or((line, ""));
    (before.to_string(), after.to_string())
}

/// The `data-status` value the style sheet colours the timer by.
const fn status_attr(status: Status) -> &'static str {
    match status {
        Status::InProgress => "in-progress",
        Status::Won => "won",
        Status::Lost => "lost",
    }
}

/// A translated line holding one time, with the time standing out.
fn figure(i18n: I18n, message: &'static str, seconds: u64) -> impl IntoView {
    let time = clock(seconds);
    let (before, after) = around(&i18n.say(message, &[("time", Arg::from(&time))]), &time);
    view! {
        <span class="timer-label">{before}</span>
        <span class="timer-time">{time}</span>
        <span class="timer-label">{after}</span>
    }
}

/// The timer. Show it only when the player has turned it on and the puzzle is
/// being timed.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn TimerView(
    /// The language in force.
    i18n: I18n,
    /// What the timer reads now.
    reading: Signal<Reading>,
    /// Whether the puzzle is still in play, and how it ended if not.
    status: Signal<Status>,
    /// The average to compare with, once there is one to show.
    average: Signal<Option<u64>>,
) -> impl IntoView {
    // Drawn with SVG attributes, as the Content Security Policy forbids inline styles.
    let arc = move || {
        let Reading { filled, of, .. } = reading.get();
        format!("{filled} {of}")
    };
    view! {
        <div class="timer" data-status=boxed_fn(Box::new(move || status_attr(status.get())))>
            <svg class="timer-dial" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M9.5 1.5h5M12 1.5v3" />
                <circle class="timer-track" cx="12" cy="13.5" r="8.5" />
                <circle
                    class="timer-arc"
                    cx="12"
                    cy="13.5"
                    r="8.5"
                    transform="rotate(-90 12 13.5)"
                    pathLength=boxed_fn(Box::new(move || reading.get().of.to_string()))
                    stroke-dasharray=boxed_fn(Box::new(arc))
                />
            </svg>
            <span role="timer">
                {boxed_fn(Box::new(move || figure(i18n, "timer-value", reading.get().seconds)))}
            </span>
            " "
            {boxed_fn(Box::new(move || {
                average.get().map(|seconds| {
                    view! { <span class="timer-average">{figure(i18n, "timer-average", seconds)}</span> }
                })
            }))}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::around;

    #[test]
    fn a_line_splits_around_its_time_wherever_a_language_puts_it() {
        let split = |line, value| {
            let (before, after) = around(line, value);
            format!("{before}|{after}")
        };
        assert_eq!(split("Time: 0:42", "0:42"), "Time: |");
        assert_eq!(split("0:42 played", "0:42"), "| played");
        assert_eq!(split("Time", "0:42"), "Time|");
    }
}
