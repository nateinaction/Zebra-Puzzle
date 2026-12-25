//! Board dimensions, tiles and filled grids.

/// Most categories a board can have: as many as all the built-in tile sets
/// can fill together, which a test in `tiles` checks.
pub const MAX_CATEGORIES: u8 = 41;
/// Most positions a board can have. Every tile family has at least this many
/// tiles, and a set of positions is one bit each in a `u16`.
pub const MAX_POSITIONS: u8 = 9;

/// The size of a board: how many categories and how many positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Board {
    categories: u8,
    positions: u8,
}

/// Why a board size was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardError {
    /// A board needs at least one category.
    NoCategories,
    /// A board needs at least one position.
    NoPositions,
    /// More categories than [`MAX_CATEGORIES`].
    TooManyCategories,
    /// More positions than [`MAX_POSITIONS`].
    TooManyPositions,
}

impl Board {
    /// Builds a board size.
    ///
    /// # Errors
    /// Returns a [`BoardError`] when either dimension is zero or too large.
    pub const fn new(categories: u8, positions: u8) -> Result<Self, BoardError> {
        if categories == 0 {
            return Err(BoardError::NoCategories);
        }
        if positions == 0 {
            return Err(BoardError::NoPositions);
        }
        if categories > MAX_CATEGORIES {
            return Err(BoardError::TooManyCategories);
        }
        if positions > MAX_POSITIONS {
            return Err(BoardError::TooManyPositions);
        }
        Ok(Self {
            categories,
            positions,
        })
    }

    /// Number of categories (rows).
    #[must_use]
    pub const fn categories(self) -> u8 {
        self.categories
    }

    /// Number of positions (columns), which is also the tiles per category.
    #[must_use]
    pub const fn positions(self) -> u8 {
        self.positions
    }

    /// Every position, one bit each.
    #[must_use]
    pub(crate) const fn all_positions(self) -> u16 {
        u16::MAX >> (u16::BITS - self.positions as u32)
    }
}

/// One tile: the `index`th tile of a category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tile {
    /// Which category the tile belongs to.
    pub category: u8,
    /// Which of the category's tiles it is.
    pub index: u8,
}

/// Why a filled grid was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridError {
    /// The grid does not have one row per category.
    WrongCategoryCount,
    /// A row does not have one cell per position.
    WrongRowLength {
        /// The offending category.
        category: usize,
    },
    /// A row repeats a tile or holds one that does not exist.
    NotAPermutation {
        /// The offending category.
        category: usize,
    },
}

/// A completely filled board: `cells[category][position]` is a tile index.
///
/// Every row is a permutation of the category's tiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    cells: Vec<Vec<u8>>,
}

impl Grid {
    /// Checks that `cells` is a valid filled board of the given size.
    ///
    /// # Errors
    /// Returns a [`GridError`] naming the first problem found.
    pub fn new(board: Board, cells: Vec<Vec<u8>>) -> Result<Self, GridError> {
        if cells.len() != usize::from(board.categories()) {
            return Err(GridError::WrongCategoryCount);
        }
        for (category, row) in cells.iter().enumerate() {
            if row.len() != usize::from(board.positions()) {
                return Err(GridError::WrongRowLength { category });
            }
            let mut seen = 0u16;
            for &tile in row {
                if tile >= board.positions() {
                    return Err(GridError::NotAPermutation { category });
                }
                let bit = 1u16 << tile;
                if seen & bit != 0 {
                    return Err(GridError::NotAPermutation { category });
                }
                seen |= bit;
            }
        }
        Ok(Self { cells })
    }

    /// Builds a grid directly for Kani harnesses that prove `Play`/`Session`
    /// invariants on a fixed tiny board without unwinding `Grid::new`.
    #[cfg(kani)]
    pub(crate) fn from_rows_for_kani(cells: Vec<Vec<u8>>) -> Self {
        Self { cells }
    }

    /// The rows, one per category.
    #[must_use]
    pub fn cells(&self) -> &[Vec<u8>] {
        &self.cells
    }

    /// The position of a tile, or `None` if the tile is not on the grid.
    #[must_use]
    pub fn position_of(&self, tile: Tile) -> Option<u8> {
        place(&self.cells, tile)
    }
}

/// Where `tile` sits in `rows`, or `None` if its category is not filled yet.
#[must_use]
pub(crate) fn place(rows: &[Vec<u8>], tile: Tile) -> Option<u8> {
    let row = rows.get(usize::from(tile.category))?;
    let at = row.iter().position(|&t| t == tile.index)?;
    u8::try_from(at).ok()
}
