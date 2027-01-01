//! Player data in `localStorage`, degrading quietly when storage is missing.
//!
//! Play never depends on storage: when it is unavailable, unreadable or full,
//! the page keeps working with in-memory data and says so.

use leptos::prelude::*;
use web_sys::wasm_bindgen::JsValue;
use zebra_core::clue::Branch;
use zebra_data::{from_json, to_json, DataError, PlayerData};

const KEY: &str = "zebra.player";
/// Progress in the puzzle being played, kept under four keys as
/// `<puzzle>|<text>`: which clues are marked as used, the committed moves made
/// (with an optional leading `!` when a warning has been shown), any active
/// Try-a-path scratchpad steps (with an optional leading `@<clue>.<1|2>;` when
/// trying a branch of an Either clue), and elapsed seconds while the timer is
/// on. Only the latest puzzle is kept, so none grows.
const MARKS: &str = "zebra.marks";
pub(crate) const MOVES: &str = "zebra.moves";
pub(crate) const TRIAL: &str = "zebra.trial";
const TIME: &str = "zebra.time";
/// Prefix inside `zebra.moves` marking that a warning was shown during this
/// puzzle, followed by how many when there was more than one. Kept inside
/// `zebra.moves` so it stays atomic with saved moves and is cleared together
/// with them on erase or replay failure.
const WARNED_PREFIX: char = '!';
/// The notes typed into the feedback form, kept as plain text.
const FEEDBACK: &str = "zebra.feedback";
/// The last new-puzzle form values, as `categories|positions|open|failure`,
/// where `open` is empty when the player never typed one.
const SETUP: &str = "zebra.setup";

/// Why stored data is not being kept or read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The browser gives this page no storage.
    Unavailable,
    /// What was stored could not be read; defaults are in use.
    Unreadable,
    /// The latest change could not be written.
    SaveFailed,
}

impl Notice {
    /// The message id that explains it.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Unavailable => "data-notice-unavailable",
            Self::Unreadable => "data-notice-unreadable",
            Self::SaveFailed => "data-notice-save-failed",
        }
    }
}

/// Extracts the payload of a `<puzzle>|<payload>` entry when it belongs to
/// `puzzle`.
fn parse_entry<'a>(entry: &'a str, puzzle: &str) -> Option<&'a str> {
    let (id, rest) = entry.split_once('|')?;
    (id == puzzle).then_some(rest)
}

/// Splits a `zebra.moves` payload into `(warnings, steps)`. A step starts with a
/// letter, so digits after the prefix can only be the count. A count that makes
/// no sense still means there was a warning.
#[must_use]
pub fn decode_moves_payload(payload: &str) -> (u32, &str) {
    let Some(rest) = payload.strip_prefix(WARNED_PREFIX) else {
        return (0, payload);
    };
    let steps = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let count = rest.strip_suffix(steps).unwrap_or_default();
    (count.parse().unwrap_or(1).max(1), steps)
}

/// Formats a `zebra.moves` payload from the number of warnings and `steps`.
#[must_use]
pub fn encode_moves_payload(warnings: u32, steps: &str) -> String {
    match warnings {
        0 => steps.to_string(),
        1 => format!("{WARNED_PREFIX}{steps}"),
        many => format!("{WARNED_PREFIX}{many}{steps}"),
    }
}

/// Parses a `zebra.moves` storage entry for `puzzle` into `(warnings, steps)`.
#[must_use]
pub fn parse_moves<'a>(entry: &'a str, puzzle: &str) -> Option<(u32, &'a str)> {
    parse_entry(entry, puzzle).map(decode_moves_payload)
}

/// Formats a `zebra.moves` storage entry for `puzzle`.
#[must_use]
pub fn format_moves(puzzle: &str, warnings: u32, steps: &str) -> String {
    format!("{puzzle}|{}", encode_moves_payload(warnings, steps))
}

pub use zebra_data::browser::{decode_trial_payload, encode_trial_payload};

/// Parses a `zebra.trial` storage entry for `puzzle` into
/// `(tried_branch, steps)`.
#[must_use]
pub fn parse_trial<'a>(entry: &'a str, puzzle: &str) -> Option<(Option<(u16, Branch)>, &'a str)> {
    decode_trial_payload(parse_entry(entry, puzzle)?)
}

