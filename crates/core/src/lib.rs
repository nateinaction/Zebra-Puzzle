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
mod tile_mask;
pub mod tiles;
pub mod tutorial_prototype;
pub mod verify;

pub use deduce::{deduce_with_stats, narrow_with_stats, DeduceStats};
pub use generate::{generate_with_stats, ClueCounts, GenerateStats};

#[cfg(test)]
mod testing;

#[cfg(test)]
mod oracle;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod pareto_research;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod disjunctive_research;
