//! Any byte slice fed to `Params::decode` never panics, and any valid decode
//! re-encodes to the exact input bytes.
#![no_main]

use libfuzzer_sys::fuzz_target;
use zebra_core::params::Params;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(params) = Params::decode(bytes) {
        assert_eq!(params.encode(), bytes);
    }
});
