//! The sync-row mapping between the two panes (S027, D045, D063).

use super::{LineDiff, Side};

/// The sync row of a view `height` rows high: its middle row, rounding down (D045).
pub fn sync_row(_height: usize) -> usize {
    todo!("S027")
}

/// The whole line of the other pane that corresponds to the driving pane's `line`, clamped to
/// the other text's last line (0 when that text is empty) (D045, D063).
pub fn sync_line(_diff: &LineDiff, _driving: Side, _line: usize) -> usize {
    todo!("S027")
}

/// The vertical offset of the other pane when the driving pane has `line` on the sync row of a
/// view `height` rows high, clamped to the other text (D045, D063).
pub fn sync_offset(_diff: &LineDiff, _driving: Side, _line: usize, _height: usize) -> usize {
    todo!("S027")
}
