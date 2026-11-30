//! The review model: the entries under review, their groups and order, the file filter and the
//! selection kept across refreshes (D011, D042, D044, D058, D059, D061, D063).

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use crate::git::{ChangeStatus, ChangedFile, UnmergedFile};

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
        match self {
            EntryStatus::Modified => 'M',
            EntryStatus::Added => 'A',
            EntryStatus::Deleted => 'D',
            EntryStatus::Renamed => 'R',
            EntryStatus::Copied => 'C',
            EntryStatus::TypeChanged => 'T',
            EntryStatus::Untracked => '?',
            EntryStatus::Unmerged => 'U',
            EntryStatus::Resolved => '✓',
            EntryStatus::Recovered => '!',
        }
    }

    /// The sidebar group of an entry with this status (D061).
    fn group(self) -> Group {
        match self {
            EntryStatus::Recovered => Group::Recovered,
            EntryStatus::Unmerged | EntryStatus::Resolved => Group::Unmerged,
            _ => Group::Other,
        }
    }
}

/// The sidebar groups, declared top to bottom so that their order is the sidebar's (D061).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    /// Recovered files (`!`).
    Recovered,
    /// Unmerged files, `U` and `✓` together.
    Unmerged,
    /// Every other file.
    Other,
}

impl From<ChangeStatus> for EntryStatus {
    fn from(status: ChangeStatus) -> Self {
        match status {
            ChangeStatus::Modified => EntryStatus::Modified,
            ChangeStatus::Added => EntryStatus::Added,
            ChangeStatus::Deleted => EntryStatus::Deleted,
            ChangeStatus::Renamed => EntryStatus::Renamed,
            ChangeStatus::Copied => EntryStatus::Copied,
            ChangeStatus::TypeChanged => EntryStatus::TypeChanged,
            ChangeStatus::Untracked => EntryStatus::Untracked,
        }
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

impl ReviewEntry {
    fn new(status: EntryStatus, path: &Path, old_path: Option<&Path>) -> Self {
        ReviewEntry {
            status,
            path: path.to_path_buf(),
            old_path: old_path.map(Path::to_path_buf),
            no_longer_changed: false,
        }
    }

    /// What identifies a row across refreshes: its path, and whether it is the recovery row of
    /// that path (a file with a recovery copy is listed twice, D063).
    fn key(&self) -> RowKey {
        RowKey {
            path: self.path.clone(),
            recovered: self.status == EntryStatus::Recovered,
        }
    }

    /// Whether the path or the old path contains `needle`, which is already in lower case (D059).
    fn matches(&self, needle: &str) -> bool {
        let contains = |p: &Path| p.to_string_lossy().to_lowercase().contains(needle);
        contains(&self.path) || self.old_path.as_deref().is_some_and(contains)
    }

    /// The sort key: the group, then the path in byte order as git sorts paths (D061).
    fn order(&self) -> (Group, &[u8]) {
        (
            self.status.group(),
            self.path.as_os_str().as_encoded_bytes(),
        )
    }
}

/// The identity of a row across refreshes: its path and whether it is that path's `!` row.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct RowKey {
    path: PathBuf,
    recovered: bool,
}

/// The list of files under review, its filter and its selection.
#[derive(Debug, Default)]
pub struct ReviewModel {
    /// Every entry, in sidebar order.
    entries: Vec<ReviewEntry>,
    /// Unmerged paths saved with no conflict markers left (`✓`, D042).
    resolved: BTreeSet<PathBuf>,
    /// The filter text as typed; empty when none.
    filter: String,
    /// The selected row.
    selected: Option<RowKey>,
}

impl ReviewModel {
    /// An empty model with no filter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuilds the list from the three sources and recomputes groups and order (D061).
    /// `recovered` names the paths of the recovery copies listed as `!` entries; the model needs
    /// no more than their paths (D044, D058). `unsaved` names the paths whose buffers have
    /// unsaved edits (D058).
    pub fn refresh(
        &mut self,
        changes: &[ChangedFile],
        unmerged: &[UnmergedFile],
        recovered: &[PathBuf],
        unsaved: &[PathBuf],
    ) {
        let unmerged_paths: HashSet<&Path> = unmerged.iter().map(|u| u.path.as_path()).collect();
        // The `✓` state ends once the file is no longer unmerged (D058).
        self.resolved
            .retain(|path| unmerged_paths.contains(path.as_path()));

        let mut entries: Vec<ReviewEntry> = recovered
            .iter()
            .map(|r| ReviewEntry::new(EntryStatus::Recovered, r, None))
            .collect();
        entries.extend(unmerged.iter().map(|u| {
            let status = if self.resolved.contains(&u.path) {
                EntryStatus::Resolved
            } else {
                EntryStatus::Unmerged
            };
            ReviewEntry::new(status, &u.path, None)
        }));
        // `git diff HEAD` also lists a conflicted file as `M`; only its `U` entry is kept (D042).
        entries.extend(
            changes
                .iter()
                .filter(|c| !unmerged_paths.contains(c.path.as_path()))
                .map(|c| ReviewEntry::new(c.status.into(), &c.path, c.old_path.as_deref())),
        );

        // An open file that left the list stays while it has unsaved edits (D058, D063). A kept
        // unmerged file is no longer a conflict: it stays as an ordinary `M` row.
        let unsaved: HashSet<&Path> = unsaved.iter().map(PathBuf::as_path).collect();
        let listed: HashSet<RowKey> = entries.iter().map(ReviewEntry::key).collect();
        let kept: Vec<ReviewEntry> = self
            .entries
            .iter()
            .filter(|old| {
                old.status != EntryStatus::Recovered && unsaved.contains(old.path.as_path())
            })
            .filter(|old| !listed.contains(&old.key()))
            .map(|old| {
                let status = match old.status {
                    EntryStatus::Unmerged | EntryStatus::Resolved => EntryStatus::Modified,
                    status => status,
                };
                ReviewEntry {
                    status,
                    no_longer_changed: true,
                    ..old.clone()
                }
            })
            .collect();
        entries.extend(kept);
        entries.sort_by(|a, b| a.order().cmp(&b.order()));

        let previous = std::mem::replace(&mut self.entries, entries);
        self.selected = self.selection_after_refresh(&previous);
    }

