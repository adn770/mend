//! Change navigation, the change counter and the take and put replacement (S028, D046, D063).

use std::fmt;
use std::ops::Range;

use super::{Change, LineDiff, Segment, Side};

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
        match self {
            Self::NoChanges => "no changes",
            Self::LastChange => "last change",
            Self::FirstChange => "first change",
        }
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
        write_position(f, "change", self.current, self.total)
    }
}

/// Writes a status line counter `<what> j/k`, with an en dash for `j` before the first item;
/// shared by the change and conflict counters so both read alike (D063).
pub(super) fn write_position(
    f: &mut fmt::Formatter<'_>,
    what: &str,
    current: Option<usize>,
    total: usize,
) -> fmt::Result {
    match current {
        Some(current) => write!(f, "{what} {current}/{total}"),
        None => write!(f, "{what} \u{2013}/{total}"),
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
        match self {
            Self::NotOnChange => "not on a change",
            Self::ReadOnly => "right side is read-only",
            Self::OutOfDate => "comparison out of date",
        }
    }
}

/// The row of `change` on `side` that navigation targets and that counts as on the change: its
/// first line, or for a change without lines on `side` the row above the gap, which is row 0 for
/// a gap at the start of the file (D013, D046).
fn anchor(change: &Change, side: Side) -> usize {
    let range = change.range(side);
    if range.is_empty() {
        row_above(range.start)
    } else {
        range.start
    }
}

/// The row above a gap before `line`: the row the underline of D013 marks, row 0 at the start
/// of the file.
fn row_above(line: usize) -> usize {
    line.saturating_sub(1)
}

/// Whether a cursor on `line` of `side` is on `change`, counting the row above a gap (D063).
fn is_on(change: &Change, side: Side, line: usize) -> bool {
    let range = change.range(side);
    if range.is_empty() {
        anchor(change, side) == line
    } else {
        range.contains(&line)
    }
}

/// The index of the change under the cursor, else of the last change before it, else `None`.
///
/// Unlike [`LineDiff::change_at`], which searches by each change's first line, this searches by
/// its anchor, so the row above a gap counts as on that change (D063).
fn change_at_anchor(diff: &LineDiff, side: Side, line: usize) -> Option<usize> {
    // Anchors are ordered, so the last change anchored at or before `line` either holds the
    // cursor or is the last one before it.
    diff.changes
        .partition_point(|change| anchor(change, side) <= line)
        .checked_sub(1)
}

/// The change under the cursor, if any.
fn change_under(diff: &LineDiff, side: Side, line: usize) -> Option<&Change> {
    change_at_anchor(diff, side, line)
        .and_then(|index| diff.changes.get(index))
        .filter(|change| is_on(change, side, line))
}

/// `current`, the change last navigated to, when the cursor is on it: among several changes
/// sharing the cursor's row it decides which one the cursor is on (D063).
fn current_on_cursor_row(
    diff: &LineDiff,
    side: Side,
    line: usize,
    current: Option<usize>,
) -> Option<usize> {
    current.filter(|&index| {
        diff.changes
            .get(index)
            .is_some_and(|change| is_on(change, side, line))
    })
}

/// Each change's index and its anchor on `side`, in file order.
fn anchors(diff: &LineDiff, side: Side) -> impl DoubleEndedIterator<Item = (usize, usize)> + '_ {
    diff.changes
        .iter()
        .map(move |change| anchor(change, side))
        .enumerate()
}

/// The navigation to `found`, a change's index and anchor; else the cursor stays for `stay`, or
/// for [`Stay::NoChanges`] in a file without changes.
fn navigation(diff: &LineDiff, found: Option<(usize, usize)>, stay: Stay) -> Navigation {
    match found {
        Some((change, line)) => Navigation::Moved { line, change },
        None if diff.changes.is_empty() => Navigation::Stayed(Stay::NoChanges),
        None => Navigation::Stayed(stay),
    }
}

/// The cursor after replacing `range` of the right side by `count` lines: the first replaced
/// line, or the row above when nothing replaces the range (row 0 at the start of the file).
pub(super) fn cursor_after(range: &Range<usize>, count: usize) -> usize {
    if count == 0 {
        row_above(range.start)
    } else {
        range.start
    }
}

/// The replacement of the right lines `range` by the left lines `from`.
fn replacement(range: Range<usize>, left: &[&str], from: Range<usize>) -> Replacement {
    // The public functions refuse a `left` without the comparison's line count; `skip` and
    // `take` still keep a hand-built diff whose ranges overrun `left` from panicking.
    let lines: Vec<String> = left
        .iter()
        .skip(from.start)
        .take(from.len())
        .map(|line| (*line).to_string())
        .collect();
    let cursor = cursor_after(&range, lines.len());
    Replacement {
        range,
        lines,
        cursor,
    }
}

