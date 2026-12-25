//! Pure parsers and codecs for browser-facing strings: page query parameters,
//! saved move logs, and saved new-puzzle setup values.
//!
//! Kept free of browser APIs so they can be unit-tested on every target and
//! fuzzed directly without `wasm32` bindings.

use zebra_core::grid::{MAX_CATEGORIES, MAX_POSITIONS};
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

/// The digits of a saved move: base 36 as it has always been written, then the
/// capitals for the numbers after it.
const DIGITS: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

const _: () = {
    assert!(MAX_CATEGORIES as usize <= DIGITS.len());
    assert!(MAX_POSITIONS as usize <= DIGITS.len());
};

fn digit(n: u8) -> char {
    DIGITS.get(usize::from(n)).map_or('0', |&d| char::from(d))
}

fn undigit(c: char) -> Option<u8> {
    let at = DIGITS.iter().position(|&d| char::from(d) == c)?;
    u8::try_from(at).ok()
}

/// A move as four characters: its kind, then category, position and tile as
/// one digit each (0-9, a-z, A-Z). A clear has no tile, written as 0.
#[must_use]
pub fn encode_move(action: Action) -> String {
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
        index: u16,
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
    let cell = CellId {
        category: undigit(a)?,
        position: undigit(b)?,
    };
    let tile = undigit(c)?;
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

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unnecessary_wraps,
        reason = "matches the fallible signature parse_query takes"
    )]

    use super::{
        decode_steps, encode_step, parse_query, parse_setup, seed_hex, Config, ConfigError,
        SavedSetup, Step,
    };
    use zebra_core::grid::MAX_CATEGORIES;
    use zebra_core::params::GENERATOR_VERSION;
    use zebra_core::play::{Action, CellId, Failure};

    fn cell(category: u8, position: u8) -> CellId {
        CellId { category, position }
    }

    fn random() -> Result<[u8; 32], String> {
        Ok([7; 32])
    }

    #[test]
    fn defaults_apply_to_an_empty_query() {
        let c = parse_query("", random).expect("config");
        assert_eq!(
            c,
            Config {
                version: GENERATOR_VERSION,
                categories: 4,
                positions: 5,
                open: 2,
                failure: Failure::WarningOnly,
                seed: [7; 32]
            }
        );
    }

    #[test]
    fn every_setting_can_be_given() {
        let c = parse_query(
            &format!("?v={GENERATOR_VERSION}&c=3&p=4&o=0&failure=quiet&seed=5"),
            random,
        )
        .expect("config");
        assert_eq!(
            (c.version, c.categories, c.positions, c.open, c.failure),
            (GENERATOR_VERSION, 3, 4, 0, Failure::Quiet)
        );
        assert_eq!(c.seed.first(), Some(&5));
    }

    #[test]
    fn unsupported_generator_versions_fail_clearly() {
        for bad in [0, GENERATOR_VERSION - 1, GENERATOR_VERSION + 1] {
            assert_eq!(
                parse_query(&format!("?v={bad}&c=3&p=4&o=0&seed=5"), random),
                Err(ConfigError::UnsupportedVersion {
                    found: bad,
                    supported: GENERATOR_VERSION,
                })
            );
        }
        assert!(matches!(
            parse_query("?v=nope&c=3&p=4&o=0&seed=5", random),
            Err(ConfigError::BadNumber(_))
        ));
    }

    #[test]
    fn failure_tokens_round_trip() {
        for f in [Failure::WarningOnly, Failure::LossOnFail, Failure::Quiet] {
            let c = parse_query(&format!("failure={}", f.token()), random).expect("config");
            assert_eq!(c.failure, f);
        }
    }

    #[test]
    fn a_hex_seed_round_trips() {
        let hex = seed_hex(&[0xab; 32]);
        let c = parse_query(&format!("seed={hex}"), random).expect("config");
        assert_eq!(c.seed, [0xab; 32]);
        assert_eq!(seed_hex(&c.seed), hex);
    }

    #[test]
    fn missing_randomness_is_an_error_only_when_it_is_needed() {
        let none = || Err("no crypto".to_string());
        assert!(matches!(parse_query("", none), Err(ConfigError::Random(_))));
        assert!(parse_query("seed=1", none).is_ok());
    }

    #[test]
    fn bad_values_are_errors() {
        assert!(matches!(
            parse_query("c=x", random),
            Err(ConfigError::BadNumber(_))
        ));
        assert!(matches!(
            parse_query("failure=nope", random),
            Err(ConfigError::BadFailure(_))
        ));
        assert!(matches!(
            parse_query("seed=zz", random),
            Err(ConfigError::BadSeed(_))
        ));
        assert!(matches!(
            parse_query(&format!("seed={}", "g".repeat(64)), random),
            Err(ConfigError::BadSeed(_))
        ));
    }

    #[test]
    fn moves_survive_a_round_trip() {
        let steps = [
            Step::Move(Action::Choose {
                cell: cell(1, 2),
                tile: 3,
            }),
            Step::Move(Action::Hide {
                cell: cell(0, 0),
                tile: 4,
            }),
            Step::Clue {
                index: 107,
                hidden: true,
            },
            Step::Move(Action::Restore {
                cell: cell(0, 0),
                tile: 4,
            }),
            Step::Clue {
                index: 7,
                hidden: false,
            },
            Step::Move(Action::Clear { cell: cell(1, 2) }),
        ];
        let text: String = steps.iter().map(|&s| encode_step(s)).collect();
        assert_eq!(text, "C123H004K107R004S007X120");
        assert_eq!(decode_steps(&text), Some(steps.to_vec()));
        assert_eq!(decode_steps(""), Some(vec![]));
    }

    #[test]
    fn steps_on_the_largest_board_survive_a_round_trip() {
        let steps = [
            Step::Move(Action::Hide {
                cell: cell(35, 8),
                tile: 8,
            }),
            Step::Move(Action::Hide {
                cell: cell(MAX_CATEGORIES - 1, 8),
                tile: 0,
            }),
            Step::Clue {
                index: 300,
                hidden: true,
            },
        ];
        let text: String = steps.iter().map(|&s| encode_step(s)).collect();
        assert_eq!(text, "Hz88HE80K300");
        assert_eq!(decode_steps(&text), Some(steps.to_vec()));
    }

    #[test]
    fn damaged_steps_are_refused() {
        for bad in ["C01", "Z012", "C0!2", "C012H0", "K0a1"] {
            assert_eq!(decode_steps(bad), None, "{bad}");
        }
    }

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
    fn a_damaged_setup_is_nothing_saved() {
        for bad in ["", "4|5", "4|5||nope", "4|5||quiet|x"] {
            assert_eq!(parse_setup(bad), None, "{bad}");
        }
    }
}
