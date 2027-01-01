//! Pure parsers and codecs for browser-facing strings: page query parameters,
//! saved move logs, and saved new-puzzle setup values.
//!
//! Kept free of browser APIs so they can be unit-tested on every target and
//! fuzzed directly without `wasm32` bindings.

use zebra_core::clue::Branch;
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

/// Reads `?v=3&c=4&p=5&o=2&failure=warning&seed=...`. Missing values take the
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

/// Digits accepted by the legacy 4-character step format (base 36, then `A`-`Z`).
const LEGACY_DIGITS: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

fn undigit(c: char) -> Option<u8> {
    let at = LEGACY_DIGITS.iter().position(|&d| char::from(d) == c)?;
    u8::try_from(at).ok()
}

/// Parses a canonical decimal `u8`: ASCII digits only, no leading `+`, and no
/// leading `0` except `"0"`.
fn parse_u8(text: &str) -> Option<u8> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if text.len() > 1 && text.starts_with('0') {
        return None;
    }
    text.parse().ok()
}

/// Parses a canonical decimal `u16`: ASCII digits only, no leading `+`, and no
/// leading `0` except `"0"`.
fn parse_u16(text: &str) -> Option<u16> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if text.len() > 1 && text.starts_with('0') {
        return None;
    }
    text.parse().ok()
}

/// A move as a `;`-terminated decimal token: `C<cat>.<pos>.<tile>;`,
/// `H<cat>.<pos>.<tile>;`, `R<cat>.<pos>.<tile>;`, or `X<cat>.<pos>;`.
/// Scales to any `u8` board dimension without fixed-width limits.
#[must_use]
pub fn encode_move(action: Action) -> String {
    match action {
        Action::Choose { cell, tile } => format!("C{}.{}.{tile};", cell.category, cell.position),
        Action::Hide { cell, tile } => format!("H{}.{}.{tile};", cell.category, cell.position),
        Action::Restore { cell, tile } => format!("R{}.{}.{tile};", cell.category, cell.position),
        Action::Clear { cell } => format!("X{}.{};", cell.category, cell.position),
    }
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
    /// The crossed-out branch of the Either clue with this index changed. It
    /// holds both ends so that undo can go back from one branch to the other.
    Branch {
        /// Index in the puzzle's clue list.
        index: u16,
        /// The branch that was crossed out before, if any.
        from: Option<Branch>,
        /// The branch crossed out since, if any.
        to: Option<Branch>,
    },
}

/// A step as a `;`-terminated token: a move from [`encode_move`], or `K<index>;`
/// (clue hidden) / `S<index>;` (clue shown), or `B<index>.<from><to>;` (the
/// crossed-out branch changed: 0 none, 1 first, 2 second).
#[must_use]
pub fn encode_step(step: Step) -> String {
    match step {
        Step::Move(action) => encode_move(action),
        Step::Clue { index, hidden } => {
            format!("{}{index};", if hidden { 'K' } else { 'S' })
        }
        Step::Branch { index, from, to } => {
            format!("B{index}.{}{};", branch_digit(from), branch_digit(to))
        }
    }
}

const fn branch_digit(out: Option<Branch>) -> char {
    match out {
        None => '0',
        Some(Branch::First) => '1',
        Some(Branch::Second) => '2',
    }
}

/// The crossed-out branches before and after a change, or `None` if the text is
/// not two different digits from [`branch_digit`].
fn parse_branch_change(text: &str) -> Option<(Option<Branch>, Option<Branch>)> {
    let states = [None, Some(Branch::First), Some(Branch::Second)];
    let state = |digit: char| states.into_iter().find(|&s| branch_digit(s) == digit);
    let mut digits = text.chars();
    let (from, to) = (state(digits.next()?)?, state(digits.next()?)?);
    (digits.next().is_none() && from != to).then_some((from, to))
}

