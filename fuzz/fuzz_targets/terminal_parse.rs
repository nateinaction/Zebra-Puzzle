//! Arbitrary terminal commands never panic in `zebra_terminal::parse`.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|line: &str| {
    let _ = zebra_terminal::parse(line);
});
