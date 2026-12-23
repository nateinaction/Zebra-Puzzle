//! Four short cues, synthesised in the browser. No audio files are shipped.
//!
//! Sound only ever repeats what the page already says in text: every cue goes
//! with a message, a status line or a marked clue, and nothing depends on it.
//! Under the Quiet failure setting no cue marks a single move, since that
//! would reveal whether the move was right.
#![allow(
    clippy::float_arithmetic,
    reason = "Web Audio takes times and gains as floating point; this is the output edge, not generation"
)]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::set_timeout;
use web_sys::wasm_bindgen::closure::Closure;
use web_sys::wasm_bindgen::JsValue;
use web_sys::{AudioContext, AudioContextState, OscillatorType};

/// The cues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// A right move.
    Correct,
    /// A wrong move.
    Wrong,
    /// The puzzle is won.
    Win,
    /// The puzzle is lost.
    Loss,
}

impl Cue {
    /// Higher-priority cues win when one player action triggers several moves
    /// in a cascade: ending the puzzle (win or loss) outweighs a wrong move,
    /// which outweighs a single right move.
    const fn priority(self) -> u8 {
        match self {
            Self::Correct => 1,
            Self::Wrong => 2,
            Self::Win | Self::Loss => 3,
        }
    }
}

/// Chooses the single cue to play across a move and any forced moves it
/// triggers. When two cues have the same priority, the later one wins.
#[must_use]
pub const fn prefer(current: Option<Cue>, next: Option<Cue>) -> Option<Cue> {
    match (current, next) {
        (Some(a), Some(b)) => {
            if b.priority() >= a.priority() {
                Some(b)
            } else {
                Some(a)
            }
        }
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

/// A tone's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    /// Smooth.
    Sine,
    /// Soft.
    Triangle,
    /// Buzzy.
    Square,
}

/// One tone of a cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    /// Pitch in hertz.
    pub hz: u16,
    /// When it starts, in milliseconds from the cue's start.
    pub start_ms: u16,
    /// How long it lasts.
    pub length_ms: u16,
    /// Its shape.
    pub wave: Wave,
}

const fn note(hz: u16, start_ms: u16, length_ms: u16, wave: Wave) -> Note {
    Note {
        hz,
        start_ms,
        length_ms,
        wave,
    }
}

/// The tones of a cue: Correct rises, Wrong falls and buzzes, Win climbs an
/// arpeggio, Loss steps down.
#[must_use]
pub fn notes(cue: Cue) -> Vec<Note> {
    match cue {
        Cue::Correct => vec![note(660, 0, 90, Wave::Sine), note(880, 90, 130, Wave::Sine)],
        Cue::Wrong => vec![
            note(220, 0, 150, Wave::Square),
            note(165, 150, 230, Wave::Square),
        ],
        Cue::Win => vec![
            note(523, 0, 110, Wave::Triangle),
            note(659, 110, 110, Wave::Triangle),
            note(784, 220, 110, Wave::Triangle),
            note(1047, 330, 260, Wave::Triangle),
        ],
        Cue::Loss => vec![
            note(392, 0, 160, Wave::Triangle),
            note(330, 160, 160, Wave::Triangle),
            note(262, 320, 160, Wave::Triangle),
            note(196, 480, 320, Wave::Triangle),
        ],
    }
}

/// The master gain for a volume from 0 to 100: a gentle curve with a low
/// ceiling, so full volume is not loud.
#[must_use]
pub fn gain(volume: u8) -> f32 {
    let v = f32::from(volume.min(100)) / 100.0;
    v * v * 0.25
}

thread_local! {
    // One context per page, made on the first cue (a user gesture) because
    // browsers refuse to start audio before one.
    static CONTEXT: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
}

/// Whether a cached `AudioContext` is closed and must be replaced.
const fn is_closed(state: AudioContextState) -> bool {
    matches!(state, AudioContextState::Closed)
}

/// How to play a cue given the current state of an `AudioContext`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayPath {
    /// The context is already running; schedule immediately.
    ScheduleNow,
    /// The context is suspended (or interrupted on iOS Safari); resume first
    /// and schedule once the promise resolves so the first note is not clipped.
    ResumeFirst,
    /// The context is closed and cannot play audio.
    Skip,
}

