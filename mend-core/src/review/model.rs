//! The review model: the entries under review, their groups and order, the file filter and the
//! selection kept across refreshes (D011, D042, D044, D058, D059, D061, D063).

use std::path::{Path, PathBuf};

use crate::git::{ChangedFile, UnmergedFile};

use super::recovery::RecoveredFile;

/// The status code of one entry (D011, D042, D044).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryStatus {
    /// `M`: modified.
    Modified,
    /// `A`: added.
    Added,
    /// `D`: deleted.
    Deleted,
    /// `R`: renamed.
    Renamed,
    /// `C`: copied.
    Copied,
    /// `T`: the kind of the file changed.
    TypeChanged,
    /// `?`: untracked.
    Untracked,
    /// `U`: unmerged, with conflict markers (or not yet known to be clean).
    Unmerged,
    /// `✓`: unmerged, saved with no markers left.
    Resolved,
    /// `!`: a recovery copy of unsaved edits.
    Recovered,
}

impl EntryStatus {
    /// The one-character code the sidebar shows.
    pub fn code(self) -> char {
        todo!("S021")
    }
}

/// One row of the review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewEntry {
    /// The entry's status code.
    pub status: EntryStatus,
    /// The path relative to the repository root (the new path of a rename or copy).
    pub path: PathBuf,
    /// For a rename or copy, the path of its source.
    pub old_path: Option<PathBuf>,
    /// Whether the file left the list while it still has unsaved edits (D058).
    pub no_longer_changed: bool,
}

/// The list of files under review, its filter and its selection.
#[derive(Debug, Default)]
pub struct ReviewModel {}

impl ReviewModel {
    /// An empty model with no filter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuilds the list from the three sources and recomputes groups and order (D061).
    /// `unsaved` names the paths whose buffers have unsaved edits (D058).
    pub fn refresh(
        &mut self,
        changes: &[ChangedFile],
        unmerged: &[UnmergedFile],
        recovered: &[RecoveredFile],
        unsaved: &[PathBuf],
    ) {
        let _ = (changes, unmerged, recovered, unsaved);
        todo!("S021")
    }

    /// The rows the filter keeps, in list order.
    pub fn rows(&self) -> Vec<&ReviewEntry> {
        todo!("S021")
    }

    /// The selected row, if any row is shown.
    pub fn selected(&self) -> Option<&ReviewEntry> {
        todo!("S021")
    }

    /// Selects the first shown row whose path is `path`; false when there is none.
    pub fn select_path(&mut self, path: &Path) -> bool {
        let _ = path;
        todo!("S021")
    }

    /// Sets the file filter and selects the first row it keeps (D059).
    pub fn set_filter(&mut self, text: &str) {
        let _ = text;
        todo!("S021")
    }

    /// Clears the file filter.
    pub fn clear_filter(&mut self) {
        todo!("S021")
    }

    /// The active filter text, empty when none.
    pub fn filter(&self) -> &str {
        todo!("S021")
    }

    /// Selects the next shown row; stays on the last one.
    pub fn next_file(&mut self) {
        todo!("S021")
    }

    /// Selects the previous shown row; stays on the first one.
    pub fn previous_file(&mut self) {
        todo!("S021")
    }

    /// Records whether the unmerged file at `path` still has conflict markers: without them its
    /// row shows `✓`, with them `U` (D042). Other paths are ignored.
    pub fn set_has_markers(&mut self, path: &Path, has_markers: bool) {
        let _ = (path, has_markers);
        todo!("S021")
    }
}
