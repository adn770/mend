//! Comparing two texts: the line diff and the change list behind navigation, the counter, the
//! bands and the take and put actions (D026, D046).

mod lines;

pub use lines::{Change, ChangeKind, LineDiff, Segment, Side, diff_lines};
