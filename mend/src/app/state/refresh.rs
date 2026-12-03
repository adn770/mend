//! The refresh command and the refresh on focus regained: the review is listed again, the left
//! side resolved again and the shown file checked on disk, keeping the user's place and unsaved
//! work (S053; D018, D034, D047, D058, D063).

use std::path::PathBuf;

use mend_core::git::ResolvedBase;

use super::{App, FileKey, Placeholder};
use crate::app::loader::{HeldRefresh, Refreshed};
use crate::ui::status::Message;
use crate::ui::summary::Notice;

impl App {
    /// `refresh`, also run when the terminal window regains focus: lists the review again, picks
    /// up a moved left side, retries files whose reading timed out and checks the shown file as
    /// when it is shown (D018, D034, D058, D063). Files with unsaved edits keep them.
    pub(super) fn refresh(&mut self) {
        // History mode reads its walk again instead (D076).
        if self.refresh_walk() {
            return;
        }
        let Refreshed {
            listing: relisted,
            base_moved,
            held,
        } = match self.loader.relist() {
            Ok(refreshed) => refreshed,
            Err(error) => {
                self.status.show(Message::Error(error));
                return;
            }
        };
        if base_moved {
            self.take_moved_base(relisted.base);
        }
        if let Some(held) = held {
            self.take_held(held);
        }
        self.retry_timed_out();
        let unsaved: Vec<PathBuf> = self
            .unsaved_keys()
            .into_iter()
            .filter(|key| !key.recovered)
            .map(|key| key.path)
            .collect();
        let recovered = self.offered_paths();
        self.model
            .refresh(&relisted.entries, &relisted.unmerged, &recovered, &unsaved);
        self.forget_resolved_conflicts();
        self.show_after_refresh();
    }

    /// Takes the left side `base`, which resolves to another commit than before: its title
    /// changes and every file is read again when next shown, and the shown one at once (D047).
    fn take_moved_base(&mut self, base: ResolvedBase) {
        self.sides.left = base.title;
        let kept = self
            .files
            .keys()
            .filter(|key| !key.recovered)
            .map(|key| key.path.clone());
        self.rereads.only_left(kept);
        self.requested.clear();
        self.placeholders.clear();
    }

    /// Takes what a refresh read again of the sides the loader holds: the `--no-index` entries,
    /// which titles and saving follow, and the files whose right side changed (S059 AC15).
    fn take_held(&mut self, held: HeldRefresh) {
        let HeldRefresh {
            entries,
            right_changed,
        } = held;
        self.set_no_index_entries(entries);
        for path in right_changed {
            self.reread_right(path);
        }
    }

    /// Reads the right side of `path` again when it is next shown, its contents having changed
    /// in the loader (S059 AC15). A right side checked on disk is left to that check, which keeps
    /// unsaved edits (D018); one that is not is read-only, so it has none to keep.
    fn reread_right(&mut self, path: PathBuf) {
        let key = FileKey::review(path);
        let unshown = self.placeholders.remove(&key).is_some();
        let held = !self.disks.contains_key(&key)
            && self.files.get(&key).is_some_and(|view| !view.unsaved);
        if unshown || held {
            self.requested.remove(&key.path);
        }
        if held {
            self.rereads.right(key.path);
        }
    }

    /// Forgets the files whose reading timed out, so that they are read again when shown (D034).
    fn retry_timed_out(&mut self) {
        let timed_out = Placeholder::Notice(Notice::GitTimedOut);
        let keys: Vec<FileKey> = self
            .placeholders
            .iter()
            .filter(|(_, placeholder)| **placeholder == timed_out)
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            self.placeholders.remove(&key);
            self.requested.remove(&key.path);
        }
    }

    /// The shown file after the list was rebuilt: checked on disk while it is still listed, else
    /// the selection, which has moved, is opened, the focus staying where it was (D058).
    fn show_after_refresh(&mut self) {
        match self.open.clone() {
            Some(open) if self.row_index(&open).is_some() => {
                if self.files.contains_key(&open) {
                    self.check_shown(&open);
                }
                self.request(&open);
            }
            _ => {
                let focus = self.focus;
                self.open_selected();
                self.set_focus(focus);
            }
        }
    }
}
