//! Player data: settings, the adaptive default, tile set choices, totals and
//! dismissed tips.
//!
//! The data lives on the player's device. It is one JSON document with five
//! sections, each with its own version, and it is the same document whether it
//! sits in storage or is exported. Import is strict and all-or-nothing.
//!
//! Not stored, by design: games in progress and the seeds of past games.
//! Nothing here goes into a puzzle's parameters.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use zebra_core::grid::MAX_DIMENSION;
use zebra_core::params::{recommended_open_cap, MIN_CATEGORIES, MIN_POSITIONS};
use zebra_core::play::Failure;

/// The `format` field of an exported file.
pub const FORMAT: &str = "zebra-player-data";
/// Version of every section at present.
pub const SECTION_VERSION: u8 = 1;

/// Pictures or words for clues.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClueView {
    /// Tiles joined by arrows.
    Pictures,
    /// Sentences.
    Words,
}

/// The light or dark appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Follow the system setting.
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// The interface language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lang {
    /// English.
    English,
    /// Spanish.
    Spanish,
    /// French.
    French,
    /// German.
    German,
    /// Portuguese.
    Portuguese,
    /// Russian.
    Russian,
}

/// Settings section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Pictures or words for clues.
    pub clue_view: ClueView,
    /// Light, dark or follow the system.
    pub theme: Theme,
    /// The interface language, or `None` to follow the browser.
    pub language: Option<Lang>,
    /// Whether sound is on.
    pub sound_on: bool,
    /// Volume from 0 to 100.
    pub volume: u8,
}

/// Difficulty section: the adaptive default for the next puzzle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Difficulty {
    /// Given positions to start with, by board size (`"4x5"`).
    pub open_by_size: BTreeMap<String, u8>,
    /// When true the default never changes by itself.
    pub frozen: bool,
}

/// Tile set choices section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileSets {
    /// Identifiers of the enabled sets.
    pub enabled: Vec<String>,
}

/// The identifiers of every built-in tile set: what a new player has enabled.
#[must_use]
pub fn all_tile_sets() -> Vec<String> {
    zebra_core::tiles::builtin()
        .into_iter()
        .map(|s| s.id)
        .collect()
}

/// Older data enabled the whole emoji group as one `emoji` set, which is now a
/// set per theme. It stands for all of them, so a player keeps what they had.
fn migrate_tile_sets(enabled: Vec<String>) -> Vec<String> {
    if !enabled.iter().any(|id| id == "emoji") {
        return enabled;
    }
    let mut next: Vec<String> = enabled.into_iter().filter(|id| id != "emoji").collect();
    for id in all_tile_sets() {
        if id != "shapes" && !next.contains(&id) {
            next.push(id);
        }
    }
    next
}
/// Wins and losses for one board size and failure setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tally {
    /// Puzzles won.
    pub wins: u32,
    /// Puzzles lost.
    pub losses: u32,
}

/// Totals section, keyed `"4x5/warning"`. Abandoned puzzles count as nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Totals {
    /// Tallies by size and failure setting.
    pub by_kind: BTreeMap<String, Tally>,
}

/// Dismissed tips section.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tips {
    /// Identifiers of the tips the player has dismissed.
    pub dismissed: Vec<String>,
}

/// Everything stored about the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerData {
    /// Settings.
    pub settings: Settings,
    /// The adaptive default.
    pub difficulty: Difficulty,
    /// Tile set choices.
    pub tile_sets: TileSets,
    /// Totals.
    pub totals: Totals,
    /// Dismissed tips.
    pub tips: Tips,
}

