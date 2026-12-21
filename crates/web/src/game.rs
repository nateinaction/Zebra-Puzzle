//! Pure helpers that turn the core's `View` into what the page shows.

use zebra_core::play::{Action, CellContent, CellId, CellView, Outcome, Play};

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

/// Moves written by [`encode_move`], or `None` if the text is not exactly that.
#[must_use]
pub fn decode_moves(text: &str) -> Option<Vec<Action>> {
    let chars: Vec<char> = text.chars().collect();
    if !chars.len().is_multiple_of(4) {
        return None;
    }
    let digit = |c: char| c.to_digit(36).and_then(|d| u8::try_from(d).ok());
    chars
        .chunks(4)
        .map(|w| {
            let [kind, category, position, tile] = *w else {
                return None;
            };
            let cell = CellId {
                category: digit(category)?,
                position: digit(position)?,
            };
            let tile = digit(tile)?;
            match kind {
                'C' => Some(Action::Choose { cell, tile }),
                'H' => Some(Action::Hide { cell, tile }),
                'R' => Some(Action::Restore { cell, tile }),
                'X' => Some(Action::Clear { cell }),
                _ => None,
            }
        })
        .collect()
}

/// Plays saved moves from the start. Saved text is untrusted: if the core
/// refuses or warns about any move, the whole record is dropped (`None`) and
/// the puzzle starts fresh. On success, the last move's outcome comes back too.
#[must_use]
pub fn replay(start: &Play, moves: &[Action]) -> Option<(Play, Option<Outcome>)> {
    let mut play = start.clone();
    let mut last = None;
    for &action in moves {
        let (next, outcome) = play.step(action);
        if !matches!(
            outcome,
            Outcome::Applied | Outcome::Won | Outcome::Lost { .. }
        ) {
            return None;
        }
        play = next;
        last = Some(outcome);
    }
    Some((play, last))
}

/// The moves that remain after taking back the player's latest move together
/// with the moves the game made for them because of it. `None` when there is
/// no move to take back or the record does not replay.
///
/// The game answers a cell at once when a move leaves it one candidate, so a
/// move the game would have made at that point is not the player's own.
#[must_use]
pub fn without_last_move(start: &Play, moves: &[Action]) -> Option<Vec<Action>> {
    let mut play = start.clone();
    // Where the latest move of the player's own is.
    let mut latest = 0;
    // Whether the game would make a move now, because of the one before.
    let mut chained = false;
    for (i, &action) in moves.iter().enumerate() {
        let by_game = chained && play.forced() == Some(action);
        if !by_game {
            latest = i;
        }
        let (next, outcome) = play.step(action);
        if !matches!(
            outcome,
            Outcome::Applied | Outcome::Won | Outcome::Lost { .. }
        ) {
            return None;
        }
        // Backing out of a cell is not followed by the game answering it again.
        chained = outcome == Outcome::Applied
            && (by_game || !matches!(action, Action::Clear { .. } | Action::Restore { .. }));
        play = next;
    }
    if moves.is_empty() {
        None
    } else {
        Some(moves.get(..latest)?.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::{band, decode_moves, encode_move, reach, replay, without_last_move};
    use zebra_core::play::{Action, CellId, Failure, Outcome, Play};

    fn cell(category: u8, position: u8) -> CellId {
        CellId { category, position }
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
        let moves = [
            Action::Choose {
                cell: cell(1, 2),
                tile: 3,
            },
            Action::Hide {
                cell: cell(0, 0),
                tile: 4,
            },
            Action::Restore {
                cell: cell(0, 0),
                tile: 4,
            },
            Action::Clear { cell: cell(1, 2) },
        ];
        let text: String = moves.iter().map(|&m| encode_move(m)).collect();
        assert_eq!(decode_moves(&text), Some(moves.to_vec()));
        assert_eq!(decode_moves(""), Some(vec![]));
    }

    #[test]
    fn damaged_text_is_refused() {
        for bad in ["C01", "Z012", "C0!2", "C012H0"] {
            assert_eq!(decode_moves(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_replay_rebuilds_the_play_and_drops_moves_the_core_refuses() {
        use zebra_core::generate::generate;
        use zebra_core::params::Params;
        let params = Params::new(3, 4, 2, [9; 32]).expect("valid");
        let start = Play::new(generate(&params).expect("a puzzle"), Failure::WarningOnly);
        // Some tile is wrong for the cell, so hiding it is allowed.
        let (hide, played) = (0..4)
            .map(|tile| Action::Hide {
                cell: cell(0, 0),
                tile,
            })
            .find_map(|a| match start.step(a) {
                (p, Outcome::Applied) => Some((a, p)),
                _ => None,
            })
            .expect("a hideable tile");
        let (rebuilt, last) = replay(&start, &[hide]).expect("replays");
        assert_eq!(rebuilt.view(), played.view());
        assert_eq!(last, Some(Outcome::Applied));
        // The same hide twice is refused the second time, so the record is bad.
        assert!(replay(&start, &[hide, hide]).is_none());
    }

    /// A puzzle, and a record of hides ending on one that makes the game answer
    /// a cell, followed by that answer.
    fn record_with_a_forced_move() -> (Play, Vec<Action>) {
        use zebra_core::generate::generate;
        use zebra_core::params::Params;
        let params = Params::new(3, 4, 2, [9; 32]).expect("valid");
        let start = Play::new(generate(&params).expect("a puzzle"), Failure::WarningOnly);
        let mut play = start.clone();
        let mut moves = Vec::new();
        for _ in 0..200 {
            if let Some(forced) = play.forced() {
                moves.push(forced);
                return (start, moves);
            }
            let hide = (0..3u8)
                .flat_map(|c| (0..4u8).flat_map(move |p| (0..4u8).map(move |t| (c, p, t))))
                .map(|(c, p, tile)| Action::Hide {
                    cell: cell(c, p),
                    tile,
                })
                .find(|&a| play.step(a).1 == Outcome::Applied)
                .expect("something can still be hidden");
            play = play.step(hide).0;
            moves.push(hide);
        }
        panic!("no hide made the game answer a cell");
    }

    #[test]
    fn undo_takes_back_one_move_at_a_time_to_the_beginning() {
        let (start, record) = record_with_a_forced_move();
        // Without the game's answer, the record is the player's moves only.
        let own = &record[..record.len() - 1];
        let mut left = own.to_vec();
        while let Some(next) = without_last_move(&start, &left) {
            assert_eq!(next.len() + 1, left.len());
            left = next;
        }
        assert!(left.is_empty());
        assert_eq!(without_last_move(&start, &[]), None);
    }

    #[test]
    fn undo_takes_back_the_answer_the_game_made_with_the_move_that_caused_it() {
        let (start, record) = record_with_a_forced_move();
        // The last two moves are the player's hide and the game's answer to it.
        let back = without_last_move(&start, &record).expect("something to take back");
        assert_eq!(back, record[..record.len() - 2].to_vec());
    }

    #[test]
    fn undo_refuses_a_record_that_does_not_replay() {
        let (start, record) = record_with_a_forced_move();
        let twice = [record[0], record[0]];
        assert_eq!(without_last_move(&start, &twice), None);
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
}
