//! Plays whole puzzles through the core's public interface, seeing only the
//! view, as a second real front end.

#![allow(
    clippy::expect_used,
    reason = "integration-test helpers sit outside #[test] fns, where clippy's test allowance does not reach"
)]

use zebra_core::generate::generate;
use zebra_core::params::Params;
use zebra_core::play::{Action, CellContent, CellId, Failure, Outcome, Status, View};
use zebra_core::session::Session;
use zebra_terminal::{format_step, losing_move, parse, parse_args, render, winning_moves, Command};

fn start(failure: Failure, seed: u8) -> Session {
    let params = Params::new(4, 5, 3, [seed; 32]).expect("valid params");
    Session::from_puzzle(generate(&params).expect("a puzzle"), failure)
}

fn play_all(mut session: Session, moves: &[Action]) -> (Session, Vec<Outcome>) {
    let mut outcomes = Vec::new();
    for &action in moves {
        if session.status() != Status::InProgress {
            break;
        }
        let step = session.apply(action);
        outcomes.push(step.final_outcome());
    }
    (session, outcomes)
}

/// First remaining candidate in any open cell, used to finish filling a Quiet
/// board after wrong moves have already been placed.
fn first_open_candidate(view: &View) -> Option<Action> {
    view.cells.iter().flatten().find_map(|c| match &c.content {
        CellContent::Open(open) => open
            .first()
            .map(|&tile| Action::Choose { cell: c.cell, tile }),
        _ => None,
    })
}

/// Plays wrong answers until the puzzle ends. Bounded by the cell count.
fn play_to_the_end_wrongly(mut session: Session) -> (Session, Vec<Outcome>) {
    let mut outcomes = Vec::new();
    for _ in 0..64 {
        let view = session.view();
        let Some(action) = losing_move(&view).or_else(|| first_open_candidate(&view)) else {
            break;
        };
        let step = session.apply(action);
        outcomes.push(step.final_outcome());
        if session.status() != Status::InProgress {
            break;
        }
    }
    (session, outcomes)
}

#[test]
fn every_failure_setting_can_be_played_to_a_win() {
    for failure in [Failure::WarningOnly, Failure::LossOnFail, Failure::Quiet] {
        for seed in 1..=5 {
            let session = start(failure, seed);
            let moves = winning_moves(&session.view());
            assert!(!moves.is_empty());
            let (end, outcomes) = play_all(session, &moves);
            assert_eq!(outcomes.last(), Some(&Outcome::Won), "{failure:?} {seed}");
            assert_eq!(end.status(), Status::Won);
            assert!(render(&end.view()).contains("Solution:"));
        }
    }
}

#[test]
fn loss_on_fail_and_quiet_can_be_played_to_a_loss() {
    for failure in [Failure::LossOnFail, Failure::Quiet] {
        for seed in 1..=5 {
            let (end, outcomes) = play_to_the_end_wrongly(start(failure, seed));
            assert!(
                outcomes.iter().any(|o| matches!(o, Outcome::Lost { .. })),
                "{failure:?} {seed}"
            );
            assert_eq!(end.status(), Status::Lost);
            assert!(render(&end.view()).contains("Solution:"));
        }
    }
}

#[test]
fn warning_only_never_ends_in_a_loss_and_names_a_clue() {
    let mut session = start(Failure::WarningOnly, 1);
    let before = session.view();
    let action = losing_move(&before).expect("a wrong move");
    let step = session.apply(action);
    assert_eq!(session.status(), Status::InProgress);
    assert!(matches!(step.outcome, Outcome::Warning { broken: Some(_) }));
    assert_eq!(session.view(), before);
    let text = format_step(&step, &session.view());
    assert!(text.contains("Warning:") && text.contains("conflicts with clue"));
}

