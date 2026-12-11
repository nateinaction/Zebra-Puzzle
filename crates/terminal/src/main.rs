//! `zebra-terminal <categories> <positions> <open> <warning|loss|quiet> <seed>`
//!
//! Reads commands from standard input, one per line. See `zebra_terminal::parse`.

use std::io::BufRead;
use std::process::ExitCode;

use zebra_core::generate::generate;
use zebra_core::params::Params;
use zebra_core::play::{Failure, Play, Status};
use zebra_terminal::{parse, render};

fn setup(args: &[String]) -> Result<Play, String> {
    let [categories, positions, open, failure, seed] = args else {
        return Err(
            "usage: zebra-terminal <categories> <positions> <open> <warning|loss|quiet> <seed>"
                .into(),
        );
    };
    let number = |s: &String| s.parse::<u8>().map_err(|e| format!("{s:?}: {e}"));
    let failure = match failure.as_str() {
        "warning" => Failure::WarningOnly,
        "loss" => Failure::LossOnFail,
        "quiet" => Failure::Quiet,
        other => return Err(format!("unknown failure setting {other:?}")),
    };
    let seed_number: u64 = seed.parse().map_err(|e| format!("{seed:?}: {e}"))?;
    let mut bytes = [0u8; 32];
    for (slot, b) in bytes.iter_mut().zip(seed_number.to_le_bytes()) {
        *slot = b;
    }
    let params = Params::new(
        number(categories)?,
        number(positions)?,
        number(open)?,
        bytes,
    )
    .map_err(|e| format!("{e:?}"))?;
    let puzzle = generate(&params).map_err(|e| format!("{e:?}"))?;
    Ok(Play::new(puzzle, failure))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut play = match setup(&args) {
        Ok(play) => play,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    println!("{}", render(&play.view()));
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else {
            eprintln!("could not read input");
            return ExitCode::from(1);
        };
        match parse(&line) {
            Ok(action) => {
                let (next, outcome) = play.step(action);
                play = next;
                println!("{outcome:?}\n{}", render(&play.view()));
            }
            Err(message) => println!("{message}"),
        }
        if play.status() != Status::InProgress {
            break;
        }
    }
    ExitCode::SUCCESS
}
