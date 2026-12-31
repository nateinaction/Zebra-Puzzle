//! The browser front end. It reads the world, calls the core and writes the
//! result back; the rules live in `zebra-core`.

pub mod announcer;
pub mod app;
pub mod art;
pub mod board;
pub mod branch_trial;
pub mod clue_dock;
pub mod clues;
pub mod config;
pub mod data_panel;
pub mod dom;
pub mod dom_ids;
pub mod feedback;
pub mod game;
pub mod i18n;
pub mod log;
pub mod pager;
pub mod perf;
pub mod session;
pub mod settings;
pub mod setup;
pub mod setup_screen;
pub mod sound;
pub mod stats_settings;
pub mod stats_view;
pub mod storage;
pub mod teach;
pub mod teach_view;
pub mod theme;
pub mod tile_picker;
pub mod tile_shortage;
pub mod timer;
pub mod timer_view;
pub mod toast;
pub mod toolbar;
pub mod tutorial_prototype;
pub mod ui;

#[cfg(test)]
mod contrast;
