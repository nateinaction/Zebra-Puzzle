//! Player data: settings, the adaptive default, tile set choices, totals and
//! dismissed tips, warnings met along the way and, once the player asks for a
//! timer, play times. [`stats`] sums the finished puzzles up for the stats page.
//!
//! The data lives on the player's device. It is one JSON document made of
//! sections, each with its own version, and it is the same document whether it
//! sits in storage or is exported. Import is strict and all-or-nothing.
//!
//! Not stored, by design: games in progress and the seeds of past games.
//! Nothing here goes into a puzzle's parameters.

use std::collections::{BTreeMap, BTreeSet};

pub mod browser;
mod json;
pub mod stats;

use serde::{Deserialize, Serialize};
use zebra_core::grid::MAX_DIMENSION;
use zebra_core::language::Language;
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

impl Lang {
    /// Every stored language variant, kept in lockstep with [`Language::ALL`].
    pub const ALL: [Self; Language::ALL.len()] = [
        Self::English,
        Self::Spanish,
        Self::French,
        Self::German,
        Self::Portuguese,
        Self::Russian,
    ];

    /// Converts a core [`Language`] into its stored [`Lang`] representation.
    #[must_use]
    pub const fn from_language(language: Language) -> Self {
        match language {
            Language::English => Self::English,
            Language::Spanish => Self::Spanish,
            Language::French => Self::French,
            Language::German => Self::German,
            Language::Portuguese => Self::Portuguese,
            Language::Russian => Self::Russian,
        }
    }

    /// Converts a stored [`Lang`] back into a core [`Language`].
    #[must_use]
    pub const fn to_language(self) -> Language {
        match self {
            Self::English => Language::English,
            Self::Spanish => Language::Spanish,
            Self::French => Language::French,
            Self::German => Language::German,
            Self::Portuguese => Language::Portuguese,
            Self::Russian => Language::Russian,
        }
    }
}

impl From<Language> for Lang {
    fn from(language: Language) -> Self {
        Self::from_language(language)
    }
}

impl From<Lang> for Language {
    fn from(lang: Lang) -> Self {
        lang.to_language()
    }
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
    zebra_core::tiles::builtin_ids()
        .iter()
        .map(|&id| id.to_string())
        .collect()
}

/// Older data enabled the whole emoji group as one `emoji` set, which is now a
/// set per theme. It stands for all of them, so a player keeps what they had.
fn migrate_tile_sets(enabled: Vec<String>) -> Vec<String> {
    if !enabled.iter().any(|id| id == "emoji") {
        return enabled;
    }
    let mut next: Vec<String> = enabled.into_iter().filter(|id| id != "emoji").collect();
    for &id in zebra_core::tiles::builtin_ids() {
        if id != "shapes" && !next.iter().any(|e| e == id) {
            next.push(id.to_string());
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

/// Solved puzzles of one kind and the time they took together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeTally {
    /// Timed puzzles solved.
    pub solved: u32,
    /// Seconds spent on them in all.
    pub seconds: u64,
}

impl TimeTally {
    /// The average time in whole seconds, or `None` when nothing was solved.
    #[must_use]
    pub fn average(&self) -> Option<u64> {
        self.seconds.checked_div(u64::from(self.solved))
    }
}

/// Play times section, keyed `"4x5/3/warning"`: board size, open clues and
/// failure setting. Every solved puzzle is timed, for the stats page. The section
/// is left out of the document until there is something in it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Times {
    /// Whether the timer is on show during play. Off until the player turns it on.
    pub enabled: bool,
    /// Times by kind of puzzle.
    pub by_kind: BTreeMap<String, TimeTally>,
}

/// What a finished puzzle leaves behind besides its result, for one board size
/// and failure setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Detail {
    /// Wrong moves met with a warning. Only the warning setting gives any: under
    /// "loss on fail" every loss is one wrong move, and "quiet" checks none.
    pub warnings: u32,
    /// Wins without a single warning, counted under the warning setting only.
    pub unaided_wins: u32,
    /// The shortest timed win, in seconds.
    pub best_seconds: Option<u32>,
    /// Seconds spent on timed puzzles that ended in a loss.
    pub lost_seconds: u64,
}

