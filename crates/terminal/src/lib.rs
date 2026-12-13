//! A terminal front end. It proves the core's boundary: everything it knows
//! about a puzzle comes from the [`View`], and everything it does goes
//! through an [`Action`].

use zebra_core::clue::Clue;
use zebra_core::deduce::solves;
use zebra_core::grid::Tile;
use zebra_core::play::{Action, CellContent, CellId, Status, View};

/// One tile as text: `A0` is tile 0 of category A.
fn name(tile: Tile) -> String {
    let letter = char::from(b'A'.saturating_add(tile.category));
    format!("{letter}{}", tile.index)
}

/// A clue in plain words.
#[must_use]
pub fn describe(clue: &Clue) -> String {
    match *clue {
        Clue::Near(a, b) => format!("{} is next to {}", name(a), name(b)),
        Clue::Directional { left, right } => {
            format!("{} is somewhere left of {}", name(left), name(right))
        }
        Clue::Vertical(a, b) => format!("{} is in the same position as {}", name(a), name(b)),
        Clue::Between { middle, a, b } => format!(
            "{} is directly between {} and {}",
            name(middle),
            name(a),
            name(b)
        ),
        Clue::Open { tile, position } => format!("{} is in position {position}", name(tile)),
    }
}

/// The whole view as text, enough to play without seeing anything else.
#[must_use]
pub fn render(view: &View) -> String {
    let mut lines = vec![format!(
        "Status: {:?}. Failure setting: {:?}.",
        view.status, view.failure
    )];
    for (category, row) in view.cells.iter().enumerate() {
        let letter = char::from(b'A'.saturating_add(u8::try_from(category).unwrap_or(0)));
        let cells: Vec<String> = row.iter().map(|cell| render_cell(&cell.content)).collect();
        lines.push(format!("{letter}: {}", cells.join(" ")));
    }
    lines.push("Clues:".to_string());
    lines.extend(
        view.clues
            .iter()
            .map(|cv| format!("{}. {}", cv.index, describe(&cv.clue))),
    );
    if let Some(solution) = &view.solution {
        lines.push("Solution:".to_string());
        lines.extend(solution.iter().map(|row| {
            let cells: Vec<String> = row.iter().map(u8::to_string).collect();
            format!("  {}", cells.join(" "))
        }));
    }
    lines.join("\n")
}

fn render_cell(content: &CellContent) -> String {
    match content {
        CellContent::Given(t) => format!("[={t}]"),
        CellContent::Answered(t) => format!("[{t}]"),
        CellContent::Open(open) => {
            let list: Vec<String> = open.iter().map(u8::to_string).collect();
            format!("({})", list.join(","))
        }
    }
}

/// Reads a command: `choose C P T`, `hide C P T`, `restore C P T` or
/// `clear C P`, all numbers counted from zero.
///
/// # Errors
/// Returns a message saying what was wrong with the line.
pub fn parse(line: &str) -> Result<Action, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let numbers = |rest: &[&str]| -> Result<Vec<u8>, String> {
        rest.iter()
            .map(|w| w.parse::<u8>().map_err(|e| format!("{w:?}: {e}")))
            .collect()
    };
    match words.as_slice() {
        ["choose" | "hide" | "restore" | "clear", ..] => {}
        _ => return Err(format!("unknown command: {line:?}")),
    }
    let (verb, rest) = words.split_first().ok_or("empty command")?;
    match (*verb, numbers(rest)?.as_slice()) {
        ("choose", &[category, position, tile]) => Ok(Action::Choose {
            cell: CellId { category, position },
            tile,
        }),
        ("hide", &[category, position, tile]) => Ok(Action::Hide {
            cell: CellId { category, position },
            tile,
        }),
        ("restore", &[category, position, tile]) => Ok(Action::Restore {
            cell: CellId { category, position },
            tile,
        }),
        ("clear", &[category, position]) => Ok(Action::Clear {
            cell: CellId { category, position },
        }),
        _ => Err(format!("wrong number of arguments: {line:?}")),
    }
}

/// The moves that finish the puzzle, worked out from the view alone with the
/// deduction rules. Empty if the puzzle is finished or the rules do not
/// solve it.
#[must_use]
pub fn winning_moves(view: &View) -> Vec<Action> {
    if view.status != Status::InProgress {
        return Vec::new();
    }
    let clues: Vec<Clue> = view.clues.iter().map(|c| c.clue).collect();
    let Some(grid) = solves(view.board, &clues) else {
        return Vec::new();
    };
    open_cells(view)
        .into_iter()
        .filter_map(|(cell, _)| {
            let tile = *grid
                .cells()
                .get(usize::from(cell.category))?
                .get(usize::from(cell.position))?;
            Some(Action::Choose { cell, tile })
        })
        .collect()
}

/// A wrong answer for the first unanswered cell, for playing to a loss.
/// Call again on the next view for the following one.
#[must_use]
pub fn losing_move(view: &View) -> Option<Action> {
    let clues: Vec<Clue> = view.clues.iter().map(|c| c.clue).collect();
    let grid = solves(view.board, &clues)?;
    open_cells(view).into_iter().find_map(|(cell, open)| {
        let truth = *grid
            .cells()
            .get(usize::from(cell.category))?
            .get(usize::from(cell.position))?;
        let tile = open
            .iter()
            .copied()
            .find(|&t| t != truth)
            .or_else(|| open.first().copied())?;
        Some(Action::Choose { cell, tile })
    })
}

/// Unanswered cells with their candidate tiles.
fn open_cells(view: &View) -> Vec<(CellId, Vec<u8>)> {
    view.cells
        .iter()
        .flatten()
        .filter_map(|c| match &c.content {
            CellContent::Open(open) => Some((c.cell, open.clone())),
            _ => None,
        })
        .collect()
}
