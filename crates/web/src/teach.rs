//! What each help topic is about, and a worked example for it.
//!
//! The data is pure: a topic's example is a clue (for the clue kinds) and a few
//! small pictures, each marked as fitting or breaking it. The tests check every
//! mark against the real clue semantics so a worked example can never be wrong.

use zebra_core::clue::Clue;
use zebra_core::grid::Tile;

/// Something the page can explain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// What the game is.
    Goal,
    /// Choosing and hiding tiles.
    Board,
    /// A Near clue.
    Near,
    /// A Directional clue.
    Directional,
    /// A Vertical clue.
    Vertical,
    /// An Either clue.
    Either,
    /// A Between clue.
    Between,
    /// An Open (given) clue.
    Open,
    /// The failure settings.
    Failure,
    /// Testing a tentative branch with Try a path.
    TryPath,
}

/// Every topic, in the order the help page shows them.
pub const ALL: [Topic; 10] = [
    Topic::Goal,
    Topic::Board,
    Topic::Near,
    Topic::Directional,
    Topic::Vertical,
    Topic::Either,
    Topic::Between,
    Topic::Open,
    Topic::Failure,
    Topic::TryPath,
];

/// Tips that appear once, until dismissed.
pub const NOTE_BOARD: &str = "first-board";
/// The tip shown after the first warning.
pub const NOTE_WARNING: &str = "first-warning";
/// The "New here?" tutorial offer on the new-puzzle form.
pub const NOTE_TUTORIAL: &str = "tutorial-offer";

/// Rows used by the worked examples: animals, fruit, food. Each example takes
/// its tiles from different rows, because a clue may join any categories.
const fn tile(category: u8, index: u8) -> Tile {
    Tile { category, index }
}
const DOG: Tile = tile(0, 0);
const APPLE: Tile = tile(1, 0);
const BANANA: Tile = tile(1, 1);
const PIZZA: Tile = tile(2, 0);

/// The solved board of the goal example: for each category, the tile index at
/// each position.
const SOLVED: [[u8; STRIP_POSITIONS as usize]; STRIP_ROWS as usize] =
    [[0, 2, 1, 3], [3, 0, 2, 1], [1, 3, 0, 2]];

/// Width of the example strip, in positions.
pub const STRIP_POSITIONS: u8 = 4;
/// Height of the example strip, in rows.
pub const STRIP_ROWS: u8 = 3;

/// What a worked picture shows about its clue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caption {
    /// A plain arrangement that makes the clue true.
    Fits,
    /// Still true with the tiles the other way round.
    Swapped,
    /// Still true with a gap between the tiles.
    Apart,
    /// Still true at another position.
    Elsewhere,
    /// False: the tiles are not neighbours.
    Gap,
    /// False: the tiles are the wrong way round.
    Reversed,
    /// False: the tiles are in different positions.
    Split,
}

impl Caption {
    /// Whether the clue is true in a picture with this caption.
    #[must_use]
    pub const fn holds(self) -> bool {
        match self {
            Self::Fits | Self::Swapped | Self::Apart | Self::Elsewhere => true,
            Self::Gap | Self::Reversed | Self::Split => false,
        }
    }

    /// The message id of the caption.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Fits => "teach-scene-fits",
            Self::Swapped => "teach-scene-swapped",
            Self::Apart => "teach-scene-apart",
            Self::Elsewhere => "teach-scene-elsewhere",
            Self::Gap => "teach-scene-gap",
            Self::Reversed => "teach-scene-reversed",
            Self::Split => "teach-scene-split",
        }
    }
}

/// One worked picture: tiles at positions counted from zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    /// The tiles placed, with their positions.
    pub tiles: Vec<(Tile, u8)>,
    /// What the picture shows, for the pictures of a clue with several.
    pub caption: Option<Caption>,
}

impl Scene {
    fn plain(tiles: &[(Tile, u8)]) -> Self {
        Self {
            tiles: tiles.to_vec(),
            caption: None,
        }
    }

    fn of(caption: Caption, tiles: &[(Tile, u8)]) -> Self {
        Self {
            tiles: tiles.to_vec(),
            caption: Some(caption),
        }
    }
}

/// Whether the order a clue's tiles are drawn in says anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// The outer tiles may be either way round.
    Either,
    /// The tiles are in the order drawn.
    Fixed,
}

impl Order {
    /// The `data-order` value the styles key on.
    #[must_use]
    pub const fn attr(self) -> &'static str {
        match self {
            Self::Either => "either",
            Self::Fixed => "fixed",
        }
    }

    /// The message id of the note.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Either => "teach-order-either",
            Self::Fixed => "teach-order-fixed",
        }
    }
}

