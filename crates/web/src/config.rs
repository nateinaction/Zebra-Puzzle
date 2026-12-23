//! Puzzle settings read from the page address, so a puzzle can be reproduced
//! from its board size, open clue count, generator version and seed.

pub use zebra_data::browser::{parse_query, seed_hex, Config, ConfigError};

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
    use zebra_core::params::GENERATOR_VERSION;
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
}