/// Formats a `zebra.trial` storage entry for `puzzle`.
#[must_use]
pub fn format_trial(puzzle: &str, branch: Option<(u16, Branch)>, steps: &str) -> String {
    format!("{puzzle}|{}", encode_trial_payload(branch, steps))
}

/// What the player has marked on one clue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClueMark {
    /// The whole clue is hidden.
    pub hidden: bool,
    /// The branch of an Either clue that is crossed out.
    pub out: Option<Branch>,
}

impl ClueMark {
    /// One digit: 0 or 1 for shown or hidden, plus 2 or 4 when the first or
    /// second branch is crossed out. Saves from before branches read the same.
    const fn digit(self) -> char {
        match (self.out, self.hidden) {
            (None, false) => '0',
            (None, true) => '1',
            (Some(Branch::First), false) => '2',
            (Some(Branch::First), true) => '3',
            (Some(Branch::Second), false) => '4',
            (Some(Branch::Second), true) => '5',
        }
    }

    const fn from_digit(digit: char) -> Option<Self> {
        let (out, hidden) = match digit {
            '0' => (None, false),
            '1' => (None, true),
            '2' => (Some(Branch::First), false),
            '3' => (Some(Branch::First), true),
            '4' => (Some(Branch::Second), false),
            '5' => (Some(Branch::Second), true),
            _ => return None,
        };
        Some(Self { hidden, out })
    }
}

/// Parses a `zebra.marks` storage entry for `puzzle`, returning `None` if it
/// belongs to another puzzle, has the wrong length, or holds an unknown digit.
#[must_use]
pub fn parse_marks(entry: &str, puzzle: &str, len: usize) -> Option<Vec<ClueMark>> {
    let digits = parse_entry(entry, puzzle)?;
    if digits.len() != len {
        return None;
    }
    digits.chars().map(ClueMark::from_digit).collect()
}

/// Parses a `zebra.time` storage entry for `puzzle`.
#[must_use]
pub fn parse_time(entry: &str, puzzle: &str) -> Option<u32> {
    parse_entry(entry, puzzle)?.parse().ok()
}

/// The text saved under `key` for `puzzle`, if it is for that puzzle. A failed
/// read is the same as nothing saved: this is a convenience, not player data.
fn saved(key: &str, puzzle: &str) -> Option<String> {
    let text = read(key)?;
    parse_entry(&text, puzzle).map(str::to_string)
}

/// The text stored under `key`, if any. A refused read is logged and treated
/// as nothing stored; the callers are conveniences, not player data.
fn read(key: &str) -> Option<String> {
    match storage()?.get_item(key) {
        Ok(text) => text,
        Err(e) => {
            tracing::warn!(key, error = ?e, "could not read storage");
            None
        }
    }
}

/// Writes `text` under `key`, logging a refusal. The callers decide that a
/// lost write costs the player nothing, so it is not surfaced further.
fn write(key: &str, text: &str) {
    if let Some(store) = storage() {
        if let Err(e) = store.set_item(key, text) {
            tracing::warn!(key, error = ?e, "could not write storage");
        }
    }
}

/// Saves `text` for `puzzle`. A failed write only means progress is not
/// remembered after a reload; play goes on, so the player is not told, and the
/// failure is only logged.
fn keep(key: &str, puzzle: &str, text: &str) {
    if let Some(store) = storage() {
        if let Err(e) = store.set_item(key, &format!("{puzzle}|{text}")) {
            tracing::warn!(key, error = ?e, "could not remember progress");
        }
    }
}

/// Logs a refused storage call and returns the notice that tells the player.
fn refused(action: &'static str, error: &JsValue, notice: Notice) -> Notice {
    tracing::warn!(action, error = ?error, "storage refused");
    notice
}

/// Whether a `<puzzle>|<payload>` entry is corrupt for `puzzle`: either it
/// lacks a separator entirely, or it belongs to `puzzle` with an unreadable
/// payload. Entries belonging to another puzzle are normal.
fn is_malformed_entry(entry: &str, puzzle: &str, parsed_ok: bool) -> bool {
    if parsed_ok {
        return false;
    }
    match entry.split_once('|') {
        None => true,
        Some((id, _)) => id == puzzle,
    }
}

