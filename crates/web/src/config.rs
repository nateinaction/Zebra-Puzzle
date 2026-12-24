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
