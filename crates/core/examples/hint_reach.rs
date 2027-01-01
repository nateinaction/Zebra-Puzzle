//! PROTOTYPE for #179: how far single-clue hints get on ordinary puzzles.
#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    missing_docs
)]
use std::time::{Duration, Instant};
use zebra_core::clue::Clue;
use zebra_core::generate::generate;
use zebra_core::params::Params;
use zebra_core::play::{Action, Failure, Status};
use zebra_core::session::Session;
use zebra_core::tutorial_prototype::{refutable, targets};

fn main() {
    for (c, p, o) in [(3u8, 4u8, 1u8), (4, 4, 2), (4, 5, 2), (5, 5, 2), (6, 6, 2)] {
        let began = Instant::now();
        // puzzles, solved by single clues, solved with paths too, first stall with no path, paths used
        let (mut n, mut single, mut with_path, mut stuck, mut paths) = (0, 0, 0, 0, 0);
        let mut first = 0.0;
        for k in 0..60u8 {
            if began.elapsed() > Duration::from_secs(40) {
                break;
            }
            let Ok(params) = Params::new(c, p, o, [k.wrapping_mul(37).wrapping_add(5); 32]) else {
                continue;
            };
            let Ok(puzzle) = generate(&params) else {
                continue;
            };
            n += 1;
            let mut clues = puzzle.clues().to_vec();
            let mut s = Session::from_puzzle(puzzle, Failure::WarningOnly);
            let (mut used, mut hid, mut at_stall) = (0, 0, None);
            let all = usize::from(c) * usize::from(p) * usize::from(p);
            for _ in 0..400 {
                if s.status() != Status::InProgress {
                    break;
                }
                let v = s.view();
                let found = clues
                    .iter()
                    .filter(|c| !matches!(c, Clue::Open { .. }))
                    .map(|c| targets(&v, c))
                    .find(|t| !t.is_empty());
                if let Some(ts) = found {
                    for t in ts {
                        s.apply(Action::Hide {
                            cell: t.cell,
                            tile: t.tile,
                        });
                        hid += 1;
                    }
                    continue;
                }
                at_stall.get_or_insert(hid as f64 / all as f64);
                let Some((i, b, _)) = refutable(s.play(), &clues) else {
                    break;
                };
                let Some(left) = clues[i].without(b) else {
                    break;
                };
                clues[i] = left;
                used += 1;
            }
            if s.status() == Status::Won {
                if used == 0 {
                    single += 1
                } else {
                    with_path += 1
                }
            } else {
                stuck += 1;
            }
            paths += used;
            first += at_stall.unwrap_or(1.0);
        }
        println!("{c}x{p} open {o}: {n} puzzles | one clue at a time {single} | plus Either paths {with_path} | neither enough {stuck} | paths {paths} | {:.1?}", began.elapsed());
        let _ = first;
    }
}