impl Topic {
    /// A stable name, used in element ids.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Goal => "goal",
            Self::Board => "board",
            Self::Near => "near",
            Self::Directional => "directional",
            Self::Vertical => "vertical",
            Self::Either => "either",
            Self::Between => "between",
            Self::Open => "open",
            Self::Failure => "failure",
            Self::TryPath => "try-path",
        }
    }

    /// The clue this topic's example illustrates, if it is a clue kind.
    #[must_use]
    pub const fn clue(self) -> Option<Clue> {
        match self {
            Self::Near => Some(Clue::Near(DOG, PIZZA)),
            Self::Directional => Some(Clue::Directional {
                left: APPLE,
                right: DOG,
            }),
            Self::Vertical => Some(Clue::Vertical(DOG, APPLE)),
            Self::Either => Some(Clue::Either {
                tile: DOG,
                first: APPLE,
                second: BANANA,
            }),
            Self::Between => Some(Clue::Between {
                middle: DOG,
                a: APPLE,
                b: PIZZA,
            }),
            Self::Open => Some(Clue::Open {
                tile: DOG,
                position: 2,
            }),
            Self::Goal | Self::Board | Self::Failure | Self::TryPath => None,
        }
    }

    /// Whether the clue fixes the order of its tiles, for the clue kinds that
    /// put tiles in a line.
    #[must_use]
    pub const fn order(self) -> Option<Order> {
        match self {
            Self::Near | Self::Either | Self::Between => Some(Order::Either),
            Self::Directional => Some(Order::Fixed),
            Self::Goal
            | Self::Board
            | Self::Vertical
            | Self::Open
            | Self::Failure
            | Self::TryPath => None,
        }
    }

    /// The worked pictures, in the order they are shown. The first picture of
    /// a clue topic makes the clue true; each caption says whether its own does.
    #[must_use]
    pub fn scenes(self) -> Vec<Scene> {
        match self {
            Self::Near => vec![
                Scene::of(Caption::Fits, &[(DOG, 1), (PIZZA, 2)]),
                Scene::of(Caption::Swapped, &[(PIZZA, 1), (DOG, 2)]),
                Scene::of(Caption::Gap, &[(DOG, 0), (PIZZA, 2)]),
            ],
            Self::Directional => vec![
                Scene::of(Caption::Fits, &[(APPLE, 1), (DOG, 2)]),
                Scene::of(Caption::Apart, &[(APPLE, 0), (DOG, 3)]),
                Scene::of(Caption::Reversed, &[(DOG, 1), (APPLE, 2)]),
            ],
            Self::Vertical => vec![
                Scene::of(Caption::Fits, &[(DOG, 1), (APPLE, 1)]),
                Scene::of(Caption::Elsewhere, &[(DOG, 3), (APPLE, 3)]),
                Scene::of(Caption::Split, &[(DOG, 1), (APPLE, 2)]),
            ],
            Self::Either => vec![
                Scene::of(Caption::Fits, &[(DOG, 1), (APPLE, 1), (BANANA, 3)]),
                Scene::of(Caption::Swapped, &[(DOG, 1), (BANANA, 1), (APPLE, 3)]),
                Scene::of(Caption::Split, &[(DOG, 1), (APPLE, 0), (BANANA, 3)]),
            ],
            Self::Between => vec![
                Scene::of(Caption::Fits, &[(APPLE, 1), (DOG, 2), (PIZZA, 3)]),
                Scene::of(Caption::Swapped, &[(PIZZA, 1), (DOG, 2), (APPLE, 3)]),
                Scene::of(Caption::Gap, &[(APPLE, 0), (DOG, 2), (PIZZA, 3)]),
            ],
            Self::Open => vec![Scene::plain(&[(DOG, 2)])],
            Self::Board => vec![Scene::plain(&[(DOG, 1)])],
            Self::Goal => {
                let solved: Vec<(Tile, u8)> = (0..STRIP_ROWS)
                    .zip(SOLVED)
                    .flat_map(|(category, row)| {
                        (0..STRIP_POSITIONS)
                            .zip(row)
                            .map(move |(position, index)| (tile(category, index), position))
                    })
                    .collect();
                vec![Scene::plain(&solved)]
            }
            Self::Failure | Self::TryPath => Vec::new(),
        }
    }

    /// The message ids for the title and the one-sentence explanation.
    #[must_use]
    pub const fn messages(self) -> (&'static str, &'static str) {
        match self {
            Self::Goal => ("teach-goal-title", "teach-goal-text"),
            Self::Board => ("teach-board-title", "teach-board-text"),
            Self::Near => ("teach-near-title", "teach-near-text"),
            Self::Directional => ("teach-directional-title", "teach-directional-text"),
            Self::Vertical => ("teach-vertical-title", "teach-vertical-text"),
            Self::Either => ("teach-either-title", "teach-either-text"),
            Self::Between => ("teach-between-title", "teach-between-text"),
            Self::Open => ("teach-open-title", "teach-open-text"),
            Self::Failure => ("teach-failure-title", "teach-failure-text"),
            Self::TryPath => ("teach-trial-title", "teach-trial-text"),
        }
    }

    /// The message id of a worked example that is plain text, for topics that
    /// have no clue to build one from.
    #[must_use]
    pub const fn example_message(self) -> Option<&'static str> {
        match self {
            Self::Goal => Some("teach-goal-example"),
            Self::Board => Some("teach-board-example"),
            Self::Failure => Some("teach-failure-example"),
            Self::TryPath => Some("teach-trial-example"),
            _ => None,
        }
    }
}

