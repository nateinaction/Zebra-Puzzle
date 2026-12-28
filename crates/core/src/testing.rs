//! Shared helpers for tests.

use crate::clue::Clue;
use crate::grid::{Board, Tile};
use crate::solver::permutations;

pub(crate) fn board(categories: u8, positions: u8) -> Board {
    Board::new(categories, positions).expect("valid board")
}

pub(crate) fn tile(category: u8, index: u8) -> Tile {
    Tile { category, index }
}

pub(crate) fn all_tiles(b: Board) -> Vec<Tile> {
    (0..b.categories())
        .flat_map(|category| (0..b.positions()).map(move |index| Tile { category, index }))
        .collect()
}

/// Every well-formed clue on the board.
pub(crate) fn all_clues(b: Board) -> Vec<Clue> {
    let tiles = all_tiles(b);
    let mut out = Vec::new();
    for &x in &tiles {
        for p in 0..b.positions() {
            out.push(Clue::Open {
                tile: x,
                position: p,
            });
        }
        for &y in &tiles {
            out.push(Clue::Near(x, y));
            out.push(Clue::Directional { left: x, right: y });
            out.push(Clue::Vertical(x, y));
            for &z in &tiles {
                if y < z && x != y {
                    out.push(Clue::Between {
                        middle: x,
                        a: y,
                        b: z,
                    });
                }
                if y.category == z.category && y < z && x.category != y.category {
                    out.push(Clue::Either {
                        tile: x,
                        first: y,
                        second: z,
                    });
                }
            }
        }
    }
    out.retain(|c| c.is_well_formed(b));
    out
}

/// Every filled board, with no pruning.
pub(crate) fn all_grids(b: Board) -> Vec<Vec<Vec<u8>>> {
    let perms = permutations(b.positions());
    (0..b.categories()).fold(vec![Vec::new()], |acc, _| {
        acc.iter()
            .flat_map(|g| {
                perms.iter().map(move |p| {
                    let mut next: Vec<Vec<u8>> = g.clone();
                    next.push(p.clone());
                    next
                })
            })
            .collect()
    })
}
