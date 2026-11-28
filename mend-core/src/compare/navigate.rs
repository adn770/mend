//! Change navigation, the change counter and the take and put replacement (S028, D046, D063).

use std::fmt;
use std::ops::Range;

use super::{LineDiff, Side};

/// The outcome of `next-change` or `previous-change`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Navigation {
    /// The cursor goes to `line` of the focused side, and `change` (an index into the change
    /// list) becomes the current change.
    Moved {
        /// The cursor's line on the focused side.
        line: usize,
        /// The index of the change navigated to.
        change: usize,
    },
    /// The cursor stays, for this reason.
    Stayed(Stay),
}

/// Why `next-change` or `previous-change` leaves the cursor where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stay {
    /// The file has no changes.
    NoChanges,
    /// There is no change after the cursor.
    LastChange,
    /// There is no change before the cursor.
    FirstChange,
}

impl Stay {
    /// The status line message for this reason.
    pub fn message(self) -> &'static str {
        todo!("S028")
    }
}

/// Whether the right side can be edited by `take-change` and `put-change`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightSide {
    /// The right side can be edited.
    Editable,
    /// The right side cannot be edited (D006 under `--staged`, or D043).
    ReadOnly,
}

/// The status line counter `change j/m`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangeCounter {
    /// The 1-based index of the change under or before the cursor; `None` before the first.
    pub current: Option<usize>,
    /// The number of changes.
    pub total: usize,
}

impl fmt::Display for ChangeCounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("S028")
    }
}

/// One edit of the right side: its `range` of lines is replaced by `lines`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    /// The right side's lines that are replaced; empty for a pure insertion.
    pub range: Range<usize>,
    /// The new lines; empty for a pure deletion.
    pub lines: Vec<String>,
    /// The right pane's cursor line after the edit is applied.
    pub cursor: usize,
}

/// Why `take-change` or `put-change` does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The cursor is outside every change.
    NotOnChange,
    /// The right side cannot be edited.
    ReadOnly,
    /// The left text does not have the comparison's line count: the comparison is out of date.
    OutOfDate,
}

impl Refusal {
    /// The status line message for this reason.
    pub fn message(self) -> &'static str {
        todo!("S028")
    }
}

/// `next-change` for a cursor on `line` of the focused `side`, where `current` is the change
/// last navigated to, if any (D046, D063).
pub fn next_change(diff: &LineDiff, side: Side, line: usize, current: Option<usize>) -> Navigation {
    let _ = (diff, side, line, current);
    todo!("S028")
}

/// `previous-change` for a cursor on `line` of the focused `side` (D046, D063).
pub fn previous_change(
    diff: &LineDiff,
    side: Side,
    line: usize,
    current: Option<usize>,
) -> Navigation {
    let _ = (diff, side, line, current);
    todo!("S028")
}

/// The counter for a cursor on `line` of the focused `side` (D046, D063).
pub fn change_counter(
    diff: &LineDiff,
    side: Side,
    line: usize,
    current: Option<usize>,
) -> ChangeCounter {
    let _ = (diff, side, line, current);
    todo!("S028")
}

/// `take-change` or `put-change`: replaces the right lines of the change under the cursor with
/// the left lines `left` (D046, D063).
pub fn take_change(
    diff: &LineDiff,
    side: Side,
    line: usize,
    current: Option<usize>,
    left: &[&str],
    right: RightSide,
) -> Result<Replacement, Refusal> {
    let _ = (diff, side, line, current, left, right);
    todo!("S028")
}

/// `take-change` inside a conflict block occupying the right lines `block` (D042, D063).
pub fn take_conflict_block(
    diff: &LineDiff,
    block: Range<usize>,
    left: &[&str],
    right: RightSide,
) -> Result<Replacement, Refusal> {
    let _ = (diff, block, left, right);
    todo!("S028")
}