/// True while a tip has not been dismissed.
#[must_use]
pub fn tip_visible(dismissed: &[String], id: &str) -> bool {
    !dismissed.iter().any(|d| d == id)
}

/// Records `id` in `dismissed` if it is not already present.
pub fn dismiss_tip(dismissed: &mut Vec<String>, id: &str) {
    if !dismissed.iter().any(|d| d == id) {
        dismissed.push(id.to_string());
    }
}

/// True when the "New here?" offer should be shown on the new-puzzle form:
/// not yet dismissed, no saved stats, and no puzzle currently in progress.
#[must_use]
pub fn show_tutorial_offer(data: &zebra_data::PlayerData, has_progress: bool) -> bool {
    tip_visible(&data.tips.dismissed, NOTE_TUTORIAL) && !data.has_saved_stats() && !has_progress
}

#[cfg(test)]
mod tests {
    use super::{tip_visible, Caption, Order, Topic, ALL, SOLVED, STRIP_POSITIONS, STRIP_ROWS};
    use zebra_core::grid::Tile;

    fn position_of(tiles: &[(Tile, u8)], tile: Tile) -> Option<u8> {
        tiles.iter().find(|(t, _)| *t == tile).map(|&(_, p)| p)
    }

    #[test]
    fn every_clue_picture_is_marked_as_the_clue_judges_it() {
        for topic in ALL {
            let Some(clue) = topic.clue() else { continue };
            let scenes = topic.scenes();
            assert!(!scenes.is_empty(), "{topic:?} has no picture");
            for (i, scene) in scenes.iter().enumerate() {
                let holds = scene.caption.is_none_or(Caption::holds);
                assert_eq!(
                    clue.eval(|t| position_of(&scene.tiles, t)),
                    Some(holds),
                    "{topic:?} picture {i}"
                );
                assert!(i > 0 || holds, "{topic:?} starts with a broken picture");
            }
        }
    }

