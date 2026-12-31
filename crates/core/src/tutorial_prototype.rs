//! PROTOTYPE for #179, not for merging: what one clue lets a player do now.
//!
//! It reads only the board as shown, never the solution, so a coach built on
//! it can explain every step without giving anything away (ADR 0009).

use crate::clue::{Branch, Clue};
use crate::grid::Tile;
use crate::play::{Action, CellContent, CellId, Play, View};
use crate::session::Session;

/// A tile a clue rules out of a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// The cell.
    pub cell: CellId,
    /// The tile that cannot be in it.
    pub tile: u8,
}

impl Target {
    /// The tile as the clues name it.
    #[must_use]
    pub const fn as_tile(self) -> Tile {
        Tile {
            category: self.cell.category,
            index: self.tile,
        }
    }
}

/// The positions the board still shows as possible for `tile`.
#[must_use]
pub fn places(view: &View, tile: Tile) -> Vec<u8> {
    let Some(row) = view.cells.get(usize::from(tile.category)) else {
        return Vec::new();
    };
    row.iter()
        .filter(|cell| match &cell.content {
            CellContent::Given(t) | CellContent::Answered(t) => *t == tile.index,
            CellContent::Open(open) => open.contains(&tile.index),
        })
        .map(|cell| cell.cell.position)
        .collect()
}

/// One way the clue can hold with `tile` at `position`, or `None` if there is
/// none. `tile` need not be one the clue mentions: it still takes up a cell.
#[must_use]
pub fn example(view: &View, clue: &Clue, tile: Tile, position: u8) -> Option<Vec<(Tile, u8)>> {
    let mut ways = vec![vec![(tile, position)]];
    for t in clue.tiles().into_iter().filter(|&t| t != tile) {
        let spots = places(view, t);
        ways = ways
            .iter()
            .flat_map(|way| {
                spots
                    .iter()
                    .filter(|&&p| {
                        way.iter()
                            .all(|&(o, op)| o.category != t.category || op != p)
                    })
                    .map(|&p| {
                        let mut next = way.clone();
                        next.push((t, p));
                        next
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    ways.into_iter()
        .find(|way| clue.eval(|t| way.iter().find(|(o, _)| *o == t).map(|&(_, p)| p)) == Some(true))
}

/// Everything `clue` alone rules out on the board as shown. For an Either clue
/// that includes other tiles, where its two have claimed a cell.
#[must_use]
pub fn targets(view: &View, clue: &Clue) -> Vec<Target> {
    let mut tiles = clue.tiles();
    if let Clue::Either { first, .. } = clue {
        tiles.extend((0..view.board.positions()).map(|index| Tile {
            category: first.category,
            index,
        }));
    }
    let mut found: Vec<Target> = Vec::new();
    for tile in tiles {
        for position in places(view, tile) {
            let cell = CellId {
                category: tile.category,
                position,
            };
            let target = Target {
                cell,
                tile: tile.index,
            };
            let open = view
                .cells
                .get(usize::from(tile.category))
                .and_then(|row| row.get(usize::from(position)))
                .is_some_and(|c| matches!(c.content, CellContent::Open(_)));
            if open && !found.contains(&target) && example(view, clue, tile, position).is_none() {
                found.push(target);
            }
        }
    }
    found
}

/// Why the board as shown cannot be finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadEnd {
    /// This clue can no longer be true.
    Clue(Clue),
    /// This tile has no cell left.
    NoPlace(Tile),
}

/// The first thing on the board that cannot work out under `clues`, if any.
#[must_use]
pub fn dead_end(view: &View, clues: &[Clue]) -> Option<DeadEnd> {
    let positions = view.board.positions();
    let homeless = (0..view.board.categories())
        .flat_map(|category| (0..positions).map(move |index| Tile { category, index }))
        .find(|&tile| places(view, tile).is_empty());
    let broken = || {
        clues.iter().find(|clue| {
            clue.tiles().first().is_some_and(|&tile| {
                places(view, tile)
                    .into_iter()
                    .all(|p| example(view, clue, tile, p).is_none())
            })
        })
    };
    broken()
        .map(|&clue| DeadEnd::Clue(clue))
        .or_else(|| homeless.map(DeadEnd::NoPlace))
}

/// How many clues in a row it takes to reach a dead end from `play` when
/// `clues` hold, or `None` when following them one at a time does not.
/// Uses a path, so nothing is checked against the solution.
#[must_use]
pub fn refutation(play: &Play, clues: &[Clue]) -> Option<usize> {
    const MOST_STEPS: usize = 60;
    let mut session = Session::new(play.clone());
    if !session.start_trial() {
        return None;
    }
    for step in 0..MOST_STEPS {
        let view = session.view();
        if dead_end(&view, clues).is_some() {
            return Some(step);
        }
        let found = clues
            .iter()
            .map(|clue| targets(&view, clue))
            .find(|found| !found.is_empty())?;
        for target in found {
            session.apply(Action::Hide {
                cell: target.cell,
                tile: target.tile,
            });
        }
    }
    None
}

/// The clues once `index`'s clue is replaced by "same position" for `branch`.
#[must_use]
pub fn supposing(clues: &[Clue], index: usize, branch: Branch) -> Option<Vec<Clue>> {
    let (a, b) = clues.get(index)?.branch_pair(branch)?;
    let rest = clues.iter().enumerate().filter(|&(i, _)| i != index);
    Some(
        std::iter::once(Clue::Vertical(a, b))
            .chain(rest.map(|(_, &clue)| clue))
            .collect(),
    )
}

/// The Either branch that takes the fewest steps to prove wrong by trying it.
#[must_use]
pub fn refutable(play: &Play, clues: &[Clue]) -> Option<(usize, Branch, usize)> {
    (0..clues.len())
        .flat_map(|i| [(i, Branch::First), (i, Branch::Second)])
        .filter_map(|(i, branch)| {
            let steps = refutation(play, &supposing(clues, i, branch)?)?;
            Some((i, branch, steps))
        })
        .min_by_key(|&(_, _, steps)| steps)
}
