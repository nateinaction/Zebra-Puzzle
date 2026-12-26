//! Closed, versioned puzzle parameters with a canonical encoding.

use crate::grid::{Board, BoardError};

/// The current generator version.
pub const GENERATOR_VERSION: u8 = 2;
/// Fewest categories a puzzle may have.
pub const MIN_CATEGORIES: u8 = 3;
/// Fewest positions a puzzle may have.
pub const MIN_POSITIONS: u8 = 4;
/// Length in bytes of the canonical encoding.
pub const ENCODED_LEN: usize = 36;

/// The most Open clues offered for a board: three eighths of its cells,
/// rounded down. Every size measured succeeds at this count; higher counts
/// can return no puzzle, because each Open clue must stay necessary.
#[must_use]
pub fn recommended_open_cap(categories: u8, positions: u8) -> u8 {
    let cells = u16::from(categories) * u16::from(positions);
    u8::try_from(cells * 3 / 8).unwrap_or(u8::MAX)
}

/// Everything that identifies a puzzle. Nothing presentational is here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params {
    generator_version: u8,
    board: Board,
    open_clues: u8,
    seed: [u8; 32],
}

/// Why parameters were refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamsError {
    /// The encoding names a generator version this build does not know.
    UnknownVersion(u8),
    /// The encoding is not [`ENCODED_LEN`] bytes.
    BadLength(usize),
    /// The board size is outside the supported range.
    Board(BoardError),
    /// Fewer than [`MIN_CATEGORIES`] categories.
    TooFewCategories,
    /// Fewer than [`MIN_POSITIONS`] positions.
    TooFewPositions,
    /// More open clues than the board has cells.
    TooManyOpenClues,
}

impl Params {
    /// Builds parameters for the current generator version.
    ///
    /// # Errors
    /// Returns a [`ParamsError`] when the settings describe no valid puzzle.
    pub fn new(
        categories: u8,
        positions: u8,
        open_clues: u8,
        seed: [u8; 32],
    ) -> Result<Self, ParamsError> {
        let board = Board::new(categories, positions).map_err(ParamsError::Board)?;
        if categories < MIN_CATEGORIES {
            return Err(ParamsError::TooFewCategories);
        }
        if positions < MIN_POSITIONS {
            return Err(ParamsError::TooFewPositions);
        }
        if usize::from(open_clues) > usize::from(categories) * usize::from(positions) {
            return Err(ParamsError::TooManyOpenClues);
        }
        Ok(Self {
            generator_version: GENERATOR_VERSION,
            board,
            open_clues,
            seed,
        })
    }

    /// The generator version.
    #[must_use]
    pub const fn generator_version(&self) -> u8 {
        self.generator_version
    }

    /// The board size.
    #[must_use]
    pub const fn board(&self) -> Board {
        self.board
    }

    /// How many Open clues the puzzle starts with.
    #[must_use]
    pub const fn open_clues(&self) -> u8 {
        self.open_clues
    }

    /// The 32-byte seed.
    #[must_use]
    pub const fn seed(&self) -> &[u8; 32] {
        &self.seed
    }

    /// The canonical encoding: version, categories, positions, open clues,
    /// then the seed. Each set of parameters has exactly one encoding.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        [
            self.generator_version,
            self.board.categories(),
            self.board.positions(),
            self.open_clues,
        ]
        .into_iter()
        .chain(self.seed)
        .collect()
    }

    /// Reads the canonical encoding, refusing anything else.
    ///
    /// # Errors
    /// Returns a [`ParamsError`] for a wrong length, an unknown version or
    /// settings that describe no valid puzzle.
    pub fn decode(bytes: &[u8]) -> Result<Self, ParamsError> {
        let [version, categories, positions, open_clues, seed @ ..] = bytes else {
            return Err(ParamsError::BadLength(bytes.len()));
        };
        let seed: [u8; 32] = seed
            .try_into()
            .map_err(|_| ParamsError::BadLength(bytes.len()))?;
        if *version != GENERATOR_VERSION {
            return Err(ParamsError::UnknownVersion(*version));
        }
        Self::new(*categories, *positions, *open_clues, seed)
    }
}