    #[test]
    fn clue_pictures_respect_each_clue_kinds_category_rules() {
        for topic in ALL.into_iter().filter(|t| t.clue().is_some()) {
            for scene in topic.scenes() {
                if topic == Topic::Either {
                    // Either pairs a subject tile with two distinct tiles of another category.
                    let cats: Vec<u8> = scene.tiles.iter().map(|(t, _)| t.category).collect();
                    assert_eq!(cats.len(), 3, "Either scene has 3 tiles");
                    assert_ne!(cats[0], cats[1]);
                    assert_eq!(cats[1], cats[2]);
                    continue;
                }
                for (i, (a, _)) in scene.tiles.iter().enumerate() {
                    for (b, _) in &scene.tiles[i + 1..] {
                        assert_ne!(a.category, b.category, "{topic:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn either_order_means_mirroring_a_fitting_picture_still_fits() {
        for topic in ALL {
            let (Some(clue), Some(order)) = (topic.clue(), topic.order()) else {
                continue;
            };
            let first = &topic.scenes()[0];
            let mirrored =
                clue.eval(|t| position_of(&first.tiles, t).map(|p| STRIP_POSITIONS - 1 - p));
            assert_eq!(mirrored, Some(order == Order::Either), "{topic:?}");
        }
        for topic in [Topic::Near, Topic::Either, Topic::Between] {
            assert!(
                topic
                    .scenes()
                    .iter()
                    .any(|s| s.caption == Some(Caption::Swapped)),
                "{topic:?} shows the other order"
            );
        }
    }

    #[test]
    fn the_goal_picture_has_every_tile_once_in_each_category() {
        for row in SOLVED {
            let mut sorted = row;
            sorted.sort_unstable();
            assert!(sorted.into_iter().eq(0..STRIP_POSITIONS));
        }
    }

    #[test]
    fn pictures_fit_the_strip_and_never_double_up_a_cell() {
        for topic in ALL {
            for scene in topic.scenes() {
                for (i, (a, pa)) in scene.tiles.iter().enumerate() {
                    assert!(a.category < STRIP_ROWS && *pa < STRIP_POSITIONS);
                    for (b, pb) in &scene.tiles[i + 1..] {
                        assert!(
                            a.category != b.category || pa != pb,
                            "{topic:?} reuses a cell"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn topics_have_distinct_ids_and_one_kind_of_example() {
        for (i, a) in ALL.iter().enumerate() {
            for b in &ALL[i + 1..] {
                assert_ne!(a.id(), b.id());
            }
            assert!(a.clue().is_some() != a.example_message().is_some());
        }
    }

    #[test]
    fn dismissed_tips_stay_hidden() {
        let dismissed = vec!["first-board".to_string()];
        assert!(!tip_visible(&dismissed, "first-board"));
        assert!(tip_visible(&dismissed, "first-warning"));
    }

    #[test]
    fn tutorial_offer_visibility_follows_all_rules() {
        use super::{dismiss_tip, show_tutorial_offer, NOTE_TUTORIAL};
        use zebra_core::play::Failure;
        use zebra_data::{record, GameResult, PlayerData};

        // Fresh player sees the offer.
        let mut fresh = PlayerData::default();
        assert!(show_tutorial_offer(&fresh, false));

        // Stats off with nothing in progress still sees it once.
        fresh.stats.enabled = false;
        assert!(show_tutorial_offer(&fresh, false));

        // A puzzle in progress hides it.
        assert!(!show_tutorial_offer(&fresh, true));

        // Dismissing it (closing with X, opening guided puzzle, or finishing a puzzle) hides it.
        dismiss_tip(&mut fresh.tips.dismissed, NOTE_TUTORIAL);
        assert!(!show_tutorial_offer(&fresh, false));

        // Existing player with saved stats never sees it, even without NOTE_TUTORIAL dismissed.
        let with_stats = record(
            &PlayerData::default(),
            3,
            4,
            Failure::WarningOnly,
            GameResult::Win { unaided: true },
        )
        .expect("record");
        assert!(!show_tutorial_offer(&with_stats, false));
    }

    #[test]
    fn every_topic_has_its_messages_in_every_language() {
        use crate::clues::Mark;
        use zebra_core::language::Language;
        use zebra_text::Text;
        for language in Language::ALL {
            let text = Text::new(language).expect("text");
            for topic in ALL {
                let (title, sentence) = topic.messages();
                assert!(text.has_message(title), "{language:?} {title}");
                assert!(text.has_message(sentence), "{language:?} {sentence}");
                for scene in topic.scenes() {
                    if let Some(caption) = scene.caption {
                        assert!(
                            text.has_message(caption.message()),
                            "{language:?} {caption:?}"
                        );
                    }
                }
                if let Some(order) = topic.order() {
                    assert!(text.has_message(order.message()), "{language:?} {order:?}");
                }
                if let Some(example) = topic.example_message() {
                    assert!(text.has_message(example), "{language:?} {example}");
                }
            }
            // Every message that has a turned wording has it in both languages.
            for id in [
                "clue-directional",
                "clue-kind-directional",
                "teach-directional-title",
                "teach-directional-text",
                "teach-vertical-text",
            ] {
                assert!(
                    text.has_message(&format!("{id}-turned")),
                    "{language:?} {id}"
                );
            }
            // The policy test sees only ids written out in a call, not those a mark returns.
            for mark in [
                Mark::Solid,
                Mark::Double,
                Mark::Corners,
                Mark::Before,
                Mark::After,
            ] {
                let sided = matches!(mark, Mark::Before | Mark::After);
                for id in [mark.candidate_message(), mark.cell_message()] {
                    assert!(text.has_message(id), "{language:?} {id}");
                    assert_eq!(
                        text.has_message(&format!("{id}-turned")),
                        sided,
                        "{language:?} {id}"
                    );
                }
            }
            for id in [
                "help-label",
                "help-position-line",
                "help-for-example",
                "note-first-board",
                "note-first-warning",
            ] {
                assert!(text.has_message(id), "{language:?} {id}");
            }
        }
    }
}
