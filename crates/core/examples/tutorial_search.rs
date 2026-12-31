//! PROTOTYPE for #179: searches for a hand-sized board a coach can walk through.
#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing
)]
use zebra_core::clue::Clue;
use zebra_core::grid::{Board, Tile};
use zebra_core::play::{Action, Failure, Status};
use zebra_core::puzzle::Puzzle;
use zebra_core::session::Session;
use zebra_core::tutorial_prototype::{refutable, targets};

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}
fn kind(c: &Clue) -> char {
    match c {
        Clue::Directional { .. } => 'D',
        Clue::Vertical(..) => 'V',
        Clue::Either { .. } => 'E',
        _ => '?',
    }
}
/// The coach's walk: take the first clue that helps; when none does, try the
/// Either branch that fails soonest and cross it out. A try is step kind 'T'.
fn walk(puzzle: &Puzzle) -> Option<Vec<(usize, char, usize)>> {
    let mut s = Session::from_puzzle(puzzle.clone(), Failure::WarningOnly);
    let mut clues = puzzle.clues().to_vec();
    let mut steps = Vec::new();
    for _ in 0..60 {
        if s.status() == Status::Won {
            return Some(steps);
        }
        let v = s.view();
        let next = clues
            .iter()
            .enumerate()
            .filter(|(_, c)| !matches!(c, Clue::Open { .. }))
            .map(|(i, c)| (i, targets(&v, c)))
            .find(|(_, t)| !t.is_empty());
        let Some((i, ts)) = next else {
            if steps.iter().any(|s: &(usize, char, usize)| s.1 == 'T') {
                return None;
            }
            let (i, branch, n) = refutable(s.play(), &clues)?;
            steps.push((i, 'T', n));
            clues[i] = clues[i].without(branch)?;
            continue;
        };
        steps.push((i, kind(&clues[i]), ts.len()));
        for _ in 0..30 {
            let Some(t) = targets(&s.view(), &clues[i]).first().copied() else {
                break;
            };
            s.apply(Action::Hide {
                cell: t.cell,
                tile: t.tile,
            });
        }
    }
    None
}
fn main() {
    let board = Board::new(3, 4).unwrap();
    let sol: Vec<Vec<u8>> = vec![vec![2, 0, 3, 1], vec![1, 3, 0, 2], vec![0, 2, 1, 3]];
    let at = |t: Tile| {
        sol[t.category as usize]
            .iter()
            .position(|&x| x == t.index)
            .map(|p| p as u8)
    };
    let tiles: Vec<Tile> = (0..3)
        .flat_map(|category| (0..4).map(move |index| Tile { category, index }))
        .collect();
    let (mut ds, mut vs, mut es) = (vec![], vec![], vec![]);
    for &a in &tiles {
        for &b in &tiles {
            if a == b {
                continue;
            }
            let d = Clue::Directional { left: a, right: b };
            if a.category != b.category && d.eval(at) == Some(true) {
                ds.push(d);
            }
            let v = Clue::Vertical(a, b);
            if a.category < b.category && v.eval(at) == Some(true) {
                vs.push(v);
            }
            for &c in &tiles {
                if b.category == c.category && b.index < c.index && a.category != b.category {
                    let e = Clue::Either {
                        tile: a,
                        first: b,
                        second: c,
                    };
                    if e.eval(at) == Some(true) {
                        es.push(e);
                    }
                }
            }
        }
    }
    let arg: u64 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0);
    let opens = (arg % 2) as usize;
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15 ^ (arg << 20));
    let (mut solved, mut all_used, mut tries) = (0, 0, 0);
    let began = std::time::Instant::now();
    let mut best = Vec::new();
    for _ in 0..2_000_000 {
        if began.elapsed().as_secs() > 50 {
            break;
        }
        let mut clues = vec![];
        for (pool, n) in [
            (&ds, 2 + rng.below(3)),
            (&vs, 1 + rng.below(3)),
            (&es, 1 + rng.below(3)),
        ] {
            for _ in 0..n {
                let c = pool[rng.below(pool.len())];
                if !clues.contains(&c) {
                    clues.push(c);
                }
            }
        }
        for i in (1..clues.len()).rev() {
            clues.swap(i, rng.below(i + 1));
        }
        for _ in 0..opens {
            let t = tiles[rng.below(12)];
            clues.push(Clue::Open {
                tile: t,
                position: at(t).unwrap(),
            });
        }
        let p = Puzzle::new(board, clues.clone(), &sol).unwrap();
        let Some(steps) = walk(&p) else { continue };
        let mut order = String::new();
        for s in &steps {
            if !order.contains(s.1) {
                order.push(s.1);
            }
        }
        let listed = clues.len() - opens;
        let used = (0..listed).all(|i| steps.iter().any(|s| s.0 == i));
        solved += 1;
        all_used += usize::from(used);
        let early = steps.iter().take(3).all(|s| s.2 <= 4);
        let tried = steps.iter().position(|s| s.1 == 'T');
        let good = tried.is_some_and(|at| {
            let before: String = steps[..at].iter().map(|s| s.1).collect();
            ['D', 'V', 'E'].iter().all(|k| before.contains(*k))
                && (2..=5).contains(&steps[at].2)
                && (1..=6).contains(&(steps.len() - at - 1))
        });
        tries += usize::from(tried.is_some());
        let _ = (early, &order);
        if used && good && steps.len() <= 16 {
            best.push((steps.len(), steps, clues));
        }
    }
    best.sort_by_key(|b| b.0);
    println!(
        "tries {tries} opens {opens} solved {solved} all used {all_used} found {}",
        best.len()
    );
    for b in best.iter().rev().take(2).chain(best.iter().take(4)) {
        println!("{} {:?}\n  {:?}", b.0, b.1, b.2);
    }
}
