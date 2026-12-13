//! What each help topic is about, and a worked example for it.
//!
//! The data is pure: a topic's example is a clue (for the clue kinds) and an
//! arrangement of tiles that makes it true, which the tests check against the
//! real clue semantics so a worked example can never be wrong.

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
    /// A Between clue.
    Between,
    /// An Open (given) clue.
    Open,
    /// The failure settings.
    Failure,
}

/// Every topic, in the order the help page shows them.
pub const ALL: [Topic; 8] = [
    Topic::Goal,
    Topic::Board,
    Topic::Near,
    Topic::Directional,
    Topic::Vertical,
    Topic::Between,
    Topic::Open,
    Topic::Failure,
];

/// Tips that appear once, until dismissed.
pub const NOTE_BOARD: &str = "first-board";
/// The tip shown after the first warning.
pub const NOTE_WARNING: &str = "first-warning";

/// Rows used by the worked examples: animals, fruit, food.
const DOG: Tile = Tile {
    category: 0,
    index: 0,
};
const CAT: Tile = Tile {
    category: 0,
    index: 1,
};
const APPLE: Tile = Tile {
    category: 1,
    index: 0,
};
const PIZZA: Tile = Tile {
    category: 2,
    index: 0,
};

/// Width of the example strip, in positions.
pub const STRIP_POSITIONS: u8 = 4;
/// Height of the example strip, in rows.
pub const STRIP_ROWS: u8 = 3;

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
            Self::Between => "between",
            Self::Open => "open",
            Self::Failure => "failure",
        }
    }

    /// The clue this topic's example illustrates, if it is a clue kind.
    #[must_use]
    pub const fn clue(self) -> Option<Clue> {
        match self {
            Self::Near => Some(Clue::Near(DOG, CAT)),
            Self::Directional => Some(Clue::Directional {
                left: DOG,
                right: CAT,
            }),
            Self::Vertical => Some(Clue::Vertical(DOG, APPLE)),
            Self::Between => Some(Clue::Between {
                middle: DOG,
                a: APPLE,
                b: PIZZA,
            }),
            Self::Open => Some(Clue::Open {
                tile: DOG,
                position: 2,
            }),
            Self::Goal | Self::Board | Self::Failure => None,
        }
    }

    /// Tiles placed in the example strip, with their positions (counted from
    /// zero). For a clue topic the placement makes the clue true.
    #[must_use]
    pub fn arrangement(self) -> Vec<(Tile, u8)> {
        match self {
            Self::Near => vec![(DOG, 1), (CAT, 2)],
            Self::Directional => vec![(DOG, 0), (CAT, 3)],
            Self::Vertical => vec![(DOG, 1), (APPLE, 1)],
            Self::Between => vec![(APPLE, 1), (DOG, 2), (PIZZA, 3)],
            Self::Open => vec![(DOG, 2)],
            Self::Board => vec![(DOG, 1)],
            Self::Goal => vec![(DOG, 0), (CAT, 2), (APPLE, 1), (PIZZA, 3)],
            Self::Failure => Vec::new(),
        }
    }

    /// The message ids for the title and the one-sentence explanation.
    #[must_use]
    pub fn messages(self) -> (String, String) {
        (
            format!("teach-{}-title", self.id()),
            format!("teach-{}-text", self.id()),
        )
    }

    /// The message id of a worked example that is plain text, for topics that
    /// have no clue to build one from.
    #[must_use]
    pub fn example_message(self) -> Option<String> {
        match self {
            Self::Goal | Self::Board | Self::Failure => {
                Some(format!("teach-{}-example", self.id()))
            }
            _ => None,
        }
    }
}

/// True while a tip has not been dismissed.
#[must_use]
pub fn tip_visible(dismissed: &[String], id: &str) -> bool {
    !dismissed.iter().any(|d| d == id)
}

#[cfg(test)]
mod tests {
    use super::{tip_visible, ALL, STRIP_POSITIONS, STRIP_ROWS};

    #[test]
    fn every_clue_example_is_true_for_its_arrangement() {
        for topic in ALL {
            let Some(clue) = topic.clue() else { continue };
            let arrangement = topic.arrangement();
            let place = |t| arrangement.iter().find(|(x, _)| *x == t).map(|&(_, p)| p);
            assert_eq!(clue.eval(place), Some(true), "{topic:?}");
        }
    }

    #[test]
    fn arrangements_fit_the_strip_and_never_double_up_a_cell() {
        for topic in ALL {
            let arrangement = topic.arrangement();
            for (tile, position) in &arrangement {
                assert!(tile.category < STRIP_ROWS && *position < STRIP_POSITIONS);
            }
            for (i, (a, pa)) in arrangement.iter().enumerate() {
                for (b, pb) in arrangement.iter().skip(i + 1) {
                    assert!(
                        a.category != b.category || pa != pb,
                        "{topic:?} reuses a cell"
                    );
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
    fn every_topic_has_its_messages_in_every_language() {
        use zebra_core::language::Language;
        use zebra_text::Text;
        for language in Language::ALL {
            let text = Text::new(language).expect("text");
            for topic in ALL {
                let (title, sentence) = topic.messages();
                assert!(text.has_message(&title), "{language:?} {title}");
                assert!(text.has_message(&sentence), "{language:?} {sentence}");
                if let Some(example) = topic.example_message() {
                    assert!(text.has_message(&example), "{language:?} {example}");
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
