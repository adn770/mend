//! One file of the review once its content has arrived: both buffers, their comparison and
//! whether the right one has unsaved edits (D017, D046, D061).

use edtui::{EditorState, Index2, Lines, SyntaxHighlighter};
use mend_core::compare::{
    LineDiff, Side, WordMarks, change_counter, diff_lines, diff_words_all, sync_row,
};

use super::Loaded;

/// A file's two buffers and their comparison. It is kept for the whole session, so the right
/// buffer's edits, its undo history and its `●` survive opening another file (D017).
pub(super) struct FileView {
    /// The left side's text, which never changes.
    left_text: String,
    /// The left pane's buffer.
    pub(super) left: EditorState,
    /// The right pane's buffer.
    pub(super) right: EditorState,
    /// The line diff of the two buffers.
    pub(super) diff: LineDiff,
    /// The changed words of each change of `diff`.
    pub(super) words: Vec<WordMarks>,
    /// The change last navigated to, which the counter prefers on its row (D063).
    current: Option<usize>,
    /// The right buffer has unsaved edits (S047 provides the real state).
    pub(super) unsaved: bool,
    /// The syntax highlighter of both panes; `None` draws no syntax colours (S039).
    pub(super) highlighter: Option<SyntaxHighlighter>,
}

impl FileView {
    /// The buffers of a file whose content has arrived, highlighted with `highlighter`.
    pub(super) fn new(loaded: Loaded, highlighter: Option<SyntaxHighlighter>) -> FileView {
        todo!("S046")
    }

    /// Compares the buffers again, after the right one changed.
    pub(super) fn rediff(&mut self) {
        todo!("S046")
    }

    /// The start-up state of D061 in a pane of `text_rows` rows: the right cursor on the first
    /// line of the first change, or line 1 without changes, placed on the sync row unless the
    /// top or the end of the file clamps the pane (D045).
    pub(super) fn place_at_start(&mut self, text_rows: usize) {
        todo!("S046")
    }

    /// The change counter of the pane on `side`, from its cursor (D046).
    pub(super) fn counter(&self, side: Side) -> (Option<usize>, usize) {
        todo!("S046")
    }
}