/// What kind of problem a document had, without any of its content.
pub(crate) const fn reason(error: &DataError) -> &'static str {
    match error {
        DataError::Malformed(_) => "malformed",
        DataError::WrongFormat(_) => "wrong format",
        DataError::UnknownVersion { .. } => "unknown version",
        DataError::Invalid(_) => "invalid value",
    }
}

/// The marks saved for `puzzle`, or `None` if none are saved for it or the
/// saved text is invalid.
#[must_use]
pub fn load_saved_marks(puzzle: &str, len: usize) -> Option<Vec<ClueMark>> {
    let text = read(MARKS)?;
    let parsed = parse_marks(&text, puzzle, len);
    if is_malformed_entry(&text, puzzle, parsed.is_some()) {
        tracing::warn!(
            key = MARKS,
            reason = "malformed",
            "stored marks are unreadable"
        );
    }
    parsed
}

/// Saves the marks for `puzzle`.
pub fn save_marks(puzzle: &str, marks: &[ClueMark]) {
    let digits: String = marks.iter().map(|m| m.digit()).collect();
    keep(MARKS, puzzle, &digits);
}

/// The moves payload saved for `puzzle` (optional `!` warning prefix and count
/// plus steps written by `game::encode_step`).
#[must_use]
pub fn load_moves(puzzle: &str) -> Option<String> {
    let text = read(MOVES)?;
    let parsed = parse_entry(&text, puzzle).map(str::to_string);
    if is_malformed_entry(&text, puzzle, parsed.is_some()) {
        tracing::warn!(
            key = MOVES,
            reason = "malformed",
            "stored moves are unreadable"
        );
    }
    parsed
}

/// Saves the moves payload for `puzzle`.
pub fn save_moves(puzzle: &str, text: &str) {
    keep(MOVES, puzzle, text);
}

/// The active Try-a-path payload saved for `puzzle` (optional `@<clue>.<1|2>;`
/// branch header plus trial steps written by `game::encode_step`).
#[must_use]
pub fn load_trial(puzzle: &str) -> Option<String> {
    let text = read(TRIAL)?;
    let parsed = parse_entry(&text, puzzle).map(str::to_string);
    if is_malformed_entry(&text, puzzle, parsed.is_some()) {
        tracing::warn!(
            key = TRIAL,
            reason = "malformed",
            "stored trial progress is unreadable"
        );
    }
    parsed
}

/// Saves the active Try-a-path payload for `puzzle`.
pub fn save_trial(puzzle: &str, text: &str) {
    keep(TRIAL, puzzle, text);
}

/// Removes the saved Try-a-path payload if it belongs to `puzzle`.
pub fn clear_trial(puzzle: &str) {
    forget_if(TRIAL, puzzle);
}

/// The seconds saved for `puzzle`, if it was being timed.
#[must_use]
pub fn load_time(puzzle: &str) -> Option<u32> {
    let text = read(TIME)?;
    let parsed = parse_time(&text, puzzle);
    if is_malformed_entry(&text, puzzle, parsed.is_some()) {
        tracing::warn!(
            key = TIME,
            reason = "malformed",
            "stored time is unreadable"
        );
    }
    parsed
}

/// Saves the seconds spent on `puzzle`.
pub fn save_time(puzzle: &str, seconds: u32) {
    keep(TIME, puzzle, &seconds.to_string());
}

/// Removes a single progress entry if it belongs to `puzzle`.
fn forget_if(key: &str, puzzle: &str) {
    if saved(key, puzzle).is_some() {
        if let Some(store) = storage() {
            if let Err(e) = store.remove_item(key) {
                tracing::warn!(key, error = ?e, "could not clear stale progress");
            }
        }
    }
}

/// Removes saved moves, clue marks, active trial progress, and elapsed time
/// belonging to `puzzle`, keeping all progress entries consistent when saved
/// moves cannot be replayed cleanly.
pub fn clear_progress(puzzle: &str) {
    for key in [MOVES, MARKS, TRIAL, TIME] {
        forget_if(key, puzzle);
    }
}

