//! Conflict resolution in the two-pane view: the left pane cycles through the versions of an
//! unmerged file, and the actions on the conflict block under the cursor move between blocks,
//! take the left pane's version of a block or take both sides (S056; D042, D046, D061, D063).

use std::path::Path;

use mend_core::compare::{
    ConflictBlock, ConflictNavigation, RightSide, Side, conflict_counter, conflicts_remain_message,
    find_conflicts, next_conflict, previous_conflict, take_both, take_conflict_block,
};
use mend_core::git::ConflictSide;
use mend_core::review::EntryStatus;

use super::file::{FileView, text_lines};
use super::{App, FileKey};
use crate::app::loader::ConflictVersions;
use crate::ui::status::Message;

/// The order `cycle-conflict-side` goes through the versions (D042).
const CYCLE: [ConflictSide; 3] = [
    ConflictSide::Ours,
    ConflictSide::Theirs,
    ConflictSide::Ancestor,
];

/// What `take-change` found under the right pane's cursor in a file with conflict blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BlockTake {
    /// The cursor is outside every block: the ordinary `take-change` applies (D061).
    OutsideBlocks,
    /// The cursor is inside a block, which was taken, or the refusal shown (D042).
    Handled,
}

/// The versions of an unmerged file and the one the left pane shows (D042).
pub(super) struct ConflictView {
    versions: ConflictVersions,
    /// The version on the left; it may be missing only when the file opened on it (D063).
    side: ConflictSide,
}

impl ConflictView {
    /// The view of `versions`, on ours, as an unmerged file opens (D042).
    pub(super) fn new(versions: ConflictVersions) -> ConflictView {
        ConflictView {
            versions,
            side: ConflictSide::Ours,
        }
    }

    /// The text of the version on `side`, if it exists.
    fn version(&self, side: ConflictSide) -> Option<&String> {
        match side {
            ConflictSide::Ours => self.versions.ours.as_ref(),
            ConflictSide::Theirs => self.versions.theirs.as_ref(),
            ConflictSide::Ancestor => self.versions.ancestor.as_ref(),
        }
    }

    /// What git said when it failed to read the version on `side`, if it did (D063).
    fn unreadable(&self, side: ConflictSide) -> Option<&str> {
        self.versions
            .unreadable
            .iter()
            .find(|(unread, _)| *unread == side)
            .map(|(_, message)| message.as_str())
    }

    /// Whether the version on `side` exists, read or not: the cycle skips only the versions
    /// that do not exist (D042, D063).
    fn exists(&self, side: ConflictSide) -> bool {
        self.version(side).is_some() || self.unreadable(side).is_some()
    }

    /// The left pane's text: the version shown, empty when it is missing or unreadable (D063).
    pub(super) fn left_text(&self) -> String {
        self.version(self.side).cloned().unwrap_or_default()
    }

    /// The title of the version on `side` for the operation in progress (D042).
    fn label(&self, side: ConflictSide) -> &str {
        let labels = &self.versions.labels;
        match side {
            ConflictSide::Ours => &labels.ours,
            ConflictSide::Theirs => &labels.theirs,
            ConflictSide::Ancestor => &labels.ancestor,
        }
    }

    /// The left pane's title: the version's label, `(<side> unreadable)` for a version git
    /// failed to read, or `(no <side>)` for a missing one (D042, D061, D063).
    pub(super) fn title(&self) -> String {
        if self.version(self.side).is_some() {
            return self.label(self.side).to_string();
        }
        let role = role(self.side);
        if self.unreadable(self.side).is_some() {
            format!("({role} unreadable)")
        } else {
            format!("(no {role})")
        }
    }

    /// `cannot read <side>: <git's message>` when git failed to read the version shown (D063).
    pub(super) fn read_error(&self) -> Option<Message> {
        let message = self.unreadable(self.side)?;
        Some(Message::Error(format!(
            "cannot read {}: {message}",
            role(self.side)
        )))
    }

