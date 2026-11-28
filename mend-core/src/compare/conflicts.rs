//! Conflict blocks in the text of an unmerged file (S030, D042, D063).

use std::fmt;
use std::ops::Range;

use super::{Refusal, Replacement};

/// One well-formed conflict block; every range counts lines of the text, from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictBlock {
    /// All the block's lines, its marker lines included.
    pub range: Range<usize>,
    /// The ours section: the lines after `<<<<<<<` up to the next marker.
    pub ours: Range<usize>,
    /// The ancestor section of the `diff3` style, between `|||||||` and `=======`.
    pub ancestor: Option<Range<usize>>,
    /// The theirs section: the lines between `=======` and `>>>>>>>`.
    pub theirs: Range<usize>,
}

/// The part of a block a line belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// A marker line.
    Marker,
    /// A line of the ours section.
    Ours,
    /// A line of the ancestor section.
    Ancestor,
    /// A line of the theirs section.
    Theirs,
}

/// Where a line lies in a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRole {
    /// The index of the block in file order.
    pub block: usize,
    /// The section of the block holding the line.
    pub section: Section,
}

/// The status line counter `conflict j/k`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConflictCounter {
    /// The 1-based index of the block under or before the cursor; `None` before the first.
    pub current: Option<usize>,
    /// The number of blocks.
    pub total: usize,
}

impl fmt::Display for ConflictCounter {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S030")
    }
}

/// The outcome of `next-conflict` or `previous-conflict`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictNavigation {
    /// The cursor goes to `line`, the first line of block `block`.
    Moved {
        /// The cursor's new line.
        line: usize,
        /// The index of the block navigated to.
        block: usize,
    },
    /// The cursor stays, for this reason.
    Stayed(ConflictStay),
}

/// Why `next-conflict` or `previous-conflict` leaves the cursor where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictStay {
    /// The text has no blocks.
    NoConflicts,
    /// There is no block after the cursor.
    LastConflict,
    /// There is no block before the cursor.
    FirstConflict,
}

impl ConflictStay {
    /// The status line message for this reason.
    pub fn message(self) -> &'static str {
        todo!("S030")
    }
}

/// The well-formed conflict blocks of `text`, in file order.
pub fn find_conflicts(_text: &str) -> Vec<ConflictBlock> {
    todo!("S030")
}

/// For each line of `text`, its place in a block, or `None` outside every block.
pub fn conflict_line_roles(_text: &str) -> Vec<Option<LineRole>> {
    todo!("S030")
}

/// The counter for a cursor on `line`: the block under the cursor, or else the last block before
/// it, and none before the first (D063).
pub fn conflict_counter(_blocks: &[ConflictBlock], _line: usize) -> ConflictCounter {
    todo!("S030")
}

/// `next-conflict` for a cursor on `line`: the first block starting after the cursor.
pub fn next_conflict(_blocks: &[ConflictBlock], _line: usize) -> ConflictNavigation {
    todo!("S030")
}

/// `previous-conflict` for a cursor on `line`: the last block starting before the cursor.
pub fn previous_conflict(_blocks: &[ConflictBlock], _line: usize) -> ConflictNavigation {
    todo!("S030")
}

/// `take-both`: replaces the whole of `block` by its ours section followed by its theirs
/// section; `lines` are the lines of the text the block was found in.
pub fn take_both(_block: &ConflictBlock, _lines: &[&str]) -> Result<Replacement, Refusal> {
    todo!("S030")
}

/// Whether no conflict block is left.
pub fn is_resolved(_blocks: &[ConflictBlock]) -> bool {
    todo!("S030")
}

/// The saving warning for `count` remaining blocks: `1 conflict remains`, `<n> conflicts remain`.
pub fn conflicts_remain_message(_count: usize) -> String {
    todo!("S030")
}
