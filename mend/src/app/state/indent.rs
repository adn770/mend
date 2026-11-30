//! Indentation editing on a pane's buffer: what `tab` inserts, the lines `shift+tab`, `>>`, `<<`,
//! `>` and `<` shift, and how far `backspace` deletes in leading spaces, following the style of
//! the file (S048; D056, D057, D063). The callers decide when these apply; each shift of lines is
//! one undo step.

use std::ops::RangeInclusive;

use edtui::actions as ed;
use edtui::{EditorState, Index2, RowIndex};
use mend_core::review::{Indent, IndentStyle};

/// The indentation editing follows in a pane: the file's style and the `tab_width` setting,
/// which tells the screen column of a tab (D057).
#[derive(Clone, Copy, Debug)]
pub(super) struct Indentation {
    /// The style detected when the file opened, or forced by the settings.
    pub(super) indent: Indent,
    /// Columns a tab character takes on screen.
    pub(super) tab_width: usize,
}

/// The spaces of one level, at least one so that columns can be divided by it.
fn width(indent: Indent) -> usize {
    indent.width.max(1)
}

/// What one level of indentation is at the start of a line: a tab, or the level's spaces.
fn level(indent: Indent) -> Vec<char> {
    match indent.style {
        IndentStyle::Tabs => vec!['\t'],
        IndentStyle::Spaces => vec![' '; width(indent)],
    }
}

/// The screen column of character column `col` of `line`: a tab advances to the next multiple
/// of `tab_width`, every other character takes one column (D057).
fn screen_column(line: &[char], col: usize, tab_width: usize) -> usize {
    let tab_width = tab_width.max(1);
    line.iter().take(col).fold(0, |at, &c| {
        if c == '\t' {
            at + tab_width - at % tab_width
        } else {
            at + 1
        }
    })
}

/// What `tab` inserts at screen column `col`: a tab, or spaces up to the next multiple of the
/// width (D057, D063).
fn indentation_at(indent: Indent, col: usize) -> Vec<char> {
    match indent.style {
        IndentStyle::Tabs => vec!['\t'],
        IndentStyle::Spaces => vec![' '; width(indent) - col % width(indent)],
    }
}

/// How many characters un-indenting `line` removes: a leading tab, or up to one level of leading
/// spaces.
fn unindent_len(line: &[char], indent: Indent) -> usize {
    if line.first() == Some(&'\t') {
        return 1;
    }
    line.iter()
        .take(width(indent))
        .take_while(|&&c| c == ' ')
        .count()
}

/// Inserts at the cursor what `tab` inserts there, as typed characters (D057).
pub(super) fn insert_indentation(state: &mut EditorState, rules: Indentation) {
    let cursor = state.cursor;
    let col = state
        .lines
        .get(RowIndex::new(cursor.row))
        .map_or(cursor.col, |line| {
            screen_column(line, cursor.col, rules.tab_width)
        });
    for c in indentation_at(rules.indent, col) {
        state.execute(ed::InsertChar(c));
    }
}

/// Indents (`indents` false: un-indents) every line of `rows` by one level as one undo step,
/// keeping the cursor on its character. Empty lines are not indented, so that no line is left
/// with only whitespace, as vim does. Nothing is recorded when no line changes.
pub(super) fn shift_rows(
    state: &mut EditorState,
    rows: RangeInclusive<usize>,
    indent: Indent,
    indents: bool,
) {
    let last = state.lines.len().saturating_sub(1);
    let rows = *rows.start()..=(*rows.end()).min(last);
    // Characters each row gains (indenting) or loses (un-indenting).
    let lengths: Vec<usize> = rows
        .clone()
        .map(|row| {
            state.lines.get(RowIndex::new(row)).map_or(0, |line| {
                if !indents {
                    unindent_len(line, indent)
                } else if line.is_empty() {
                    0
                } else {
                    level(indent).len()
                }
            })
        })
        .collect();
    if lengths.iter().all(|&n| n == 0) {
        return;
    }
    state.capture();
    let cursor = state.cursor;
    for (row, len) in rows.zip(lengths) {
        let Some(line) = state.lines.get_mut(RowIndex::new(row)) else {
            continue;
        };
        if len == 0 {
            continue;
        }
        if indents {
            line.splice(0..0, level(indent));
            if row == cursor.row {
                state.cursor.col += len;
            }
        } else {
            line.drain(..len);
            if row == cursor.row {
                state.cursor.col = cursor.col.saturating_sub(len);
            }
        }
    }
}

/// Puts the cursor on the first character of `row` that is not a space or a tab, where vim
/// leaves it after shifting the lines of a visual selection.
pub(super) fn cursor_to_first_non_blank(state: &mut EditorState, row: usize) {
    // A line of only blanks keeps the cursor on its last character, as normal mode needs.
    let col = state.lines.get(RowIndex::new(row)).map_or(0, |line| {
        let blanks = line.iter().take_while(|&&c| c == ' ' || c == '\t').count();
        blanks.min(line.len().saturating_sub(1))
    });
    state.cursor = Index2::new(row, col);
}

/// How many characters `backspace` deletes before the cursor: back to the previous indent stop
/// when only spaces precede the cursor on its line, else one (D057).
pub(super) fn backspace_len(state: &EditorState, indent: Indent) -> usize {
    let col = state.cursor.col;
    let in_leading_spaces = col > 0
        && state
            .lines
            .get(RowIndex::new(state.cursor.row))
            .is_some_and(|line| line.len() >= col && line[..col].iter().all(|&c| c == ' '));
    if in_leading_spaces {
        col - (col - 1) / width(indent) * width(indent)
    } else {
        1
    }
}
