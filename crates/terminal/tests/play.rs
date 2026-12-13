//! Plays whole puzzles through the core's public interface, seeing only the
//! view, as a second real front end.

#![allow(
    clippy::expect_used,
    reason = "integration-test helpers sit outside #[test] fns, where clippy's test allowance does not reach"
)]

use zebra_core::generate::generate;
use zebra_core::params::Params;
use zebra_core::play::{Action, Failure, Outcome, Play, Status};
use zebra_terminal::{losing_move, parse, render, winning_moves};

fn start(failure: Failure, seed: u8) -> Play {
    let params = Params::new(4, 5, 3, [seed; 32]).expect("valid params");
    Play::new(generate(&params).expect("a puzzle"), failure)
}

fn play_all(mut play: Play, moves: &[Action]) -> (Play, Vec<Outcome>) {
    let mut outcomes = Vec::new();
    for &action in moves {
        let (next, outcome) = play.step(action);
        play = next;
        outcomes.push(outcome);
    }
    (play, outcomes)
}

#[test]
fn every_failure_setting_can_be_played_to_a_win() {
    for failure in [Failure::WarningOnly, Failure::LossOnFail, Failure::Quiet] {
        for seed in 1..=5 {
            let play = start(failure, seed);
            let moves = winning_moves(&play.view());
            assert!(!moves.is_empty());
            let (end, outcomes) = play_all(play, &moves);
            assert_eq!(outcomes.last(), Some(&Outcome::Won), "{failure:?} {seed}");
            assert_eq!(end.status(), Status::Won);
            assert!(render(&end.view()).contains("Solution:"));
        }
    }
}

/// Plays wrong answers until the puzzle ends. Bounded by the cell count.
fn play_to_the_end_wrongly(mut play: Play) -> (Play, Vec<Outcome>) {
    let mut outcomes = Vec::new();
    for _ in 0..64 {
        let Some(action) = losing_move(&play.view()) else {
            break;
        };
        let (next, outcome) = play.step(action);
        play = next;
        outcomes.push(outcome);
        if play.status() != Status::InProgress {
            break;
        }
    }
    (play, outcomes)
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
    let play = start(Failure::WarningOnly, 1);
    let action = losing_move(&play.view()).expect("a wrong move");
    let (after, outcome) = play.step(action);
    assert_eq!(after.status(), Status::InProgress);
    assert!(matches!(outcome, Outcome::Warning { broken: Some(_) }));
    assert_eq!(after, play);
}

#[test]
fn the_text_view_lists_every_clue_and_cell() {
    let play = start(Failure::Quiet, 2);
    let view = play.view();
    let text = render(&view);
    for cv in &view.clues {
        assert!(text.contains(&format!("{}. ", cv.index)));
    }
    assert_eq!(
        text.lines()
            .filter(|l| l.len() > 1 && l.as_bytes()[1] == b':')
            .count(),
        4
    );
}

#[test]
fn commands_parse() {
    assert!(matches!(parse("choose 0 1 2"), Ok(Action::Choose { .. })));
    assert!(matches!(parse("clear 3 4"), Ok(Action::Clear { .. })));
    assert!(parse("choose 0 1").is_err());
    assert!(parse("dance").is_err());
    assert!(parse("hide a b c").is_err());
}
