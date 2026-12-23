//! Pure helpers that turn the core's `View` into what the page shows.

use zebra_core::play::{Action, CellContent, CellId, CellView};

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

/// The number of columns in the candidate grid inside each cell: roughly square.
#[must_use]
pub fn candidate_columns(positions: usize) -> usize {
    (1..=positions).find(|c| c * c >= positions).unwrap_or(1)
}

/// Where an arrow key, Home or End takes focus inside a cell's 2D candidate
/// grid of `positions` tiles laid out in `columns` columns, or `None` for any
/// other key.
#[must_use]
pub fn step_candidate(key: &str, tile: usize, positions: usize, columns: usize) -> Option<usize> {
    if positions == 0 || columns == 0 {
        return None;
    }
    let last = positions - 1;
    let clamped = tile.min(last);
    match key {
        "ArrowRight" => Some((clamped + 1).min(last)),
        "ArrowLeft" => Some(clamped.saturating_sub(1)),
        "ArrowDown" => {
            if clamped + columns < positions {
                Some(clamped + columns)
            } else if clamped / columns < last / columns {
                Some(last)
            } else {
                Some(clamped)
            }
        }
        "ArrowUp" => {
            if clamped >= columns {
                Some(clamped - columns)
            } else {
                Some(clamped)
            }
        }
        "Home" => Some(0),
        "End" => Some(last),
        _ => None,
    }
}

/// The first candidate tile in `cell` that is not ruled out (preferring an open
/// candidate, then a hidden candidate, falling back to `0` if none).
#[must_use]
pub fn first_playable_candidate(cell: &CellView, positions: usize) -> usize {
    let status = |t: usize| u8::try_from(t).ok().map(|b| tile_status(cell, b));
    (0..positions)
        .find(|&t| status(t) == Some(TileStatus::Candidate))
        .or_else(|| (0..positions).find(|&t| status(t) == Some(TileStatus::Hidden)))
        .unwrap_or(0)
}

/// Whether a horizontally scrollable container has hidden overflow to its
/// `(left, right)` beyond a 1 px rounding tolerance.
#[must_use]
pub const fn scroll_edges(scroll_left: i32, client_width: i32, scroll_width: i32) -> (bool, bool) {
    let can_left = scroll_left > 1;
    let can_right = scroll_width
        .saturating_sub(client_width)
        .saturating_sub(scroll_left)
        > 1;
    (can_left, can_right)
}

/// Whether a keyboard event is the desktop Undo shortcut (`Ctrl+Z` or `Cmd+Z`,
/// without `Shift` or `Alt`).
#[must_use]
pub fn is_undo_shortcut(key: &str, primary_modifier: bool, extra_modifier: bool) -> bool {
    primary_modifier && !extra_modifier && key.eq_ignore_ascii_case("z")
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

/// How strongly the cell at `(r, c)` is lit while the pointer is over
/// `hovered`: 5 for the hovered cell's own row or column right beside it,
/// fading to 1 four cells away or further, and 0 for every other cell.
#[must_use]
pub fn reach(hovered: Option<(usize, usize)>, r: usize, c: usize) -> u8 {
    let Some((hr, hc)) = hovered else {
        return 0;
    };
    // Plain subtraction: the repository policy keeps clue geometry helpers out of this crate.
    let gap = |a: usize, b: usize| a.max(b) - a.min(b);
    let distance = if r == hr {
        gap(c, hc)
    } else if c == hc {
        gap(r, hr)
    } else {
        return 0;
    };
    // The hovered cell has its own glow, so it counts as the strongest.
    u8::try_from(5usize.saturating_sub(distance.min(4))).unwrap_or(1)
}

/// The `data-glow` attribute value for a hover reach level (`0..=5`).
#[must_use]
pub const fn reach_attr(level: u8) -> &'static str {
    match level {
        1 => "1",
        2 => "2",
        3 => "3",
        4 => "4",
        5 => "5",
        _ => "0",
    }
}

