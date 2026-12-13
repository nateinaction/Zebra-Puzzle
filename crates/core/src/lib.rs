//! Pure puzzle core: no I/O, no clock, no ambient state.
//!
//! Everything here is a function of its inputs so that native and wasm32
//! builds agree bit for bit.

#![no_std]

/// Name of the game, used by front ends for a title.
#[must_use]
pub const fn title() -> &'static str {
    "Zebra Puzzle"
}

#[cfg(test)]
mod tests {
    use super::title;
    use wasm_bindgen_test::wasm_bindgen_test;

    // Runs natively under cargo test and on wasm32 under wasm-bindgen-test.
    #[wasm_bindgen_test]
    #[test]
    fn title_is_stable() {
        assert_eq!(title(), "Zebra Puzzle");
    }
}
