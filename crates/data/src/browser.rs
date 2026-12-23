//! Pure parsers and codecs for browser-facing strings: page query parameters,
//! saved move logs, and saved new-puzzle setup values.
//!
//! Kept free of browser APIs so they can be unit-tested on every target and
//! fuzzed directly without `wasm32` bindings.

use zebra_core::params::GENERATOR_VERSION;
use zebra_core::play::{Action, CellId, Failure};

/// Everything needed to start a puzzle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Generator version (`v=` in the address).
    pub version: u8,
    /// Number of categories.
    pub categories: u8,
    /// Number of positions.
    pub positions: u8,
    /// Open clues.
    pub open: u8,
    /// How wrong moves are handled.
    pub failure: Failure,
    /// The seed.
    pub seed: [u8; 32],
}

/// Why the address could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// A value was not a number in range.
    BadNumber(String),
    /// The address names a generator version this build does not support.
    UnsupportedVersion {
        /// Version present in the address.
        found: u8,
        /// Generator version supported by this build.
        supported: u8,
    },
    /// The failure setting is unknown.
    BadFailure(String),
    /// The seed is neither decimal nor 64 hex digits.
    BadSeed(String),
    /// The browser could not supply random bytes for a new seed.
    Random(String),
}

/// Reads `?v=2&c=4&p=5&o=2&failure=warning&seed=...`. Missing values take the
/// defaults (current generator version for `v`), and a missing seed comes from
/// `random`. An explicit `v` that does not match [`GENERATOR_VERSION`] fails
/// with [`ConfigError::UnsupportedVersion`].
///
/// # Errors
/// Returns a [`ConfigError`] for a value that does not parse or an unsupported
/// generator version.
pub fn parse_query(
    query: &str,
    random: impl FnOnce() -> Result<[u8; 32], String>,
) -> Result<Config, ConfigError> {
    let mut config = Config {
        version: GENERATOR_VERSION,
        categories: 4,
        positions: 5,
        open: 2,
        failure: Failure::WarningOnly,
        seed: [0; 32],
    };
    let mut seed = None;
    for pair in query
        .trim_start_matches('?')
        .split('&')
        .filter(|p| !p.is_empty())
    {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "v" => {
                let v = number(value)?;
                if v != GENERATOR_VERSION {
                    return Err(ConfigError::UnsupportedVersion {
                        found: v,
                        supported: GENERATOR_VERSION,
                    });
                }
                config.version = v;
            }
            "c" => config.categories = number(value)?,
            "p" => config.positions = number(value)?,
            "o" => config.open = number(value)?,
            "failure" => config.failure = failure(value)?,
            "seed" => seed = Some(parse_seed(value)?),
            _ => {}
        }
    }
    config.seed = match seed {
        Some(seed) => seed,
        None => random().map_err(ConfigError::Random)?,
    };
    Ok(config)
}

fn number(value: &str) -> Result<u8, ConfigError> {
    value
        .parse()
        .map_err(|_| ConfigError::BadNumber(value.to_string()))
}

fn failure(value: &str) -> Result<Failure, ConfigError> {
    Failure::from_token(value).ok_or_else(|| ConfigError::BadFailure(value.to_string()))
}

fn parse_seed(value: &str) -> Result<[u8; 32], ConfigError> {
    let bad = || ConfigError::BadSeed(value.to_string());
    if value.len() == 64 {
        let mut out = [0u8; 32];
        for (slot, pair) in out.iter_mut().zip(value.as_bytes().chunks(2)) {
            let text = std::str::from_utf8(pair).map_err(|_| bad())?;
            *slot = u8::from_str_radix(text, 16).map_err(|_| bad())?;
        }
        return Ok(out);
    }
    let n: u64 = value.parse().map_err(|_| bad())?;
    let mut out = [0u8; 32];
    for (slot, b) in out.iter_mut().zip(n.to_le_bytes()) {
        *slot = b;
    }
    Ok(out)
}

/// The seed as 64 lowercase hex digits.
#[must_use]
pub fn seed_hex(seed: &[u8; 32]) -> String {
    seed.iter()
        .flat_map(|b| [b >> 4, b & 0xf])
        .filter_map(|n| char::from_digit(u32::from(n), 16))
        .collect()
}

/// A move as four characters: its kind, then category, position and tile in
/// base 36. A clear has no tile, written as 0.
#[must_use]
pub fn encode_move(action: Action) -> String {
    let digit = |n: u8| char::from_digit(u32::from(n), 36).unwrap_or('0');
    let (kind, cell, tile) = match action {
        Action::Choose { cell, tile } => ('C', cell, tile),
        Action::Hide { cell, tile } => ('H', cell, tile),
        Action::Restore { cell, tile } => ('R', cell, tile),
        Action::Clear { cell } => ('X', cell, 0),
    };
    format!(
        "{kind}{}{}{}",
        digit(cell.category),
        digit(cell.position),
        digit(tile)
    )
}

/// One thing the player can take back: a move on the board, or a clue hidden or
/// shown. The board itself knows nothing of clue marks, so they are kept beside
/// its moves, in the order things happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A move on the board.
    Move(Action),
    /// The clue with this index was hidden (`true`) or shown again.
    Clue {
        /// Index in the puzzle's clue list.
        index: u8,
        /// Whether the step hid it.
        hidden: bool,
    },
}

/// A step as four characters: a move as [`encode_move`] writes it, or `K`
/// (clue hidden) or `S` (clue shown) and the clue's index as three digits.
#[must_use]
pub fn encode_step(step: Step) -> String {
    match step {
        Step::Move(action) => encode_move(action),
        Step::Clue { index, hidden } => {
            format!("{}{index:03}", if hidden { 'K' } else { 'S' })
        }
    }
}

fn decode_step(word: [char; 4]) -> Option<Step> {
    let [kind, a, b, c] = word;
    if matches!(kind, 'K' | 'S') {
        let index = [a, b, c].iter().collect::<String>().parse().ok()?;
        return Some(Step::Clue {
            index,
            hidden: kind == 'K',
        });
    }
    let digit = |c: char| c.to_digit(36).and_then(|d| u8::try_from(d).ok());
    let cell = CellId {
        category: digit(a)?,
        position: digit(b)?,
    };
    let tile = digit(c)?;
    match kind {
        'C' => Some(Step::Move(Action::Choose { cell, tile })),
        'H' => Some(Step::Move(Action::Hide { cell, tile })),
        'R' => Some(Step::Move(Action::Restore { cell, tile })),
        'X' => Some(Step::Move(Action::Clear { cell })),
        _ => None,
    }
}

/// Steps written by [`encode_step`], or `None` if the text is not exactly that.
#[must_use]
pub fn decode_steps(text: &str) -> Option<Vec<Step>> {
    let chars: Vec<char> = text.chars().collect();
    if !chars.len().is_multiple_of(4) {
        return None;
    }
    chars
        .chunks(4)
        .map(|word| decode_step(word.try_into().ok()?))
        .collect()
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
#[must_use]
pub fn parse_setup(text: &str) -> Option<SavedSetup> {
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
