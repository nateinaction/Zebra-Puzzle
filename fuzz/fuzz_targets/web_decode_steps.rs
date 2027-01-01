//! Arbitrary storage strings never panic in `zebra_data::browser::decode_steps`
//! or `decode_trial_payload`, and every accepted sequence round-trips cleanly.
#![no_main]

use libfuzzer_sys::fuzz_target;
use zebra_data::browser::{decode_steps, decode_trial_payload, encode_step, encode_trial_payload};

fuzz_target!(|text: &str| {
    if let Some(steps) = decode_steps(text) {
        let encoded: String = steps.iter().map(|&step| encode_step(step)).collect();
        let reparsed = decode_steps(&encoded).expect("encoded steps re-parse");
        assert_eq!(reparsed, steps);
    }
    if let Some((branch, step_text)) = decode_trial_payload(text) {
        if let Some(steps) = decode_steps(step_text) {
            let encoded_steps: String = steps.iter().map(|&step| encode_step(step)).collect();
            let payload = encode_trial_payload(branch, &encoded_steps);
            let (reparsed_branch, reparsed_steps) =
                decode_trial_payload(&payload).expect("encoded trial payload re-parses");
            assert_eq!(reparsed_branch, branch);
            assert_eq!(
                decode_steps(reparsed_steps).expect("encoded trial steps re-parse"),
                steps
            );
        }
    }
});
