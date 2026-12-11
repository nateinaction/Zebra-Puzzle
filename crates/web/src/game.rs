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
    use super::{candidate_id, cell_id, cell_state, parse_id, tile_status, Focused, TileStatus};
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
}
