//! One file of the review once its content has arrived: both buffers, their comparison and
//! whether the right one has unsaved edits (D017, D043, D046, D052, D061, D063).

use std::ops::Range;
use std::time::Duration;

use edtui::{EditorMode, EditorState, Index2, Lines, SyntaxHighlighter};
use mend_core::compare::{
    ConflictBlock, LineDiff, Navigation, Refusal, Replacement, RightSide, Side, WordMarks,
    change_counter, diff_lines, diff_words_all, find_conflicts, next_change, previous_change,
    sync_row, take_change,
};
use mend_core::review::{
    Indent, IndentSettings, ReadOnlyReason, RediffTiming, TextDigest, detect_indent, rediff_timing,
    reload_position,
};

use super::Loaded;
use super::conflict::ConflictView;
use super::edit::{Anchors, clamp_column};
use super::scroll::{Linked, LongestLines, WheelHold};
use crate::app::clipboard::Clipboard;

/// A file's two buffers and their comparison. It is kept for the whole session, so the right
/// buffer's edits, its undo history and its `●` survive opening another file (D017).
pub(super) struct FileView {
    /// The left side's text, which changes only when a refresh finds the left side moved (D047).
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
    /// The shared horizontal offset a sideways wheel step holds past a cursor (D063, Q235).
    pub(super) wheel_hold: WheelHold,
    /// Where each buffer's longest line ends, measured for sideways wheel steps (D063); `None`
    /// until first measured and after a buffer is replaced.
    pub(super) longest: Option<LongestLines>,
    /// The indentation editing follows, detected when the file opened (D057, D063).
    pub(super) indent: Indent,
    /// The right buffer is an unmerged file, whose conflict blocks are found (D042, D061).
    pub(super) markers: bool,
    /// The conflict blocks of the right buffer, found again with each edit; empty unless
    /// `markers` (D042).
    pub(super) blocks: Vec<ConflictBlock>,
    /// The versions of an unmerged file the left pane cycles through; `None` for any other row,
    /// a recovery row of an unmerged file included (D042, D061).
    pub(super) conflict: Option<ConflictView>,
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
        let mut left = limited_buffer(&loaded.left);
        let mut right = limited_buffer(&loaded.right);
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
            wheel_hold: WheelHold::default(),
            longest: None,
            indent,
            markers: false,
            blocks: Vec::new(),
            conflict: None,
        };
        view.rediff();
        view
    }

    /// Marks the right buffer as an unmerged file, so that its conflict blocks are found and
    /// kept up to date (D042, D061).
    pub(super) fn recognise_markers(&mut self) {
        self.markers = true;
        self.blocks = find_conflicts(&self.right.lines.to_string());
    }

    /// Gives both panes `clipboard`, the one every pane shares (D049).
    pub(super) fn share_clipboard(&mut self, clipboard: &Clipboard) {
        self.left.set_clipboard(clipboard.clone());
        self.right.set_clipboard(clipboard.clone());
    }

    /// Compares the buffers again, after the right one changed.
    pub(super) fn rediff(&mut self) {
        let right = self.right.lines.to_string();
        self.diff = diff_lines(&self.left_text, &right);
        self.words = diff_words_all(&self.left_text, &right, &self.diff.changes);
        if self.markers {
            self.blocks = find_conflicts(&right);
        }
    }

    /// Compares again at once when a large buffer's delayed comparison is pending, so that what
    /// an action reads matches the text it changes (D052).
    pub(super) fn rediff_now(&mut self) {
        if self.rediff_due.take().is_some() {
            self.rediff();
        }
    }

    /// The left side's text.
    pub(super) fn left_text(&self) -> &str {
        &self.left_text
    }

    /// Takes the right buffer's edits into account once its revision has changed: the buffer is
    /// unsaved unless its text hashes as the text last read or saved (D017, D063), and the
    /// comparison is recomputed at once for a file of up to 1 MB, else 100 ms after `now`
    /// (D052); the conflict blocks of an unmerged file are found again at once either way. Keys
    /// that leave the revision alone cost nothing; an edit hashes, measures and, in an unmerged
    /// file, scans the whole buffer, O(size) per edit.
    pub(super) fn note_edits(&mut self, now: Duration) {
        if !self.note_revision() {
            return;
        }
        let size = byte_len(&self.right.lines).max(self.left_text.len() as u64);
        match rediff_timing(size) {
            RediffTiming::AfterEveryEdit => {
                self.rediff_due = None;
                self.rediff();
            }
            RediffTiming::After(delay) => {
                self.rediff_due = Some(now.saturating_add(delay));
                if self.markers {
                    // The conflict counter reads the blocks of the text as edited while the
                    // comparison waits (D052, D063).
                    self.blocks = find_conflicts(&self.right.lines.to_string());
                }
            }
        }
    }

    /// Records the right buffer's revision; when it has changed the buffer is unsaved unless its
    /// text hashes as the text last read or saved (D017, D063). Says whether it changed.
    fn note_revision(&mut self) -> bool {
        let revision = self.right.revision();
        if revision == self.revision {
            return false;
        }
        self.revision = revision;
        self.unsaved = text_digest(&self.right.lines) != self.clean_digest;
        true
    }

    /// The right buffer's revision, which changes with every edit (D063).
    pub(super) fn right_revision(&self) -> u64 {
        self.right.revision()
    }

    /// Records that the right buffer's text is now the file's text, as after a save: the buffer
    /// is clean until it is edited again (D017, D063).
    pub(super) fn mark_saved(&mut self) {
        self.clean_digest = text_digest(&self.right.lines);
        self.revision = self.right.revision();
        self.unsaved = false;
    }

    /// Replaces the right buffer with `text` read from disk, which may be edited unless
    /// `read_only` says why not: the undo history and the edits are dropped, and the cursor and
    /// scroll stay on the same line numbers, clamped to the new length (D018, D058). The new
    /// buffer shares `clipboard`, the application's, when one is installed (D049).
    pub(super) fn reload_right(
        &mut self,
        text: &str,
        read_only: Option<ReadOnlyReason>,
        clipboard: Option<&Clipboard>,
    ) {
        self.right = reloaded(&self.right, text, clipboard);
        self.right_read_only = read_only;
        self.mark_saved();
        self.compare_reloaded();
    }

    /// Replaces the left buffer with `text`, the left side read again after it moved, keeping
    /// its cursor and scroll lines as [`FileView::reload_right`] does; the right buffer and its
    /// edits stay (D018, D047).
    pub(super) fn reload_left(&mut self, text: String, clipboard: Option<&Clipboard>) {
        self.left = reloaded(&self.left, &text, clipboard);
        self.left_text = text;
        self.compare_reloaded();
    }

    /// Compares the buffers again once one of them was replaced: the places and selections that
    /// named the old text are dropped.
    fn compare_reloaded(&mut self) {
        self.current = None;
        self.rediff_due = None;
        self.anchors = Anchors::default();
        self.linked = None;
        self.wheel_hold.release();
        // A new buffer may start again at an earlier revision.
        self.longest = None;
        self.rediff();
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
        self.wheel_hold.release();
    }

    /// `next-change` (`forward`) or `previous-change` in the pane on `side`, `rows` high: its
    /// cursor goes to the change's first line, or to the row above a gap, scrolled onto the sync
    /// row unless an end of the file clamps the pane; the other pane follows when the panes are
    /// next linked (D045, D046).
    pub(super) fn move_to_change(&mut self, side: Side, forward: bool, rows: usize) -> Navigation {
        let row = self.pane(side).cursor.row;
        let navigation = if forward {
            next_change(&self.diff, side, row, self.current)
        } else {
            previous_change(&self.diff, side, row, self.current)
        };
        if let Navigation::Moved { line, change } = navigation {
            self.current = Some(change);
            self.go_to_row(side, line, rows);
        }
        navigation
    }

    /// Puts the cursor of the pane on `side`, `rows` high, on `line`, scrolled onto the sync row
    /// unless an end of the file clamps the pane; the other pane follows when the panes are next
    /// linked (D045, D046).
    pub(super) fn go_to_row(&mut self, side: Side, line: usize, rows: usize) {
        let last_offset = self.line_count(side).saturating_sub(rows);
        let offset = line.saturating_sub(sync_row(rows)).min(last_offset);
        let state = self.pane_mut(side);
        let (x, _) = state.viewport_offset();
        state.set_viewport_offset(x, offset);
        state.cursor = Index2::new(line, 0);
    }

    /// `take-change` or `put-change` from the pane on `side`: replaces the right lines of the
    /// change under its cursor with the left ones as one undo step, the right cursor on the first
    /// replaced line or the row above, and compares again at once (D046, D063).
    pub(super) fn take_change(&mut self, side: Side, right: RightSide) -> Result<(), Refusal> {
        self.rediff_now();
        let left: Vec<&str> = text_lines(&self.left_text).collect();
        let row = self.pane(side).cursor.row;
        let replacement = take_change(&self.diff, side, row, self.current, &left, right)?;
        self.replace_right(replacement);
        Ok(())
    }

    /// Applies `replacement` to the right buffer as one undo step, the right cursor where it
    /// says, and compares again at once (D046, D063).
    pub(super) fn replace_right(&mut self, replacement: Replacement) {
        self.right.capture();
        // A selection or visual range named lines that are being replaced (D046).
        self.take_selection(Side::Right);
        if self.right.mode == EditorMode::Visual {
            self.right.mode = EditorMode::Normal;
        }
        replace_rows(&mut self.right.lines, replacement.range, &replacement.lines);
        self.right.cursor = Index2::new(replacement.cursor, 0);
        // The change list is new, so the change last navigated to no longer names one.
        self.current = None;
        self.note_revision();
        self.rediff();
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

/// The most undo steps a buffer keeps (D056).
const MAX_UNDO_STEPS: usize = 100;

/// The largest total size of a buffer's undo copies, 100 MB (D056).
const MAX_UNDO_BYTES: usize = 100_000_000;

/// A buffer holding `text`, with D056's limits on its undo history.
fn limited_buffer(text: &str) -> EditorState {
    let mut state = EditorState::new(Lines::from(text));
    state.set_max_undo_steps(MAX_UNDO_STEPS);
    state.set_max_undo_bytes(Some(MAX_UNDO_BYTES));
    state
}

/// A buffer of `text` in place of `old`: in its mode (visual becomes normal), with the cursor and
/// scroll on the same line numbers clamped to the new length (D058), sharing `clipboard`. The
/// length counts the text's lines, so a final newline does not count the empty row after it.
fn reloaded(old: &EditorState, text: &str, clipboard: Option<&Clipboard>) -> EditorState {
    let mut state = limited_buffer(text);
    state.mode = match old.mode {
        EditorMode::Visual => EditorMode::Normal,
        mode => mode,
    };
    let (x, y) = old.viewport_offset();
    let kept = reload_position(old.cursor.row + 1, y + 1, text_lines(text).count());
    state.cursor = Index2::new(kept.cursor_line - 1, old.cursor.col);
    clamp_column(&mut state);
    state.set_viewport_offset(x, kept.first_visible_line - 1);
    if let Some(clipboard) = clipboard {
        state.set_clipboard(clipboard.clone());
    }
    state
}

/// Replaces the rows `range` of `lines`, clamped to the rows there are, with `new`, keeping the
/// rows after them.
fn replace_rows(lines: &mut Lines, range: Range<usize>, new: &[String]) {
    let start = range.start.min(lines.len());
    let end = range.end.clamp(start, lines.len());
    let mut tail = lines.extract_rows(start..);
    // The first `end - start` rows of the tail are the replaced ones, dropped here.
    drop(tail.extract_rows(..end - start));
    let rows: Vec<Vec<char>> = new.iter().map(|line| line.chars().collect()).collect();
    lines.append(&mut Lines::new(rows));
    lines.append(&mut tail);
}

/// The lines of `text` as the comparison counts them: split at `\n` only, a final newline ending
/// the last line, none in an empty text (D026, D043).
pub(super) fn text_lines(text: &str) -> impl Iterator<Item = &str> {
    let body = text.strip_suffix('\n').unwrap_or(text);
    (!text.is_empty())
        .then(|| body.split('\n'))
        .into_iter()
        .flatten()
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
