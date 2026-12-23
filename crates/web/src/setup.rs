//! Deciding what the setup form means: the open clue cap, the preset
//! shortcuts, and turning the form into an address or a readable error.

use zebra_core::generate::{generate, GenerateError};
use zebra_core::grid::BoardError;
use zebra_core::grid::MAX_DIMENSION;
use zebra_core::params::{
    recommended_open_cap, Params, ParamsError, MIN_CATEGORIES, MIN_POSITIONS,
};
use zebra_core::play::Failure;
use zebra_core::tiles::{builtin, draw_families, DrawError};
use zebra_text::Arg;

use crate::config::seed_hex;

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

/// The most given positions offered for a board. See
/// [`recommended_open_cap`].
#[must_use]
pub fn open_cap(categories: u8, positions: u8) -> u8 {
    recommended_open_cap(categories, positions)
}

/// Shortcut values for the given-positions field: many, some, none. They only
/// fill the field in; a puzzle never records or shows which one was used.
#[must_use]
pub fn presets(categories: u8, positions: u8) -> [u8; 3] {
    let cap = open_cap(categories, positions);
    [cap, cap / 2, 0]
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
                vec![("max", Arg::from(MAX_DIMENSION))],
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
    let (c, p, o) = (number(categories)?, number(positions)?, number(open)?);
    let params = Params::new(c, p, o, seed).map_err(SetupError::Params)?;
    let ids: Vec<&str> = enabled.iter().map(String::as_str).collect();
    draw_families(&builtin(), &ids, c, 0).map_err(SetupError::Tiles)?;
    generate(&params).map_err(SetupError::Generate)?;
    Ok(format!(
        "?c={c}&p={p}&o={o}&failure={}&seed={}",
        failure.token(),
        seed_hex(&seed)
    ))
}

#[cfg(test)]
mod tests {
    use super::{open_cap, plan, presets, SetupError};
    use crate::config::parse_query;
    use zebra_core::params::ParamsError;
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
    fn presets_are_many_some_none() {
        assert_eq!(presets(4, 5), [7, 3, 0]);
    }

    #[test]
    fn a_good_form_gives_an_address_that_reproduces_the_puzzle() {
        let query = plan("3", "4", "1", Failure::LossOnFail, &both(), [9; 32]).expect("plan");
        let config = parse_query(&query, || Err("no randomness".into())).expect("config");
        assert_eq!(
            (config.categories, config.positions, config.open),
            (3, 4, 1)
        );
        assert_eq!(config.failure, Failure::LossOnFail);
        assert_eq!(config.seed, [9; 32]);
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
        let large = plan("9", "4", "0", Failure::Quiet, &both(), [1; 32]).expect_err("large");
        assert_eq!(large.message(9, 4).0, "setup-error-too-large");
    }
}
