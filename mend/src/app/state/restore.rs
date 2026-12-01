//! Restoring a deleted file from the sidebar: `restore-file` brings the selected file back from
//! the comparison's left side without asking, then refreshes the review (S057; D041, D050, D061,
//! D063).

use std::path::PathBuf;

use mend_core::git::RestoreError;
use mend_core::review::EntryStatus;

use super::no_index::NOT_AVAILABLE;
use super::{App, FileKey};
use crate::ui::status::Message;

impl App {
    /// `restore-file` on the selected row: refused under `--no-index`, under `--staged` and for
    /// any status but deleted, saying why (D006, D048, D061); otherwise the file is restored and
    /// the review refreshed (D018, D041). A failure is an error that stays until `esc` (D050,
    /// D063).
    pub(super) fn restore_file(&mut self) {
        let Some(entry) = self.model.selected() else {
            return;
        };
        // There is no left side to restore from outside a repository (D048, D061).
        if self.no_index.is_some() {
            self.status.show(Message::Info(NOT_AVAILABLE.to_string()));
            return;
        }
        // `--staged` is refused first, before the status is looked at, in the same order as
        // `mend_core::git::restore_deleted`: keep the two in step. The check is repeated here so
        // a refusal is an info message and never reaches the loader.
        let refusal = if self.staged {
            Some(RestoreError::Staged)
        } else if entry.status != EntryStatus::Deleted {
            Some(RestoreError::NotDeleted)
        } else {
            None
        };
        if let Some(refusal) = refusal {
            self.status.show(Message::Info(refusal.to_string()));
            return;
        }
        let path = entry.path.clone();
        if let Err(error) = self.loader.restore(&path) {
            self.status.show(Message::Error(format!(
                "cannot restore {}: {error}",
                path.display()
            )));
            return;
        }
        self.forget_restored(path);
        self.refresh();
    }

    /// Drops what was read of the restored `path`, an empty right side that no longer matches
    /// the disk, so the refresh reads the file again if it is still listed (D041).
    fn forget_restored(&mut self, path: PathBuf) {
        let key = FileKey::review(path);
        self.files.remove(&key);
        self.disks.remove(&key);
        self.placeholders.remove(&key);
        self.requested.remove(&key.path);
    }
}
