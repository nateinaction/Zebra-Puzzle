//! A terminal front end. It proves the core's boundary: everything it knows
//! about a puzzle comes from the [`View`], and everything it does goes
//! through [`zebra_core::session::Session`] and [`Action`].

use zebra_core::clue::Clue;
use zebra_core::deduce::solves;
use zebra_core::generate::GenerateError;
use zebra_core::grid::{BoardError, Tile};
use zebra_core::params::{Params, ParamsError, ENCODED_LEN};
use zebra_core::play::{
    Action, CellContent, CellId, CellView, Failure, Outcome, Refusal, Status, View,
};
use zebra_core::session::StepOutcome;

/// A parsed player command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// A board action sent to the core session.
    Action(Action),
    /// Take back the latest move together with any forced moves it cascaded.
    Undo,
    /// Re-apply the most recently undone move.
    Redo,
    /// Print the command and board-notation help.
    Help,
    /// Exit the terminal session.
    Quit,
}

/// One tile as text: `A0` is tile 0 of category A.
fn name(tile: Tile) -> String {
    let letter = category_letter(tile.category);
    format!("{letter}{}", tile.index)
}

/// Letters in the alphabet that names categories.
const LETTERS: u8 = 26;

/// Category index in letters, as spreadsheets name columns (`0` -> `A`,
/// `25` -> `Z`, `26` -> `AA`, ...).
fn category_letter(category: u8) -> String {
    let letter = |n: u8| char::from(b'A' + n % LETTERS);
    (category / LETTERS)
        .checked_sub(1)
        .map(letter)
        .into_iter()
        .chain([letter(category)])
        .collect()
}

/// Human-readable status label.
#[must_use]
pub const fn status_label(status: Status) -> &'static str {
    match status {
        Status::InProgress => "In progress",
        Status::Won => "Won",
        Status::Lost => "Lost",
    }
}

/// Human-readable failure-setting label.
#[must_use]
pub const fn failure_label(failure: Failure) -> &'static str {
    match failure {
        Failure::WarningOnly => "warning only",
        Failure::LossOnFail => "loss on fail",
        Failure::Quiet => "quiet",
    }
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
        Clue::Either {
            tile,
            first,
            second,
        } => format!(
            "{} is in the same position as either {} or {}",
            name(tile),
            name(first),
            name(second)
        ),
        Clue::Between { middle, a, b } => format!(
            "{} is directly between {} and {}",
            name(middle),
            name(a),
            name(b)
        ),
        Clue::Open { tile, position } => format!("{} is in position {position}", name(tile)),
    }
}

/// A player or forced action in plain words.
#[must_use]
pub fn format_action(action: Action) -> String {
    match action {
        Action::Choose { cell, tile } => format!(
            "choose {} at position {}",
            name(Tile {
                category: cell.category,
                index: tile,
            }),
            cell.position
        ),
        Action::Hide { cell, tile } => format!(
            "hide {} at position {}",
            name(Tile {
                category: cell.category,
                index: tile,
            }),
            cell.position
        ),
        Action::Restore { cell, tile } => format!(
            "restore {} at position {}",
            name(Tile {
                category: cell.category,
                index: tile,
            }),
            cell.position
        ),
        Action::Clear { cell } => format!(
            "clear cell {} position {}",
            category_letter(cell.category),
            cell.position
        ),
    }
}

/// Human-readable explanation for a [`Refusal`].
#[must_use]
pub const fn format_refusal(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Finished => "the puzzle is already finished",
        Refusal::OutOfRange => "that cell or tile is outside the board",
        Refusal::Given => "that cell was revealed by an open clue and cannot change",
        Refusal::NotACandidate => "that tile is hidden or already placed elsewhere in its category",
        Refusal::Answered => "that cell already has an answer",
        Refusal::NoChange => "that action would change nothing",
    }
}

