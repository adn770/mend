//! The sync-row mapping between the two panes (S027, D045, D063).

use std::ops::Range;

use super::{Change, LineDiff, Side};

/// The sync row of a view `height` rows high: its middle row, rounding down (D045).
pub fn sync_row(height: usize) -> usize {
    height / 2
}

/// The whole line of the other pane that corresponds to the driving pane's `line`, clamped to
/// the other text's last line (0 when that text is empty) (D045, D063).
pub fn sync_line(diff: &LineDiff, driving: Side, line: usize) -> usize {
    let other_lines = other_lines(diff, driving);
    map_line(&diff.changes, driving, line).min(other_lines.saturating_sub(1))
}

/// The vertical offset of the other pane when the driving pane has `line` on the sync row of a
/// view `height` rows high, clamped to the other text (D045, D063).
pub fn sync_offset(diff: &LineDiff, driving: Side, line: usize, height: usize) -> usize {
    let other_lines = other_lines(diff, driving);
    sync_line(diff, driving, line)
        .saturating_sub(sync_row(height))
        .min(other_lines.saturating_sub(height))
}

/// The line count of the text opposite the driving side.
fn other_lines(diff: &LineDiff, driving: Side) -> usize {
    match driving {
        Side::Left => diff.right_lines,
        Side::Right => diff.left_lines,
    }
}

/// The change's ranges as (driving side, other side).
fn ranges(change: &Change, driving: Side) -> (&Range<usize>, &Range<usize>) {
    match driving {
        Side::Left => (&change.left, &change.right),
        Side::Right => (&change.right, &change.left),
    }
}

/// The other side's line for `line`, before clamping to the other text: equal runs shift by the
/// difference of their starts, changes interpolate and round down (D045, D063).
fn map_line(changes: &[Change], driving: Side, line: usize) -> usize {
    // The ends of the previous change on each side, where the current equal run starts.
    let (mut drv_end, mut oth_end) = (0, 0);
    for change in changes {
        let (drv, oth) = ranges(change, driving);
        if line < drv.start {
            break;
        }
        if line < drv.end {
            // A change with nothing on the other side has an empty `oth`, giving `oth.start`.
            return oth.start + (line - drv.start).saturating_mul(oth.len()) / drv.len();
        }
        (drv_end, oth_end) = (drv.end, oth.end);
    }
    (line - drv_end) + oth_end
}