/// Which of the hovered cell's lines a cell lies on, and on which side of the
/// hovered cell it lies along that line: `row` or `col` when it comes after the
/// hovered cell, `row-rev` or `col-rev` when it comes before, `both` for the
/// hovered cell itself, or an empty string.
#[must_use]
pub const fn band(hovered: Option<(usize, usize)>, r: usize, c: usize) -> &'static str {
    match hovered {
        Some((hr, hc)) if r == hr && c == hc => "both",
        Some((hr, hc)) if r == hr => {
            if c > hc {
                "row"
            } else {
                "row-rev"
            }
        }
        Some((hr, hc)) if c == hc => {
            if r > hr {
                "col"
            } else {
                "col-rev"
            }
        }
        _ => "",
    }
}

/// A move as four characters: its kind, then category, position and tile in
/// base 36. A clear has no tile, written as 0.
#[must_use]
pub fn encode_move(action: Action) -> String {
    let digit = |n: u8| char::from_digit(u32::from(n), 36).unwrap_or('0');
    let (kind, cell, tile) = match action {
        Action::Choose { cell, tile } => ('C', cell, tile),
        Action::Hide { cell, tile } => ('H', cell, tile),
        Action::Restore { cell, tile } => ('R', cell, tile),
        Action::Clear { cell } => ('X', cell, 0),
    };
    format!(
        "{kind}{}{}{}",
        digit(cell.category),
        digit(cell.position),
        digit(tile)
    )
}

/// One thing the player can take back: a move on the board, or a clue hidden or
/// shown. The board itself knows nothing of clue marks, so they are kept beside
/// its moves, in the order things happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A move on the board.
    Move(Action),
    /// The clue with this index was hidden (`true`) or shown again.
    Clue {
        /// Index in the puzzle's clue list.
        index: u8,
        /// Whether the step hid it.
        hidden: bool,
    },
}

/// A step as four characters: a move as [`encode_move`] writes it, or `K`
/// (clue hidden) or `S` (clue shown) and the clue's index as three digits.
#[must_use]
pub fn encode_step(step: Step) -> String {
    match step {
        Step::Move(action) => encode_move(action),
        Step::Clue { index, hidden } => {
            format!("{}{index:03}", if hidden { 'K' } else { 'S' })
        }
    }
}

fn decode_step(word: [char; 4]) -> Option<Step> {
    let [kind, a, b, c] = word;
    if matches!(kind, 'K' | 'S') {
        let index = [a, b, c].iter().collect::<String>().parse().ok()?;
        return Some(Step::Clue {
            index,
            hidden: kind == 'K',
        });
    }
    let digit = |c: char| c.to_digit(36).and_then(|d| u8::try_from(d).ok());
    let cell = CellId {
        category: digit(a)?,
        position: digit(b)?,
    };
    let tile = digit(c)?;
    match kind {
        'C' => Some(Step::Move(Action::Choose { cell, tile })),
        'H' => Some(Step::Move(Action::Hide { cell, tile })),
        'R' => Some(Step::Move(Action::Restore { cell, tile })),
        'X' => Some(Step::Move(Action::Clear { cell })),
        _ => None,
    }
}

/// Steps written by [`encode_step`], or `None` if the text is not exactly that.
#[must_use]
pub fn decode_steps(text: &str) -> Option<Vec<Step>> {
    let chars: Vec<char> = text.chars().collect();
    if !chars.len().is_multiple_of(4) {
        return None;
    }
    chars
        .chunks(4)
        .map(|word| decode_step(word.try_into().ok()?))
        .collect()
}

/// Whether taking back `dropped` changed `tile` in the cell at `(r, c)`, or,
/// for `None`, changed the cell as a whole by giving it back its answer.
#[must_use]
pub fn undone_at(dropped: &[Step], r: usize, c: usize, tile: Option<usize>) -> bool {
    let at = |cell: CellId| usize::from(cell.category) == r && usize::from(cell.position) == c;
    dropped.iter().any(|&step| match step {
        Step::Move(
            Action::Choose { cell, tile: t }
            | Action::Hide { cell, tile: t }
            | Action::Restore { cell, tile: t },
        ) => at(cell) && tile == Some(usize::from(t)),
        Step::Move(Action::Clear { cell }) => at(cell) && tile.is_none(),
        Step::Clue { .. } => false,
    })
}

