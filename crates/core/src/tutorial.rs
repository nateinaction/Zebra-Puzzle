//! Pure tutorial logic: what one clue rules out on the visible board, why it
//! rules it out, whether a tentative path hit a dead end, the hand-picked
//! guided puzzle, and the clue drills.
//!
//! Every deduction reads only the clues and the board as shown, never the
//! solution (ADR 0007, ADR 0009).

use crate::clue::{Branch, Clue};
use crate::grid::{Board, Tile};
use crate::play::{Action, CellContent, CellId, Failure, Play, View};
use crate::puzzle::Puzzle;
use crate::session::Session;

/// A candidate tile that a clue rules out of a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// The cell containing the ruled-out candidate.
    pub cell: CellId,
    /// The tile index that cannot sit in `cell`.
    pub tile: u8,
}

impl Target {
    /// The ruled-out candidate as a [`Tile`].
    #[must_use]
    pub const fn as_tile(self) -> Tile {
        Tile {
            category: self.cell.category,
            index: self.tile,
        }
    }
}

/// Structured, language-free explanation of why a clue rules a tile out of one
/// or more positions. Front-ends pass this to `zebra-text` for localized
/// sentences (ADR 0012).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Directional: placing `tile` there leaves `other` with nowhere to go
    /// after it (to its right, or below it on a turned board).
    DirectionalAfter {
        /// The ruled-out left/upper tile.
        tile: Tile,
        /// The right/lower tile with nowhere left to go.
        other: Tile,
    },
    /// Directional: placing `tile` there leaves `other` with nowhere to go
    /// before it (to its left, or above it on a turned board).
    DirectionalBefore {
        /// The ruled-out right/lower tile.
        tile: Tile,
        /// The left/upper tile with nowhere left to go.
        other: Tile,
    },
    /// Vertical: `other` cannot be at those positions, and both share a
    /// position, so `tile` cannot be there either.
    Vertical {
        /// The ruled-out tile.
        tile: Tile,
        /// The partner tile that cannot be there.
        other: Tile,
    },
    /// Either (subject): neither `first` nor `second` can be at those
    /// positions, so `tile` cannot be there.
    EitherSubject {
        /// The subject tile of the Either clue.
        tile: Tile,
        /// The first branch tile.
        first: Tile,
        /// The second branch tile.
        second: Tile,
    },
    /// Either (one of the two branches): `subject` cannot go with `other`, so
    /// it must go with `tile`, which cannot happen at those positions.
    EitherBranch {
        /// The subject tile of the Either clue.
        subject: Tile,
        /// The ruled-out branch tile.
        tile: Tile,
        /// The other branch tile.
        other: Tile,
    },
    /// Either (another tile in the branches' category): those positions must
    /// hold `first` or `second`, leaving no room for `tile`.
    EitherOther {
        /// The ruled-out tile from the branches' category.
        tile: Tile,
        /// The first branch tile.
        first: Tile,
        /// The second branch tile.
        second: Tile,
    },
    /// Near: placing `tile` there leaves `other` with no adjacent position.
    Near {
        /// The ruled-out tile.
        tile: Tile,
        /// The neighboring tile.
        other: Tile,
    },
    /// Between (middle): placing `tile` there leaves no room for `a` and `b` on
    /// both sides of it.
    BetweenMiddle {
        /// The middle tile.
        tile: Tile,
        /// One outer tile.
        a: Tile,
        /// The other outer tile.
        b: Tile,
    },
    /// Between (outer): placing `tile` there leaves no room for `middle` beside
    /// it and `far` just beyond.
    BetweenOuter {
        /// The ruled-out outer tile.
        tile: Tile,
        /// The middle tile.
        middle: Tile,
        /// The opposite outer tile.
        far: Tile,
    },
}