    /// Why a block cannot be taken from the left pane: `no <side> version to take` when the
    /// version shown is missing or unreadable (D063).
    fn take_refusal(&self) -> Option<String> {
        self.version(self.side)
            .is_none()
            .then(|| format!("no {} version to take", role(self.side)))
    }

    /// Moves to the next version that exists after the one shown, in the order ours, theirs,
    /// ancestor, wrapping round; says whether the version shown changed (D042, D063).
    fn cycle(&mut self) -> bool {
        let at = CYCLE
            .iter()
            .position(|&side| side == self.side)
            .unwrap_or(0);
        let next = (1..CYCLE.len())
            .filter_map(|step| CYCLE.get((at + step) % CYCLE.len()).copied())
            .find(|&side| self.exists(side));
        match next {
            Some(side) => {
                self.side = side;
                true
            }
            None => false,
        }
    }
}

/// The plain name of the version on `side`.
fn role(side: ConflictSide) -> &'static str {
    match side {
        ConflictSide::Ours => "ours",
        ConflictSide::Theirs => "theirs",
        ConflictSide::Ancestor => "ancestor",
    }
}

impl FileView {
    /// Stops treating the right buffer as an unmerged file: no blocks, no versions (D042).
    pub(super) fn forget_conflict(&mut self) {
        self.markers = false;
        self.blocks.clear();
        self.conflict = None;
    }

    /// The conflict block holding the right pane's cursor line, if any.
    fn block_under_cursor(&self) -> Option<&ConflictBlock> {
        let row = self.right.cursor.row;
        self.blocks.iter().find(|block| block.range.contains(&row))
    }
}

impl App {
    /// Whether `path` is listed as an unmerged file, `U` or `✓`, whose markers are recognised in
    /// the right pane of each of its rows (D042, D061).
    pub(super) fn is_unmerged(&self, path: &Path) -> bool {
        self.model.rows().into_iter().any(|entry| {
            entry.path == path
                && matches!(entry.status, EntryStatus::Unmerged | EntryStatus::Resolved)
        })
    }

    /// After a refresh, the files no longer unmerged, staged outside mend, compare as any other
    /// file: their blocks are no longer recognised, and the left pane of a review row is read
    /// again from the left side when next shown (D042, D047).
    pub(super) fn forget_resolved_conflicts(&mut self) {
        let resolved: Vec<FileKey> = self
            .files
            .iter()
            .filter(|(key, view)| view.markers && !self.is_unmerged(&key.path))
            .map(|(key, _)| key.clone())
            .collect();
        for key in resolved {
            if let Some(view) = self.files.get_mut(&key) {
                view.forget_conflict();
            }
            if !key.recovered {
                self.left_rereads.insert(key.path.clone());
                self.requested.remove(&key.path);
            }
        }
    }

    /// `cycle-conflict-side`: the left pane shows the next version of the unmerged file that
    /// exists; a file without versions is left alone (D042).
    pub(super) fn cycle_conflict_side(&mut self) {
        let Some(key) = self.open.clone() else {
            return;
        };
        let clipboard = self.clipboard.clone();
        let Some(view) = self.files.get_mut(&key) else {
            return;
        };
        let Some(conflict) = view.conflict.as_mut() else {
            return;
        };
        if !conflict.cycle() {
            return;
        }
        let text = conflict.left_text();
        let read_error = conflict.read_error();
        view.reload_left(text, clipboard.as_ref());
        self.buffers_replaced(&key);
        if let Some(message) = read_error {
            self.status.show(message);
        }
    }