impl Default for PlayerData {
    fn default() -> Self {
        Self {
            settings: Settings {
                clue_view: ClueView::Pictures,
                theme: Theme::System,
                language: None,
                sound_on: true,
                volume: 60,
            },
            difficulty: Difficulty {
                open_by_size: BTreeMap::new(),
                frozen: false,
            },
            tile_sets: TileSets {
                enabled: all_tile_sets(),
            },
            totals: Totals::default(),
            tips: Tips::default(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Section<T> {
    version: u8,
    data: T,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sections {
    settings: Section<Settings>,
    difficulty: Section<Difficulty>,
    tile_sets: Section<TileSets>,
    totals: Section<Totals>,
    tips: Section<Tips>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: String,
    sections: Sections,
}

/// Why a document was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataError {
    /// Not JSON, or not the expected shape, or it has fields we do not know.
    Malformed(String),
    /// The `format` field is not [`FORMAT`].
    WrongFormat(String),
    /// A section has a version this build does not know.
    UnknownVersion {
        /// The section.
        section: &'static str,
        /// The version found.
        found: u8,
    },
    /// A value is out of range or a key is not valid.
    Invalid(String),
}

fn wrap<T>(data: T) -> Section<T> {
    Section {
        version: SECTION_VERSION,
        data,
    }
}

/// The document as JSON, the same for storage and export.
///
/// # Errors
/// Returns [`DataError::Malformed`] if serialising fails, which it cannot for
/// these types.
pub fn to_json(data: &PlayerData) -> Result<String, DataError> {
    let doc = Document {
        format: FORMAT.to_string(),
        sections: Sections {
            settings: wrap(data.settings.clone()),
            difficulty: wrap(data.difficulty.clone()),
            tile_sets: wrap(data.tile_sets.clone()),
            totals: wrap(data.totals.clone()),
            tips: wrap(data.tips.clone()),
        },
    };
    serde_json::to_string_pretty(&doc).map_err(|e| DataError::Malformed(e.to_string()))
}

fn version_ok(section: &'static str, found: u8) -> Result<(), DataError> {
    if found == SECTION_VERSION {
        Ok(())
    } else {
        Err(DataError::UnknownVersion { section, found })
    }
}

fn size_key_ok(key: &str) -> bool {
    let Some((c, p)) = key.split_once('x') else {
        return false;
    };
    matches!(
        (c.parse::<u8>(), p.parse::<u8>()),
        (Ok(c), Ok(p)) if (MIN_CATEGORIES..=MAX_DIMENSION).contains(&c)
            && (MIN_POSITIONS..=MAX_DIMENSION).contains(&p)
    )
}

fn validate(data: &PlayerData) -> Result<(), DataError> {
    let bad = |what: String| Err(DataError::Invalid(what));
    if data.settings.volume > 100 {
        return bad(format!("volume {} is above 100", data.settings.volume));
    }
    for (key, &open) in &data.difficulty.open_by_size {
        let Some((c, p)) = key.split_once('x') else {
            return bad(format!("board size {key:?}"));
        };
        if !size_key_ok(key) {
            return bad(format!("board size {key:?}"));
        }
        let cap = recommended_open_cap(c.parse().unwrap_or(0), p.parse().unwrap_or(0));
        if open > cap {
            return bad(format!("{open} given positions for {key} is above {cap}"));
        }
    }
    for key in data.totals.by_kind.keys() {
        let ok = key.split_once('/').is_some_and(|(size, failure)| {
            size_key_ok(size) && Failure::from_token(failure).is_some()
        });
        if !ok {
            return bad(format!("totals key {key:?}"));
        }
    }
    Ok(())
}

/// Reads a document strictly: unknown fields, unknown versions, missing
/// sections and out-of-range values are all refused, and nothing partial is
/// returned.
///
/// # Errors
/// Returns a [`DataError`] naming the first problem found.
pub fn from_json(text: &str) -> Result<PlayerData, DataError> {
    let doc: Document =
        serde_json::from_str(text).map_err(|e| DataError::Malformed(e.to_string()))?;
    if doc.format != FORMAT {
        return Err(DataError::WrongFormat(doc.format));
    }
    let s = doc.sections;
    version_ok("settings", s.settings.version)?;
    version_ok("difficulty", s.difficulty.version)?;
    version_ok("tile_sets", s.tile_sets.version)?;
    version_ok("totals", s.totals.version)?;
    version_ok("tips", s.tips.version)?;
    let data = PlayerData {
        settings: s.settings.data,
        difficulty: s.difficulty.data,
        tile_sets: TileSets {
            enabled: migrate_tile_sets(s.tile_sets.data.enabled),
        },
        totals: s.totals.data,
        tips: s.tips.data,
    };
    validate(&data)?;
    Ok(data)
}

/// What an import would bring in, shown before anything changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    /// Total wins across all sizes and settings.
    pub wins: u32,
    /// Total losses.
    pub losses: u32,
    /// Board sizes with a remembered default.
    pub sizes: usize,
    /// Enabled tile sets.
    pub tile_sets: usize,
    /// Dismissed tips.
    pub tips: usize,
}

/// Summarises data for a preview.
#[must_use]
pub fn preview(data: &PlayerData) -> Preview {
    let (wins, losses) = data
        .totals
        .by_kind
        .values()
        .fold((0u32, 0u32), |(w, l), t| {
            (w.saturating_add(t.wins), l.saturating_add(t.losses))
        });
    Preview {
        wins,
        losses,
        sizes: data.difficulty.open_by_size.len(),
        tile_sets: data.tile_sets.enabled.len(),
        tips: data.tips.dismissed.len(),
    }
}

fn size_key(categories: u8, positions: u8) -> String {
    format!("{categories}x{positions}")
}

/// The given positions to offer for a board: the stored default, or half the
/// cap for a size not played yet.
#[must_use]
pub fn default_open(data: &PlayerData, categories: u8, positions: u8) -> u8 {
    data.difficulty
        .open_by_size
        .get(&size_key(categories, positions))
        .copied()
        .unwrap_or_else(|| recommended_open_cap(categories, positions) / 2)
}

/// How a puzzle ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameResult {
    /// Won. `unaided` is true when no Warning was shown along the way.
    Win {
        /// No Warning was shown.
        unaided: bool,
    },
    /// Lost.
    Loss,
}

/// Records a finished puzzle: updates the totals and, unless frozen, steps the
/// default. Only an unaided Win lowers the default (a harder next puzzle);
/// a Loss raises it by one, up to the cap. An aided Win changes nothing.
/// Abandoning a puzzle is simply never recorded.
#[must_use]
pub fn record(
    data: &PlayerData,
    categories: u8,
    positions: u8,
    failure: Failure,
    result: GameResult,
) -> PlayerData {
    let mut next = data.clone();
    let tally = next
        .totals
        .by_kind
        .entry(format!(
            "{}/{}",
            size_key(categories, positions),
            failure.token()
        ))
        .or_default();
    match result {
        GameResult::Win { .. } => tally.wins = tally.wins.saturating_add(1),
        GameResult::Loss => tally.losses = tally.losses.saturating_add(1),
    }
    if !data.difficulty.frozen {
        let current = default_open(data, categories, positions);
        let cap = recommended_open_cap(categories, positions);
        let stepped = match result {
            GameResult::Win { unaided: true } => Some(current.saturating_sub(1)),
            GameResult::Win { unaided: false } => None,
            GameResult::Loss => Some((current + 1).min(cap)),
        };
        if let Some(open) = stepped {
            next.difficulty
                .open_by_size
                .insert(size_key(categories, positions), open);
        }
    }
    next
}

#[cfg(test)]
mod tests {
    use super::{
        default_open, from_json, preview, record, to_json, DataError, GameResult, PlayerData,
        Tally, FORMAT,
    };
    use zebra_core::play::Failure;

    fn json() -> String {
        to_json(&PlayerData::default()).expect("json")
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn data_round_trips_through_its_own_json() {
        let played = record(
            &PlayerData::default(),
            4,
            5,
            Failure::Quiet,
            GameResult::Win { unaided: true },
        );
        assert_eq!(from_json(&to_json(&played).expect("json")), Ok(played));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn only_an_unaided_win_lowers_the_default() {
        let start = PlayerData::default();
        let base = default_open(&start, 4, 5);
        assert_eq!(base, 3);
        let aided = record(
            &start,
            4,
            5,
            Failure::WarningOnly,
            GameResult::Win { unaided: false },
        );
        assert_eq!(default_open(&aided, 4, 5), base);
        let unaided = record(
            &start,
            4,
            5,
            Failure::WarningOnly,
            GameResult::Win { unaided: true },
        );
        assert_eq!(default_open(&unaided, 4, 5), base - 1);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_loss_raises_the_default_up_to_the_cap() {
        let mut data = PlayerData::default();
        for _ in 0..20 {
            data = record(&data, 4, 5, Failure::LossOnFail, GameResult::Loss);
        }
        assert_eq!(default_open(&data, 4, 5), 7);
        assert_eq!(
            data.totals.by_kind["4x5/loss"],
            Tally {
                wins: 0,
                losses: 20
            }
        );
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_win_never_goes_below_zero_and_a_frozen_default_never_moves() {
        let mut data = PlayerData::default();
        for _ in 0..10 {
            data = record(
                &data,
                3,
                4,
                Failure::Quiet,
                GameResult::Win { unaided: true },
            );
        }
        assert_eq!(default_open(&data, 3, 4), 0);
        data.difficulty.frozen = true;
        let after = record(&data, 3, 4, Failure::Quiet, GameResult::Loss);
        assert_eq!(default_open(&after, 3, 4), 0);
        assert_eq!(after.totals.by_kind["3x4/quiet"].losses, 1);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn totals_are_kept_per_size_and_failure_setting() {
        let mut data = PlayerData::default();
        data = record(
            &data,
            4,
            5,
            Failure::WarningOnly,
            GameResult::Win { unaided: false },
        );
        data = record(
            &data,
            4,
            5,
            Failure::Quiet,
            GameResult::Win { unaided: true },
        );
        data = record(&data, 3, 4, Failure::Quiet, GameResult::Loss);
        assert_eq!(data.totals.by_kind.len(), 3);
        let p = preview(&data);
        assert_eq!((p.wins, p.losses), (2, 1));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn import_is_strict() {
        assert!(matches!(
            from_json("not json"),
            Err(DataError::Malformed(_))
        ));
        let wrong_format = json().replace(FORMAT, "something-else");
        assert!(matches!(
            from_json(&wrong_format),
            Err(DataError::WrongFormat(_))
        ));
        let new_version = json().replacen("\"version\": 1", "\"version\": 2", 1);
        assert!(matches!(
            from_json(&new_version),
            Err(DataError::UnknownVersion { .. })
        ));
        let extra = json().replacen("\"volume\"", "\"extra\": 1,\n        \"volume\"", 1);
        assert!(matches!(from_json(&extra), Err(DataError::Malformed(_))));
        let loud = json().replace("\"volume\": 60", "\"volume\": 250");
        assert!(matches!(
            from_json(&loud),
            Err(DataError::Malformed(_) | DataError::Invalid(_))
        ));
        let missing = json().replace("\"tips\"", "\"tipz\"");
        assert!(matches!(from_json(&missing), Err(DataError::Malformed(_))));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn import_checks_keys_and_ranges() {
        let mut data = PlayerData::default();
        data.difficulty.open_by_size.insert("4x5".into(), 99);
        let text = to_json(&data).expect("json");
        assert!(matches!(from_json(&text), Err(DataError::Invalid(_))));
        let mut data = PlayerData::default();
        data.totals
            .by_kind
            .insert("nonsense".into(), Tally::default());
        let text = to_json(&data).expect("json");
        assert!(matches!(from_json(&text), Err(DataError::Invalid(_))));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn nothing_about_games_in_progress_or_seeds_is_stored() {
        let text = json().to_lowercase();
        assert!(!text.contains("seed"));
        assert!(!text.contains("progress"));
        assert!(!text.contains("clue\""));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_new_player_has_every_set_and_old_emoji_data_keeps_its_choice() {
        let fresh = PlayerData::default();
        assert!(fresh.tile_sets.enabled.len() > 30);
        assert!(fresh.tile_sets.enabled.iter().any(|s| s == "shapes"));
        // Data saved before the split: "emoji" and "shapes" enabled.
        let mut old = PlayerData::default();
        old.tile_sets.enabled = vec!["emoji".to_string()];
        let loaded = from_json(&to_json(&old).expect("json")).expect("loads");
        assert!(!loaded.tile_sets.enabled.iter().any(|s| s == "emoji"));
        assert!(loaded.tile_sets.enabled.iter().any(|s| s == "animals"));
        assert!(!loaded.tile_sets.enabled.iter().any(|s| s == "shapes"));
        // A choice made after the split is left alone.
        old.tile_sets.enabled = vec!["music".to_string()];
        let kept = from_json(&to_json(&old).expect("json")).expect("loads");
        assert_eq!(kept.tile_sets.enabled, vec!["music".to_string()]);
    }
}