    /// The selection once the list is rebuilt: the same file by path if it is still shown,
    /// otherwise the first shown row that follows the place where the removed row would sit in
    /// the new order, or the last shown row when none follows (D058, D063).
    fn selection_after_refresh(&self, previous: &[ReviewEntry]) -> Option<RowKey> {
        let shown = self.rows();
        let Some(selected) = &self.selected else {
            return shown.first().map(|e| e.key());
        };
        if shown.iter().any(|e| &e.key() == selected) {
            return Some(selected.clone());
        }
        let removed = previous.iter().find(|e| &e.key() == selected);
        removed
            .and_then(|removed| shown.iter().find(|e| e.order() > removed.order()))
            .or_else(|| shown.last())
            .map(|e| e.key())
    }

    /// The rows the filter keeps, in list order.
    pub fn rows(&self) -> Vec<&ReviewEntry> {
        let needle = self.filter.to_lowercase();
        self.entries.iter().filter(|e| e.matches(&needle)).collect()
    }

    /// The keys of the rows the filter keeps, in list order.
    fn shown_keys(&self) -> Vec<RowKey> {
        self.rows().into_iter().map(ReviewEntry::key).collect()
    }

    /// The selected row, if any row is shown.
    pub fn selected(&self) -> Option<&ReviewEntry> {
        let selected = self.selected.as_ref()?;
        self.rows().into_iter().find(|e| &e.key() == selected)
    }

    /// Selects the first shown row whose path is `path`; false when there is none.
    pub fn select_path(&mut self, path: &Path) -> bool {
        let found = self
            .rows()
            .into_iter()
            .find(|e| e.path == path)
            .map(ReviewEntry::key);
        if let Some(key) = found {
            self.selected = Some(key);
            true
        } else {
            false
        }
    }

    /// Sets the file filter and selects the first row it keeps (D059).
    pub fn set_filter(&mut self, text: &str) {
        self.filter = text.to_string();
        self.selected = self.rows().first().map(|e| e.key());
    }

    /// Clears the file filter.
    pub fn clear_filter(&mut self) {
        self.filter.clear();
        if self.selected().is_none() {
            self.selected = self.rows().first().map(|e| e.key());
        }
    }

    /// The active filter text, empty when none.
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Selects the next shown row; stays on the last one.
    pub fn next_file(&mut self) {
        self.step(1);
    }

    /// Selects the previous shown row; stays on the first one.
    pub fn previous_file(&mut self) {
        self.step(-1);
    }

    /// Selects the first shown row (D055).
    pub fn select_first(&mut self) {
        self.step(isize::MIN);
    }

    /// Selects the last shown row (D055).
    pub fn select_last(&mut self) {
        self.step(isize::MAX);
    }

    /// Selects the shown row at `index`, counted from 0 in list order; false when there is none.
    /// Unlike [`ReviewModel::select_path`] it tells apart two rows of the same path.
    pub fn select_row(&mut self, index: usize) -> bool {
        match self.shown_keys().into_iter().nth(index) {
            Some(key) => {
                self.selected = Some(key);
                true
            }
            None => false,
        }
    }

    /// Moves the selection `delta` shown rows, clamped to the first and last of them (D059).
    fn step(&mut self, delta: isize) {
        let shown = self.shown_keys();
        let Some(last) = shown.len().checked_sub(1) else {
            return;
        };
        let index = match self
            .selected
            .as_ref()
            .and_then(|s| shown.iter().position(|k| k == s))
        {
            Some(i) => i.saturating_add_signed(delta).min(last),
            None => 0,
        };
        self.selected = Some(shown[index].clone());
    }

    /// Removes the recovery row (`!`) of `path`, once its copy has been saved or discarded
    /// (D044, D063). A selected row that leaves the list moves the selection as a refresh does.
    /// Says whether there was such a row.
    pub fn remove_recovered(&mut self, path: &Path) -> bool {
        let before = self.entries.len();
        let previous = self.entries.clone();
        self.entries
            .retain(|e| !(e.status == EntryStatus::Recovered && e.path == path));
        if self.entries.len() == before {
            return false;
        }
        self.selected = self.selection_after_refresh(&previous);
        true
    }

    /// Records whether the unmerged file at `path` still has conflict markers: without them its
    /// row shows `✓`, with them `U` (D042). Other paths are ignored.
    pub fn set_has_markers(&mut self, path: &Path, has_markers: bool) {
        let Some(entry) = self.entries.iter_mut().find(|e| {
            e.path == path
                && !e.no_longer_changed
                && matches!(e.status, EntryStatus::Unmerged | EntryStatus::Resolved)
        }) else {
            return;
        };
        if has_markers {
            entry.status = EntryStatus::Unmerged;
            self.resolved.remove(path);
        } else {
            entry.status = EntryStatus::Resolved;
            self.resolved.insert(path.to_path_buf());
        }
    }
}