/// Formats a [`StepOutcome`] as human-readable lines for the terminal.
#[must_use]
pub fn format_step(step: &StepOutcome, view: &View) -> String {
    let broken_clue = |index: Option<usize>| -> String {
        index
            .and_then(|i| view.clues.get(i))
            .map_or_else(String::new, |cv| {
                format!(
                    " (conflicts with clue {}: {})",
                    cv.index,
                    describe(&cv.clue)
                )
            })
    };

    let mut lines = Vec::new();
    match step.outcome {
        Outcome::Applied => lines.push(format!("Applied: {}.", format_action(step.action))),
        Outcome::Warning { broken } => {
            lines.push(format!("Warning: wrong move{}.", broken_clue(broken)));
        }
        Outcome::Refused(reason) => {
            lines.push(format!("Refused: {}.", format_refusal(reason)));
        }
        Outcome::Won => lines.push("Won! Every cell is correctly answered.".to_string()),
        Outcome::Lost { broken } => {
            lines.push(format!(
                "Lost: puzzle ended unsolved{}.",
                broken_clue(broken)
            ));
        }
    }

    for forced in &step.forced {
        lines.push(format!("Forced: {}.", format_action(forced.action)));
        match forced.outcome {
            Outcome::Won => lines.push("Won! Every cell is correctly answered.".to_string()),
            Outcome::Lost { broken } => {
                lines.push(format!(
                    "Lost: puzzle ended unsolved{}.",
                    broken_clue(broken)
                ));
            }
            Outcome::Applied | Outcome::Warning { .. } | Outcome::Refused(_) => {}
        }
    }

    lines.join("\n")
}

/// Human-readable description of a [`ParamsError`].
#[must_use]
pub fn format_params_error(error: ParamsError) -> String {
    match error {
        ParamsError::UnknownVersion(v) => format!("unsupported generator version {v}"),
        ParamsError::BadLength(n) => {
            format!("puzzle code must be {ENCODED_LEN} bytes (got {n})")
        }
        ParamsError::Board(BoardError::NoCategories) => {
            "board must have at least one category".into()
        }
        ParamsError::Board(BoardError::NoPositions) => {
            "board must have at least one position".into()
        }
        ParamsError::Board(BoardError::TooManyPositions) => "too many positions for board".into(),
        ParamsError::TooFewCategories => "board needs at least 3 categories".into(),
        ParamsError::TooFewPositions => "board needs at least 4 positions".into(),
        ParamsError::TooManyOpenClues => "more open clues than cells on the board".into(),
    }
}

/// Human-readable description of a [`GenerateError`].
#[must_use]
pub const fn format_generate_error(error: GenerateError) -> &'static str {
    match error {
        GenerateError::NoPuzzleFound => "no solvable puzzle found for those settings",
        GenerateError::Unverified(_) => "generated puzzle failed internal verification",
    }
}

/// Short command and board-notation reference printed by `help`.
#[must_use]
pub const fn help_text() -> &'static str {
    "Commands (category may be A/B/... or 0/1/..., position and tile count from 0):\n\
     \x20 choose <C> <P> <T>   answer cell (C, P) with tile T\n\
     \x20 hide <C> <P> <T>     hide candidate tile T in cell (C, P)\n\
     \x20 restore <C> <P> <T>  restore hidden tile T in cell (C, P)\n\
     \x20 clear <C> <P>        clear your answer in cell (C, P)\n\
     \x20 undo                 take back the latest move (and its forced moves)\n\
     \x20 redo                 re-apply the most recently undone move\n\
     \x20 help                 show this help\n\
     \x20 quit (or q)          exit\n\
     Board notation: [=t] given, [t] answered, (0,~1,2) open candidate vs ~hidden (ruled-out tiles omitted)."
}

