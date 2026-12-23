//! Puzzle settings read from the page address, so a puzzle can be reproduced
//! from its board size, open clue count, generator version and seed.

use zebra_core::play::Failure;

/// Everything needed to start a puzzle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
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
    /// The failure setting is unknown.
    BadFailure(String),
    /// The seed is neither decimal nor 64 hex digits.
    BadSeed(String),
    /// The browser could not supply random bytes for a new seed.
    Random(String),
}

/// Reads `?c=4&p=5&o=2&failure=warning&seed=...`. Missing values take the
/// defaults, and a missing seed comes from `random`.
///
/// # Errors
/// Returns a [`ConfigError`] for a value that does not parse.
pub fn parse_query(
    query: &str,
    random: impl FnOnce() -> Result<[u8; 32], String>,
) -> Result<Config, ConfigError> {
    let mut config = Config {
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

/// Draws 32 cryptographically random bytes from the browser's `crypto` API.
///
/// # Errors
/// Returns a description when `window.crypto.getRandomValues` is unavailable
/// or refuses the call.
pub fn random_seed() -> Result<[u8; 32], String> {
    let crypto = web_sys::window()
        .ok_or("no window")?
        .crypto()
        .map_err(|e| format!("no crypto: {e:?}"))?;
    let mut bytes = [0u8; 32];
    crypto
        .get_random_values_with_u8_array(&mut bytes)
        .map_err(|e| format!("no random bytes: {e:?}"))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unnecessary_wraps,
        reason = "matches the fallible signature parse_query takes"
    )]

    use super::{parse_query, seed_hex, Config, ConfigError};
    use zebra_core::play::Failure;

    fn random() -> Result<[u8; 32], String> {
        Ok([7; 32])
    }

    #[test]
    fn defaults_apply_to_an_empty_query() {
        let c = parse_query("", random).expect("config");
        assert_eq!(
            c,
            Config {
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
        let c = parse_query("?c=3&p=4&o=0&failure=quiet&seed=5", random).expect("config");
        assert_eq!(
            (c.categories, c.positions, c.open, c.failure),
            (3, 4, 0, Failure::Quiet)
        );
        assert_eq!(c.seed.first(), Some(&5));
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
}
