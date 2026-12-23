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

/// Whether the core took a move, so that it belongs in the record.
const fn taken(outcome: Outcome) -> bool {
    matches!(
        outcome,
        Outcome::Applied | Outcome::Won | Outcome::Lost { .. }
    )
}

/// Plays saved steps from the start. Saved text is untrusted: if the core
/// refuses or warns about any move, or a step names a clue the puzzle does not
/// have, the whole record is dropped (`None`) and the puzzle starts fresh. On
/// success, the last move's outcome comes back too.
#[must_use]
pub fn replay(start: &Play, steps: &[Step]) -> Option<(Play, Option<Outcome>)> {
    let clues = start.view().clues.len();
    let mut play = start.clone();
    let mut last = None;
    for &step in steps {
        match step {
            Step::Clue { index, .. } if usize::from(index) >= clues => return None,
            Step::Clue { .. } => {}
            Step::Move(action) => {
                let (next, outcome) = play.step(action);
                if !taken(outcome) {
                    return None;
                }
                play = next;
                last = Some(outcome);
            }
        }
    }
    Some((play, last))
}

/// Splits the record at the player's latest step: what is left after taking it
/// back, and what is taken back, which is that step and the moves the game made
/// because of it. `None` when there is nothing to take back or the record does
/// not replay.
///
/// The game answers a cell at once when a move leaves it one candidate, so a
/// move the game would have made at that point is not the player's own.
#[must_use]
pub fn split_last_step(start: &Play, steps: &[Step]) -> Option<(Vec<Step>, Vec<Step>)> {
    let mut play = start.clone();
    // Where the latest step of the player's own is.
    let mut latest = 0;
    // Whether the game would make a move now, because of the one before.
    let mut chained = false;
    for (i, &step) in steps.iter().enumerate() {
        let Step::Move(action) = step else {
            latest = i;
            chained = false;
            continue;
        };
        let by_game = chained && play.forced() == Some(action);
        if !by_game {
            latest = i;
        }
        let (next, outcome) = play.step(action);
        if !taken(outcome) {
            return None;
        }
        // Backing out of a cell is not followed by the game answering it again.
        chained = outcome == Outcome::Applied
            && (by_game || !matches!(action, Action::Clear { .. } | Action::Restore { .. }));
        play = next;
    }
    if steps.is_empty() {
        return None;
    }
    let (kept, dropped) = steps.split_at_checked(latest)?;
    Some((kept.to_vec(), dropped.to_vec()))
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
    use super::{band, decode_steps, encode_step, reach, replay, split_last_step, undone_at, Step};
    use zebra_core::play::{Action, CellId, Failure, Outcome, Play};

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
        let (rebuilt, last) = replay(&start, &[Step::Move(hide)]).expect("replays");
        assert_eq!(rebuilt.view(), played.view());
        assert_eq!(last, Some(Outcome::Applied));
        // The same hide twice is refused the second time, so the record is bad.
        assert!(replay(&start, &[Step::Move(hide), Step::Move(hide)]).is_none());
        // So is a step about a clue the puzzle does not have.
        assert!(replay(&start, &[clue(0, true)]).is_some());
        assert!(replay(&start, &[clue(255, true)]).is_none());
    }

    /// A puzzle, and a record of hides ending on one that makes the game answer
    /// a cell, followed by that answer.
    fn record_with_a_forced_move() -> (Play, Vec<Step>) {
        use zebra_core::generate::generate;
        use zebra_core::params::Params;
        let params = Params::new(3, 4, 2, [9; 32]).expect("valid");
        let start = Play::new(generate(&params).expect("a puzzle"), Failure::WarningOnly);
        let mut play = start.clone();
        let mut moves = Vec::new();
        for _ in 0..200 {
            if let Some(forced) = play.forced() {
                moves.push(Step::Move(forced));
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
            moves.push(Step::Move(hide));
        }
        panic!("no hide made the game answer a cell");
    }

    #[test]
    fn undo_takes_back_one_move_at_a_time_to_the_beginning() {
        let (start, record) = record_with_a_forced_move();
        // Without the game's answer, the record is the player's moves only.
        let own = &record[..record.len() - 1];
        let mut left = own.to_vec();
        while let Some((next, dropped)) = split_last_step(&start, &left) {
            assert_eq!(dropped.len(), 1);
            assert_eq!(next.len() + 1, left.len());
            left = next;
        }
        assert!(left.is_empty());
        assert_eq!(split_last_step(&start, &[]), None);
    }

    #[test]
    fn undo_takes_back_the_answer_the_game_made_with_the_move_that_caused_it() {
        let (start, record) = record_with_a_forced_move();
        // The last two moves are the player's hide and the game's answer to it.
        let (back, dropped) = split_last_step(&start, &record).expect("something to take back");
        assert_eq!(back, record[..record.len() - 2].to_vec());
        assert_eq!(dropped, record[record.len() - 2..].to_vec());
    }

    #[test]
    fn undo_takes_back_a_clue_hidden_after_a_move_on_its_own() {
        let (start, record) = record_with_a_forced_move();
        let mixed = [record.as_slice(), &[clue(1, true), clue(1, false)]].concat();
        let (once, dropped) = split_last_step(&start, &mixed).expect("the clue shown");
        assert_eq!(dropped, vec![clue(1, false)]);
        let (twice, dropped) = split_last_step(&start, &once).expect("the clue hidden");
        assert_eq!(dropped, vec![clue(1, true)]);
        assert_eq!(twice, record);
        // A clue hidden before the move stays hidden when the move is taken back.
        let mixed = [&[clue(1, true)], record.as_slice()].concat();
        let (kept, dropped) = split_last_step(&start, &mixed).expect("the move");
        assert_eq!(kept.first(), Some(&clue(1, true)));
        assert_eq!(dropped, record[record.len() - 2..].to_vec());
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

    #[test]
    fn undo_refuses_a_record_that_does_not_replay() {
        let (start, record) = record_with_a_forced_move();
        let twice = [record[0], record[0]];
        assert_eq!(split_last_step(&start, &twice), None);
    }

    #[test]
    fn undo_in_quiet_mode_takes_back_only_the_players_manual_choose() {
        use zebra_core::generate::generate;
        use zebra_core::params::Params;
        let params = Params::new(3, 4, 2, [9; 32]).expect("valid");
        let start = Play::new(generate(&params).expect("a puzzle"), Failure::Quiet);
        let open_cell = start
            .view()
            .cells
            .iter()
            .flatten()
            .find_map(|c| match &c.content {
                CellContent::Open(cs) if cs.len() >= 2 => Some((c.cell, cs.clone())),
                _ => None,
            })
            .expect("an open cell");
        let (target, candidates) = open_cell;
        let (last, rest) = candidates.split_last().expect("candidates");
        let mut steps: Vec<Step> = rest
            .iter()
            .map(|&tile| Step::Move(Action::Hide { cell: target, tile }))
            .collect();
        let manual_choose = Step::Move(Action::Choose {
            cell: target,
            tile: *last,
        });
        steps.push(manual_choose);
        let (kept, dropped) = split_last_step(&start, &steps).expect("undoable");
        assert_eq!(dropped, vec![manual_choose]);
        assert_eq!(kept, steps[..steps.len() - 1].to_vec());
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
