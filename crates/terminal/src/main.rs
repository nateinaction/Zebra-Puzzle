//! Interactive terminal front end for Zebra Puzzle.
//!
//! Accepts `<categories> <positions> <open> <warning|loss|quiet> <seed>`,
//! a canonical 72-hex-digit `Params` code, or a web query string.
//! Reads commands from standard input, one per line. See `zebra_terminal::parse`.

use std::io::BufRead;
use std::process::ExitCode;

use zebra_core::generate::generate;
use zebra_core::play::Status;
use zebra_core::session::Session;
use zebra_terminal::{
    format_action, format_generate_error, format_step, help_text, parse, parse_args, render,
    Command,
};

fn setup(args: &[String]) -> Result<Session, String> {
    let (params, failure) = parse_args(args)?;
    let puzzle = generate(&params).map_err(format_generate_error)?;
    Ok(Session::from_puzzle(puzzle, failure))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut session = match setup(&args) {
        Ok(session) => session,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    println!("{}", render(&session.view()));
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else {
            eprintln!("could not read input");
            return ExitCode::from(1);
        };
        if line.trim().is_empty() {
            continue;
        }
        match parse(&line) {
            Ok(Command::Action(action)) => {
                let step = session.apply(action);
                let view = session.view();
                println!("{}\n{}", format_step(&step, &view), render(&view));
            }
            Ok(Command::Undo) => match session.undo() {
                Some(undone) => {
                    let forced_note = match undone.forced.len() {
                        0 => String::new(),
                        1 => " (and 1 forced move)".to_string(),
                        n => format!(" (and {n} forced moves)"),
                    };
                    println!(
                        "Undid {}{forced_note}.\n{}",
                        format_action(undone.action),
                        render(&session.view())
                    );
                }
                None => println!("Nothing to undo."),
            },
            Ok(Command::Redo) => match session.redo() {
                Some(redone) => {
                    let forced_note = match redone.forced.len() {
                        0 => String::new(),
                        1 => " (and 1 forced move)".to_string(),
                        n => format!(" (and {n} forced moves)"),
                    };
                    println!(
                        "Redid {}{forced_note}.\n{}",
                        format_action(redone.action),
                        render(&session.view())
                    );
                }
                None => println!("Nothing to redo."),
            },
            Ok(Command::Help) => println!("{}", help_text()),
            Ok(Command::Quit) => break,
            Err(message) => println!("{message}"),
        }
        if session.status() != Status::InProgress {
            break;
        }
    }
    ExitCode::SUCCESS
}