/// The structured reason why `clue` rules `tile` out, or `None` for an open
/// clue or a tile outside what `clue` constrains.
#[must_use]
pub fn reason(clue: &Clue, tile: Tile) -> Option<Reason> {
    match *clue {
        Clue::Directional { left, right } if tile == left => {
            Some(Reason::DirectionalAfter { tile, other: right })
        }
        Clue::Directional { left, right } if tile == right => {
            Some(Reason::DirectionalBefore { tile, other: left })
        }
        Clue::Vertical(a, b) if tile == a => Some(Reason::Vertical { tile, other: b }),
        Clue::Vertical(a, b) if tile == b => Some(Reason::Vertical { tile, other: a }),
        Clue::Either {
            tile: subject,
            first,
            second,
        } if tile == subject => Some(Reason::EitherSubject {
            tile,
            first,
            second,
        }),
        Clue::Either {
            tile: subject,
            first,
            second,
        } if tile == first => Some(Reason::EitherBranch {
            subject,
            tile,
            other: second,
        }),
        Clue::Either {
            tile: subject,
            first,
            second,
        } if tile == second => Some(Reason::EitherBranch {
            subject,
            tile,
            other: first,
        }),
        Clue::Either { first, second, .. } if tile.category == first.category => {
            Some(Reason::EitherOther {
                tile,
                first,
                second,
            })
        }
        Clue::Near(a, b) if tile == a => Some(Reason::Near { tile, other: b }),
        Clue::Near(a, b) if tile == b => Some(Reason::Near { tile, other: a }),
        Clue::Between { middle, a, b } if tile == middle => {
            Some(Reason::BetweenMiddle { tile, a, b })
        }
        Clue::Between { middle, a, b } if tile == a => Some(Reason::BetweenOuter {
            tile,
            middle,
            far: b,
        }),
        Clue::Between { middle, a, b } if tile == b => Some(Reason::BetweenOuter {
            tile,
            middle,
            far: a,
        }),
        _ => None,
    }
}

/// Groups targets by tile in order of first appearance, collecting the ruled-out
/// positions for each tile.
#[must_use]
pub fn group_targets(found: &[Target]) -> Vec<(Tile, Vec<u8>)> {
    let mut by_tile: Vec<(Tile, Vec<u8>)> = Vec::new();
    for &target in found {
        let position = target.cell.position;
        let tile = target.as_tile();
        if let Some((_, positions)) = by_tile.iter_mut().find(|(t, _)| *t == tile) {
            positions.push(position);
        } else {
            by_tile.push((tile, vec![position]));
        }
    }
    by_tile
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

/// One way `clue` can hold with `tile` at `position`, or `None` if no such
/// arrangement exists on the visible board. `tile` need not be mentioned by
/// `clue`: it still occupies that cell in its category.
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

/// Witness placements of the other tiles in `clue` showing that `tile` still
/// fits at `position`, or `None` when `clue` does not mention `tile` or rules
/// it out there.
#[must_use]
pub fn still_fits_witness(
    view: &View,
    clue: &Clue,
    tile: Tile,
    position: u8,
) -> Option<Vec<(Tile, u8)>> {
    let clue_tiles = clue.tiles();
    if !clue_tiles.contains(&tile) {
        return None;
    }
    let witness = example(view, clue, tile, position)?;
    let others: Vec<(Tile, u8)> = witness
        .into_iter()
        .filter(|&(t, _)| t != tile && clue_tiles.contains(&t))
        .collect();
    (!others.is_empty()).then_some(others)
}

/// Everything `clue` alone rules out on the board as shown. For an Either clue
/// that includes other tiles in the branches' category when the clue claims a
/// position for one of its two branches.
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

/// The index in `clues` of a clue that alone proves `action` on `view`, if one
/// exists.
#[must_use]
pub fn proof(view: &View, clues: &[Clue], action: Action) -> Option<usize> {
    let all: Vec<Vec<Target>> = clues.iter().map(|c| targets(view, c)).collect();
    match action {
        Action::Hide { cell, tile } => all
            .iter()
            .position(|ts| ts.contains(&Target { cell, tile })),
        Action::Choose { cell, tile } => {
            let me = Target { cell, tile }.as_tile();
            let elsewhere: Vec<Target> = places(view, me)
                .into_iter()
                .filter(|&p| p != cell.position)
                .map(|position| Target {
                    cell: CellId {
                        category: cell.category,
                        position,
                    },
                    tile,
                })
                .collect();
            let here: Vec<Target> = match view
                .cells
                .get(usize::from(cell.category))
                .and_then(|r| r.get(usize::from(cell.position)))
                .map(|c| &c.content)
            {
                Some(CellContent::Open(open)) => open
                    .iter()
                    .filter(|&&o| o != tile)
                    .map(|&o| Target { cell, tile: o })
                    .collect(),
                _ => Vec::new(),
            };
            let covered = |need: &[Target]| {
                !need.is_empty() && need.iter().all(|n| all.iter().any(|ts| ts.contains(n)))
            };
            let need = if covered(&elsewhere) {
                elsewhere
            } else if covered(&here) {
                here
            } else {
                return None;
            };
            let first = need.first()?;
            all.iter().position(|ts| ts.contains(first))
        }
        Action::Restore { .. } | Action::Clear { .. } => None,
    }
}

/// True when every cell on `view` has an answer (none are open).
#[must_use]
pub fn board_full(view: &View) -> bool {
    view.cells
        .iter()
        .flatten()
        .all(|c| !matches!(c.content, CellContent::Open(_)))
}

/// Why the board as shown cannot be finished under the active clues.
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
    let broken = clues.iter().find(|clue| {
        let clue_tiles = clue.tiles();
        let all_placed_somewhere = clue_tiles.iter().all(|&t| !places(view, t).is_empty());
        all_placed_somewhere
            && clue_tiles.first().is_some_and(|&tile| {
                places(view, tile)
                    .into_iter()
                    .all(|p| example(view, clue, tile, p).is_none())
            })
    });
    broken
        .map(|&clue| DeadEnd::Clue(clue))
        .or_else(|| homeless.map(DeadEnd::NoPlace))
}

