//! One file of the review once its content has arrived: both buffers, their comparison and
//! whether the right one has unsaved edits (D017, D046, D061).

use edtui::{EditorState, Index2, Lines, SyntaxHighlighter};
use mend_core::compare::{
    LineDiff, Side, WordMarks, change_counter, diff_lines, diff_words_all, sync_row,
};

use super::Loaded;
use super::scroll::Linked;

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
    /// Both panes' offsets after the other pane last followed the driving one; `None` until
    /// the panes are first linked (S049).
    pub(super) linked: Option<Linked>,
}

impl FileView {
    /// The buffers of a file whose content has arrived, highlighted with `highlighter`.
    pub(super) fn new(loaded: Loaded, highlighter: Option<SyntaxHighlighter>) -> FileView {
        let mut view = FileView {
            left: EditorState::new(Lines::from(&loaded.left)),
            right: EditorState::new(Lines::from(&loaded.right)),
            left_text: loaded.left,
            diff: diff_lines("", ""),
            words: Vec::new(),
            current: None,
            unsaved: false,
            highlighter,
            linked: None,
        };
        view.rediff();
        view
    }

    /// Compares the buffers again, after the right one changed.
    pub(super) fn rediff(&mut self) {
        let right = self.right.lines.to_string();
        self.diff = diff_lines(&self.left_text, &right);
        self.words = diff_words_all(&self.left_text, &right, &self.diff.changes);
    }

    /// The start-up state of D061 in a pane of `text_rows` rows: the right cursor on the first
    /// line of the first change, or line 1 without changes, placed on the sync row unless the
    /// top or the end of the file clamps the pane (D045).
    pub(super) fn place_at_start(&mut self, text_rows: usize) {
        let first = self.diff.changes.first();
        self.current = first.map(|_| 0);
        let line = first.map_or(0, |change| {
            // A change with no lines on the right is marked on the row above its gap (D046).
            if change.right.is_empty() {
                change.right.start.saturating_sub(1)
            } else {
                change.right.start
            }
        });
        let last_offset = self.diff.right_lines.saturating_sub(text_rows);
        let offset = line.saturating_sub(sync_row(text_rows)).min(last_offset);
        self.right.cursor = Index2::new(line, 0);
        self.right.set_viewport_offset(0, offset);
        // The left pane follows the new place, whatever offset it was given before (D045).
        self.linked = None;
    }

    /// The change counter of the pane on `side`, from its cursor (D046).
    pub(super) fn counter(&self, side: Side) -> (Option<usize>, usize) {
        let state = match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        };
        let counter = change_counter(&self.diff, side, state.cursor.row, self.current);
        (counter.current, counter.total)
    }
}
