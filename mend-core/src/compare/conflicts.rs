//! Conflict blocks in the text of an unmerged file (S030, D042, D063).

use std::fmt;
use std::ops::Range;

use super::navigate::{cursor_after, write_position};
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

impl ConflictBlock {
    /// The section of this block holding `line`, or `None` outside the block: a line of the
    /// block outside its ours, ancestor and theirs sections is a marker line.
    fn section_of(&self, line: usize) -> Option<Section> {
        if !self.range.contains(&line) {
            None
        } else if self.ours.contains(&line) {
            Some(Section::Ours)
        } else if self.ancestor.as_ref().is_some_and(|a| a.contains(&line)) {
            Some(Section::Ancestor)
        } else if self.theirs.contains(&line) {
            Some(Section::Theirs)
        } else {
            Some(Section::Marker)
        }
    }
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
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_position(f, "conflict", self.current, self.total)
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
        match self {
            Self::NoConflicts => "no conflicts",
            Self::LastConflict => "last conflict",
            Self::FirstConflict => "first conflict",
        }
    }
}

/// The kind of a marker line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Open,
    Ancestor,
    Separator,
    Close,
}

/// The marker on `line`, if it is one: seven `<`, `|` or `>` at the start of the line followed by
/// a space or the line's end, or the whole line `=======` (D063).
fn marker(line: &str) -> Option<Marker> {
    if line == "=======" {
        return Some(Marker::Separator);
    }
    let first = *line.as_bytes().first()?;
    let kind = match first {
        b'<' => Marker::Open,
        b'|' => Marker::Ancestor,
        b'>' => Marker::Close,
        _ => return None,
    };
    let (run, rest) = line.split_at_checked(7)?;
    let well_formed = run.bytes().all(|b| b == first) && (rest.is_empty() || rest.starts_with(' '));
    well_formed.then_some(kind)
}

/// The parser's place inside an open block, with the lines of its markers seen so far.
#[derive(Debug, Clone, Copy)]
enum OpenBlock {
    Ours {
        open: usize,
    },
    Ancestor {
        open: usize,
        ancestor: usize,
    },
    Theirs {
        open: usize,
        ancestor: Option<usize>,
        separator: usize,
    },
}

/// The well-formed conflict blocks of `text`, in file order.
pub fn find_conflicts(text: &str) -> Vec<ConflictBlock> {
    let mut blocks = Vec::new();
    let mut state: Option<OpenBlock> = None;
    for (index, line) in text.lines().enumerate() {
        state = match (marker(line), state) {
            // A new opener restarts the block, discarding any earlier unclosed one (D063).
            (Some(Marker::Open), _) => Some(OpenBlock::Ours { open: index }),
            (Some(Marker::Ancestor), Some(OpenBlock::Ours { open })) => Some(OpenBlock::Ancestor {
                open,
                ancestor: index,
            }),
            (Some(Marker::Separator), Some(OpenBlock::Ours { open })) => Some(OpenBlock::Theirs {
                open,
                ancestor: None,
                separator: index,
            }),
            (Some(Marker::Separator), Some(OpenBlock::Ancestor { open, ancestor })) => {
                Some(OpenBlock::Theirs {
                    open,
                    ancestor: Some(ancestor),
                    separator: index,
                })
            }
            (
                Some(Marker::Close),
                Some(OpenBlock::Theirs {
                    open,
                    ancestor,
                    separator,
                }),
            ) => {
                let ours_end = ancestor.unwrap_or(separator);
                blocks.push(ConflictBlock {
                    range: open..index + 1,
                    ours: open + 1..ours_end,
                    ancestor: ancestor.map(|a| a + 1..separator),
                    theirs: separator + 1..index,
                });
                None
            }
            // Any other marker out of order is plain text.
            (_, state) => state,
        };
    }
    blocks
}

/// For each line of `text`, its place in a block, or `None` outside every block.
pub fn conflict_line_roles(text: &str) -> Vec<Option<LineRole>> {
    let mut roles = vec![None; text.lines().count()];
    for (block, found) in find_conflicts(text).iter().enumerate() {
        for line in found.range.clone() {
            if let (Some(role), Some(section)) = (roles.get_mut(line), found.section_of(line)) {
                *role = Some(LineRole { block, section });
            }
        }
    }
    roles
}

/// The counter for a cursor on `line`: the block under the cursor, or else the last block before
/// it, and none before the first (D063).
pub fn conflict_counter(blocks: &[ConflictBlock], line: usize) -> ConflictCounter {
    let before = blocks.iter().filter(|b| b.range.start <= line).count();
    ConflictCounter {
        current: (before > 0).then_some(before),
        total: blocks.len(),
    }
}

/// `next-conflict` for a cursor on `line`: the first block starting after the cursor.
pub fn next_conflict(blocks: &[ConflictBlock], line: usize) -> ConflictNavigation {
    let found = blocks
        .iter()
        .enumerate()
        .find(|(_, b)| b.range.start > line);
    navigation(blocks, found, ConflictStay::LastConflict)
}

/// `previous-conflict` for a cursor on `line`: the last block starting before the cursor.
pub fn previous_conflict(blocks: &[ConflictBlock], line: usize) -> ConflictNavigation {
    let found = blocks
        .iter()
        .enumerate()
        .rev()
        .find(|(_, b)| b.range.start < line);
    navigation(blocks, found, ConflictStay::FirstConflict)
}

/// Moves to the `found` block, or stays for `stay`, or for no blocks at all.
fn navigation(
    blocks: &[ConflictBlock],
    found: Option<(usize, &ConflictBlock)>,
    stay: ConflictStay,
) -> ConflictNavigation {
    match found {
        Some((block, b)) => ConflictNavigation::Moved {
            line: b.range.start,
            block,
        },
        None if blocks.is_empty() => ConflictNavigation::Stayed(ConflictStay::NoConflicts),
        None => ConflictNavigation::Stayed(stay),
    }
}

/// `take-both`: replaces the whole of `block` by its ours section followed by its theirs
/// section; `lines` are the lines of the text the block was found in. The cursor goes where
/// `take-change` puts it (S028). A block reaching past `lines` was found in another text and is
/// refused as [`Refusal::OutOfDate`], rather than dropping its text.
pub fn take_both(block: &ConflictBlock, lines: &[&str]) -> Result<Replacement, Refusal> {
    let section = |range: &Range<usize>| lines.get(range.clone()).ok_or(Refusal::OutOfDate);
    if block.range.end > lines.len() {
        return Err(Refusal::OutOfDate);
    }
    let lines: Vec<String> = section(&block.ours)?
        .iter()
        .chain(section(&block.theirs)?)
        .map(|line| (*line).to_string())
        .collect();
    let cursor = cursor_after(&block.range, lines.len());
    Ok(Replacement {
        range: block.range.clone(),
        lines,
        cursor,
    })
}

/// Whether no conflict block is left.
pub fn is_resolved(blocks: &[ConflictBlock]) -> bool {
    blocks.is_empty()
}

/// The saving warning for `count` remaining blocks: `1 conflict remains`, `<n> conflicts remain`.
///
/// It takes a count rather than the blocks because the count is that of the list found again in
/// the edited text (AC6), which the caller already holds as a number when it warns on saving.
pub fn conflicts_remain_message(count: usize) -> String {
    if count == 1 {
        "1 conflict remains".to_string()
    } else {
        format!("{count} conflicts remain")
    }
}