/// Removes the saved seconds, as when the timer is turned off. A refusal leaves
/// one small number behind that the next timed puzzle replaces, so it is only
/// logged.
pub fn forget_time() {
    if let Some(store) = storage() {
        if let Err(e) = store.remove_item(TIME) {
            tracing::warn!(error = ?e, "could not remove the saved time");
        }
    }
}

/// The saved feedback notes, or empty when there are none or storage is blocked.
#[must_use]
pub fn load_feedback() -> String {
    read(FEEDBACK).unwrap_or_default()
}

/// Saves the feedback notes. A failed write loses only what was typed since
/// the last good one, and the text stays in the box, so it is only logged.
pub fn save_feedback(text: &str) {
    write(FEEDBACK, text);
}

pub use zebra_data::browser::{parse_setup, SavedSetup};

/// The last form values, if any were saved and still make sense.
#[must_use]
pub fn load_setup() -> Option<SavedSetup> {
    let text = read(SETUP)?;
    let parsed = parse_setup(&text);
    if parsed.is_none() {
        tracing::warn!(
            key = SETUP,
            reason = "malformed",
            "stored setup is unreadable"
        );
    }
    parsed
}

/// Remembers the form values. A failed write only means the form starts from
/// its defaults next time, so the error is only logged.
pub fn save_setup(setup: &SavedSetup) {
    let text = format!(
        "{}|{}|{}|{}",
        setup.categories,
        setup.positions,
        setup.open.as_deref().unwrap_or(""),
        setup.failure.token()
    );
    write(SETUP, &text);
}

/// The browser's storage, or `None` when it is blocked or missing. A blocked
/// storage is the same as none, and is reported through [`Notice`].
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// Reads the stored data, or the defaults with a notice saying why.
#[must_use]
pub fn load() -> (PlayerData, Option<Notice>) {
    let Some(store) = storage() else {
        return (PlayerData::default(), Some(Notice::Unavailable));
    };
    match store.get_item(KEY) {
        Ok(None) => (PlayerData::default(), None),
        Ok(Some(text)) => match from_json(&text) {
            Ok(data) => (data, None),
            Err(e) => {
                tracing::warn!(reason = reason(&e), "stored data is unreadable");
                (PlayerData::default(), Some(Notice::Unreadable))
            }
        },
        Err(e) => {
            tracing::warn!(error = ?e, "could not read stored data");
            (PlayerData::default(), Some(Notice::Unavailable))
        }
    }
}

/// Writes the data.
///
/// # Errors
/// Returns the [`Notice`] to show when the data could not be written.
pub fn save(data: &PlayerData) -> Result<(), Notice> {
    let text = to_json(data).map_err(|e| {
        tracing::error!(reason = reason(&e), "player data could not be written out");
        Notice::SaveFailed
    })?;
    let store = storage().ok_or(Notice::Unavailable)?;
    store
        .set_item(KEY, &text)
        .map_err(|e| refused("write", &e, Notice::SaveFailed))
}

/// Removes the stored data.
///
/// # Errors
/// Returns the [`Notice`] to show when storage refused.
pub fn erase() -> Result<(), Notice> {
    let store = storage().ok_or(Notice::Unavailable)?;
    for key in [MARKS, MOVES, TRIAL, TIME, FEEDBACK, SETUP, KEY] {
        store
            .remove_item(key)
            .map_err(|e| refused("remove", &e, Notice::SaveFailed))?;
    }
    Ok(())
}