/// How many single-clue steps it takes to reach a dead end from `play` when
/// `clues` hold, or `None` when following them one at a time does not.
/// Uses a trial path so nothing is checked against the solution.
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

/// The clues once `index`'s Either clue is replaced by a Vertical clue for
/// `branch`.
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

const fn tile(category: u8, index: u8) -> Tile {
    Tile { category, index }
}

/// The hand-picked 3x4 guided puzzle. It brings in Left of, Same position, and
/// Either one at a time, then reaches a point where no clue helps on its own
/// until a path is tried.
#[must_use]
pub fn guided_puzzle() -> Option<Puzzle> {
    let left_of = |left, right| Clue::Directional { left, right };
    let either = |tile, first, second| Clue::Either {
        tile,
        first,
        second,
    };
    let clues = vec![
        left_of(tile(2, 2), tile(1, 0)),
        left_of(tile(2, 1), tile(1, 2)),
        Clue::Vertical(tile(0, 1), tile(2, 3)),
        left_of(tile(0, 2), tile(1, 2)),
        left_of(tile(2, 0), tile(0, 0)),
        Clue::Vertical(tile(0, 3), tile(2, 1)),
        either(tile(1, 3), tile(2, 1), tile(2, 2)),
        either(tile(1, 2), tile(2, 1), tile(2, 3)),
    ];
    let solution = [vec![2, 0, 3, 1], vec![1, 3, 0, 2], vec![0, 2, 1, 3]];
    Puzzle::new(Board::new(3, 4).ok()?, clues, &solution).ok()
}

/// One clue-drill chapter, ordered easiest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chapter {
    /// Left of / Above.
    Directional,
    /// Same position.
    Vertical,
    /// Next to.
    Near,
    /// Between.
    Between,
    /// Either (includes the three "Compare the clues" rounds).
    Either,
}

impl Chapter {
    /// Every chapter, easiest first.
    pub const ALL: [Self; 5] = [
        Self::Directional,
        Self::Vertical,
        Self::Near,
        Self::Between,
        Self::Either,
    ];
}

/// One drill round: either a tiny board with one clue to exhaust, or a
/// "Compare the clues" round (`clues.len() > 1`) with no board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drill {
    /// The chapter this round belongs to.
    pub chapter: Chapter,
    /// The clue being practiced comes first. Additional clues appear in
    /// "Compare the clues" rounds.
    pub clues: Vec<Clue>,
    /// A tile revealed at the start of a board round, if any.
    pub given: Option<(Tile, u8)>,
    /// Candidates already hidden at the start of a board round.
    pub out: Vec<(Tile, u8)>,
    /// A valid complete board that satisfies `clues`, `given`, and `out`.
    pub solution: Vec<Vec<u8>>,
}

