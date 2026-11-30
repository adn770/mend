//! One file of the review once its content has arrived: both buffers, their comparison and
//! whether the right one has unsaved edits (D017, D043, D046, D052, D061, D063).

use std::time::Duration;

use edtui::{EditorMode, EditorState, Index2, Lines, SyntaxHighlighter};
use mend_core::compare::{
    LineDiff, Side, WordMarks, change_counter, diff_lines, diff_words_all, sync_row,
};
use mend_core::review::{
    Indent, IndentSettings, ReadOnlyReason, RediffTiming, TextDigest, detect_indent, rediff_timing,
};

use super::Loaded;
use super::edit::Anchors;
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
    /// The right buffer's text differs from the text last read or saved (D017, D063).
    pub(super) unsaved: bool,
    /// Why the right side cannot be edited, if it cannot (D043).
    pub(super) right_read_only: Option<ReadOnlyReason>,
    /// The digest of the right text as last read or saved (D063).
    clean_digest: TextDigest,
    /// The right buffer's revision when its edits were last taken into account (D063).
    revision: u64,
    /// When a large buffer's comparison is due to be recomputed after its last edit (D052).
    rediff_due: Option<Duration>,
    /// Where the meld keymap's selection of each pane started (D054).
    pub(super) anchors: Anchors,
    /// The syntax highlighter of both panes; `None` draws no syntax colours (S039).
    pub(super) highlighter: Option<SyntaxHighlighter>,
    /// Both panes' offsets after the other pane last followed the driving one; `None` until
    /// the panes are first linked (S049).
    pub(super) linked: Option<Linked>,
    /// The indentation editing follows, detected when the file opened (D057, D063).
    pub(super) indent: Indent,
}

impl FileView {
    /// The buffers of a file whose content has arrived, highlighted with `highlighter`, with the
    /// indentation detected from its texts under `indent` (D057). In a modeless keymap
    /// (`modeless`, the meld keymap) both buffers stay in edtui's insert mode, where the cursor
    /// may stand after a line's last character (D054).
    pub(super) fn new(
        loaded: Loaded,
        highlighter: Option<SyntaxHighlighter>,
        modeless: bool,
        indent: &IndentSettings,
    ) -> FileView {
        let indent = detect_indent(&loaded.right, &loaded.left, indent);
        let mut left = EditorState::new(Lines::from(&loaded.left));
        let mut right = EditorState::new(Lines::from(&loaded.right));
        if modeless {
            left.mode = EditorMode::Insert;
            right.mode = EditorMode::Insert;
        }
        let mut view = FileView {
            clean_digest: text_digest(&right.lines),
            revision: right.revision(),
            left,
            right,
            left_text: loaded.left,
            diff: diff_lines("", ""),
            words: Vec::new(),
            current: None,
            unsaved: false,
            right_read_only: loaded.right_read_only,
            rediff_due: None,
            anchors: Anchors::default(),
            highlighter,
            linked: None,
            indent,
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

    /// Takes the right buffer's edits into account once its revision has changed: the buffer is
    /// unsaved unless its text hashes as the text last read or saved (D017, D063), and the
    /// comparison is recomputed at once for a file of up to 1 MB, else 100 ms after `now`
    /// (D052). Keys that leave the revision alone cost nothing; an edit hashes and measures the
    /// whole buffer, O(size) per edit.
    pub(super) fn note_edits(&mut self, now: Duration) {
        let revision = self.right.revision();
        if revision == self.revision {
            return;
        }
        self.revision = revision;
        self.unsaved = text_digest(&self.right.lines) != self.clean_digest;
        let size = byte_len(&self.right.lines).max(self.left_text.len() as u64);
        match rediff_timing(size) {
            RediffTiming::AfterEveryEdit => {
                self.rediff_due = None;
                self.rediff();
            }
            RediffTiming::After(delay) => self.rediff_due = Some(now.saturating_add(delay)),
        }
    }

    /// Recomputes a delayed comparison once its time has come at `now` (D052).
    pub(super) fn rediff_if_due(&mut self, now: Duration) {
        if self.rediff_due.is_some_and(|due| due <= now) {
            self.rediff_due = None;
            self.rediff();
        }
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

/// The digest of the text of `lines` (D063). It reads the whole buffer, so it is taken only when
/// the buffer's revision has changed.
fn text_digest(lines: &Lines) -> TextDigest {
    TextDigest::of_rows(lines.iter_row().map(|row| row.iter().copied()))
}

/// The size in bytes of the text of `lines` in UTF-8, its rows joined by line breaks. It walks the
/// whole buffer, so it is taken only when the buffer's revision has changed.
fn byte_len(lines: &Lines) -> u64 {
    let chars: usize = lines.iter_row().flatten().map(|c| c.len_utf8()).sum();
    let breaks = lines.len().saturating_sub(1);
    (chars + breaks) as u64
}
