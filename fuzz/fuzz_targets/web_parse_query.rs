//! Arbitrary query strings never panic in `zebra_data::browser::parse_query`,
//! and every accepted configuration round-trips through a canonical query string.
#![no_main]

use libfuzzer_sys::fuzz_target;
use zebra_core::params::GENERATOR_VERSION;
use zebra_data::browser::{parse_query, seed_hex};

fuzz_target!(|query: &str| {
    if let Ok(config) = parse_query(query, || Ok([0x5a; 32])) {
        assert_eq!(config.version, GENERATOR_VERSION);
        let canonical = format!(
            "?v={}&c={}&p={}&o={}&failure={}&seed={}",
            config.version,
            config.categories,
            config.positions,
            config.open,
            config.failure.token(),
            seed_hex(&config.seed),
        );
        let reparsed = parse_query(&canonical, || Err("unexpected random call".to_string()))
            .expect("canonical query string re-parses");
        assert_eq!(reparsed, config);
    }
    let _ = parse_query(query, || Err("no crypto".to_string()));
});