#[cfg(test)]
mod tests {
    use super::{band, decode_steps, encode_step, reach, undone_at, Step};
    use zebra_core::play::{Action, CellId};

    fn cell(category: u8, position: u8) -> CellId {
        CellId { category, position }
    }

    fn clue(index: u8, hidden: bool) -> Step {
        Step::Clue { index, hidden }
    }

    #[test]
    fn the_hover_highlight_covers_the_row_and_column_and_fades_with_distance() {
        let at = Some((1, 2));
        assert_eq!(reach(None, 1, 2), 0);
        assert_eq!(reach(at, 1, 2), 5);
        assert_eq!(reach(at, 1, 3), 4);
        assert_eq!(reach(at, 3, 2), 3);
        assert_eq!(reach(at, 1, 0), 3);
        assert_eq!(reach(at, 0, 2), 4);
        assert_eq!(reach(at, 0, 7), 0);
        assert_eq!(reach(Some((0, 0)), 0, 9), 1);
        assert_eq!(reach(at, 0, 0), 0);
        assert_eq!(super::reach_attr(0), "0");
        assert_eq!(super::reach_attr(5), "5");
        assert_eq!(super::reach_attr(99), "0");
    }

    #[test]
    fn a_cell_knows_which_of_the_hovered_lines_it_is_on() {
        let at = Some((1, 2));
        assert_eq!(band(at, 1, 2), "both");
        assert_eq!(band(at, 1, 0), "row-rev");
        assert_eq!(band(at, 1, 3), "row");
        assert_eq!(band(at, 3, 2), "col");
        assert_eq!(band(at, 0, 2), "col-rev");
        assert_eq!(band(at, 0, 0), "");
        assert_eq!(band(None, 1, 2), "");
    }

    #[test]
    fn moves_survive_a_round_trip() {
        let steps = [
            Step::Move(Action::Choose {
                cell: cell(1, 2),
                tile: 3,
            }),
            Step::Move(Action::Hide {
                cell: cell(0, 0),
                tile: 4,
            }),
            Step::Clue {
                index: 107,
                hidden: true,
            },
            Step::Move(Action::Restore {
                cell: cell(0, 0),
                tile: 4,
            }),
            Step::Clue {
                index: 7,
                hidden: false,
            },
            Step::Move(Action::Clear { cell: cell(1, 2) }),
        ];
        let text: String = steps.iter().map(|&s| encode_step(s)).collect();
        assert_eq!(text, "C123H004K107R004S007X120");
        assert_eq!(decode_steps(&text), Some(steps.to_vec()));
        assert_eq!(decode_steps(""), Some(vec![]));
    }

    #[test]
    fn damaged_text_is_refused() {
        for bad in ["C01", "Z012", "C0!2", "C012H0", "K0a1", "K999"] {
            assert_eq!(decode_steps(bad), None, "{bad}");
        }
    }

    #[test]
    fn what_was_taken_back_is_marked_where_it_was() {
        let dropped = [
            Step::Move(Action::Hide {
                cell: cell(1, 2),
                tile: 3,
            }),
            Step::Move(Action::Clear { cell: cell(0, 1) }),
            clue(0, true),
        ];
        assert!(undone_at(&dropped, 1, 2, Some(3)));
        assert!(!undone_at(&dropped, 1, 2, None));
        assert!(!undone_at(&dropped, 1, 2, Some(0)));
        assert!(undone_at(&dropped, 0, 1, None));
        assert!(!undone_at(&[], 1, 2, Some(3)));
    }

    use super::{
        candidate_id, cell_id, cell_state, parse_id, step_cell, tile_status, Focused, TileStatus,
    };
    use zebra_core::play::{CellContent, CellView};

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

