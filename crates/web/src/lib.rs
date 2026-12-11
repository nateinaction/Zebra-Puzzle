//! The browser front end. It reads the world, calls the core and writes the
//! result back; the rules live in `zebra-core`.

pub mod app;
pub mod clues;
pub mod config;
pub mod data_panel;
pub mod game;
pub mod i18n;
pub mod setup;
pub mod setup_screen;
pub mod sound;
pub mod storage;
pub mod toolbar;

#[cfg(test)]
mod contrast;
