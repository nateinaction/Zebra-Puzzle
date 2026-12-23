//! Player data in `localStorage`, degrading quietly when storage is missing.
//!
//! Play never depends on storage: when it is unavailable, unreadable or full,
//! the page keeps working with in-memory data and says so.

use leptos::prelude::*;
use web_sys::wasm_bindgen::JsValue;
use zebra_core::play::Failure;
use zebra_data::{from_json, to_json, DataError, PlayerData};

const KEY: &str = "zebra.player";
/// Progress in the puzzle being played, kept under two keys as
/// `<puzzle>|<text>`: which clues are marked as used, and the moves made.
/// Only the latest puzzle is kept, so neither grows.
const MARKS: &str = "zebra.marks";
const MOVES: &str = "zebra.moves";
/// Seconds spent on the puzzle being played, kept the same way and only while
/// the timer is on.
const TIME: &str = "zebra.time";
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

/// The text saved under `key` for `puzzle`, if it is for that puzzle. A failed
/// read is the same as nothing saved: this is a convenience, not player data.
fn saved(key: &str, puzzle: &str) -> Option<String> {
    let text = read(key)?;
    let (id, rest) = text.split_once('|')?;
    (id == puzzle).then(|| rest.to_string())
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

/// What kind of problem a document had, without any of its content.
const fn reason(error: &DataError) -> &'static str {
    match error {
        DataError::Malformed(_) => "malformed",
        DataError::WrongFormat(_) => "wrong format",
        DataError::UnknownVersion { .. } => "unknown version",
        DataError::Invalid(_) => "invalid value",
    }
}

/// The marks saved for `puzzle`, or all unmarked if none or the wrong length.
#[must_use]
pub fn load_marks(puzzle: &str, len: usize) -> Vec<bool> {
    saved(MARKS, puzzle)
        .filter(|bits| bits.len() == len)
        .map_or_else(
            || vec![false; len],
            |bits| bits.chars().map(|c| c == '1').collect(),
        )
}

/// Saves the marks for `puzzle`.
pub fn save_marks(puzzle: &str, marks: &[bool]) {
    let bits: String = marks.iter().map(|&m| if m { '1' } else { '0' }).collect();
    keep(MARKS, puzzle, &bits);
}

/// The moves saved for `puzzle`, as text written by `game::encode_step`.
#[must_use]
pub fn load_moves(puzzle: &str) -> Option<String> {
    saved(MOVES, puzzle)
}

/// Saves the moves for `puzzle`.
pub fn save_moves(puzzle: &str, text: &str) {
    keep(MOVES, puzzle, text);
}

/// The seconds saved for `puzzle`, if it was being timed.
#[must_use]
pub fn load_time(puzzle: &str) -> Option<u32> {
    saved(TIME, puzzle)?.parse().ok()
}

/// Saves the seconds spent on `puzzle`.
pub fn save_time(puzzle: &str, seconds: u32) {
    keep(TIME, puzzle, &seconds.to_string());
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
    parse_setup(&read(SETUP)?)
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
    use super::{parse_setup, SavedSetup};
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
}
