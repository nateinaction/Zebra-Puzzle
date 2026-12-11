//! Pure helpers that turn the core's `View` into what the page shows.

use zebra_core::play::{CellContent, CellView};

/// What a tile is, inside one cell that is not yet answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileStatus {
    /// Still possible.
    Candidate,
    /// Hidden by the player.
    Hidden,
    /// Answered in another cell of the same category.
    RuledOut,
}

impl TileStatus {
    /// The value of the `data-status` attribute, which the styles key on.
    #[must_use]
    pub const fn attr(self) -> &'static str {
        match self {
            Self::Candidate => "candidate",
            Self::Hidden => "hidden",
            Self::RuledOut => "ruled-out",
        }
    }
}

/// The status of `tile` in `cell`.
#[must_use]
pub fn tile_status(cell: &CellView, tile: u8) -> TileStatus {
    match &cell.content {
        CellContent::Open(candidates) if candidates.contains(&tile) => TileStatus::Candidate,
        _ if cell.hidden.contains(&tile) => TileStatus::Hidden,
        _ => TileStatus::RuledOut,
    }
}

/// Which element has focus on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focused {
    /// A cell: category, position.
    Cell(usize, usize),
    /// A candidate button inside a cell: category, position, tile.
    Candidate(usize, usize, usize),
}

/// The element id of a cell.
#[must_use]
pub fn cell_id(category: usize, position: usize) -> String {
    format!("cell-{category}-{position}")
}

/// The element id of a candidate button.
#[must_use]
pub fn candidate_id(category: usize, position: usize, tile: usize) -> String {
    format!("cand-{category}-{position}-{tile}")
}

/// Reads an element id made by [`cell_id`] or [`candidate_id`].
#[must_use]
pub fn parse_id(id: &str) -> Option<Focused> {
    let mut parts = id.split('-');
    let kind = parts.next()?;
    let numbers: Vec<usize> = parts.map(str::parse).collect::<Result<_, _>>().ok()?;
    match (kind, numbers.as_slice()) {
        ("cell", &[r, c]) => Some(Focused::Cell(r, c)),
        ("cand", &[r, c, t]) => Some(Focused::Candidate(r, c, t)),
        _ => None,
    }
}

/// Where an arrow key, Home or End takes the cursor, or `None` for any other
/// key. When the board is turned (portrait), Down and Up walk along the
/// positions and Right and Left across the categories, so the arrows follow
/// what is on screen. Home and End always mean the first and last position.
#[must_use]
pub fn step_cell(
    key: &str,
    portrait: bool,
    (r, c): (usize, usize),
    categories: usize,
    positions: usize,
) -> Option<(usize, usize)> {
    let last_category = categories.saturating_sub(1);
    let last_position = positions.saturating_sub(1);
    let along = |forward: bool| {
        (
            r,
            if forward {
                (c + 1).min(last_position)
            } else {
                c.saturating_sub(1)
            },
        )
    };
    let across = |forward: bool| {
        (
            if forward {
                (r + 1).min(last_category)
            } else {
                r.saturating_sub(1)
            },
            c,
        )
    };
    match (key, portrait) {
        ("ArrowRight", false) | ("ArrowDown", true) => Some(along(true)),
        ("ArrowLeft", false) | ("ArrowUp", true) => Some(along(false)),
        ("ArrowDown", false) | ("ArrowRight", true) => Some(across(true)),
        ("ArrowUp", false) | ("ArrowLeft", true) => Some(across(false)),
        ("Home", _) => Some((r, 0)),
        ("End", _) => Some((r, last_position)),
        _ => None,
    }
}

/// The `data-state` of a cell.
#[must_use]
pub const fn cell_state(cell: &CellView) -> &'static str {
    match cell.content {
        CellContent::Given(_) => "given",
        CellContent::Answered(_) => "answered",
        CellContent::Open(_) => "open",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        candidate_id, cell_id, cell_state, parse_id, step_cell, tile_status, Focused, TileStatus,
    };
    use zebra_core::play::{CellContent, CellId, CellView};

    fn open_cell() -> CellView {
        CellView {
            cell: CellId {
                category: 0,
                position: 0,
            },
            content: CellContent::Open(vec![0, 1]),
            hidden: vec![2],
            clues: vec![],
        }
    }

    #[test]
    fn tiles_are_candidate_hidden_or_ruled_out() {
        let cell = open_cell();
        assert_eq!(tile_status(&cell, 1), TileStatus::Candidate);
        assert_eq!(tile_status(&cell, 2), TileStatus::Hidden);
        assert_eq!(tile_status(&cell, 3), TileStatus::RuledOut);
    }

    #[test]
    fn cells_report_their_state() {
        let mut cell = open_cell();
        assert_eq!(cell_state(&cell), "open");
        cell.content = CellContent::Given(0);
        assert_eq!(cell_state(&cell), "given");
        cell.content = CellContent::Answered(0);
        assert_eq!(cell_state(&cell), "answered");
    }

    #[test]
    fn element_ids_round_trip() {
        assert_eq!(parse_id(&cell_id(2, 3)), Some(Focused::Cell(2, 3)));
        assert_eq!(
            parse_id(&candidate_id(1, 0, 4)),
            Some(Focused::Candidate(1, 0, 4))
        );
        assert_eq!(parse_id("pop-choose"), None);
        assert_eq!(parse_id("cell-1"), None);
        assert_eq!(parse_id("cell-a-b"), None);
        assert_eq!(parse_id(""), None);
    }

    #[test]
    fn arrows_follow_the_screen_in_both_orientations() {
        let at = (1, 2);
        // Landscape: positions run across, categories down.
        assert_eq!(step_cell("ArrowRight", false, at, 4, 5), Some((1, 3)));
        assert_eq!(step_cell("ArrowDown", false, at, 4, 5), Some((2, 2)));
        // Portrait: the board is turned, so the axes swap.
        assert_eq!(step_cell("ArrowDown", true, at, 4, 5), Some((1, 3)));
        assert_eq!(step_cell("ArrowRight", true, at, 4, 5), Some((2, 2)));
        assert_eq!(step_cell("ArrowUp", true, at, 4, 5), Some((1, 1)));
        assert_eq!(step_cell("ArrowLeft", true, at, 4, 5), Some((0, 2)));
    }

    #[test]
    fn the_cursor_stops_at_the_edges_and_home_end_mean_positions() {
        assert_eq!(step_cell("ArrowRight", false, (0, 4), 3, 5), Some((0, 4)));
        assert_eq!(step_cell("ArrowUp", false, (0, 0), 3, 5), Some((0, 0)));
        assert_eq!(step_cell("ArrowDown", false, (2, 0), 3, 5), Some((2, 0)));
        for portrait in [false, true] {
            assert_eq!(step_cell("Home", portrait, (1, 3), 3, 5), Some((1, 0)));
            assert_eq!(step_cell("End", portrait, (1, 3), 3, 5), Some((1, 4)));
        }
        assert_eq!(step_cell("Tab", false, (1, 1), 3, 5), None);
    }
}