const fn play_path(state: AudioContextState) -> PlayPath {
    match state {
        AudioContextState::Running => PlayPath::ScheduleNow,
        AudioContextState::Closed => PlayPath::Skip,
        _ => PlayPath::ResumeFirst,
    }
}

fn context() -> Result<AudioContext, String> {
    CONTEXT.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some(existing) = slot.as_ref() {
            if !is_closed(existing.state()) {
                return Ok(existing.clone());
            }
            // Drop a closed context (for instance after backgrounding on iOS
            // Safari) so a fresh one can be created.
            *slot = None;
        }
        let created = AudioContext::new().map_err(|e| format!("{e:?}"))?;
        *slot = Some(created.clone());
        Ok(created)
    })
}

const fn wave_type(wave: Wave) -> OscillatorType {
    match wave {
        Wave::Sine => OscillatorType::Sine,
        Wave::Triangle => OscillatorType::Triangle,
        Wave::Square => OscillatorType::Square,
    }
}

fn schedule(ctx: &AudioContext, cue: Cue, volume: u8) -> Result<(), String> {
    let js = |e: JsValue| format!("{e:?}");
    let master = ctx.create_gain().map_err(js)?;
    master.gain().set_value(gain(volume));
    master
        .connect_with_audio_node(&ctx.destination())
        .map_err(js)?;
    let now = ctx.current_time();
    for tone in notes(cue) {
        let start = now + f64::from(tone.start_ms) / 1000.0;
        let end = start + f64::from(tone.length_ms) / 1000.0;
        let osc = ctx.create_oscillator().map_err(js)?;
        osc.set_type(wave_type(tone.wave));
        osc.frequency().set_value(f32::from(tone.hz));
        // A short fade in and out keeps the tones from clicking.
        let envelope = ctx.create_gain().map_err(js)?;
        let level = envelope.gain();
        level.set_value_at_time(0.0, start).map_err(js)?;
        level
            .linear_ramp_to_value_at_time(1.0, start + 0.01)
            .map_err(js)?;
        level.linear_ramp_to_value_at_time(0.0, end).map_err(js)?;
        osc.connect_with_audio_node(&envelope).map_err(js)?;
        envelope.connect_with_audio_node(&master).map_err(js)?;
        osc.start_with_when(start).map_err(js)?;
        osc.stop_with_when(end + 0.02).map_err(js)?;
    }
    Ok(())
}

type ResumeHandlers = (Closure<dyn FnMut(JsValue)>, Closure<dyn FnMut(JsValue)>);

fn release_soon(handlers: Rc<RefCell<Option<ResumeHandlers>>>) {
    // Drop both callbacks on the next turn so neither is freed while still on
    // the JS-to-Wasm call stack and neither leaks once the promise settles.
    set_timeout(
        move || {
            drop(handlers.borrow_mut().take());
        },
        Duration::ZERO,
    );
}

fn resume_and_schedule(ctx: AudioContext, cue: Cue, volume: u8) {
    let promise = match ctx.resume() {
        Ok(promise) => promise,
        Err(error) => {
            tracing::debug!(?error, "the audio context would not resume");
            return;
        }
    };
    let handlers: Rc<RefCell<Option<ResumeHandlers>>> = Rc::new(RefCell::new(None));
    let on_ok = {
        let handlers = Rc::clone(&handlers);
        Closure::<dyn FnMut(JsValue)>::once(move |_: JsValue| {
            release_soon(handlers);
            if is_closed(ctx.state()) {
                tracing::debug!("the audio context closed before a cue could play");
                return;
            }
            if let Err(error) = schedule(&ctx, cue, volume) {
                tracing::debug!(error, "a cue was not played");
            }
        })
    };
    let on_err = {
        let handlers = Rc::clone(&handlers);
        Closure::<dyn FnMut(JsValue)>::once(move |error: JsValue| {
            release_soon(handlers);
            tracing::debug!(?error, "the audio context refused to resume");
        })
    };
    let _ = promise.then2(&on_ok, &on_err);
    *handlers.borrow_mut() = Some((on_ok, on_err));
}