/// Details section, keyed like [`Totals`]. It is left out of the document until
/// there is something in it, and says nothing of puzzles finished before the
/// section existed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Details {
    /// Details by size and failure setting.
    pub by_kind: BTreeMap<String, Detail>,
}

/// One engagement feature: its name, and whether some data has it turned on.
pub type EngagementFeature = (&'static str, fn(&PlayerData) -> bool);

/// Every feature that could make the game compulsive (ADR 0003). Each one must
/// be off in the default data; a new one is added here first.
pub const ENGAGEMENT: [EngagementFeature; 1] = [("timer", |data| data.times.enabled)];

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
    /// Play times.
    pub times: Times,
    /// Warnings, best times and time spent on losses.
    pub details: Details,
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
            times: Times::default(),
            details: Details::default(),
        }
    }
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

/// The document as JSON, the same for storage and export.
///
/// # Errors
/// Returns [`DataError::Malformed`] if serialising fails, which it cannot for
/// these types.
pub fn to_json(data: &PlayerData) -> Result<String, DataError> {
    Ok(json::encode_player_data(data))
}

fn version_ok(section: &'static str, found: u8) -> Result<(), DataError> {
    if found == SECTION_VERSION {
        Ok(())
    } else {
        Err(DataError::UnknownVersion { section, found })
    }
}

/// Parses a canonical base-10 `u8`: ASCII digits only, no leading `+`, and no
/// leading `0` except `"0"` itself.
fn parse_canonical_u8(s: &str) -> Option<u8> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if s.len() > 1 && s.starts_with('0') {
        return None;
    }
    s.parse().ok()
}

fn dimensions_ok(categories: u8, positions: u8) -> bool {
    (MIN_CATEGORIES..=MAX_DIMENSION).contains(&categories)
        && (MIN_POSITIONS..=MAX_DIMENSION).contains(&positions)
}

fn parse_size_key(key: &str) -> Option<(u8, u8)> {
    let (c, p) = key.split_once('x')?;
    let c = parse_canonical_u8(c)?;
    let p = parse_canonical_u8(p)?;
    dimensions_ok(c, p).then_some((c, p))
}

