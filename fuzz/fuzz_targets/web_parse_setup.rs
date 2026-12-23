//! Arbitrary storage strings never panic in `zebra_data::browser::parse_setup`,
//! and every accepted setup re-formats to the exact input text.
#![no_main]

use libfuzzer_sys::fuzz_target;
use zebra_data::browser::parse_setup;

fuzz_target!(|text: &str| {
    if let Some(setup) = parse_setup(text) {
        let formatted = format!(
            "{}|{}|{}|{}",
            setup.categories,
            setup.positions,
            setup.open.as_deref().unwrap_or(""),
            setup.failure.token(),
        );
        assert_eq!(formatted, text);
        assert_eq!(parse_setup(&formatted), Some(setup));
    }
});
