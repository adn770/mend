//! The sampled shape of the gutter's bands (S066; D013, D035, D069).

use super::Change;
use crate::config::BandStyle;

/// What covers a sample of the gutter: the gutter's background, or the band of a change.
pub type BandOwner = Option<usize>;

/// One gutter cell of the sampled shape (D069).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShapedCell {
    /// The character drawn, a space for a blank or whole cell.
    pub symbol: char,
    /// The owner of the character's filled part.
    pub front: BandOwner,
    /// The owner of the rest of the cell.
    pub back: BandOwner,
}

/// The gutter's cells for the visible changes, `height` rows of `width` cells indexed
/// `[row][column]`, with the panes' vertical offsets applied (D013, D035, D069).
pub fn band_shape(
    changes: &[Change],
    left_offset: usize,
    right_offset: usize,
    height: usize,
    width: usize,
    style: BandStyle,
) -> Vec<Vec<ShapedCell>> {
    let _ = (changes, left_offset, right_offset, height, width, style);
    todo!("S066")
}