fn decode_delimited_step(token: &str) -> Option<Step> {
    let mut chars = token.chars();
    let kind = chars.next()?;
    let rest = chars.as_str();
    match kind {
        'K' | 'S' => Some(Step::Clue {
            index: parse_u16(rest)?,
            hidden: kind == 'K',
        }),
        'B' => {
            let (index, change) = rest.split_once('.')?;
            let (from, to) = parse_branch_change(change)?;
            Some(Step::Branch {
                index: parse_u16(index)?,
                from,
                to,
            })
        }
        'X' => {
            let (cat, pos) = rest.split_once('.')?;
            let cell = CellId {
                category: parse_u8(cat)?,
                position: parse_u8(pos)?,
            };
            Some(Step::Move(Action::Clear { cell }))
        }
        'C' | 'H' | 'R' => {
            let mut parts = rest.split('.');
            let (Some(cat), Some(pos), Some(tile), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return None;
            };
            let cell = CellId {
                category: parse_u8(cat)?,
                position: parse_u8(pos)?,
            };
            let tile = parse_u8(tile)?;
            match kind {
                'C' => Some(Step::Move(Action::Choose { cell, tile })),
                'H' => Some(Step::Move(Action::Hide { cell, tile })),
                'R' => Some(Step::Move(Action::Restore { cell, tile })),
                _ => None,
            }
        }
        _ => None,
    }
}

