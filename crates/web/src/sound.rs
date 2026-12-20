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

use web_sys::{AudioContext, OscillatorType};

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

fn context() -> Result<AudioContext, String> {
    CONTEXT.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some(existing) = slot.as_ref() {
            return Ok(existing.clone());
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
    let js = |e: web_sys::wasm_bindgen::JsValue| format!("{e:?}");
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

/// Plays a cue at the given volume. Sound is never required: if the browser
/// refuses, the page carries on silently, since every cue also has text.
pub fn play(cue: Cue, volume: u8) {
    if volume == 0 {
        return;
    }
    let played = context().and_then(|ctx| {
        // A context made before a gesture starts suspended; ask it to run.
        // The promise it returns is dropped: a refusal shows up as silence.
        // Failing to even ask is routine before a gesture, so only debug.
        if let Err(e) = ctx.resume() {
            tracing::debug!(error = ?e, "the audio context would not resume");
        }
        schedule(&ctx, cue, volume)
    });
    if let Err(error) = played {
        // Not an error for the player (see above), so only a debug event: a
        // browser refusing audio before a gesture is routine.
        tracing::debug!(error, "a cue was not played");
    }
}

#[cfg(test)]
mod tests {
    use super::{gain, notes, Cue};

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
}