/// Whether `key` reads `<size>/<open clues>/<failure>` with canonical numbers
/// and values in range for that board size.
fn time_key_ok(key: &str) -> bool {
    let mut parts = key.split('/');
    let (Some(size), Some(open), Some(failure), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let Some((categories, positions)) = parse_size_key(size) else {
        return false;
    };
    let Some(open) = parse_canonical_u8(open) else {
        return false;
    };
    u16::from(open) <= u16::from(categories) * u16::from(positions)
        && Failure::from_token(failure).is_some()
}

fn validate_tile_sets_raw(enabled: &[String]) -> Result<(), DataError> {
    let mut seen = BTreeSet::new();
    for id in enabled {
        if id.is_empty() {
            return Err(DataError::Invalid("empty tile set id".to_string()));
        }
        if !seen.insert(id.as_str()) {
            return Err(DataError::Invalid(format!("duplicate tile set \"{id}\"")));
        }
    }
    Ok(())
}

/// Whether `key` reads `<size>/<failure>` for a board size in range.
fn totals_key_ok(key: &str) -> bool {
    parse_totals_key(key).is_some()
}

/// The board size and failure setting a `<size>/<failure>` key names.
fn parse_totals_key(key: &str) -> Option<(u8, u8, Failure)> {
    let (size, failure) = key.split_once('/')?;
    let (categories, positions) = parse_size_key(size)?;
    Some((categories, positions, Failure::from_token(failure)?))
}

/// Details must agree with the totals of the same kind of puzzle: nothing can
/// be said of wins or losses that never happened.
fn validate_details(data: &PlayerData) -> Result<(), DataError> {
    for (key, detail) in &data.details.by_kind {
        if !totals_key_ok(key) {
            return Err(DataError::Invalid(format!("details key \"{key}\"")));
        }
        let tally = data.totals.by_kind.get(key).copied().unwrap_or_default();
        if detail.unaided_wins > tally.wins
            || (detail.best_seconds.is_some() && tally.wins == 0)
            || (detail.lost_seconds > 0 && tally.losses == 0)
        {
            return Err(DataError::Invalid(format!(
                "details \"{key}\" do not fit its {} wins and {} losses",
                tally.wins, tally.losses
            )));
        }
    }
    Ok(())
}

fn validate(data: &PlayerData) -> Result<(), DataError> {
    let bad = |what: String| Err(DataError::Invalid(what));
    if data.settings.volume > 100 {
        return bad(format!("volume {} is above 100", data.settings.volume));
    }
    for (key, &open) in &data.difficulty.open_by_size {
        let Some((c, p)) = parse_size_key(key) else {
            return bad(format!("board size \"{key}\""));
        };
        let cap = recommended_open_cap(c, p);
        if open > cap {
            return bad(format!("{open} given positions for {key} is above {cap}"));
        }
    }
    let known_sets = all_tile_sets();
    let mut seen_sets = BTreeSet::new();
    for id in &data.tile_sets.enabled {
        if id.is_empty() {
            return bad("empty tile set id".to_string());
        }
        if !known_sets.iter().any(|k| k == id) {
            return bad(format!("unknown tile set \"{id}\""));
        }
        if !seen_sets.insert(id.as_str()) {
            return bad(format!("duplicate tile set \"{id}\""));
        }
    }
    for key in data.totals.by_kind.keys() {
        if !totals_key_ok(key) {
            return bad(format!("totals key \"{key}\""));
        }
    }
    let mut seen_tips = BTreeSet::new();
    for id in &data.tips.dismissed {
        if id.is_empty() || id.chars().any(char::is_whitespace) {
            return bad(format!("tip id \"{id}\""));
        }
        if !seen_tips.insert(id.as_str()) {
            return bad(format!("duplicate tip \"{id}\""));
        }
    }
    for (key, tally) in &data.times.by_kind {
        if !time_key_ok(key) {
            return bad(format!("play time key \"{key}\""));
        }
        if tally.solved == 0 && tally.seconds > 0 {
            return bad(format!(
                "play time \"{key}\" has {} seconds with 0 solved",
                tally.seconds
            ));
        }
    }
    validate_details(data)
}

/// Reads a document strictly: unknown fields, unknown versions, missing
/// sections and out-of-range values are all refused, and nothing partial is
/// returned.
///
/// # Errors
/// Returns a [`DataError`] naming the first problem found.
pub fn from_json(text: &str) -> Result<PlayerData, DataError> {
    let doc = json::decode_document(text)?;
    if doc.format != FORMAT {
        return Err(DataError::WrongFormat(doc.format));
    }
    version_ok("settings", doc.settings.0)?;
    version_ok("difficulty", doc.difficulty.0)?;
    version_ok("tile_sets", doc.tile_sets.0)?;
    version_ok("totals", doc.totals.0)?;
    version_ok("tips", doc.tips.0)?;
    let times = match doc.times {
        Some((version, data)) => {
            version_ok("times", version)?;
            data
        }
        None => Times::default(),
    };
    let details = match doc.details {
        Some((version, data)) => {
            version_ok("details", version)?;
            data
        }
        None => Details::default(),
    };
    validate_tile_sets_raw(&doc.tile_sets.1.enabled)?;
    let data = PlayerData {
        settings: doc.settings.1,
        difficulty: doc.difficulty.1,
        tile_sets: TileSets {
            enabled: migrate_tile_sets(doc.tile_sets.1.enabled),
        },
        totals: doc.totals.1,
        tips: doc.tips.1,
        times,
        details,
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
    /// Timed puzzles solved.
    pub timed: u32,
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
        timed: data
            .times
            .by_kind
            .values()
            .fold(0u32, |n, t| n.saturating_add(t.solved)),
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
///
/// # Errors
/// Returns [`DataError::Invalid`] if `categories` or `positions` is outside
/// the supported board size range.
pub fn record(
    data: &PlayerData,
    categories: u8,
    positions: u8,
    failure: Failure,
    result: GameResult,
) -> Result<PlayerData, DataError> {
    if !dimensions_ok(categories, positions) {
        return Err(DataError::Invalid(format!(
            "board size {categories}x{positions}"
        )));
    }
    let mut next = data.clone();
    let tally = next
        .totals
        .by_kind
        .entry(totals_key(categories, positions, failure))
        .or_default();
    match result {
        GameResult::Win { .. } => tally.wins = tally.wins.saturating_add(1),
        GameResult::Loss => tally.losses = tally.losses.saturating_add(1),
    }
    if !data.difficulty.frozen {
        let current = default_open(data, categories, positions);
        let cap = recommended_open_cap(categories, positions);
        let stepped = match result {
            GameResult::Win { unaided: true } => Some(current.saturating_sub(1).min(cap)),
            GameResult::Win { unaided: false } => None,
            GameResult::Loss => Some(current.saturating_add(1).min(cap)),
        };
        if let Some(open) = stepped {
            next.difficulty
                .open_by_size
                .insert(size_key(categories, positions), open);
        }
    }
    Ok(next)
}

/// The key totals and details are kept under for one kind of puzzle.
#[must_use]
pub fn totals_key(categories: u8, positions: u8, failure: Failure) -> String {
    format!("{}/{}", size_key(categories, positions), failure.token())
}

/// Adds a finished puzzle's warnings and, if it was timed, its time to the
/// details of its kind. Call it after [`record`], which counts the result.
///
/// # Errors
/// Returns [`DataError::Invalid`] if the board size is out of range.
pub fn record_details(
    data: &PlayerData,
    categories: u8,
    positions: u8,
    failure: Failure,
    result: GameResult,
    warnings: u32,
    seconds: Option<u32>,
) -> Result<PlayerData, DataError> {
    if !dimensions_ok(categories, positions) {
        return Err(DataError::Invalid(format!(
            "board size {categories}x{positions}"
        )));
    }
    let mut next = data.clone();
    let key = totals_key(categories, positions, failure);
    let mut detail = next.details.by_kind.get(&key).copied().unwrap_or_default();
    if failure == Failure::WarningOnly {
        detail.warnings = detail.warnings.saturating_add(warnings);
        if result == (GameResult::Win { unaided: true }) {
            detail.unaided_wins = detail.unaided_wins.saturating_add(1);
        }
    }
    if let Some(seconds) = seconds {
        match result {
            GameResult::Win { .. } => {
                let best = detail.best_seconds.map_or(seconds, |b| b.min(seconds));
                detail.best_seconds = Some(best);
            }
            GameResult::Loss => {
                detail.lost_seconds = detail.lost_seconds.saturating_add(u64::from(seconds));
            }
        }
    }
    if detail != Detail::default() {
        next.details.by_kind.insert(key, detail);
    }
    Ok(next)
}

/// The key play times are kept under for one kind of puzzle.
#[must_use]
pub fn time_key(categories: u8, positions: u8, open: u8, failure: Failure) -> String {
    format!(
        "{}/{open}/{}",
        size_key(categories, positions),
        failure.token()
    )
}

/// Adds a solved puzzle's time to its kind, whether or not the timer is on show.
///
/// # Errors
/// Returns [`DataError::Invalid`] if the board size is out of range or `open`
/// exceeds the board's cell count.
pub fn record_time(
    data: &PlayerData,
    categories: u8,
    positions: u8,
    open: u8,
    failure: Failure,
    seconds: u32,
) -> Result<PlayerData, DataError> {
    if !dimensions_ok(categories, positions) {
        return Err(DataError::Invalid(format!(
            "board size {categories}x{positions}"
        )));
    }
    if u16::from(open) > u16::from(categories) * u16::from(positions) {
        return Err(DataError::Invalid(format!(
            "{open} open clues for {categories}x{positions}"
        )));
    }
    let mut next = data.clone();
    let key = time_key(categories, positions, open, failure);
    let tally = next.times.by_kind.entry(key).or_default();
    tally.solved = tally.solved.saturating_add(1);
    tally.seconds = tally.seconds.saturating_add(u64::from(seconds));
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::{
        default_open, from_json, preview, record, record_details, record_time, time_key, to_json,
        DataError, Detail, GameResult, PlayerData, Tally, TimeTally, ENGAGEMENT, FORMAT,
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
        )
        .expect("valid");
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
        )
        .expect("valid");
        assert_eq!(default_open(&aided, 4, 5), base);
        let unaided = record(
            &start,
            4,
            5,
            Failure::WarningOnly,
            GameResult::Win { unaided: true },
        )
        .expect("valid");
        assert_eq!(default_open(&unaided, 4, 5), base - 1);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn a_loss_raises_the_default_up_to_the_cap() {
        let mut data = PlayerData::default();
        for _ in 0..20 {
            data = record(&data, 4, 5, Failure::LossOnFail, GameResult::Loss).expect("valid");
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
            )
            .expect("valid");
        }
        assert_eq!(default_open(&data, 3, 4), 0);
        data.difficulty.frozen = true;
        let after = record(&data, 3, 4, Failure::Quiet, GameResult::Loss).expect("valid");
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
        )
        .expect("valid");
        data = record(
            &data,
            4,
            5,
            Failure::Quiet,
            GameResult::Win { unaided: true },
        )
        .expect("valid");
        data = record(&data, 3, 4, Failure::Quiet, GameResult::Loss).expect("valid");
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
    fn every_engagement_feature_is_off_until_the_player_turns_it_on() {
        let fresh = PlayerData::default();
        for (name, on) in ENGAGEMENT {
            assert!(!on(&fresh), "{name} is on by default");
        }
        assert!(!json().contains("times"));
        // Finishing a puzzle keeps its time for the stats page, and turns nothing on.
        let played = record_time(&fresh, 4, 5, 3, Failure::WarningOnly, 90).expect("valid");
        assert_eq!(played.times.by_kind["4x5/3/warning"].seconds, 90);
        for (name, on) in ENGAGEMENT {
            assert!(!on(&played), "{name} was turned on by playing");
        }
        assert_eq!(from_json(&to_json(&played).expect("json")), Ok(played));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn details_keep_warnings_and_times_whether_or_not_the_timer_shows() {
        let win = GameResult::Win { unaided: false };
        let finish = |data: &PlayerData, result, warnings, seconds| {
            let counted = record(data, 4, 5, Failure::WarningOnly, result).expect("valid");
            record_details(
                &counted,
                4,
                5,
                Failure::WarningOnly,
                result,
                warnings,
                seconds,
            )
            .expect("valid")
        };
        let untimed = finish(&PlayerData::default(), win, 3, None);
        assert_eq!(
            untimed.details.by_kind["4x5/warning"],
            Detail {
                warnings: 3,
                ..Detail::default()
            }
        );
        assert!(!untimed.times.enabled);
        let timed = finish(&untimed, GameResult::Win { unaided: true }, 0, Some(80));
        let timed = finish(&timed, win, 1, Some(200));
        let timed = finish(&timed, GameResult::Loss, 0, Some(15));
        assert_eq!(
            timed.details.by_kind["4x5/warning"],
            Detail {
                warnings: 4,
                unaided_wins: 1,
                best_seconds: Some(80),
                lost_seconds: 15,
            }
        );
        assert_eq!(from_json(&to_json(&timed).expect("json")), Ok(timed));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn details_with_nothing_to_say_are_not_written() {
        let quiet = GameResult::Win { unaided: true };
        let after = record_details(&PlayerData::default(), 4, 5, Failure::Quiet, quiet, 0, None)
            .expect("valid");
        assert_eq!(after, PlayerData::default());
        assert!(!json().contains("details"));
        assert!(record_details(&after, 9, 9, Failure::Quiet, quiet, 0, None).is_err());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn import_refuses_details_that_contradict_the_totals() {
        let detail = Detail::default();
        for (key, bad) in [
            ("4x5/3/warning", detail),
            ("04x5/warning", detail),
            (
                "4x5/warning",
                Detail {
                    unaided_wins: 2,
                    ..detail
                },
            ),
            (
                "4x5/warning",
                Detail {
                    lost_seconds: 5,
                    ..detail
                },
            ),
            (
                "3x4/warning",
                Detail {
                    best_seconds: Some(5),
                    ..detail
                },
            ),
        ] {
            let mut data = PlayerData::default();
            data.totals
                .by_kind
                .insert("4x5/warning".into(), Tally { wins: 1, losses: 0 });
            data.details.by_kind.insert(key.into(), bad);
            let text = to_json(&data).expect("json");
            assert!(
                matches!(from_json(&text), Err(DataError::Invalid(_))),
                "{key} {bad:?}"
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn play_times_average_per_kind_of_puzzle_and_survive_a_round_trip() {
        let mut data = PlayerData::default();
        data.times.enabled = true;
        let easy = time_key(4, 5, 3, Failure::WarningOnly);
        let hard = time_key(4, 5, 1, Failure::WarningOnly);
        assert_eq!(easy, "4x5/3/warning");
        for (open, seconds) in [(3, 60), (3, 91), (1, 600)] {
            data = record_time(&data, 4, 5, open, Failure::WarningOnly, seconds).expect("valid");
        }
        assert_eq!(data.times.by_kind[&easy].average(), Some(75));
        assert_eq!(data.times.by_kind[&hard].average(), Some(600));
        assert_eq!(TimeTally::default().average(), None);
        assert_eq!(preview(&data).timed, 3);
        assert_eq!(from_json(&to_json(&data).expect("json")), Ok(data));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn import_refuses_a_play_time_for_no_real_kind_of_puzzle() {
        for key in [
            "4x5/warning",
            "4x5/300/warning",
            "3x4/13/warning",
            "3x4/64/warning",
            "4x5/21/warning",
            "1x5/3/loss",
            "4x5/3/nope",
            "4x5/3/loss/x",
            "+4x5/3/warning",
            "04x5/3/warning",
            "4x05/3/warning",
            "4x5/+3/warning",
            "4x5/+03/warning",
            "4x5/03/warning",
            "4x5/00/warning",
        ] {
            let mut data = PlayerData::default();
            data.times.by_kind.insert(key.into(), TimeTally::default());
            let text = to_json(&data).expect("json");
            assert!(
                matches!(from_json(&text), Err(DataError::Invalid(_))),
                "{key}"
            );
        }
        // Boundary valid open counts (0 and full cell count) still import.
        for key in ["3x4/0/warning", "3x4/12/warning", "8x8/64/quiet"] {
            let mut data = PlayerData::default();
            data.times.by_kind.insert(
                key.into(),
                TimeTally {
                    solved: 1,
                    seconds: 0,
                },
            );
            let text = to_json(&data).expect("json");
            assert!(from_json(&text).is_ok(), "{key}");
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn import_refuses_non_canonical_size_and_totals_keys() {
        for size in ["+4x5", "4x+5", "04x5", "4x05", "+4x05", "4x5 ", " 4x5"] {
            let mut data = PlayerData::default();
            data.difficulty.open_by_size.insert(size.into(), 1);
            let text = to_json(&data).expect("json");
            assert!(
                matches!(from_json(&text), Err(DataError::Invalid(_))),
                "difficulty {size:?}"
            );

            let mut data = PlayerData::default();
            data.totals
                .by_kind
                .insert(format!("{size}/warning"), Tally::default());
            let text = to_json(&data).expect("json");
            assert!(
                matches!(from_json(&text), Err(DataError::Invalid(_))),
                "totals {size:?}"
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn import_validates_tile_sets_tips_and_time_tallies() {
        // Tile sets: empty id, unknown id, duplicates (including legacy emoji).
        for bad_sets in [
            vec![""],
            vec!["not-a-real-set"],
            vec!["shapes", "shapes"],
            vec!["emoji", "emoji"],
            vec!["emoji", "not-a-real-set"],
        ] {
            let mut data = PlayerData::default();
            data.tile_sets.enabled = bad_sets.into_iter().map(str::to_string).collect();
            let text = to_json(&data).expect("json");
            assert!(matches!(from_json(&text), Err(DataError::Invalid(_))));
        }
        // Empty enabled list is valid (player turned all sets off).
        let mut none_enabled = PlayerData::default();
        none_enabled.tile_sets.enabled.clear();
        assert!(from_json(&to_json(&none_enabled).expect("json")).is_ok());

        // Tips: empty, whitespace-only, embedded whitespace, duplicates.
        for bad_tips in [
            vec![""],
            vec!["   "],
            vec!["\t"],
            vec![" first-board"],
            vec!["first board"],
            vec!["first-board", "first-board"],
        ] {
            let mut data = PlayerData::default();
            data.tips.dismissed = bad_tips.into_iter().map(str::to_string).collect();
            let text = to_json(&data).expect("json");
            assert!(matches!(from_json(&text), Err(DataError::Invalid(_))));
        }
        let mut good_tips = PlayerData::default();
        good_tips.tips.dismissed = vec!["first-board".into(), "first-warning".into()];
        assert!(from_json(&to_json(&good_tips).expect("json")).is_ok());

        // TimeTally: nonzero seconds with zero solved is impossible.
        let mut data = PlayerData::default();
        data.times.enabled = true;
        data.times.by_kind.insert(
            "4x5/3/warning".into(),
            TimeTally {
                solved: 0,
                seconds: 1,
            },
        );
        let text = to_json(&data).expect("json");
        assert!(matches!(from_json(&text), Err(DataError::Invalid(_))));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn record_and_record_time_reject_out_of_range_inputs_and_saturate() {
        let mut data = PlayerData::default();
        data.times.enabled = true;

        for (c, p) in [(0, 4), (2, 4), (3, 3), (9, 4), (4, 9), (255, 255)] {
            assert!(
                matches!(
                    record(&data, c, p, Failure::Quiet, GameResult::Loss),
                    Err(DataError::Invalid(_))
                ),
                "record {c}x{p}"
            );
            assert!(
                matches!(
                    record_time(&data, c, p, 0, Failure::Quiet, 10),
                    Err(DataError::Invalid(_))
                ),
                "record_time {c}x{p}"
            );
        }

        // Open count above categories * positions is refused, timer on show or not.
        let off = PlayerData::default();
        assert!(matches!(
            record_time(&off, 3, 4, 13, Failure::WarningOnly, 10),
            Err(DataError::Invalid(_))
        ));
        assert!(matches!(
            record_time(&data, 3, 4, 13, Failure::WarningOnly, 10),
            Err(DataError::Invalid(_))
        ));
        assert!(record_time(&data, 3, 4, 12, Failure::WarningOnly, 10).is_ok());

        // A crafted u8::MAX stored open count never overflows on Loss or stays above cap.
        let mut maxed = PlayerData::default();
        maxed.difficulty.open_by_size.insert("4x5".into(), u8::MAX);
        let after_loss = record(&maxed, 4, 5, Failure::Quiet, GameResult::Loss).expect("valid");
        assert_eq!(default_open(&after_loss, 4, 5), 7);
        let after_win = record(
            &maxed,
            4,
            5,
            Failure::Quiet,
            GameResult::Win { unaided: true },
        )
        .expect("valid");
        assert_eq!(default_open(&after_win, 4, 5), 7);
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

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn stored_languages_stay_in_parity_with_core_languages() {
        use super::Lang;
        use zebra_core::language::Language;

        assert_eq!(Lang::ALL.len(), Language::ALL.len());
        for (lang, core) in Lang::ALL.into_iter().zip(Language::ALL) {
            assert_eq!(Lang::from(core), lang);
            assert_eq!(Language::from(lang), core);

            let mut data = PlayerData::default();
            data.settings.language = Some(lang);
            let loaded = from_json(&to_json(&data).expect("json")).expect("loads");
            assert_eq!(loaded.settings.language, Some(lang));
        }
    }
}