impl Drill {
    /// True for an Either "Compare the clues" round (clues only, no board).
    #[must_use]
    pub fn is_compare(&self) -> bool {
        self.clues.len() > 1
    }
}

const DOG: Tile = tile(0, 0);
const APPLE: Tile = tile(1, 0);
const BANANA: Tile = tile(1, 1);
const PIZZA: Tile = tile(2, 0);

/// All clue drills, grouped by chapter from easiest to hardest.
#[must_use]
pub fn drills() -> Vec<Drill> {
    let mut all = early_board_drills();
    all.extend(later_board_drills());
    all.extend(compare_drills());
    all
}

fn board_drill(
    chapter: Chapter,
    clue: Clue,
    given: Option<(Tile, u8)>,
    out: &[(Tile, u8)],
    animals: [u8; 4],
    fruit: [u8; 4],
) -> Drill {
    Drill {
        chapter,
        clues: vec![clue],
        given,
        out: out.to_vec(),
        solution: vec![animals.to_vec(), fruit.to_vec()],
    }
}

fn early_board_drills() -> Vec<Drill> {
    let order = Clue::Directional {
        left: APPLE,
        right: DOG,
    };
    let same = Clue::Vertical(DOG, APPLE);
    let near = Clue::Near(DOG, APPLE);
    let (a, d) = (APPLE, DOG);
    vec![
        board_drill(
            Chapter::Directional,
            order,
            None,
            &[],
            [1, 2, 0, 3],
            [1, 0, 2, 3],
        ),
        board_drill(
            Chapter::Directional,
            order,
            None,
            &[(d, 3)],
            [1, 2, 0, 3],
            [1, 0, 2, 3],
        ),
        board_drill(
            Chapter::Directional,
            order,
            None,
            &[(a, 0), (a, 1)],
            [1, 2, 3, 0],
            [1, 2, 0, 3],
        ),
        board_drill(
            Chapter::Vertical,
            same,
            Some((d, 1)),
            &[],
            [1, 0, 2, 3],
            [1, 0, 2, 3],
        ),
        board_drill(
            Chapter::Vertical,
            same,
            None,
            &[(d, 0), (d, 3)],
            [1, 0, 2, 3],
            [1, 0, 2, 3],
        ),
        board_drill(
            Chapter::Vertical,
            same,
            None,
            &[(d, 0), (a, 2)],
            [1, 0, 2, 3],
            [1, 0, 2, 3],
        ),
        board_drill(
            Chapter::Near,
            near,
            Some((d, 1)),
            &[],
            [1, 0, 2, 3],
            [1, 2, 0, 3],
        ),
        board_drill(
            Chapter::Near,
            near,
            None,
            &[(a, 1)],
            [1, 0, 2, 3],
            [1, 2, 0, 3],
        ),
        board_drill(
            Chapter::Near,
            near,
            None,
            &[(d, 1), (d, 2)],
            [0, 1, 2, 3],
            [1, 0, 2, 3],
        ),
    ]
}

fn later_board_drills() -> Vec<Drill> {
    let between = Clue::Between {
        middle: DOG,
        a: APPLE,
        b: BANANA,
    };
    let either = Clue::Either {
        tile: DOG,
        first: APPLE,
        second: BANANA,
    };
    let (a, d, b) = (APPLE, DOG, BANANA);
    vec![
        board_drill(
            Chapter::Between,
            between,
            None,
            &[],
            [1, 0, 2, 3],
            [0, 2, 1, 3],
        ),
        board_drill(
            Chapter::Between,
            between,
            Some((a, 0)),
            &[],
            [1, 0, 2, 3],
            [0, 2, 1, 3],
        ),
        board_drill(
            Chapter::Between,
            between,
            None,
            &[(d, 0), (d, 3), (a, 0), (a, 2)],
            [1, 2, 0, 3],
            [2, 1, 3, 0],
        ),
        board_drill(
            Chapter::Either,
            either,
            None,
            &[(a, 0), (b, 0)],
            [1, 0, 2, 3],
            [2, 0, 3, 1],
        ),
        board_drill(
            Chapter::Either,
            either,
            Some((d, 1)),
            &[],
            [1, 0, 2, 3],
            [2, 0, 3, 1],
        ),
        board_drill(
            Chapter::Either,
            either,
            Some((d, 2)),
            &[(a, 2)],
            [1, 2, 0, 3],
            [0, 2, 1, 3],
        ),
    ]
}

