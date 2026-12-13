//! Player data in `localStorage`, degrading quietly when storage is missing.
//!
//! Play never depends on storage: when it is unavailable, unreadable or full,
//! the page keeps working with in-memory data and says so.

use leptos::prelude::*;
use zebra_data::{from_json, to_json, PlayerData};

const KEY: &str = "zebra.player";
/// The clues marked as used in the puzzle being played, as `<puzzle>|0101`.
/// Only the latest puzzle is kept, so this never grows.
const MARKS: &str = "zebra.marks";

/// The marks saved for `puzzle`, or all unmarked if none, if they belong to
/// another puzzle, or if storage cannot be read. Marks are a convenience, so a
/// failed read is the same as nothing saved.
#[must_use]
pub fn load_marks(puzzle: &str, len: usize) -> Vec<bool> {
    let saved = storage()
        .and_then(|store| store.get_item(MARKS).ok().flatten())
        .and_then(|text| {
            let (id, bits) = text.split_once('|')?;
            (id == puzzle && bits.len() == len).then(|| bits.chars().map(|c| c == '1').collect())
        });
    saved.unwrap_or_else(|| vec![false; len])
}

/// Saves the marks for `puzzle`. A failed write only means the marks are not
/// remembered after a reload; play goes on, so the error is not surfaced.
pub fn save_marks(puzzle: &str, marks: &[bool]) {
    let bits: String = marks.iter().map(|&m| if m { '1' } else { '0' }).collect();
    if let Some(store) = storage() {
        // Not remembering the marks is harmless; see the doc comment above.
        let _ = store.set_item(MARKS, &format!("{puzzle}|{bits}"));
    }
}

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
            Err(_) => (PlayerData::default(), Some(Notice::Unreadable)),
        },
        Err(_) => (PlayerData::default(), Some(Notice::Unavailable)),
    }
}

/// Writes the data.
///
/// # Errors
/// Returns the [`Notice`] to show when the data could not be written.
pub fn save(data: &PlayerData) -> Result<(), Notice> {
    let text = to_json(data).map_err(|_| Notice::SaveFailed)?;
    let store = storage().ok_or(Notice::Unavailable)?;
    store.set_item(KEY, &text).map_err(|_| Notice::SaveFailed)
}

/// Removes the stored data.
///
/// # Errors
/// Returns the [`Notice`] to show when storage refused.
pub fn erase() -> Result<(), Notice> {
    let store = storage().ok_or(Notice::Unavailable)?;
    store.remove_item(MARKS).map_err(|_| Notice::SaveFailed)?;
    store.remove_item(KEY).map_err(|_| Notice::SaveFailed)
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