/// Plays a cue at the given volume. Sound is never required: if the browser
/// refuses, the page carries on silently, since every cue also has text.
pub fn play(cue: Cue, volume: u8) {
    if volume == 0 {
        return;
    }
    let ctx = match context() {
        Ok(ctx) => ctx,
        Err(error) => {
            // Not an error for the player (see above), so only a debug event: a
            // browser refusing audio before a gesture is routine.
            tracing::debug!(error, "a cue was not played");
            return;
        }
    };
    match play_path(ctx.state()) {
        PlayPath::ScheduleNow => {
            if let Err(error) = schedule(&ctx, cue, volume) {
                tracing::debug!(error, "a cue was not played");
            }
        }
        PlayPath::ResumeFirst => resume_and_schedule(ctx, cue, volume),
        PlayPath::Skip => {
            tracing::debug!("the audio context is closed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{gain, is_closed, notes, play_path, prefer, Cue, PlayPath};
    use web_sys::AudioContextState;

    const CUES: [Cue; 4] = [Cue::Correct, Cue::Wrong, Cue::Win, Cue::Loss];

    #[test]
    fn every_cue_is_short_and_audible() {
        for cue in CUES {
            let tones = notes(cue);
            assert!(!tones.is_empty());
            let end = tones
                .iter()
                .map(|n| n.start_ms + n.length_ms)
                .max()
                .unwrap_or(0);
            assert!(end <= 1000, "{cue:?} lasts {end} ms");
            assert!(tones.iter().all(|n| (100..=2000).contains(&n.hz)));
        }
    }

    #[test]
    fn the_cues_are_distinguishable_without_sight() {
        for (i, a) in CUES.iter().enumerate() {
            for b in &CUES[i + 1..] {
                assert_ne!(notes(*a), notes(*b));
            }
        }
        let first = |c| notes(c)[0].hz;
        let last = |c| notes(c).last().map_or(0, |n| n.hz);
        // Good news rises; bad news falls.
        assert!(last(Cue::Correct) > first(Cue::Correct));
        assert!(last(Cue::Win) > first(Cue::Win));
        assert!(last(Cue::Wrong) < first(Cue::Wrong));
        assert!(last(Cue::Loss) < first(Cue::Loss));
    }

    #[test]
    fn volume_maps_to_a_gentle_bounded_gain() {
        assert!(gain(0).abs() < f32::EPSILON);
        assert!(gain(100) <= 0.25 + f32::EPSILON);
        assert!(gain(30) < gain(60) && gain(60) < gain(100));
        assert!((gain(250) - gain(100)).abs() < f32::EPSILON);
    }

    #[test]
    fn prefer_keeps_terminal_and_warning_cues_over_correct() {
        assert_eq!(prefer(None, None), None);
        assert_eq!(prefer(None, Some(Cue::Correct)), Some(Cue::Correct));
        assert_eq!(prefer(Some(Cue::Correct), None), Some(Cue::Correct));
        assert_eq!(
            prefer(Some(Cue::Correct), Some(Cue::Correct)),
            Some(Cue::Correct)
        );
        assert_eq!(prefer(Some(Cue::Correct), Some(Cue::Win)), Some(Cue::Win));
        assert_eq!(prefer(Some(Cue::Win), Some(Cue::Correct)), Some(Cue::Win));
        assert_eq!(prefer(Some(Cue::Correct), Some(Cue::Loss)), Some(Cue::Loss));
        assert_eq!(prefer(Some(Cue::Loss), Some(Cue::Correct)), Some(Cue::Loss));
        assert_eq!(
            prefer(Some(Cue::Correct), Some(Cue::Wrong)),
            Some(Cue::Wrong)
        );
        assert_eq!(prefer(Some(Cue::Wrong), Some(Cue::Win)), Some(Cue::Win));
        assert_eq!(prefer(Some(Cue::Wrong), Some(Cue::Loss)), Some(Cue::Loss));
    }

    #[test]
    fn context_state_routes_running_suspended_and_closed() {
        assert!(!is_closed(AudioContextState::Running));
        assert!(!is_closed(AudioContextState::Suspended));
        assert!(is_closed(AudioContextState::Closed));

        assert_eq!(play_path(AudioContextState::Running), PlayPath::ScheduleNow);
        assert_eq!(
            play_path(AudioContextState::Suspended),
            PlayPath::ResumeFirst
        );
        assert_eq!(play_path(AudioContextState::Closed), PlayPath::Skip);
    }
}