#[cfg(test)]
mod tests {
    use super::{Params, ParamsError, ENCODED_LEN, GENERATOR_VERSION};
    use crate::grid::BoardError;

    fn seed() -> [u8; 32] {
        std::array::from_fn(|i| u8::try_from(i).expect("small"))
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn encoding_round_trips() {
        let p = Params::new(4, 5, 3, seed()).expect("valid");
        let bytes = p.encode();
        assert_eq!(bytes.len(), ENCODED_LEN);
        assert_eq!(Params::decode(&bytes), Ok(p));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn encoding_is_canonical_and_fixed() {
        let p = Params::new(3, 4, 0, [7; 32]).expect("valid");
        let mut expected = vec![GENERATOR_VERSION, 3, 4, 0];
        expected.extend([7; 32]);
        assert_eq!(p.encode(), expected);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn unknown_versions_are_rejected() {
        let mut bytes = Params::new(3, 4, 0, seed()).expect("valid").encode();
        for bad in [0, GENERATOR_VERSION - 1, GENERATOR_VERSION + 1] {
            bytes[0] = bad;
            assert_eq!(
                Params::decode(&bytes),
                Err(ParamsError::UnknownVersion(bad))
            );
        }
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn wrong_lengths_are_rejected() {
        let bytes = Params::new(3, 4, 0, seed()).expect("valid").encode();
        assert_eq!(
            Params::decode(&bytes[..35]),
            Err(ParamsError::BadLength(35))
        );
        let mut long = bytes;
        long.push(0);
        assert_eq!(Params::decode(&long), Err(ParamsError::BadLength(37)));
        assert_eq!(Params::decode(&[]), Err(ParamsError::BadLength(0)));
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn impossible_settings_give_typed_errors() {
        assert_eq!(
            Params::new(2, 4, 0, seed()),
            Err(ParamsError::TooFewCategories)
        );
        assert_eq!(
            Params::new(3, 3, 0, seed()),
            Err(ParamsError::TooFewPositions)
        );
        assert_eq!(
            Params::new(3, 4, 13, seed()),
            Err(ParamsError::TooManyOpenClues)
        );
        assert_eq!(
            Params::new(3, crate::grid::MAX_POSITIONS + 1, 0, seed()),
            Err(ParamsError::Board(BoardError::TooManyPositions))
        );
        assert!(Params::new(50, 12, 0, seed()).is_ok());
        assert!(Params::new(u8::MAX, crate::grid::MAX_POSITIONS, 0, seed()).is_ok());
        assert!(Params::new(3, 4, 12, seed()).is_ok());
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn decode_applies_the_same_checks_as_new() {
        let mut bytes = Params::new(3, 4, 0, seed()).expect("valid").encode();
        bytes[1] = 2;
        assert_eq!(Params::decode(&bytes), Err(ParamsError::TooFewCategories));
    }
}

/// Bounded model checks, run by Kani in the nightly job and before release.
/// They cover small, closed properties only; Kani cannot show that native and
/// wasm32 agree, which the golden vectors check instead.
#[cfg(kani)]
mod proofs {
    use super::{recommended_open_cap, Params, ENCODED_LEN};

    /// Any bytes that decode re-encode to exactly the same bytes, so each set
    /// of parameters has one encoding, and decoding never panics.
    #[kani::proof]
    #[kani::unwind(40)]
    fn decoding_is_canonical() {
        let bytes: [u8; ENCODED_LEN] = kani::any();
        if let Ok(params) = Params::decode(&bytes) {
            assert_eq!(params.encode(), bytes.to_vec());
        }
    }

    /// The open clue cap never exceeds the number of cells.
    #[kani::proof]
    fn the_open_cap_fits_the_board() {
        let categories: u8 = kani::any();
        let positions: u8 = kani::any();
        let cap = recommended_open_cap(categories, positions);
        assert!(u16::from(cap) <= u16::from(categories) * u16::from(positions));
    }
}
