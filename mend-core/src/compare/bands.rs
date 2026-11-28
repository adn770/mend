//! Connector band geometry for the gutter between the panes (S029, D013, D035, D063).

use std::ops::Range;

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
        match (self.upper, self.lower) {
            (None, None) => CellFill::Empty,
            (Some(_), None) => CellFill::Upper,
            (None, Some(_)) => CellFill::Lower,
            (Some(_), Some(_)) => CellFill::Full,
        }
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
///
/// Each band's top and bottom edges run straight from its left end to its right end, in half
/// rows rounded to the nearest half (D063); an end on a side without lines is the half row just
/// below the row above the gap. Later changes are drawn over earlier ones. A width below 2 is
/// treated as if every column were the first.
pub fn band_geometry(
    changes: &[Change],
    left_offset: usize,
    right_offset: usize,
    height: usize,
    width: usize,
) -> BandGeometry {
    let empty = BandCell {
        upper: None,
        lower: None,
    };
    let mut rows = vec![vec![empty; width]; height];
    let half_rows = 2 * height;
    let span = to_signed(width.saturating_sub(1));
    for change in changes {
        let (left_top, left_bottom) = end(&change.left, left_offset);
        let (right_top, right_bottom) = end(&change.right, right_offset);
        for x in 0..width {
            let top = in_view(
                interpolate(left_top, right_top, to_signed(x), span),
                half_rows,
            );
            let bottom = in_view(
                interpolate(left_bottom, right_bottom, to_signed(x), span),
                half_rows,
            );
            // Both edges are clamped to the view, so every cell looked up here exists.
            for half in top..bottom {
                if let Some(cell) = rows.get_mut(half / 2).and_then(|row| row.get_mut(x)) {
                    if half % 2 == 0 {
                        cell.upper = Some(change.kind);
                    } else {
                        cell.lower = Some(change.kind);
                    }
                }
            }
        }
    }
    BandGeometry {
        rows,
        left_underlines: underlines(changes, Pane::Left, left_offset, height),
        right_underlines: underlines(changes, Pane::Right, right_offset, height),
    }
}

/// The half rows `[top, bottom)` of one end of a band, relative to the view: the side's lines,
/// or for a side without lines the upper half of the row at the gap (D013, D063).
///
/// Line numbers and offsets are file line counts, far inside `i64`, so the signed arithmetic
/// here and in `interpolate` cannot overflow.
fn end(lines: &Range<usize>, offset: usize) -> (i64, i64) {
    let top = 2 * (to_signed(lines.start) - to_signed(offset));
    if lines.is_empty() {
        (top, top + 1)
    } else {
        (top, 2 * (to_signed(lines.end) - to_signed(offset)))
    }
}

/// `from + (to - from) * x / span`, rounded to the nearest integer, ties upwards (down the
/// screen, AC14), in exact integer arithmetic so the result does not depend on floating point.
fn interpolate(from: i64, to: i64, x: i64, span: i64) -> i64 {
    if span <= 0 {
        return from;
    }
    let numerator = from * span + (to - from) * x;
    (2 * numerator + span).div_euclid(2 * span)
}

/// A half row relative to the view clamped into `0..=half_rows`, as an index.
fn in_view(half: i64, half_rows: usize) -> usize {
    usize::try_from(half).map_or(0, |half| half.min(half_rows))
}

/// Which pane a list of underline rows is for.
#[derive(Clone, Copy)]
enum Pane {
    Left,
    Right,
}

impl Pane {
    /// The change's lines on this pane's side and on the other side.
    fn sides(self, change: &Change) -> (&Range<usize>, &Range<usize>) {
        match self {
            Pane::Left => (&change.left, &change.right),
            Pane::Right => (&change.right, &change.left),
        }
    }
}

/// The screen rows of one pane to underline: the row above the gap of each change with no
/// lines on that pane's side but some on the other (a change empty on both sides marks
/// nothing), when the gap is not at the start of the file and the row is visible, whether or
/// not the band itself is (D013).
fn underlines(changes: &[Change], pane: Pane, offset: usize, height: usize) -> Vec<usize> {
    let mut rows: Vec<usize> = changes
        .iter()
        .filter_map(|change| {
            let (own, other) = pane.sides(change);
            if !own.is_empty() || other.is_empty() {
                return None;
            }
            let row = own.start.checked_sub(1)?.checked_sub(offset)?;
            (row < height).then_some(row)
        })
        .collect();
    rows.sort_unstable();
    rows
}

/// A line or row count as a signed number, saturating on the (unreachable) overflow.
fn to_signed(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}
