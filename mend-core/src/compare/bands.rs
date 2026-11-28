//! Connector band geometry for the gutter between the panes (S029, D013, D035, D063).

use super::{Change, ChangeKind};

/// What a gutter cell shows at half-row resolution (D013).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellFill {
    /// Nothing.
    Empty,
    /// The upper half of the row.
    Upper,
    /// The lower half of the row.
    Lower,
    /// The whole row.
    Full,
}

/// One gutter cell: the kind of the band covering each half of the row, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BandCell {
    /// The band over the upper half of the row.
    pub upper: Option<ChangeKind>,
    /// The band over the lower half of the row.
    pub lower: Option<ChangeKind>,
}

impl BandCell {
    /// Which halves of the row the cell covers. `Full` only says both halves are covered: where
    /// two bands meet in a cell the halves may belong to different kinds, so read `upper` and
    /// `lower` for the kind of each half.
    pub fn fill(&self) -> CellFill {
        todo!("S029")
    }
}

/// The gutter's cells and the rows the underline of an empty side marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BandGeometry {
    /// `height` rows of `width` cells each, indexed `rows[row][column]`.
    pub rows: Vec<Vec<BandCell>>,
    /// Screen rows of the left pane to underline, ascending.
    pub left_underlines: Vec<usize>,
    /// Screen rows of the right pane to underline, ascending.
    pub right_underlines: Vec<usize>,
}

/// The bands of the visible changes across a gutter `width` columns wide, with the panes'
/// vertical offsets applied, in a view `height` rows high (D013, D035, D045).
pub fn band_geometry(
    changes: &[Change],
    left_offset: usize,
    right_offset: usize,
    height: usize,
    width: usize,
) -> BandGeometry {
    let _ = (changes, left_offset, right_offset, height, width);
    todo!("S029")
}