#[test]
fn the_text_view_lists_every_clue_and_cell_and_distinguishes_hidden_tiles() {
    let mut session = start(Failure::Quiet, 2);
    let view = session.view();
    let text = render(&view);
    assert!(text.contains("Status: In progress. Failure setting: quiet."));
    for cv in &view.clues {
        assert!(text.contains(&format!("{}. ", cv.index)));
    }
    assert_eq!(
        text.lines()
            .filter(|l| l.len() > 1 && l.as_bytes()[1] == b':')
            .count(),
        4
    );

    // Hide a candidate in an open cell and verify it renders as `~tile`.
    let (cell, tile) = view
        .cells
        .iter()
        .flatten()
        .find_map(|c| match &c.content {
            CellContent::Open(open) => open.first().map(|&t| (c.cell, t)),
            _ => None,
        })
        .expect("an open cell");
    let step = session.apply(Action::Hide { cell, tile });
    assert_eq!(step.outcome, Outcome::Applied);
    let after_hide = render(&session.view());
    assert!(
        after_hide.contains(&format!("~{tile}")),
        "expected hidden tile ~{tile} in:\n{after_hide}"
    );
}

#[test]
fn session_undo_and_redo_work_through_terminal_front_end() {
    let mut session = start(Failure::WarningOnly, 1);
    let initial = session.view();
    let moves = winning_moves(&initial);
    let first = *moves.first().expect("a move");
    let applied = session.apply(first);
    assert!(applied.applied());
    let after_first = session.view();
    assert_ne!(after_first, initial);

    let undone = session.undo().expect("undoable");
    assert_eq!(undone.action, first);
    assert_eq!(session.view(), initial);

    let redone = session.redo().expect("redoable");
    assert_eq!(redone.action, first);
    assert_eq!(session.view(), after_first);
}

#[test]
fn losing_move_skips_singleton_open_cell_and_never_returns_true_answer() {
    // Under Quiet mode, narrow the first open cell down to ONLY its true
    // candidate, then verify losing_move picks a wrong candidate from a later
    // cell rather than returning the true answer for the first cell.
    let mut session = start(Failure::Quiet, 1);
    let solution_moves = winning_moves(&session.view());
    let first_open = session
        .view()
        .cells
        .into_iter()
        .flatten()
        .find(|c| matches!(c.content, CellContent::Open(_)))
        .expect("an open cell");
    let first_truth = solution_moves
        .iter()
        .find_map(|a| match *a {
            Action::Choose { cell, tile } if cell == first_open.cell => Some(tile),
            _ => None,
        })
        .expect("truth for first open cell");

    let CellContent::Open(candidates) = first_open.content else {
        panic!("expected open cell");
    };
    for tile in candidates.into_iter().filter(|&t| t != first_truth) {
        let step = session.apply(Action::Hide {
            cell: first_open.cell,
            tile,
        });
        assert_eq!(step.outcome, Outcome::Applied);
    }

    // Confirm the first open cell now has ONLY the true candidate left.
    let view = session.view();
    assert_eq!(
        view.cells[usize::from(first_open.cell.category)][usize::from(first_open.cell.position)]
            .content,
        CellContent::Open(vec![first_truth])
    );

    // losing_move must skip it and return a genuinely wrong move in another cell!
    let wrong = losing_move(&view).expect("a wrong move exists in a later cell");
    let Action::Choose { cell, tile } = wrong else {
        panic!("expected Choose action");
    };
    assert_ne!(cell, first_open.cell, "must skip the singleton true cell");
    let cell_truth = solution_moves
        .iter()
        .find_map(|a| match *a {
            Action::Choose { cell: c, tile: t } if c == cell => Some(t),
            _ => None,
        })
        .expect("truth for chosen cell");
    assert_ne!(
        tile, cell_truth,
        "losing_move must never return the true answer"
    );
}

