//! Deciding what the setup form means: the open clue cap, the preset
//! shortcuts, and turning the form into an address or a readable error.

use zebra_core::generate::{generate, GenerateError};
use zebra_core::grid::{BoardError, MAX_POSITIONS};
use zebra_core::params::{
    recommended_open_cap, Params, ParamsError, GENERATOR_VERSION, MIN_CATEGORIES, MIN_POSITIONS,
};
use zebra_core::play::Failure;
use zebra_core::puzzle::Puzzle;
use zebra_core::tiles::{builtin_sets, draw_families_for_board, DrawError, Family};
use zebra_text::Arg;

use crate::config::{seed_hex, Config};

/// Why the form could not start a puzzle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupError {
    /// A field was not a whole number.
    NotANumber,
    /// The core refused the settings.
    Params(ParamsError),
    /// No puzzle came out of the generator.
    Generate(GenerateError),
    /// Too few tile families are enabled for this many rows.
    Tiles(DrawError),
}

/// The number in a size field one step up or down, kept within `min..=max`.
/// Anything that is not a number steps from `min`.
#[must_use]
pub fn stepped(text: &str, up: bool, min: u8, max: u8) -> u8 {
    text.trim().parse::<u8>().map_or(min, |n| {
        let next = if up {
            n.saturating_add(1)
        } else {
            n.saturating_sub(1)
        };
        next.clamp(min, max)
    })
}

/// The most given positions offered for a board. See
/// [`recommended_open_cap`].
#[must_use]
pub fn open_cap(categories: u8, positions: u8) -> u8 {
    recommended_open_cap(categories, positions)
}

/// A one-tap board size preset offered on the setup screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizePreset {
    /// Number of categories.
    pub categories: u8,
    /// Number of positions.
    pub positions: u8,
    /// Fluent message id for the preset button label.
    pub label: &'static str,
}

/// One-tap board sizes on the setup form: small, classic, and large.
pub const SIZE_PRESETS: [SizePreset; 3] = [
    SizePreset {
        categories: 3,
        positions: 4,
        label: "setup-size-small",
    },
    SizePreset {
        categories: 4,
        positions: 5,
        label: "setup-size-classic",
    },
    SizePreset {
        categories: 6,
        positions: 6,
        label: "setup-size-large",
    },
];

/// The given positions the form offers until the player picks a number.
#[must_use]
pub fn suggested_open(categories: u8, positions: u8) -> u8 {
    open_cap(categories, positions) / 2
}

/// Shortcut values for the given-positions field: many, some, none. They only
/// fill the field in; a puzzle never records or shows which one was used.
#[must_use]
pub fn presets(categories: u8, positions: u8) -> [u8; 3] {
    let cap = open_cap(categories, positions);
    [cap, suggested_open(categories, positions), 0]
}

impl SetupError {
    /// The message id and its arguments.
    #[must_use]
    pub fn message(
        &self,
        categories: u8,
        positions: u8,
    ) -> (&'static str, Vec<(&'static str, Arg<'static>)>) {
        let min = |n: u8| vec![("min", Arg::from(n))];
        match self {
            Self::NotANumber => ("setup-error-number", vec![]),
            Self::Params(
                ParamsError::TooFewCategories | ParamsError::Board(BoardError::NoCategories),
            ) => ("setup-error-too-few-categories", min(MIN_CATEGORIES)),
            Self::Params(
                ParamsError::TooFewPositions | ParamsError::Board(BoardError::NoPositions),
            ) => ("setup-error-too-few-positions", min(MIN_POSITIONS)),
            Self::Params(ParamsError::Board(_)) => (
                "setup-error-too-large",
                vec![
                    ("categories", Arg::from(u8::MAX)),
                    ("positions", Arg::from(MAX_POSITIONS)),
                ],
            ),
            Self::Params(ParamsError::TooManyOpenClues) => (
                "setup-error-too-many-open",
                vec![("max", Arg::from(open_cap(categories, positions)))],
            ),
            Self::Generate(GenerateError::NoPuzzleFound) => ("setup-error-no-puzzle", vec![]),
            Self::Tiles(DrawError::NotEnoughFamilies { needed, available }) => (
                "setup-error-tiles",
                vec![
                    ("needed", Arg::from(*needed)),
                    ("available", Arg::from(*available)),
                ],
            ),
            Self::Params(_) | Self::Generate(GenerateError::Unverified(_)) => {
                ("setup-error-internal", vec![])
            }
        }
    }
}

