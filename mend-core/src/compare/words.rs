//! The changed-word pass (S026, D026, D052, D063).

use std::ops::Range;

use super::Change;

/// One changed word or token: the line it lies in and its column range inside that line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordMark {
    /// The line of the pane the mark lies in, counted from the start of the text.
    pub line: usize,
    /// The half-open column range inside that line, counted in characters (not bytes).
    pub columns: Range<usize>,
}

/// The changed words of one change on each side, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WordMarks {
    /// The marks on the left side.
    pub left: Vec<WordMark>,
    /// The marks on the right side.
    pub right: Vec<WordMark>,
}

/// Diffs the words of the two sides of `change` and returns the changed ones (D026).
pub fn diff_words(_left: &str, _right: &str, _change: &Change) -> WordMarks {
    todo!("S026")
}

/// Diffs the words of every change in `changes` in one pass over both texts.
pub fn diff_words_all(_left: &str, _right: &str, _changes: &[Change]) -> Vec<WordMarks> {
    todo!("S026")
}
