//! Any UTF-8 input fed to `zebra_data::from_json` never panics, and every
//! accepted document round-trips through `to_json` and `from_json`.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    if let Ok(data) = zebra_data::from_json(text) {
        let encoded = zebra_data::to_json(&data).expect("valid player data encodes");
        let reparsed = zebra_data::from_json(&encoded).expect("encoded player data re-parses");
        assert_eq!(reparsed, data);
    }
});