fn compare_drills() -> Vec<Drill> {
    let either = Clue::Either {
        tile: DOG,
        first: APPLE,
        second: BANANA,
    };
    vec![
        // Compare 1: another clue directly contradicts one branch.
        Drill {
            chapter: Chapter::Either,
            clues: vec![
                either,
                Clue::Directional {
                    left: DOG,
                    right: APPLE,
                },
            ],
            given: None,
            out: vec![],
            solution: vec![vec![1, 0, 2, 3], vec![2, 1, 0, 3]],
        },
        // Compare 2: two other clues together contradict one branch.
        Drill {
            chapter: Chapter::Either,
            clues: vec![
                either,
                Clue::Vertical(BANANA, PIZZA),
                Clue::Directional {
                    left: PIZZA,
                    right: DOG,
                },
            ],
            given: None,
            out: vec![],
            solution: vec![vec![1, 2, 0, 3], vec![1, 2, 0, 3], vec![0, 1, 2, 3]],
        },
        // Compare 3: both branches still fit ("Can't tell yet").
        Drill {
            chapter: Chapter::Either,
            clues: vec![
                either,
                Clue::Directional {
                    left: PIZZA,
                    right: APPLE,
                },
            ],
            given: None,
            out: vec![],
            solution: vec![vec![1, 0, 2, 3], vec![2, 0, 3, 1], vec![0, 1, 2, 3]],
        },
    ]
}

/// Builds a playable [`Session`] for `drill`, applying its starting open clue
/// and pre-hidden candidates.
#[must_use]
pub fn start_drill(drill: &Drill) -> Option<Session> {
    let mut clues = drill.clues.clone();
    clues.extend(
        drill
            .given
            .map(|(tile, position)| Clue::Open { tile, position }),
    );
    let rows = u8::try_from(drill.solution.len()).ok()?;
    let puzzle = Puzzle::new(Board::new(rows, 4).ok()?, clues, &drill.solution).ok()?;
    let mut session = Session::from_puzzle(puzzle, Failure::WarningOnly);
    for &(tile, position) in &drill.out {
        let cell = CellId {
            category: tile.category,
            position,
        };
        session.apply(Action::Hide {
            cell,
            tile: tile.index,
        });
    }
    Some(session)
}

/// The right answer to a "Compare the clues" drill: the branch contradicted by
/// the other clues, or `None` when both branches still fit ("Can't tell yet").
#[must_use]
pub fn compare_answer(drill: &Drill) -> Option<Branch> {
    if !drill.is_compare() {
        return None;
    }
    let session = start_drill(drill)?;
    [Branch::First, Branch::Second]
        .into_iter()
        .filter_map(|branch| {
            let supposed = supposing(&drill.clues, 0, branch)?;
            let steps = refutation(session.play(), &supposed)?;
            Some((branch, steps))
        })
        .min_by_key(|&(_, steps)| steps)
        .map(|(branch, _)| branch)
}

#[cfg(test)]
mod tests {
    use super::{
        board_full, compare_answer, dead_end, drills, guided_puzzle, places, proof, reason,
        refutable, refutation, start_drill, still_fits_witness, supposing, targets, Chapter,
        DeadEnd, Target,
    };
    use crate::clue::{Branch, Clue};
    use crate::grid::{Board, Tile};
    use crate::play::{Action, CellContent, Failure, Status};
    use crate::session::Session;
    use crate::solver::count_solutions;

