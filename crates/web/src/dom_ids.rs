//! Typed DOM element ids and CSS selectors shared across web modules.

/// Top-bar hamburger menu button.
pub const MENU_BUTTON: &str = "menu-button";
/// Top-bar navigation menu container.
pub const MENU: &str = "menu";
/// First item inside the top-bar navigation menu.
pub const MENU_NEW: &str = "menu-new";
/// Settings item inside the top-bar navigation menu.
pub const MENU_SETTINGS: &str = "menu-settings";
/// Stats item inside the top-bar navigation menu.
pub const MENU_STATS: &str = "menu-stats";
/// Help item inside the top-bar navigation menu.
pub const MENU_HOWTO: &str = "menu-howto";
/// Back button shown on secondary screens (settings, stats, help).
pub const SCREEN_BACK: &str = "screen-back";

/// Panel on the new-puzzle form saying the enabled tile sets cannot fill it.
pub const SETUP_SHORTAGE: &str = "setup-shortage";
/// Button in the tile set picker that turns every set on.
pub const TILE_SETS_ALL: &str = "ts-all";

/// Primary action button inside the board tile/cell popover.
pub const POP_PRIMARY: &str = "pop-primary";
/// Primary action button inside a clue card's popover.
pub const CLUE_POP_PRIMARY: &str = "clue-pop-primary";

/// Clue-dock previous-page arrow button.
pub const DOCK_PREVIOUS: &str = "dock-previous";
/// Clue-dock next-page arrow button.
pub const DOCK_NEXT: &str = "dock-next";
/// Clue-dock page indicator (`current / total`).
pub const DOCK_PAGE: &str = "dock-page";
/// Clue-dock empty-filter reset button ("Show all").
pub const DOCK_SHOW_ALL: &str = "dock-show-all";
/// Label element for the clue-dock filter group.
pub const DOCK_FILTERS_LABEL: &str = "dock-filters-label";
/// Visually-hidden count description for the hidden-clues filter chip.
pub const DOCK_HIDDEN_COUNT: &str = "dock-hidden-count";

/// Close button inside the topic explainer dialog.
pub const EXPLAIN_CLOSE: &str = "explain-close";
/// Heading element inside the topic explainer dialog.
pub const EXPLAIN_TITLE: &str = "explain-title";

/// Top-bar feedback trigger button.
pub const FEEDBACK_BUTTON: &str = "feedback-button";
/// Close button inside the feedback dialog.
pub const FEEDBACK_CLOSE: &str = "feedback-close";
/// Heading element inside the feedback dialog.
pub const FEEDBACK_TITLE: &str = "feedback-title";
/// Notes textarea inside the feedback dialog.
pub const FEEDBACK_NOTES: &str = "feedback-notes";
/// Collapsible summary trigger for opt-in diagnostics inside the feedback dialog.
pub const FEEDBACK_DIAG_TOGGLE: &str = "feedback-diag-toggle";
/// Opt-in checkbox controlling whether the puzzle seed appears in diagnostics.
pub const FEEDBACK_DIAG_INCLUDE_SEED: &str = "feedback-diag-include-seed";
/// Read-only preview textarea showing the exact diagnostic summary text.
pub const FEEDBACK_DIAG_PREVIEW: &str = "feedback-diag-preview";
/// Button copying the diagnostic summary text to the clipboard.
pub const FEEDBACK_DIAG_COPY: &str = "feedback-diag-copy";
/// Link downloading the diagnostic summary as a plain-text file.
pub const FEEDBACK_DIAG_DOWNLOAD: &str = "feedback-diag-download";
/// Live status message reporting diagnostic copy success or fallback instructions.
pub const FEEDBACK_DIAG_STATUS: &str = "feedback-diag-status";

/// New-puzzle action button inside the end-of-game status banner.
pub const STATUS_NEW_PUZZLE: &str = "status-new-puzzle";
/// Try-again action button inside the lost-puzzle status banner.
pub const STATUS_TRY_AGAIN: &str = "status-try-again";

/// The one Try-a-path button: starts a path, offers the ways to finish it, and
/// goes back to it. It never moves, so a second press is always safe.
pub const TRIAL_START: &str = "trial-start";
/// Visually-hidden count of the changes on the path, read after the button's name.
pub const TRIAL_COUNT: &str = "trial-count";
/// Button that commits surviving Try-a-path moves onto the real board.
pub const TRIAL_KEEP: &str = "trial-keep";
/// Button that discards Try-a-path changes and returns to the checkpoint.
pub const TRIAL_DISCARD: &str = "trial-discard";

/// Live percentage readout beside the settings volume slider.
pub const VOLUME_VALUE: &str = "volume-value";

/// The button that clears the stats.
pub const STATS_CLEAR: &str = "stats-clear";
/// The button that erases everything.
pub const ERASE: &str = "erase";
/// The heading of the question asked before removing data.
pub const CONFIRM_TITLE: &str = "confirm-title";
/// What removing the data means.
pub const CONFIRM_NOTE: &str = "confirm-note";
/// The button that goes ahead with removing data.
pub const CONFIRM_YES: &str = "confirm-yes";
/// The button that leaves the data alone.
pub const CONFIRM_CANCEL: &str = "confirm-cancel";
/// The close button of the question.
pub const CONFIRM_CLOSE: &str = "confirm-close";
/// Selector matching any open dialog element.
pub const SEL_DIALOG: &str = "[role=dialog]";
/// One cell of the board.
pub const SEL_CELL: &str = ".cell";
/// Where a click leaves the highlighted clue alone: controls, messages, dialogs
/// with what is behind them, and the whole board, so that a tap landing between
/// two tiles does not lose the clue.
pub const SEL_KEEPS_HIGHLIGHT: &str = "button, a, .board-wrap, .toast, .note, .notice, \
    .status-won, .status-lost, .dock-note, .branch-trial, .trial-caption, \
    .menu-scrim, .scrim, [role=dialog]";
/// Selector matching the board cell popover.
pub const SEL_CELL_POPOVER: &str = ".cell .popover";
/// Selector matching a clue card popover.
pub const SEL_CLUE_POPOVER: &str = ".clue .popover";
/// Selector matching the row of filters, Undo and Try-a-path buttons.
pub const SEL_DOCK_BAR: &str = ".dock-bar";
/// Selector matching the clue panel container.
pub const SEL_CLUE_PANEL: &str = ".clue-panel";
/// Selector matching the horizontally scrollable board wrapper.
pub const SEL_BOARD_WRAP: &str = ".board-wrap";

/// The element id of a clue card list item.
#[must_use]
pub fn clue_id(index: usize) -> String {
    format!("clue-{index}")
}

/// The element id of the button that opens a clue's popup.
#[must_use]
pub fn clue_button_id(index: usize) -> String {
    format!("clue-btn-{index}")
}

/// The element id of a contextual help button for `topic_id`.
#[must_use]
pub fn help_id(topic_id: &str) -> String {
    format!("help-{topic_id}")
}

/// The element id of the visually-hidden count description for a clue-kind
/// filter chip.
#[must_use]
pub fn dock_filter_count_id(kind_attr: &str) -> String {
    format!("dock-count-{kind_attr}")
}