fn number(text: &str) -> Result<u8, SetupError> {
    text.trim().parse().map_err(|_| SetupError::NotANumber)
}

/// A validated, generated puzzle ready to play, together with the query string
/// that reproduces it.
#[derive(Clone, Debug)]
pub struct Planned {
    /// The query string (`?v=...&c=...&p=...&o=...&failure=...&seed=...`).
    pub query: String,
    /// The parsed configuration.
    pub config: Config,
    /// The generated puzzle.
    pub puzzle: Puzzle,
    /// The tile families drawn for each category.
    pub families: Vec<Family>,
}

/// Deterministic key derived from the seed for drawing tile families.
#[must_use]
pub(crate) fn family_key(seed: &[u8; 32]) -> u64 {
    seed.iter()
        .take(8)
        .fold(0u64, |acc, &b| (acc << 8) | u64::from(b))
}

/// Parses and validates the raw size and open-clue inputs before starting
/// puzzle generation.
///
/// # Errors
/// Returns [`SetupError::NotANumber`] or [`SetupError::Params`] for invalid
/// form values.
pub fn validate_inputs(
    categories: &str,
    positions: &str,
    open: &str,
    seed: [u8; 32],
) -> Result<Params, SetupError> {
    let (c, p, o) = (number(categories)?, number(positions)?, number(open)?);
    Params::new(c, p, o, seed).map_err(SetupError::Params)
}

/// Validates the form, draws tile families, generates the puzzle once, and
/// returns everything needed to start playing without regenerating on reload.
///
/// # Errors
/// Returns a [`SetupError`] for a field that is not a number, settings the
/// core refuses, too few enabled tile sets, or settings for which no puzzle
/// exists.
pub fn build(
    categories: &str,
    positions: &str,
    open: &str,
    failure: Failure,
    enabled: &[String],
    seed: [u8; 32],
) -> Result<Planned, SetupError> {
    let params = validate_inputs(categories, positions, open, seed)?;
    let (c, p, o) = (
        params.board().categories(),
        params.board().positions(),
        params.open_clues(),
    );
    let ids: Vec<&str> = enabled.iter().map(String::as_str).collect();
    let families = draw_families_for_board(builtin_sets(), &ids, c, p, family_key(&seed))
        .map_err(SetupError::Tiles)?
        .into_iter()
        .map(|f| f.family.clone())
        .collect();
    let puzzle = crate::perf::measure_scope("zebra:generate", || generate(&params))
        .map_err(SetupError::Generate)?;
    let query = format!(
        "?v={GENERATOR_VERSION}&c={c}&p={p}&o={o}&failure={}&seed={}",
        failure.token(),
        seed_hex(&seed)
    );
    let config = Config {
        version: GENERATOR_VERSION,
        categories: c,
        positions: p,
        open: o,
        failure,
        seed,
    };
    Ok(Planned {
        query,
        config,
        puzzle,
        families,
    })
}

/// Turns the form into the address query for a puzzle, after proving that a
/// puzzle exists for it. The seed is part of the query, so the same address
/// always gives the same puzzle.
///
/// # Errors
/// Returns a [`SetupError`] for a field that is not a number, settings the
/// core refuses, or settings for which no puzzle exists.
pub fn plan(
    categories: &str,
    positions: &str,
    open: &str,
    failure: Failure,
    enabled: &[String],
    seed: [u8; 32],
) -> Result<String, SetupError> {
    build(categories, positions, open, failure, enabled, seed).map(|p| p.query)
}

#[cfg(test)]
mod tests {
    use super::{open_cap, plan, presets, SetupError};
    use crate::config::parse_query;
    use zebra_core::params::{ParamsError, GENERATOR_VERSION};
    use zebra_core::play::Failure;
    use zebra_text::Arg;

    fn both() -> Vec<String> {
        zebra_data::all_tile_sets()
    }

    #[test]
    fn too_few_tile_sets_are_a_readable_error() {
        let one = vec!["shapes".to_string()];
        let e = plan("8", "8", "0", Failure::Quiet, &one, [1; 32]).expect_err("too few");
        assert_eq!(e.message(8, 8).0, "setup-error-tiles");
        assert!(plan("3", "4", "0", Failure::Quiet, &[], [1; 32]).is_err());
    }