/// The whole view as text, enough to play without seeing anything else.
#[must_use]
pub fn render(view: &View) -> String {
    let mut lines = vec![format!(
        "Status: {}. Failure setting: {}.",
        status_label(view.status),
        failure_label(view.failure)
    )];
    for (category, row) in view.cells.iter().enumerate() {
        let letter = category_letter(u8::try_from(category).unwrap_or(0));
        let cells: Vec<String> = row.iter().map(render_cell).collect();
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

/// Renders one cell: `[=t]` for given, `[t]` for answered, or `(a,~b,c)` for
/// open cells where `~t` marks a tile hidden by the player (distinct from tiles
/// ruled out by answers elsewhere, which are omitted).
fn render_cell(cell: &CellView) -> String {
    match &cell.content {
        CellContent::Given(t) => format!("[={t}]"),
        CellContent::Answered(t) => format!("[{t}]"),
        CellContent::Open(open) => {
            let mut entries: Vec<(u8, bool)> = open
                .iter()
                .map(|&t| (t, false))
                .chain(cell.hidden.iter().map(|&t| (t, true)))
                .collect();
            entries.sort_unstable_by_key(|&(tile, _)| tile);
            let list: Vec<String> = entries
                .into_iter()
                .map(|(tile, hidden)| {
                    if hidden {
                        format!("~{tile}")
                    } else {
                        tile.to_string()
                    }
                })
                .collect();
            format!("({})", list.join(","))
        }
    }
}

/// Parses a category argument: either letters as [`category_letter`] writes them,
/// in either case (`A`/`a` -> 0, `AA`/`aa` -> 26, ...), or a decimal number (`0`, `1`, ...).
fn parse_category(token: &str) -> Result<u8, String> {
    let letter = |byte: u8| {
        byte.is_ascii_alphabetic()
            .then(|| byte.to_ascii_uppercase() - b'A')
    };
    let named = match *token.as_bytes() {
        [only] => letter(only),
        [first, second] => letter(first)
            .zip(letter(second))
            .and_then(|(first, second)| (first + 1).checked_mul(LETTERS)?.checked_add(second)),
        _ => None,
    };
    named
        .map_or_else(|| token.parse::<u8>(), Ok)
        .map_err(|_| format!("invalid category {token:?}: expected a letter (A, B, ...) or number"))
}

fn parse_u8_arg(token: &str, kind: &str) -> Result<u8, String> {
    token
        .parse::<u8>()
        .map_err(|_| format!("invalid {kind} {token:?}: expected a whole number"))
}

/// Reads a player command:
/// - `choose <C> <P> <T>`, `hide <C> <P> <T>`, `restore <C> <P> <T>`, `clear <C> <P>`
///   (category `<C>` accepts letters like `A`/`a` or numbers like `0`; positions and tiles count from 0)
/// - `undo`, `redo`, `help` (`?`), `quit` (`q`)
///
/// # Errors
/// Returns a readable message saying what was wrong with the line.
pub fn parse(line: &str) -> Result<Command, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some((&raw_verb, rest)) = words.split_first() else {
        return Err("empty command (type 'help' for a list of commands)".into());
    };
    let verb = raw_verb.to_ascii_lowercase();
    match (verb.as_str(), rest) {
        ("choose", &[cat, pos, tile]) => Ok(Command::Action(Action::Choose {
            cell: CellId {
                category: parse_category(cat)?,
                position: parse_u8_arg(pos, "position")?,
            },
            tile: parse_u8_arg(tile, "tile")?,
        })),
        ("hide", &[cat, pos, tile]) => Ok(Command::Action(Action::Hide {
            cell: CellId {
                category: parse_category(cat)?,
                position: parse_u8_arg(pos, "position")?,
            },
            tile: parse_u8_arg(tile, "tile")?,
        })),
        ("restore", &[cat, pos, tile]) => Ok(Command::Action(Action::Restore {
            cell: CellId {
                category: parse_category(cat)?,
                position: parse_u8_arg(pos, "position")?,
            },
            tile: parse_u8_arg(tile, "tile")?,
        })),
        ("clear", &[cat, pos]) => Ok(Command::Action(Action::Clear {
            cell: CellId {
                category: parse_category(cat)?,
                position: parse_u8_arg(pos, "position")?,
            },
        })),
        ("undo", &[]) => Ok(Command::Undo),
        ("redo", &[]) => Ok(Command::Redo),
        ("help" | "?", &[]) => Ok(Command::Help),
        ("quit" | "q", &[]) => Ok(Command::Quit),
        (
            "choose" | "hide" | "restore" | "clear" | "undo" | "redo" | "help" | "?" | "quit" | "q",
            _,
        ) => Err(format!("wrong number of arguments for '{verb}': {line:?}")),
        _ => Err(format!(
            "unknown command {raw_verb:?} (type 'help' for a list of commands)"
        )),
    }
}

/// Decodes a hex string into bytes, returning `None` for odd lengths or
/// non-hex characters.
fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) || !hex.is_ascii() {
        return None;
    }
    hex.as_bytes()
        .chunks(2)
        .map(|pair| {
            let text = std::str::from_utf8(pair).ok()?;
            u8::from_str_radix(text, 16).ok()
        })
        .collect()
}

/// Parses a 32-byte seed from either 64 hex digits or a decimal `u64`.
fn parse_seed(value: &str) -> Result<[u8; 32], String> {
    if value.len() == 64 {
        let bytes = decode_hex(value)
            .ok_or_else(|| format!("invalid hex seed {value:?}: expected 64 hex digits"))?;
        return bytes
            .try_into()
            .map_err(|_| format!("invalid hex seed {value:?}: expected 64 hex digits"));
    }
    let seed_number: u64 = value
        .parse()
        .map_err(|_| format!("invalid seed {value:?}: expected a u64 number or 64 hex digits"))?;
    let mut bytes = [0u8; 32];
    for (slot, b) in bytes.iter_mut().zip(seed_number.to_le_bytes()) {
        *slot = b;
    }
    Ok(bytes)
}