fn decode_legacy_step(word: [char; 4]) -> Option<Step> {
    let [kind, a, b, c] = word;
    if matches!(kind, 'K' | 'S') {
        let digits: String = [a, b, c].into_iter().collect();
        if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let index = digits.parse().ok()?;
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

/// Steps written by [`encode_step`] (or the legacy 4-character format from
/// earlier builds), or `None` if the text is malformed.
#[must_use]
pub fn decode_steps(text: &str) -> Option<Vec<Step>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    if text.contains(';') {
        let body = text.strip_suffix(';')?;
        return body.split(';').map(decode_delimited_step).collect();
    }
    let chars: Vec<char> = text.chars().collect();
    if !chars.len().is_multiple_of(4) {
        return None;
    }
    chars
        .chunks(4)
        .map(|word| decode_legacy_step(word.try_into().ok()?))
        .collect()
}

/// Prefix inside `zebra.trial` naming the Either branch being tried as
/// `@<clue>.<1|2>;` ahead of the trial's steps.
const TRIAL_BRANCH_PREFIX: char = '@';

/// Formats a `zebra.trial` payload from an optional tried Either branch and
/// encoded trial `steps`.
#[must_use]
pub fn encode_trial_payload(branch: Option<(u16, Branch)>, steps: &str) -> String {
    match branch {
        None => steps.to_string(),
        Some((clue, which)) => format!(
            "{TRIAL_BRANCH_PREFIX}{clue}.{};{steps}",
            branch_digit(Some(which))
        ),
    }
}

/// Splits a `zebra.trial` payload into `(tried_branch, steps)`. Returns `None`
/// when a leading `@` branch header is malformed.
#[must_use]
pub fn decode_trial_payload(payload: &str) -> Option<(Option<(u16, Branch)>, &str)> {
    let Some(rest) = payload.strip_prefix(TRIAL_BRANCH_PREFIX) else {
        return Some((None, payload));
    };
    let (header, steps) = rest.split_once(';')?;
    let (clue, branch_text) = header.split_once('.')?;
    let clue = parse_u16(clue)?;
    let branch = match branch_text {
        "1" => Branch::First,
        "2" => Branch::Second,
        _ => return None,
    };
    Some((Some((clue, branch)), steps))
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
        decode_steps, decode_trial_payload, encode_step, encode_trial_payload, parse_query,
        parse_setup, seed_hex, Config, ConfigError, SavedSetup, Step,
    };
    use zebra_core::clue::Branch;
    use zebra_core::params::GENERATOR_VERSION;
    use zebra_core::play::{Action, CellId, Failure};

    fn cell(category: u8, position: u8) -> CellId {
        CellId { category, position }
    }

    fn random() -> Result<[u8; 32], String> {
        Ok([7; 32])
    }

    #[test]
    fn branch_steps_round_trip_and_reject_bad_text() {
        let states = [None, Some(Branch::First), Some(Branch::Second)];
        for from in states {
            for to in states.into_iter().filter(|&to| to != from) {
                let step = Step::Branch {
                    index: 300,
                    from,
                    to,
                };
                assert_eq!(decode_steps(&encode_step(step)), Some(vec![step]));
            }
        }
        for bad in [
            "B7;",
            "B7.;",
            "B7.1;",
            "B7.11;",
            "B7.03;",
            "B7.012;",
            "B.01;",
            "B65536.01;",
        ] {
            assert_eq!(decode_steps(bad), None, "{bad}");
        }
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
        assert_eq!(text, "C1.2.3;H0.0.4;K107;R0.0.4;S7;X1.2;");
        assert_eq!(decode_steps(&text), Some(steps.to_vec()));
        // Legacy 4-character saves still load cleanly.
        assert_eq!(
            decode_steps("C123H004K107R004S007X120"),
            Some(steps.to_vec())
        );
        assert_eq!(decode_steps(""), Some(vec![]));
    }

    #[test]
    fn steps_on_arbitrary_board_sizes_and_clue_counts_survive_a_round_trip() {
        let steps = [
            Step::Move(Action::Hide {
                cell: cell(35, 8),
                tile: 8,
            }),
            Step::Move(Action::Hide {
                cell: cell(40, 8),
                tile: 0,
            }),
            Step::Move(Action::Choose {
                cell: cell(u8::MAX, 15),
                tile: 14,
            }),
            Step::Move(Action::Clear {
                cell: cell(100, 12),
            }),
            Step::Clue {
                index: 1234,
                hidden: true,
            },
            Step::Clue {
                index: u16::MAX,
                hidden: false,
            },
        ];
        let text: String = steps.iter().map(|&s| encode_step(s)).collect();
        assert_eq!(text, "H35.8.8;H40.8.0;C255.15.14;X100.12;K1234;S65535;");
        assert_eq!(decode_steps(&text), Some(steps.to_vec()));
        // Legacy base-62 4-char saves still load.
        assert_eq!(
            decode_steps("Hz88HE80K300"),
            Some(vec![
                Step::Move(Action::Hide {
                    cell: cell(35, 8),
                    tile: 8,
                }),
                Step::Move(Action::Hide {
                    cell: cell(40, 8),
                    tile: 0,
                }),
                Step::Clue {
                    index: 300,
                    hidden: true,
                },
            ])
        );
    }

    #[test]
    fn damaged_steps_are_refused() {
        for bad in [
            "C01",
            "Z012",
            "C0!2",
            "C012H0",
            "K0a1",
            "C1.2.3",
            "C1.2.3;H0",
            "C1.2.3;;",
            "C01.2.3;",
            "C256.0.0;",
            "X1.2.0;",
            "K01;",
            "K70000;",
            ";",
        ] {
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

    #[test]
    fn trial_payloads_round_trip_and_reject_bad_headers() {
        for (branch, steps, expected) in [
            (None, "", ""),
            (None, "H0.1.2;K3;", "H0.1.2;K3;"),
            (Some((0, Branch::First)), "", "@0.1;"),
            (Some((4, Branch::Second)), "C1.2.3;", "@4.2;C1.2.3;"),
            (Some((u16::MAX, Branch::First)), "B4.02;", "@65535.1;B4.02;"),
        ] {
            let encoded = encode_trial_payload(branch, steps);
            assert_eq!(encoded, expected);
            assert_eq!(decode_trial_payload(&encoded), Some((branch, steps)));
        }
        for bad in [
            "@",
            "@;",
            "@4.1",
            "@04.1;",
            "@4.0;",
            "@4.3;",
            "@4;",
            "@.1;",
            "@65536.1;",
            "@4.1.2;",
            "@-1.1;",
        ] {
            assert_eq!(decode_trial_payload(bad), None, "{bad}");
        }
    }
}
