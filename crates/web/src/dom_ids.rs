//! Typed DOM element ids and CSS selectors shared across web modules.

/// Prefix scoping board, clue-dock, and popover DOM IDs so a hidden in-progress
/// puzzle and an active lesson screen never share duplicate element IDs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdScope(pub &'static str);

impl IdScope {
    /// Ordinary puzzle screen (unprefixed IDs).
    pub const MAIN: Self = Self("");
    /// Guided puzzle lesson screen.
    pub const GUIDED: Self = Self("guided-");
    /// Clue drills lesson screen.
    pub const DRILL: Self = Self("drill-");

    /// Returns `id` prefixed with this scope.
    #[must_use]
    pub fn id(self, id: &str) -> String {
        if self.0.is_empty() {
            id.to_string()
        } else {
            format!("{}{id}", self.0)
        }
    }

    /// Strips this scope prefix from `id`, if present.
    #[must_use]
    pub fn strip(self, id: &str) -> Option<&str> {
        id.strip_prefix(self.0)
    }

    /// Cell element id within this scope.
    #[must_use]
    pub fn cell_id(self, category: usize, position: usize) -> String {
        format!("{}cell-{category}-{position}", self.0)
    }

    /// Candidate element id within this scope.
    #[must_use]
    pub fn candidate_id(self, category: usize, position: usize, tile: usize) -> String {
        format!("{}cand-{category}-{position}-{tile}", self.0)
    }

    /// Clue list item id within this scope.
    #[must_use]
    pub fn clue_id(self, index: usize) -> String {
        format!("{}clue-{index}", self.0)
    }

    /// Clue button id within this scope.
    #[must_use]
    pub fn clue_button_id(self, index: usize) -> String {
        format!("{}clue-btn-{index}", self.0)
    }

    /// Clue filter count id within this scope.
    #[must_use]
    pub fn dock_filter_count_id(self, kind_attr: &str) -> String {
        format!("{}dock-count-{kind_attr}", self.0)
    }
}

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
/// "Practice this clue" button inside the topic explainer dialog.
pub const EXPLAIN_PRACTICE: &str = "explain-practice";

/// "New here?" tutorial offer card on the setup screen.
pub const TUTORIAL_OFFER: &str = "tutorial-offer";
/// Button starting the guided puzzle from the "New here?" offer.
pub const TUTORIAL_OFFER_START: &str = "tutorial-offer-start";
/// Button dismissing the "New here?" offer.
pub const TUTORIAL_OFFER_DISMISS: &str = "tutorial-offer-dismiss";
/// Primary setup start button, focused when the tutorial offer is dismissed.
pub const SETUP_START: &str = "setup-start";
/// Heading of the guided coach panel.
pub const COACH_HEADING: &str = "coach-heading";
/// Completion action at the end of the guided puzzle.
pub const GUIDED_DONE_ACTION: &str = "guided-done-action";
/// Heading of the current drill round.
pub const DRILL_HEADING: &str = "drill-heading";
/// "Next" button advancing to the next drill round.
pub const DRILL_NEXT: &str = "drill-next";
/// Action button on the drill completion card.
pub const DRILL_DONE_ACTION: &str = "drill-done-action";
/// Clue panel container id (scoped by `IdScope`).
pub const DOCK_CLUE_PANEL: &str = "dock-clue-panel";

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
    .status-won, .status-lost, .dock-note, .branch-trial, .trial-caption, .coach, \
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