    #[test]
    fn candidate_navigation_moves_in_two_dimensions() {
        use super::{candidate_columns, step_candidate};

        // 4 positions -> 2x2 grid: [0, 1] / [2, 3]
        assert_eq!(candidate_columns(4), 2);
        assert_eq!(step_candidate("ArrowDown", 0, 4, 2), Some(2));
        assert_eq!(step_candidate("ArrowDown", 1, 4, 2), Some(3));
        assert_eq!(step_candidate("ArrowDown", 2, 4, 2), Some(2));
        assert_eq!(step_candidate("ArrowUp", 3, 4, 2), Some(1));
        assert_eq!(step_candidate("ArrowUp", 1, 4, 2), Some(1));
        assert_eq!(step_candidate("ArrowRight", 1, 4, 2), Some(2));
        assert_eq!(step_candidate("ArrowLeft", 2, 4, 2), Some(1));
        assert_eq!(step_candidate("Home", 3, 4, 2), Some(0));
        assert_eq!(step_candidate("End", 0, 4, 2), Some(3));

        // 5 positions -> 3x2 ragged grid: [0, 1, 2] / [3, 4]
        assert_eq!(candidate_columns(5), 3);
        assert_eq!(step_candidate("ArrowDown", 0, 5, 3), Some(3));
        assert_eq!(step_candidate("ArrowDown", 1, 5, 3), Some(4));
        assert_eq!(step_candidate("ArrowDown", 2, 5, 3), Some(4));
        assert_eq!(step_candidate("ArrowDown", 3, 5, 3), Some(3));
        assert_eq!(step_candidate("ArrowUp", 4, 5, 3), Some(1));
        assert_eq!(step_candidate("ArrowUp", 2, 5, 3), Some(2));

        // 8 positions -> 3x3 grid: [0, 1, 2] / [3, 4, 5] / [6, 7]
        assert_eq!(candidate_columns(8), 3);
        assert_eq!(step_candidate("ArrowDown", 2, 8, 3), Some(5));
        assert_eq!(step_candidate("ArrowDown", 5, 8, 3), Some(7));
        assert_eq!(step_candidate("ArrowUp", 7, 8, 3), Some(4));
        assert_eq!(step_candidate("Tab", 0, 8, 3), None);
    }

    #[test]
    fn first_playable_candidate_skips_ruled_out_slots() {
        use super::first_playable_candidate;

        let open_view = CellView {
            cell: cell(0, 0),
            content: CellContent::Open(vec![2, 3]),
            hidden: vec![1],
            clues: vec![],
        };
        assert_eq!(first_playable_candidate(&open_view, 4), 2);

        let all_hidden = CellView {
            cell: cell(0, 0),
            content: CellContent::Open(vec![]),
            hidden: vec![1, 3],
            clues: vec![],
        };
        assert_eq!(first_playable_candidate(&all_hidden, 4), 1);

        let none_left = CellView {
            cell: cell(0, 0),
            content: CellContent::Open(vec![]),
            hidden: vec![],
            clues: vec![],
        };
        assert_eq!(first_playable_candidate(&none_left, 4), 0);
    }

    #[test]
    fn scroll_edges_detect_left_and_right_overflow() {
        use super::scroll_edges;

        assert_eq!(scroll_edges(0, 400, 400), (false, false));
        assert_eq!(scroll_edges(0, 400, 401), (false, false));
        assert_eq!(scroll_edges(0, 400, 600), (false, true));
        assert_eq!(scroll_edges(100, 400, 600), (true, true));
        assert_eq!(scroll_edges(200, 400, 600), (true, false));
    }

    #[test]
    fn undo_shortcut_matches_plain_ctrl_or_meta_z_only() {
        use super::is_undo_shortcut;

        assert!(is_undo_shortcut("z", true, false));
        assert!(is_undo_shortcut("Z", true, false));
        assert!(!is_undo_shortcut("z", false, false));
        assert!(!is_undo_shortcut("z", true, true));
        assert!(!is_undo_shortcut("y", true, false));
    }
}
