//! The line diff (S025, D026, D046, D063).

use std::ops::Range;

/// One side of the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The left pane.
    Left,
    /// The right pane.
    Right,
}

/// Which sides of a change have lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// Lines on both sides.
    Changed,
    /// Lines on the right side only.
    Added,
    /// Lines on the left side only.
    Removed,
}

/// One run of consecutive differing lines, with half-open line ranges on both sides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The lines on the left side; empty for an added change.
    pub left: Range<usize>,
    /// The lines on the right side; empty for a removed change.
    pub right: Range<usize>,
    /// Which of the three kinds this change is.
    pub kind: ChangeKind,
}

/// An element of the walk over both texts: a run of equal lines or a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// Lines equal on both sides, with their ranges on each side.
    Equal {
        /// The equal lines on the left side.
        left: Range<usize>,
        /// The equal lines on the right side.
        right: Range<usize>,
    },
    /// A change.
    Change(Change),
}

/// The result of comparing two texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineDiff {
    /// The changes in file order.
    pub changes: Vec<Change>,
    /// The number of lines of the left text.
    pub left_lines: usize,
    /// The number of lines of the right text.
    pub right_lines: usize,
    /// The side that lacks a final newline when only one side does (D043), else `None`.
    pub missing_final_newline: Option<Side>,
}

impl LineDiff {
    /// The equal runs and changes in order, covering every line of both texts once.
    pub fn segments(&self) -> Vec<Segment> {
        todo!("S025")
    }

    /// The index of the change containing `line` on `side`, else the last change that ends
    /// before it, else `None` before the first change (D046).
    pub fn change_at(&self, side: Side, line: usize) -> Option<usize> {
        let _ = (side, line);
        todo!("S025")
    }
}

/// Diffs two texts line by line with the Histogram algorithm (D026), without line terminators.
pub fn diff_lines(left: &str, right: &str) -> LineDiff {
    let _ = (left, right);
    todo!("S025")
}