#[test]
fn commands_parse_with_letter_or_numeric_categories_and_repl_commands() {
    assert_eq!(
        parse("choose 0 1 2"),
        Ok(Command::Action(Action::Choose {
            cell: CellId {
                category: 0,
                position: 1,
            },
            tile: 2,
        }))
    );
    assert_eq!(
        parse("choose A 1 2"),
        Ok(Command::Action(Action::Choose {
            cell: CellId {
                category: 0,
                position: 1,
            },
            tile: 2,
        }))
    );
    assert_eq!(
        parse("hide b 2 3"),
        Ok(Command::Action(Action::Hide {
            cell: CellId {
                category: 1,
                position: 2,
            },
            tile: 3,
        }))
    );
    assert_eq!(
        parse("restore C 0 1"),
        Ok(Command::Action(Action::Restore {
            cell: CellId {
                category: 2,
                position: 0,
            },
            tile: 1,
        }))
    );
    assert_eq!(
        parse("clear 3 4"),
        Ok(Command::Action(Action::Clear {
            cell: CellId {
                category: 3,
                position: 4,
            },
        }))
    );
    assert_eq!(
        parse("clear d 4"),
        Ok(Command::Action(Action::Clear {
            cell: CellId {
                category: 3,
                position: 4,
            },
        }))
    );
    assert_eq!(parse("undo"), Ok(Command::Undo));
    assert_eq!(parse("redo"), Ok(Command::Redo));
    assert_eq!(parse("help"), Ok(Command::Help));
    assert_eq!(parse("?"), Ok(Command::Help));
    assert_eq!(parse("quit"), Ok(Command::Quit));
    assert_eq!(parse("q"), Ok(Command::Quit));

    assert!(parse("choose 0 1").is_err());
    assert!(parse("dance").is_err());
    assert!(parse("hide a b c").is_err());
    assert!(parse("undo now").is_err());
}

#[test]
fn categories_after_z_are_named_with_two_letters() {
    let at = |category| {
        Ok(Command::Action(Action::Clear {
            cell: CellId {
                category,
                position: 0,
            },
        }))
    };
    assert_eq!(parse("clear z 0"), at(25));
    assert_eq!(parse("clear AA 0"), at(26));
    assert_eq!(parse("clear ao 0"), at(40));
    assert!(parse("clear zz 0").is_err());
    assert!(parse("clear aaa 0").is_err());
}

#[test]
fn cli_args_accept_dimensions_canonical_params_hex_and_web_query() {
    let expected = Params::new(4, 5, 2, [0xab; 32]).expect("valid params");
    let hex_params: String = expected
        .encode()
        .iter()
        .flat_map(|b| [b >> 4, b & 0xf])
        .filter_map(|n| char::from_digit(u32::from(n), 16))
        .collect();
    let hex_seed: String = [0xab_u8; 32]
        .iter()
        .flat_map(|b| [b >> 4, b & 0xf])
        .filter_map(|n| char::from_digit(u32::from(n), 16))
        .collect();

    // Canonical 72-hex Params code (default warning, and explicit failure).
    assert_eq!(
        parse_args(std::slice::from_ref(&hex_params)),
        Ok((expected.clone(), Failure::WarningOnly))
    );
    assert_eq!(
        parse_args(&[hex_params, "quiet".into()]),
        Ok((expected.clone(), Failure::Quiet))
    );

    // Web query string.
    assert_eq!(
        parse_args(&[format!("?c=4&p=5&o=2&failure=loss&seed={hex_seed}")]),
        Ok((expected.clone(), Failure::LossOnFail))
    );

    // 5-argument form with 64-hex seed and with u64 decimal seed.
    assert_eq!(
        parse_args(&[
            "4".into(),
            "5".into(),
            "2".into(),
            "warning".into(),
            hex_seed
        ]),
        Ok((expected, Failure::WarningOnly))
    );
    let (u64_params, u64_failure) = parse_args(&[
        "3".into(),
        "4".into(),
        "1".into(),
        "quiet".into(),
        "42".into(),
    ])
    .expect("parses u64 seed");
    assert_eq!(u64_failure, Failure::Quiet);
    assert_eq!(u64_params.seed()[0], 42);

    // Invalid inputs produce readable errors.
    assert!(parse_args(&[]).is_err());
    assert!(parse_args(&["not-hex".into()]).is_err());
    assert!(parse_args(&[
        "4".into(),
        "5".into(),
        "2".into(),
        "nope".into(),
        "1".into()
    ])
    .is_err());
}
