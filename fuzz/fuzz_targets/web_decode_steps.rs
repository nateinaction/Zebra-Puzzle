//! Arbitrary storage strings never panic in `zebra_data::browser::decode_steps`,
//! and every accepted step sequence round-trips through `encode_step`.
#![no_main]

use libfuzzer_sys::fuzz_target;
use zebra_data::browser::{decode_steps, encode_step};

fuzz_target!(|text: &str| {
    if let Some(steps) = decode_steps(text) {
        let encoded: String = steps.iter().map(|&step| encode_step(step)).collect();
        let reparsed = decode_steps(&encoded).expect("encoded steps re-parse");
        assert_eq!(reparsed, steps);
    }
});
