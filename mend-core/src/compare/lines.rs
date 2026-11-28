//! The line diff (S025, D026, D046, D063).

use std::ops::Range;

use imara_diff::{Algorithm, Diff, InternedInput};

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
        let mut segments = Vec::with_capacity(2 * self.changes.len() + 1);
        let (mut left, mut right) = (0, 0);
        for change in &self.changes {
            if change.left.start > left {
                segments.push(Segment::Equal {
                    left: left..change.left.start,
                    right: right..change.right.start,
                });
            }
            segments.push(Segment::Change(change.clone()));
            (left, right) = (change.left.end, change.right.end);
        }
        if self.left_lines > left {
            segments.push(Segment::Equal {
                left: left..self.left_lines,
                right: right..self.right_lines,
            });
        }
        segments
    }

    /// The index of the change containing `line` on `side`, else the last change that ends
    /// before it, else `None` before the first change (D046).
    pub fn change_at(&self, side: Side, line: usize) -> Option<usize> {
        // Changes are ordered and disjoint, so the last change starting at or before `line`
        // either contains it or is the last one ending before it.
        let starts_at_or_before = self
            .changes
            .partition_point(|change| change.range(side).start <= line);
        starts_at_or_before.checked_sub(1)
    }
}

impl Change {
    /// The lines of this change on `side`.
    pub(super) fn range(&self, side: Side) -> &Range<usize> {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }
}

/// Diffs two texts line by line with the Histogram algorithm (D026), without line terminators.
///
/// The changes are imara-diff's hunks after its line post-processing, which slides ambiguous
/// changes to indentation boundaries (D063). A final newline adds no empty last line, and a
/// difference only in the final newline is reported in `missing_final_newline`, not as a change.
///
/// The texts are expected as S017 decodes them, with the `\r` of each CRLF already removed
/// (D043); only `\n` ends a line here, so a `\r` left in a text is part of its line.
pub fn diff_lines(left: &str, right: &str) -> LineDiff {
    let mut input = InternedInput::default();
    input.update_before(split_lines(left));
    input.update_after(split_lines(right));
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);
    let changes = diff
        .hunks()
        .map(|hunk| {
            let left = hunk.before.start as usize..hunk.before.end as usize;
            let right = hunk.after.start as usize..hunk.after.end as usize;
            let kind = if left.is_empty() {
                ChangeKind::Added
            } else if right.is_empty() {
                ChangeKind::Removed
            } else {
                ChangeKind::Changed
            };
            Change { left, right, kind }
        })
        .collect();
    let missing_final_newline = match (lacks_final_newline(left), lacks_final_newline(right)) {
        (true, false) => Some(Side::Left),
        (false, true) => Some(Side::Right),
        _ => None,
    };
    LineDiff {
        changes,
        left_lines: input.before.len(),
        right_lines: input.after.len(),
        missing_final_newline,
    }
}

/// The lines of `text` without their `\n` terminators; a final newline ends the last line
/// rather than starting an empty one, and an empty text has no lines. The word pass uses it
/// too, so both passes agree on what a line is.
pub(super) fn split_lines(text: &str) -> impl Iterator<Item = &str> {
    let body = text.strip_suffix('\n').unwrap_or(text);
    (!text.is_empty())
        .then(|| body.split('\n'))
        .into_iter()
        .flatten()
}

/// Whether `text` has a last line without a terminator; an empty text has no last line.
fn lacks_final_newline(text: &str) -> bool {
    !text.is_empty() && !text.ends_with('\n')
}