    fn active_clues(
        base: &[Clue],
        out: &[Option<Branch>],
        tried: Option<(usize, Branch)>,
    ) -> Vec<Clue> {
        base.iter()
            .enumerate()
            .map(|(i, &clue)| {
                if let Some((_, tb)) = tried.filter(|&(ti, _)| ti == i) {
                    if let Some((a, b)) = clue.branch_pair(tb) {
                        return Clue::Vertical(a, b);
                    }
                }
                out.get(i)
                    .copied()
                    .flatten()
                    .and_then(|b| clue.without(b))
                    .unwrap_or(clue)
            })
            .collect()
    }

    /// Simulates following the guided coach from start to finish, choosing
    /// `first_branch` when the coach asks the player to pick either branch of
    /// the Either clue. Asserts every single step follows strictly from the
    /// clues and the visible board.
    fn play_guided(first_branch: Branch) -> (usize, bool) {
        let puzzle = guided_puzzle().expect("valid guided puzzle");
        let base_clues: Vec<Clue> = puzzle.clues().to_vec();
        let mut session = Session::from_puzzle(puzzle, Failure::WarningOnly);
        let mut out: Vec<Option<Branch>> = vec![None; base_clues.len()];
        let mut tried: Option<(usize, Branch)> = None;
        let mut tried_once = false;
        let mut steps = 0usize;
        let mut seen_dead: Option<(usize, Branch)> = None;
        let mut next_branch_to_try: Option<Branch> = Some(first_branch);

        for _ in 0..200 {
            let view = session.view();
            if view.status == Status::Won {
                return (steps, tried_once);
            }
            assert_eq!(view.status, Status::InProgress);
            let clues = active_clues(&base_clues, &out, tried);

            if session.is_trying() {
                let (ci, br) = tried.expect("trying a branch");
                if dead_end(&view, &clues).is_some() {
                    assert!(session.discard_trial());
                    tried = None;
                    seen_dead = Some((ci, br));
                    continue;
                }
                if board_full(&view) {
                    let kept = session.keep_trial();
                    assert!(kept.iter().all(crate::session::StepOutcome::applied));
                    tried = None;
                    continue;
                }
                let next_clue = std::iter::once(ci)
                    .chain(0..clues.len())
                    .find(|&i| !targets(&view, &clues[i]).is_empty());
                if let Some(i) = next_clue {
                    let ts = targets(&view, &clues[i]);
                    let first = ts[0];
                    assert!(
                        reason(&clues[i], first.as_tile()).is_some(),
                        "every guided step has a reason"
                    );
                    let action = Action::Hide {
                        cell: first.cell,
                        tile: first.tile,
                    };
                    assert!(
                        proof(&view, &clues, action).is_some(),
                        "every step on a path follows from a visible clue"
                    );
                    let outcome = session.apply(action);
                    assert!(outcome.applied());
                    steps += 1;
                } else {
                    // Loose path: nothing broke and nothing more follows.
                    assert!(session.discard_trial());
                    tried = None;
                    next_branch_to_try = Some(match br {
                        Branch::First => Branch::Second,
                        Branch::Second => Branch::First,
                    });
                }
                continue;
            }

            if let Some((ci, br)) = seen_dead.take() {
                // Verify crossing out this branch is provably sound.
                let supposed = supposing(&clues, ci, br).expect("either clue");
                assert!(refutation(session.play(), &supposed).is_some());
                out[ci] = Some(br);
                continue;
            }

            if let Some(i) = (0..clues.len()).find(|&i| !targets(&view, &clues[i]).is_empty()) {
                let ts = targets(&view, &clues[i]);
                let first = ts[0];
                assert!(
                    reason(&clues[i], first.as_tile()).is_some(),
                    "every guided step has a reason"
                );
                let action = Action::Hide {
                    cell: first.cell,
                    tile: first.tile,
                };
                assert!(
                    proof(&view, &clues, action).is_some(),
                    "every guided step follows from a visible clue"
                );
                let outcome = session.apply(action);
                assert!(
                    outcome.applied(),
                    "guided step must be accepted without warning"
                );
                steps += 1;
                continue;
            }

            // No single clue helps: coach offers Try a path on the refutable Either clue.
            let (ci, _, _) = refutable(session.play(), &clues)
                .expect("stalled guided board must have a refutable Either clue");
            let pick = next_branch_to_try.take().unwrap_or(Branch::First);
            assert!(session.start_trial());
            tried = Some((ci, pick));
            tried_once = true;
        }
        panic!("guided puzzle did not finish within 200 steps");
    }