/// `next-change` for a cursor on `line` of the focused `side`, where `current` is the change
/// last navigated to, if any: the first change anchored after the cursor, so a cursor on a
/// change, or on the row above a gap, skips that change. When the cursor is on `current`, a
/// later change anchored on the cursor's row comes first, and the cursor stays on the row (D063).
pub fn next_change(diff: &LineDiff, side: Side, line: usize, current: Option<usize>) -> Navigation {
    let tie = current_on_cursor_row(diff, side, line, current);
    let found = anchors(diff, side)
        .find(|&(index, target)| target > line || tie.is_some_and(|c| target == line && index > c));
    navigation(diff, found, Stay::LastChange)
}

/// `previous-change` for a cursor on `line` of the focused `side`, where `current` is the change
/// last navigated to, if any: the last change anchored before the cursor, which is the change
/// itself when the cursor is below its first line (D063). When the cursor is on `current`, an
/// earlier change anchored on the cursor's row comes first, and the cursor stays on the row
/// (D063).
pub fn previous_change(
    diff: &LineDiff,
    side: Side,
    line: usize,
    current: Option<usize>,
) -> Navigation {
    let tie = current_on_cursor_row(diff, side, line, current);
    let found = anchors(diff, side)
        .rev()
        .find(|&(index, target)| target < line || tie.is_some_and(|c| target == line && index < c));
    navigation(diff, found, Stay::FirstChange)
}

/// The counter for a cursor on `line` of the focused `side`; `current`, the change last navigated
/// to, is the one counted when it is on the cursor's row (D063).
pub fn change_counter(
    diff: &LineDiff,
    side: Side,
    line: usize,
    current: Option<usize>,
) -> ChangeCounter {
    ChangeCounter {
        current: current_on_cursor_row(diff, side, line, current)
            .or_else(|| change_at_anchor(diff, side, line))
            .map(|index| index + 1),
        total: diff.changes.len(),
    }
}

/// `take-change` (right pane focused) or `put-change` (left pane focused): replaces the right
/// lines of the change under the cursor with the left lines `left`. `current`, the change last
/// navigated to, is the one taken when it is on the cursor's row (D063).
///
/// Refusals, in order: a read-only right side; a `left` without the comparison's line count
/// (`left` must be the left text the diff was computed from); a cursor outside every change.
pub fn take_change(
    diff: &LineDiff,
    side: Side,
    line: usize,
    current: Option<usize>,
    left: &[&str],
    right: RightSide,
) -> Result<Replacement, Refusal> {
    check_takeable(diff, left, right)?;
    let change = current_on_cursor_row(diff, side, line, current)
        .and_then(|index| diff.changes.get(index))
        .or_else(|| change_under(diff, side, line))
        .ok_or(Refusal::NotOnChange)?;
    Ok(replacement(change.right.clone(), left, change.left.clone()))
}

/// `take-change` inside a conflict block occupying the right lines `block`: replaces the block
/// with the left lines of its region, from just after the last equal line before the block to
/// just before the first equal line after it (D042, D063).
///
/// Refusals, in order: a read-only right side; a `left` without the comparison's line count
/// (`left` must be the left text the diff was computed from). A `block` reaching past the right
/// side is clamped to it, and an inverted one is empty at its start.
pub fn take_conflict_block(
    diff: &LineDiff,
    block: Range<usize>,
    left: &[&str],
    right: RightSide,
) -> Result<Replacement, Refusal> {
    check_takeable(diff, left, right)?;
    let start = block.start.min(diff.right_lines);
    let block = start..block.end.clamp(start, diff.right_lines);
    let region = left_region(diff, &block);
    Ok(replacement(block, left, region))
}

/// The refusals that do not depend on the cursor: a read-only right side first, then a `left`
/// whose line count is not the comparison's, an out-of-date comparison (D063).
fn check_takeable(diff: &LineDiff, left: &[&str], right: RightSide) -> Result<(), Refusal> {
    if right == RightSide::ReadOnly {
        Err(Refusal::ReadOnly)
    } else if left.len() != diff.left_lines {
        Err(Refusal::OutOfDate)
    } else {
        Ok(())
    }
}

/// The left lines between the equal lines around the right lines `block`.
fn left_region(diff: &LineDiff, block: &Range<usize>) -> Range<usize> {
    let (mut start, mut end) = (0, diff.left_lines);
    for segment in diff.segments() {
        let Segment::Equal { left, right } = segment else {
            continue;
        };
        // Equal runs pair lines one to one, so a right line maps to the same offset on the left.
        if right.start < block.start {
            let last_before = right.end.min(block.start) - 1;
            start = left.start + (last_before - right.start) + 1;
        }
        if right.end > block.end {
            let first_after = right.start.max(block.end);
            end = left.start + (first_after - right.start);
            break;
        }
    }
    start..end.max(start)
}
