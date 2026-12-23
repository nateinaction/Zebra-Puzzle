//! Pure puzzle core: no I/O, no clock, no ambient state.
//!
//! Everything here is a function of its inputs so that native and wasm32
//! builds agree bit for bit.

pub mod clue;
pub mod deduce;
pub mod generate;
pub mod grid;
pub mod language;
pub mod params;
pub mod play;
pub mod puzzle;
pub mod session;
pub mod solver;
mod tile_data;
pub mod tiles;
pub mod verify;

#[cfg(test)]
mod testing;

#[cfg(test)]
mod oracle;