fn parse_failure(token: &str) -> Result<Failure, String> {
    Failure::from_token(token).ok_or_else(|| {
        format!("unknown failure setting {token:?}: expected warning, loss, or quiet")
    })
}

/// Parses a canonical 36-byte (`72` hex digit) encoded [`Params`] puzzle code.
fn parse_params_hex(code: &str) -> Result<Params, String> {
    let bytes = decode_hex(code).ok_or_else(|| {
        format!(
            "invalid puzzle code {code:?}: expected {} hex digits",
            ENCODED_LEN * 2
        )
    })?;
    Params::decode(&bytes).map_err(format_params_error)
}

/// Parses a web query string (`?c=4&p=5&o=2&failure=warning&seed=...`).
fn parse_web_query(query: &str) -> Result<(Params, Failure), String> {
    let mut categories: u8 = 4;
    let mut positions: u8 = 5;
    let mut open: u8 = 2;
    let mut failure = Failure::WarningOnly;
    let mut seed: Option<[u8; 32]> = None;

    for pair in query
        .trim_start_matches('?')
        .split('&')
        .filter(|p| !p.is_empty())
    {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "c" => categories = parse_u8_arg(value, "categories")?,
            "p" => positions = parse_u8_arg(value, "positions")?,
            "o" => open = parse_u8_arg(value, "open clues")?,
            "failure" => failure = parse_failure(value)?,
            "seed" => seed = Some(parse_seed(value)?),
            _ => {}
        }
    }
    let seed =
        seed.ok_or_else(|| "web puzzle query must include a seed=... parameter".to_string())?;
    let params = Params::new(categories, positions, open, seed).map_err(format_params_error)?;
    Ok((params, failure))
}

/// Usage message for `zebra-terminal`.
pub const USAGE: &str = "\
usage:
  zebra-terminal <categories> <positions> <open> <warning|loss|quiet> <seed-u64-or-64hex>
  zebra-terminal <72-hex-params-code> [warning|loss|quiet]
  zebra-terminal \"?c=4&p=5&o=2&failure=warning&seed=...\"";

/// Parses CLI arguments into puzzle [`Params`] and a [`Failure`] setting.
///
/// Accepts:
/// - 5 arguments: `<categories> <positions> <open> <failure> <seed>` (`seed` is `u64` or 64 hex digits)
/// - 1 or 2 arguments with a canonical 36-byte (72 hex digit) `Params` code and optional `<failure>`
/// - 1 argument with a web query string (`?c=...&p=...&o=...&failure=...&seed=...`)
///
/// # Errors
/// Returns a readable usage or validation message.
pub fn parse_args(args: &[String]) -> Result<(Params, Failure), String> {
    match args {
        [single] if single.contains('=') => parse_web_query(single),
        [code] => Ok((parse_params_hex(code)?, Failure::WarningOnly)),
        [code, failure] => Ok((parse_params_hex(code)?, parse_failure(failure)?)),
        [categories, positions, open, failure, seed] => {
            let params = Params::new(
                parse_u8_arg(categories, "categories")?,
                parse_u8_arg(positions, "positions")?,
                parse_u8_arg(open, "open clues")?,
                parse_seed(seed)?,
            )
            .map_err(format_params_error)?;
            Ok((params, parse_failure(failure)?))
        }
        _ => Err(USAGE.to_string()),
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

/// A wrong answer for an open cell, for playing to a loss.
///
/// Searches across open cells for a candidate that differs from the solution,
/// and never returns the true answer. Returns `None` if the puzzle is finished,
/// cannot be solved by the deduction rules, or has no wrong candidate left.
#[must_use]
pub fn losing_move(view: &View) -> Option<Action> {
    if view.status != Status::InProgress {
        return None;
    }
    let clues: Vec<Clue> = view.clues.iter().map(|c| c.clue).collect();
    let grid = solves(view.board, &clues)?;
    open_cells(view).into_iter().find_map(|(cell, open)| {
        let truth = *grid
            .cells()
            .get(usize::from(cell.category))?
            .get(usize::from(cell.position))?;
        let tile = open.into_iter().find(|&t| t != truth)?;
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