    #[test]
    fn the_cap_matches_the_measured_recommendation() {
        // From the measurements: 3x4 4, 4x4 6, 4x5 7, 5x5 9, 6x6 13, 6x8 18, 8x8 24.
        let caps: Vec<u8> = [(3, 4), (4, 4), (4, 5), (5, 5), (6, 6), (6, 8), (8, 8)]
            .iter()
            .map(|&(c, p)| open_cap(c, p))
            .collect();
        assert_eq!(caps, vec![4, 6, 7, 9, 13, 18, 24]);
    }

    #[test]
    fn stepping_a_size_stays_in_range() {
        assert_eq!(super::stepped("4", true, 3, 16), 5);
        assert_eq!(super::stepped(" 4 ", false, 3, 16), 3);
        assert_eq!(super::stepped("3", false, 3, 16), 3);
        assert_eq!(super::stepped("16", true, 3, 16), 16);
        assert_eq!(super::stepped("200", false, 3, 16), 16);
        assert_eq!(super::stepped("", true, 3, 16), 3);
        assert_eq!(super::stepped("x", false, 3, 16), 3);
    }

    #[test]
    fn a_board_can_have_sixteen_categories_and_nine_positions() {
        let planned = super::build("16", "9", "0", Failure::Quiet, &both(), [3; 32]);
        assert_eq!(planned.expect("a puzzle").families.len(), 16);
    }

    #[test]
    fn presets_are_many_some_none() {
        assert_eq!(presets(4, 5), [7, 3, 0]);
    }

    #[test]
    fn every_board_size_preset_is_valid() {
        for preset in super::SIZE_PRESETS {
            let params =
                zebra_core::params::Params::new(preset.categories, preset.positions, 0, [1; 32]);
            assert!(params.is_ok(), "{preset:?} must be valid params");
            assert!(open_cap(preset.categories, preset.positions) > 0);
        }
    }

    #[test]
    fn a_good_form_gives_an_address_that_reproduces_the_puzzle() {
        let planned =
            super::build("3", "4", "1", Failure::LossOnFail, &both(), [9; 32]).expect("build");
        let query = plan("3", "4", "1", Failure::LossOnFail, &both(), [9; 32]).expect("plan");
        assert_eq!(planned.query, query);
        let config = parse_query(&query, || Err("no randomness".into())).expect("config");
        assert_eq!(planned.config, config);
        assert!(query.starts_with(&format!("?v={GENERATOR_VERSION}&")));
        assert_eq!(config.version, GENERATOR_VERSION);
        assert_eq!(
            (config.categories, config.positions, config.open),
            (3, 4, 1)
        );
        assert_eq!(config.failure, Failure::LossOnFail);
        assert_eq!(config.seed, [9; 32]);
        assert_eq!(planned.families.len(), 3);
    }

    #[test]
    fn impossible_settings_give_readable_errors() {
        assert_eq!(
            plan("x", "4", "1", Failure::Quiet, &both(), [1; 32]),
            Err(SetupError::NotANumber)
        );
        assert_eq!(
            plan("2", "4", "0", Failure::Quiet, &both(), [1; 32]),
            Err(SetupError::Params(ParamsError::TooFewCategories))
        );
        let too_many =
            plan("3", "4", "13", Failure::Quiet, &both(), [1; 32]).expect_err("too many");
        assert_eq!(too_many.message(3, 4).0, "setup-error-too-many-open");
        assert_eq!(too_many.message(3, 4).1, vec![("max", Arg::from(4_u8))]);
        let none = plan("3", "4", "12", Failure::Quiet, &both(), [1; 32]).expect_err("no puzzle");
        assert_eq!(none.message(3, 4).0, "setup-error-no-puzzle");
        let too_many_cats =
            plan("42", "4", "0", Failure::Quiet, &both(), [1; 32]).expect_err("shortage");
        assert_eq!(too_many_cats.message(42, 4).0, "setup-error-tiles");
        let too_many_pos =
            plan("4", "17", "0", Failure::Quiet, &both(), [1; 32]).expect_err("large");
        assert_eq!(too_many_pos.message(4, 17).0, "setup-error-too-large");
    }
}