/// Replaces the in-memory data and writes it. A failed write leaves the
/// in-memory change in place and raises a notice, so play carries on.
pub fn commit(data: RwSignal<PlayerData>, notice: RwSignal<Option<Notice>>, next: PlayerData) {
    let saved = save(&next);
    data.set(next);
    match saved {
        Ok(()) => {
            if notice.get_untracked() == Some(Notice::SaveFailed) {
                notice.set(None);
            }
        }
        Err(n) => notice.set(Some(n)),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        decode_moves_payload, encode_moves_payload, format_moves, format_trial, is_malformed_entry,
        parse_marks, parse_moves, parse_time, parse_trial, Branch, ClueMark,
    };

    #[test]
    fn moves_payload_round_trips_the_warning_count_and_scopes_by_puzzle_id() {
        let id = "3x4/1/warning/v1/00";
        let other = "3x4/1/loss/v1/00";

        let unaided = format_moves(id, 0, "H001K000");
        assert_eq!(unaided, format!("{id}|H001K000"));
        assert_eq!(parse_moves(&unaided, id), Some((0, "H001K000")));
        assert_eq!(parse_moves(&unaided, other), None);

        let warned_with_steps = format_moves(id, 1, "H001");
        assert_eq!(warned_with_steps, format!("{id}|!H001"));
        assert_eq!(parse_moves(&warned_with_steps, id), Some((1, "H001")));
        assert_eq!(parse_moves(&warned_with_steps, other), None);

        let warned_empty = format_moves(id, 1, "");
        assert_eq!(warned_empty, format!("{id}|!"));
        assert_eq!(parse_moves(&warned_empty, id), Some((1, "")));

        for warnings in [0, 1, 2, 37, u32::MAX] {
            assert_eq!(
                decode_moves_payload(&encode_moves_payload(warnings, "C012")),
                (warnings, "C012")
            );
        }
        // A damaged count never turns an aided win into an unaided one.
        for damaged in ["!0C012", "!99999999999C012"] {
            assert_eq!(decode_moves_payload(damaged), (1, "C012"));
        }
    }

    #[test]
    fn marks_and_time_entries_scope_by_puzzle_id_and_reject_bad_data() {
        let id = "3x4/1/warning/v1/00";
        let other = "3x4/1/quiet/v1/00";

        assert_eq!(
            parse_marks(&format!("{id}|101"), id, 3).map(|m| m.iter().map(|m| m.hidden).collect()),
            Some(vec![true, false, true])
        );
        let every: Vec<ClueMark> = [None, Some(Branch::First), Some(Branch::Second)]
            .into_iter()
            .flat_map(|out| [false, true].map(|hidden| ClueMark { hidden, out }))
            .collect();
        let digits: String = every.iter().map(|m| m.digit()).collect();
        assert_eq!(digits, "012345");
        assert_eq!(parse_marks(&format!("{id}|{digits}"), id, 6), Some(every));
        assert_eq!(parse_marks(&format!("{id}|106"), id, 3), None);
        assert_eq!(parse_marks(&format!("{id}|101"), other, 3), None);
        assert_eq!(parse_marks(&format!("{id}|10"), id, 3), None);
        assert_eq!(parse_marks(&format!("{id}|10x"), id, 3), None);

        assert_eq!(parse_time(&format!("{id}|42"), id), Some(42));
        assert_eq!(parse_time(&format!("{id}|42"), other), None);
        assert_eq!(parse_time(&format!("{id}|nope"), id), None);
    }

    #[test]
    fn malformed_entry_flags_corrupt_entries_and_ignores_other_puzzles() {
        let id = "3x4/1/warning/v1/00";
        let other = "3x4/1/quiet/v1/00";

        assert!(!is_malformed_entry(&format!("{id}|101"), id, true));
        assert!(!is_malformed_entry(&format!("{other}|101"), id, false));
        assert!(!is_malformed_entry(&format!("{other}|corrupt"), id, false));
        assert!(is_malformed_entry("no-separator", id, false));
        assert!(is_malformed_entry(&format!("{id}|nope"), id, false));
        assert!(is_malformed_entry(&format!("{id}|10x"), id, false));
    }

    #[test]
    fn trial_entries_scope_by_puzzle_id_and_round_trip() {
        let id = "3x4/1/warning/v1/00";
        let other = "3x4/1/loss/v1/00";

        let empty = format_trial(id, None, "");
        assert_eq!(empty, format!("{id}|"));
        assert_eq!(parse_trial(&empty, id), Some((None, "")));
        assert_eq!(parse_trial(&empty, other), None);

        let with_branch = format_trial(id, Some((4, Branch::Second)), "H0.0.1;K2;");
        assert_eq!(with_branch, format!("{id}|@4.2;H0.0.1;K2;"));
        assert_eq!(
            parse_trial(&with_branch, id),
            Some((Some((4, Branch::Second)), "H0.0.1;K2;"))
        );
        assert_eq!(parse_trial(&with_branch, other), None);
        assert_eq!(parse_trial(&format!("{id}|@4.3;"), id), None);
    }
}