    #[test]
    fn guided_puzzle_is_unique_and_finishes_whichever_branch_is_tried_first() {
        let puzzle = guided_puzzle().expect("valid guided puzzle");
        assert_eq!(count_solutions(puzzle.board(), puzzle.clues(), 2), Ok(1));

        for branch in [Branch::First, Branch::Second] {
            let (steps, used_path) = play_guided(branch);
            assert!(steps > 5, "guided puzzle takes multiple deduced steps");
            assert!(
                used_path,
                "guided puzzle reaches a stall requiring Try a path (first branch {branch:?})"
            );
        }
    }

    #[test]
    fn guided_puzzle_introduces_directional_vertical_and_either_before_stalling() {
        let puzzle = guided_puzzle().expect("valid guided puzzle");
        let clues: Vec<Clue> = puzzle.clues().to_vec();
        let mut session = Session::from_puzzle(puzzle, Failure::WarningOnly);
        let mut kinds_seen = Vec::new();
        loop {
            let view = session.view();
            let Some(i) = (0..clues.len()).find(|&i| !targets(&view, &clues[i]).is_empty()) else {
                break;
            };
            let kind = match clues[i] {
                Clue::Directional { .. } => "directional",
                Clue::Vertical(..) => "vertical",
                Clue::Either { .. } => "either",
                _ => "other",
            };
            if !kinds_seen.contains(&kind) {
                kinds_seen.push(kind);
            }
            for target in targets(&view, &clues[i]) {
                let step = session.apply(Action::Hide {
                    cell: target.cell,
                    tile: target.tile,
                });
                assert!(step.applied());
            }
        }
        assert_eq!(kinds_seen, vec!["directional", "vertical", "either"]);
        assert_eq!(session.status(), Status::InProgress);
        assert!(refutable(session.play(), &clues).is_some());
    }

    #[test]
    fn every_board_drill_has_sound_targets_reasons_and_still_fits_witnesses() {
        let all = drills();
        for chapter in Chapter::ALL {
            let board_rounds: Vec<_> = all
                .iter()
                .filter(|d| d.chapter == chapter && !d.is_compare())
                .collect();
            assert_eq!(
                board_rounds.len(),
                3,
                "{chapter:?} must have 3 board rounds"
            );
            for (idx, drill) in board_rounds.into_iter().enumerate() {
                let mut session = start_drill(drill).expect("valid drill");
                let clue = drill.clues[0];
                let initial = targets(&session.view(), &clue);
                assert!(
                    !initial.is_empty(),
                    "{chapter:?} round {idx} must rule something out"
                );
                // Every non-target open candidate mentioned by the clue has a witness.
                let view0 = session.view();
                for row in &view0.cells {
                    for cell in row {
                        let CellContent::Open(open) = &cell.content else {
                            continue;
                        };
                        for &t in open {
                            let target = Target {
                                cell: cell.cell,
                                tile: t,
                            };
                            if !initial.contains(&target) {
                                let tile = target.as_tile();
                                if clue.tiles().contains(&tile) {
                                    assert!(
                                        still_fits_witness(&view0, &clue, tile, cell.cell.position)
                                            .is_some(),
                                        "{chapter:?} round {idx}: non-target {tile:?} at {} needs witness",
                                        cell.cell.position
                                    );
                                }
                            }
                        }
                    }
                }
                // Exhausting targets one by one succeeds with zero warnings and every target has a Reason.
                for _ in 0..40 {
                    let view = session.view();
                    let found = targets(&view, &clue);
                    let Some(&target) = found.first() else {
                        break;
                    };
                    assert!(reason(&clue, target.as_tile()).is_some());
                    let action = Action::Hide {
                        cell: target.cell,
                        tile: target.tile,
                    };
                    assert!(proof(&view, &[clue], action).is_some());
                    let step = session.apply(action);
                    assert!(
                        step.applied(),
                        "{chapter:?} round {idx}: target {target:?} contradicted drill solution"
                    );
                }
                assert!(
                    targets(&session.view(), &clue).is_empty(),
                    "{chapter:?} round {idx} did not finish"
                );
            }
        }
    }

