//! Player data in `localStorage`, degrading quietly when storage is missing.
//!
//! Play never depends on storage: when it is unavailable, unreadable or full,
//! the page keeps working with in-memory data and says so.

use leptos::prelude::*;
use web_sys::wasm_bindgen::JsValue;
use zebra_core::play::Failure;
use zebra_data::{from_json, to_json, DataError, PlayerData};

const KEY: &str = "zebra.player";
/// Progress in the puzzle being played, kept under three keys as
/// `<puzzle>|<text>`: which clues are marked as used, the moves made (with an
/// optional leading `!` when a warning has been shown), and elapsed seconds
/// while the timer is on. Only the latest puzzle is kept, so none grows.
const MARKS: &str = "zebra.marks";
pub(crate) const MOVES: &str = "zebra.moves";
const TIME: &str = "zebra.time";
/// Prefix inside `zebra.moves` marking that a warning was shown during this
/// puzzle. Kept inside `zebra.moves` so it stays atomic with saved moves and
/// is cleared together with them on erase or replay failure.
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

/// Splits a `zebra.moves` payload into `(warned, steps)`.
#[must_use]
pub fn decode_moves_payload(payload: &str) -> (bool, &str) {
    payload
        .strip_prefix(WARNED_PREFIX)
        .map_or((false, payload), |steps| (true, steps))
}

/// Formats a `zebra.moves` payload from `warned` and `steps`.
#[must_use]
pub fn encode_moves_payload(warned: bool, steps: &str) -> String {
    if warned {
        format!("{WARNED_PREFIX}{steps}")
    } else {
        steps.to_string()
    }
}

/// Parses a `zebra.moves` storage entry for `puzzle` into `(warned, steps)`.
#[must_use]
pub fn parse_moves<'a>(entry: &'a str, puzzle: &str) -> Option<(bool, &'a str)> {
    parse_entry(entry, puzzle).map(decode_moves_payload)
}

/// Formats a `zebra.moves` storage entry for `puzzle`.
#[must_use]
pub fn format_moves(puzzle: &str, warned: bool, steps: &str) -> String {
    format!("{puzzle}|{}", encode_moves_payload(warned, steps))
}

/// Parses a `zebra.marks` storage entry for `puzzle`, returning `None` if it
/// belongs to another puzzle, has the wrong length, or holds non-binary text.
#[must_use]
pub fn parse_marks(entry: &str, puzzle: &str, len: usize) -> Option<Vec<bool>> {
    let bits = parse_entry(entry, puzzle)?;
    if bits.len() != len || !bits.bytes().all(|b| b == b'0' || b == b'1') {
        return None;
    }
    Some(bits.bytes().map(|b| b == b'1').collect())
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
pub fn load_saved_marks(puzzle: &str, len: usize) -> Option<Vec<bool>> {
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

/// The marks saved for `puzzle`, or all unmarked if none or the wrong length.
#[must_use]
pub fn load_marks(puzzle: &str, len: usize) -> Vec<bool> {
    load_saved_marks(puzzle, len).unwrap_or_else(|| vec![false; len])
}

/// Saves the marks for `puzzle`.
pub fn save_marks(puzzle: &str, marks: &[bool]) {
    let bits: String = marks.iter().map(|&m| if m { '1' } else { '0' }).collect();
    keep(MARKS, puzzle, &bits);
}

/// The moves payload saved for `puzzle` (optional `!` warned flag plus steps
/// written by `game::encode_step`).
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

/// Removes saved moves, clue marks, and elapsed time belonging to `puzzle`,
/// keeping all three progress entries consistent when saved moves cannot be
/// replayed cleanly.
pub fn clear_progress(puzzle: &str) {
    for key in [MOVES, MARKS, TIME] {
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

/// The new-puzzle form values the player last started a puzzle with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedSetup {
    /// Categories, as typed.
    pub categories: String,
    /// Positions, as typed.
    pub positions: String,
    /// Open clues, only if the player chose a number rather than the default.
    pub open: Option<String>,
    /// What happens on a wrong move.
    pub failure: Failure,
}

/// Reads [`SavedSetup`] text. Anything that does not parse is "nothing saved".
fn parse_setup(text: &str) -> Option<SavedSetup> {
    let mut parts = text.split('|');
    let categories = parts.next()?.to_string();
    let positions = parts.next()?.to_string();
    let open = parts.next()?;
    let failure = Failure::from_token(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    Some(SavedSetup {
        categories,
        positions,
        open: (!open.is_empty()).then(|| open.to_string()),
        failure,
    })
}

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
    for key in [MARKS, MOVES, TIME, FEEDBACK, SETUP, KEY] {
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
mod setup_tests {
    use super::{
        decode_moves_payload, encode_moves_payload, format_moves, is_malformed_entry, parse_marks,
        parse_moves, parse_setup, parse_time, SavedSetup,
    };
    use zebra_core::play::Failure;

    #[test]
    fn saved_form_values_read_back() {
        let got = parse_setup("5|6|2|loss").expect("parses");
        assert_eq!(
            got,
            SavedSetup {
                categories: "5".into(),
                positions: "6".into(),
                open: Some("2".into()),
                failure: Failure::LossOnFail,
            }
        );
        assert_eq!(parse_setup("4|5||quiet").expect("parses").open, None);
    }

    #[test]
    fn damaged_text_is_nothing_saved() {
        for bad in ["", "4|5", "4|5||nope", "4|5||quiet|x"] {
            assert_eq!(parse_setup(bad), None, "{bad}");
        }
    }

    #[test]
    fn moves_payload_round_trips_warned_flag_and_scopes_by_puzzle_id() {
        let id = "3x4/1/warning/v1/00";
        let other = "3x4/1/loss/v1/00";

        let unaided = format_moves(id, false, "H001K000");
        assert_eq!(unaided, format!("{id}|H001K000"));
        assert_eq!(parse_moves(&unaided, id), Some((false, "H001K000")));
        assert_eq!(parse_moves(&unaided, other), None);

        let warned_with_steps = format_moves(id, true, "H001");
        assert_eq!(warned_with_steps, format!("{id}|!H001"));
        assert_eq!(parse_moves(&warned_with_steps, id), Some((true, "H001")));
        assert_eq!(parse_moves(&warned_with_steps, other), None);

        let warned_empty = format_moves(id, true, "");
        assert_eq!(warned_empty, format!("{id}|!"));
        assert_eq!(parse_moves(&warned_empty, id), Some((true, "")));

        assert_eq!(
            decode_moves_payload(&encode_moves_payload(true, "C012")),
            (true, "C012")
        );
        assert_eq!(
            decode_moves_payload(&encode_moves_payload(false, "C012")),
            (false, "C012")
        );
    }

    #[test]
    fn marks_and_time_entries_scope_by_puzzle_id_and_reject_bad_data() {
        let id = "3x4/1/warning/v1/00";
        let other = "3x4/1/quiet/v1/00";

        assert_eq!(
            parse_marks(&format!("{id}|101"), id, 3),
            Some(vec![true, false, true])
        );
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
}