    /// `next-conflict` (`forward`) or `previous-conflict`: the right pane's cursor goes to the
    /// first line of the block, scrolled onto the sync row; otherwise the status line says why
    /// (D042, D045, D063).
    pub(super) fn step_conflict(&mut self, forward: bool) {
        let rows = self.text_rows();
        let Some(view) = self.open_file_mut() else {
            return;
        };
        // A large buffer's pending comparison must match the blocks being stepped to (D052).
        view.rediff_now();
        let row = view.right.cursor.row;
        let navigation = if forward {
            next_conflict(&view.blocks, row)
        } else {
            previous_conflict(&view.blocks, row)
        };
        match navigation {
            ConflictNavigation::Moved { line, .. } => view.go_to_row(Side::Right, line, rows),
            ConflictNavigation::Stayed(stay) => {
                self.status.show(Message::Info(stay.message().to_string()))
            }
        }
    }

    /// `take-both`: the block under the right pane's cursor becomes its ours lines followed by
    /// its theirs lines, as one undo step; outside a block nothing happens (D042, D063).
    pub(super) fn take_both(&mut self) {
        if self.focused_side() != Some(Side::Right) || !self.right_writable() {
            return;
        }
        let Some(view) = self.open_file_mut() else {
            return;
        };
        view.rediff_now();
        let Some(block) = view.block_under_cursor() else {
            return;
        };
        let right = view.right.lines.to_string();
        let lines: Vec<&str> = text_lines(&right).collect();
        let Ok(replacement) = take_both(block, &lines) else {
            return;
        };
        view.replace_right(replacement);
        self.relink_panes();
    }

    /// Whether the open file's right side can be written to: editable and not deleted (D046).
    pub(super) fn right_writable(&self) -> bool {
        self.editable(Side::Right) && !self.open_deleted()
    }

    /// `take-change` with the right pane's cursor inside a conflict block: the whole block is
    /// replaced with the left pane's lines of its region, or the status line says why not
    /// (D042, D046, D063). Outside every block the action is the ordinary `take-change`.
    pub(super) fn take_conflict(&mut self, right: RightSide) -> BlockTake {
        let Some(view) = self.open_file_mut() else {
            return BlockTake::OutsideBlocks;
        };
        view.rediff_now();
        let Some(block) = view.block_under_cursor().map(|block| block.range.clone()) else {
            return BlockTake::OutsideBlocks;
        };
        // A missing or unreadable version has no lines of the block to give (D063).
        let refusal = view.conflict.as_ref().and_then(ConflictView::take_refusal);
        if let Some(refusal) = refusal {
            self.status.show(Message::Info(refusal));
            return BlockTake::Handled;
        }
        let left: Vec<&str> = text_lines(view.left_text()).collect();
        let taken = take_conflict_block(&view.diff, block, &left, right);
        match taken {
            Ok(replacement) => {
                view.replace_right(replacement);
                self.relink_panes();
            }
            Err(refusal) => self
                .status
                .show(Message::Info(refusal.message().to_string())),
        }
        BlockTake::Handled
    }

    /// The conflict counter `conflict j/k` of the open file, from the right pane's cursor;
    /// `None` for a file whose markers are not recognised (D042, D061).
    pub(super) fn conflict_position(&self) -> Option<(Option<usize>, usize)> {
        let view = self.open_file().filter(|view| view.markers)?;
        let counter = conflict_counter(&view.blocks, view.right.cursor.row);
        Some((counter.current, counter.total))
    }

    /// After the right buffer of the row `key`, holding `text`, was written: an unmerged file
    /// with blocks left warns how many remain and stays `U`; without any its row shows `✓` and
    /// the status line suggests `git add <path>`. mend never stages (D042, D063).
    pub(super) fn conflicts_saved(&mut self, key: &FileKey, text: &str) -> Option<Message> {
        if !self.files.get(key).is_some_and(|view| view.markers) {
            return None;
        }
        let remaining = find_conflicts(text).len();
        self.model.set_has_markers(&key.path, remaining > 0);
        let text = if remaining > 0 {
            conflicts_remain_message(remaining)
        } else {
            format!("git add {}", key.path.display())
        };
        Some(Message::Info(text))
    }
}