    #[test]
    fn compare_drills_have_verified_answers_and_exactly_one_cant_tell_yet() {
        let compare: Vec<_> = drills()
            .into_iter()
            .filter(super::Drill::is_compare)
            .collect();
        assert_eq!(compare.len(), 3, "Either has 3 Compare the clues rounds");
        assert!(compare.iter().all(|d| d.chapter == Chapter::Either));

        let answers: Vec<Option<Branch>> = compare.iter().map(compare_answer).collect();
        assert_eq!(
            answers.iter().filter(|a| a.is_none()).count(),
            1,
            "Can't tell yet must be right in exactly one comparing round"
        );
        assert_eq!(
            answers,
            vec![Some(Branch::First), Some(Branch::Second), None]
        );

        // Verify with the exact solver which branches are actually satisfiable!
        for (idx, (drill, answer)) in compare.iter().zip(answers).enumerate() {
            let rows = u8::try_from(drill.solution.len()).expect("small");
            let board = Board::new(rows, 4).expect("board");
            let first_clues = supposing(&drill.clues, 0, Branch::First).expect("first");
            let second_clues = supposing(&drill.clues, 0, Branch::Second).expect("second");
            let first_sat = count_solutions(board, &first_clues, 1).expect("solve") > 0;
            let second_sat = count_solutions(board, &second_clues, 1).expect("solve") > 0;
            match answer {
                Some(Branch::First) => {
                    assert!(!first_sat, "compare {idx}: First should be unsatisfiable");
                    assert!(second_sat, "compare {idx}: Second should be satisfiable");
                }
                Some(Branch::Second) => {
                    assert!(first_sat, "compare {idx}: First should be satisfiable");
                    assert!(!second_sat, "compare {idx}: Second should be unsatisfiable");
                    // Round 2 requires BOTH other clues together, not either alone.
                    let only_second_clue =
                        supposing(&[drill.clues[0], drill.clues[1]], 0, Branch::Second)
                            .expect("subset 1");
                    let only_third_clue =
                        supposing(&[drill.clues[0], drill.clues[2]], 0, Branch::Second)
                            .expect("subset 2");
                    assert!(count_solutions(board, &only_second_clue, 1).expect("solve") > 0);
                    assert!(count_solutions(board, &only_third_clue, 1).expect("solve") > 0);
                }
                None => {
                    assert!(first_sat, "compare {idx}: First should still fit");
                    assert!(second_sat, "compare {idx}: Second should still fit");
                }
            }
        }
    }

    #[test]
    fn dead_end_reports_homeless_tile_and_broken_clue() {
        let tile1 = Tile {
            category: 0,
            index: 1,
        };
        // Hide tile 1 from pos 0 and 1, then choose other tiles at pos 2 and 3 -> tile 1 has no cell left.
        let mut session =
            Session::from_puzzle(guided_puzzle().expect("valid"), Failure::WarningOnly);
        assert!(session.start_trial());
        session.apply(Action::Hide {
            cell: crate::play::CellId {
                category: 0,
                position: 0,
            },
            tile: 1,
        });
        session.apply(Action::Hide {
            cell: crate::play::CellId {
                category: 0,
                position: 1,
            },
            tile: 1,
        });
        session.apply(Action::Choose {
            cell: crate::play::CellId {
                category: 0,
                position: 2,
            },
            tile: 2,
        });
        session.apply(Action::Choose {
            cell: crate::play::CellId {
                category: 0,
                position: 3,
            },
            tile: 3,
        });
        let view = session.view();
        assert!(places(&view, tile1).is_empty());
        let clues: Vec<Clue> = view.clues.iter().map(|c| c.clue).collect();
        assert_eq!(dead_end(&view, &clues), Some(DeadEnd::NoPlace(tile1)));
    }
}
