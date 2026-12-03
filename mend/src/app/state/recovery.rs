//! Recovery copies in the application: written on a timer and on signals, deleted when no longer
//! needed, offered back at start as `!` entries (S052; D044, D063, D067).
//!
//! The copies of buffers with unsaved edits are published at the end of every event into
//! [`RecoveryCopies`], so that the hook, which runs on the signal thread or in the panic hook,
//! writes them without reaching into the application; the timer writes the same published copies
//! from [`App::poll`].

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use mend_core::review::{
    EntryStatus, FileForm, RecoveredFile, RecoveryError, RecoveryStore, decode, recovered_message,
};

use super::{App, FileKey, Loaded};
use crate::app::RecoveryHook;
use crate::ui::status::Message;

/// How often the copies of buffers with unsaved edits are written (D044).
pub(super) const RECOVERY_INTERVAL: Duration = Duration::from_secs(30);

/// The title of a `!` entry whose copy's time is unknown.
const RECOVERED: &str = "recovered";

/// The title of the left pane of a `!` entry: `recovered <date> <time>` from the copy's
/// modification time in `zone`, such as `recovered 2026-11-27 14:03` (D063, D067).
pub(super) fn recovered_title(modified: SystemTime, zone: &TimeZone) -> String {
    match Timestamp::try_from(modified) {
        Ok(time) => format!(
            "recovered {}",
            zone.to_datetime(time).strftime("%Y-%m-%d %H:%M")
        ),
        // A time outside the range jiff represents cannot be shown.
        Err(_) => RECOVERED.to_string(),
    }
}

/// The application's side of the recovery store (D044).
pub(super) struct Recovery {
    /// Where the copies go; `None` until [`App::set_recovery`] is called, and then nothing is
    /// written.
    store: Option<RecoveryStore>,
    /// The copies a previous run left, offered as `!` entries, by path. While a path is here its
    /// copy is pending: no copy of that file is written or deleted except by settling its `!` row
    /// (D063).
    offered: HashMap<PathBuf, Offered>,
    /// The copies the hook and the timer write, shared with the hook.
    shared: RecoveryCopies,
    /// The paths whose copies this session wrote, deleted on a normal quit (D063).
    written: HashSet<PathBuf>,
    /// When the timer next writes the copies; `None` until the first poll with a store.
    due: Option<Duration>,
    /// The zone the `recovered <date> <time>` title is shown in (D067).
    zone: TimeZone,
}

impl Recovery {
    /// Nothing to write yet; titles in the system's local zone, UTC when it cannot be read (D067).
    pub(super) fn new() -> Recovery {
        Recovery {
            store: None,
            offered: HashMap::new(),
            shared: RecoveryCopies::default(),
            written: HashSet::new(),
            due: None,
            zone: TimeZone::system(),
        }
    }
}

/// A copy a previous run left.
struct Offered {
    /// The recovered text, as the left pane shows it.
    text: String,
    /// The copy's modification time, for the left pane's title.
    modified: Option<SystemTime>,
}

/// The copies of the buffers with unsaved edits, as the application last published them, shared
/// with the hook that writes them on SIGHUP, SIGTERM and a panic (D044). It is made before the
/// terminal session, whose hook it gives, and handed to [`App::set_recovery`].
#[derive(Clone, Default)]
pub struct RecoveryCopies(Arc<Mutex<Published>>);

/// The published copies and where they go.
#[derive(Default)]
struct Published {
    store: Option<RecoveryStore>,
    /// Each row's right buffer with unsaved edits: what a save would write (D063).
    buffers: HashMap<FileKey, Copy>,
}

/// A published copy of a right buffer.
struct Copy {
    /// The copy's name in the store (S059 AC17).
    name: PathBuf,
    /// The buffer's revision when it was published, so an unchanged buffer is not copied again.
    revision: u64,
    text: String,
    form: FileForm,
}

impl RecoveryCopies {
    /// The hook of S045 that writes the copies at once.
    pub fn hook(&self) -> RecoveryHook {
        let copies = self.clone();
        Box::new(move || {
            copies.write_all();
        })
    }

    /// The published copies, also after a thread panicked while holding them: each is replaced
    /// whole, so none is ever half written.
    fn lock(&self) -> MutexGuard<'_, Published> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes every published copy through the store; gives the paths written. A copy that
    /// cannot be written is passed over: the others are still written, and the next timer tries
    /// again. The copies are taken out of the lock first, so a panic while writing cannot leave
    /// the panic hook waiting for it.
    fn write_all(&self) -> Vec<PathBuf> {
        let (store, copies) = {
            let published = self.lock();
            let Some(store) = published.store.clone() else {
                return Vec::new();
            };
            let copies: Vec<(PathBuf, PathBuf, String, FileForm)> = published
                .buffers
                .iter()
                .map(|(key, copy)| {
                    let (name, text, form) = (&copy.name, &copy.text, &copy.form);
                    (key.path.clone(), name.clone(), text.clone(), form.clone())
                })
                .collect();
            (store, copies)
        };
        copies
            .into_iter()
            .filter(|(_, name, text, form)| store.write(name, text, form).is_ok())
            .map(|(path, _, _, _)| path)
            .collect()
    }
}

impl App {
    /// Tells the application where its recovery copies go, offers the `copies` a previous run
    /// left there (the store's listing, from which the model's `!` rows were made) and publishes
    /// the copies of buffers with unsaved edits into `shared`, whose hook the terminal session
    /// holds. The status line gets the start-up message, and a `!` entry opens with the copy on
    /// the left. Call it right after [`App::new`], before the first [`App::poll`].
    pub fn set_recovery(
        &mut self,
        store: RecoveryStore,
        copies: Vec<RecoveredFile>,
        shared: RecoveryCopies,
    ) {
        if !copies.is_empty() {
            self.status
                .show(Message::Info(recovered_message(copies.len())));
        }
        for copy in copies {
            let modified = fs::metadata(store.dir().join(&copy.path))
                .and_then(|meta| meta.modified())
                .ok();
            let text = decode(&copy.content).text;
            let path = self.recovered_path(&copy.path);
            self.recovery
                .offered
                .insert(path, Offered { text, modified });
        }
        shared.lock().store = Some(store.clone());
        self.recovery.shared = shared;
        self.recovery.store = Some(store);
        // The `!` entry selected at start was opened before its copy was known.
        if let Some(open) = self.open.clone()
            && open.recovered
            && !self.files.contains_key(&open)
        {
            self.open_recovered(open);
        }
    }

    /// The hook that writes the copies this application publishes (S045).
    #[cfg(test)]
    pub fn recovery_hook(&self) -> RecoveryHook {
        self.recovery.shared.hook()
    }

    /// Replaces the time zone the `recovered <date> <time>` title is shown in; the real zone is
    /// the system's local one (D067). Only tests replace it.
    #[cfg(test)]
    pub fn set_time_zone(&mut self, zone: TimeZone) {
        self.recovery.zone = zone;
    }

    /// The paths of the copies still offered as `!` entries, as the review model lists them
    /// (D044, D058).
    pub(super) fn offered_paths(&self) -> Vec<PathBuf> {
        self.recovery.offered.keys().cloned().collect()
    }

    /// Opens the `!` entry `key`, which must be the open row: the copy on the left, the file on
    /// disk on the right (D044). Before the copies are known nothing opens.
    pub(super) fn open_recovered(&mut self, key: FileKey) {
        let Some(offered) = self.recovery.offered.get(&key.path) else {
            return;
        };
        let mut loaded = Loaded {
            path: key.path.clone(),
            left: offered.text.clone(),
            right: String::new(),
            right_read_only: None,
        };
        self.recovered_right(&mut loaded);
        self.insert_view(key, loaded);
    }

    /// The left title of the `!` entry of `path` (D063).
    pub(super) fn recovered_left_title(&self, path: &Path) -> String {
        self.recovery
            .offered
            .get(path)
            .and_then(|offered| offered.modified)
            .map_or_else(
                || RECOVERED.to_string(),
                |modified| recovered_title(modified, &self.recovery.zone),
            )
    }

    /// Publishes the copies of the buffers whose unsaved edits changed since the last event, and
    /// withdraws those of buffers that no longer have any. A file whose recovered copy is pending
    /// is not published, so its copy is never overwritten (D063). A buffer that cannot be saved
    /// (its file could not be recorded) has no form to write a copy with. After a normal quit
    /// nothing is published: the quit has settled every buffer (D044). While the history is shown
    /// the review's buffers, parked, cannot change, so their copies stay as published (D076).
    pub(super) fn publish_recovery(&mut self) {
        if self.recovery.store.is_none() || self.exit_code.is_some() || self.history.is_some() {
            return;
        }
        let offered = &self.recovery.offered;
        let protected = |key: &FileKey, unsaved: bool| unsaved && !offered.contains_key(&key.path);
        let mut published = self.recovery.shared.lock();
        published.buffers.retain(|key, _| {
            self.files
                .get(key)
                .is_some_and(|view| protected(key, view.unsaved))
        });
        for (key, view) in &self.files {
            if !protected(key, view.unsaved) {
                continue;
            }
            let revision = view.right_revision();
            if published
                .buffers
                .get(key)
                .is_some_and(|copy| copy.revision == revision)
            {
                continue;
            }
            let Some(Ok(disk)) = self.disks.get(key) else {
                continue;
            };
            let copy = Copy {
                name: self.copy_name(&key.path),
                revision,
                text: view.right.lines.to_string(),
                form: disk.form().clone(),
            };
            published.buffers.insert(key.clone(), copy);
        }
    }

    /// Writes the published copies every [`RECOVERY_INTERVAL`] of the injected clock (D044); not
    /// after a normal quit, whose copies are deleted.
    pub(super) fn recovery_timer(&mut self) {
        if self.recovery.store.is_none() || self.exit_code.is_some() {
            return;
        }
        let now = self.clock.now();
        let due = *self
            .recovery
            .due
            .get_or_insert(now.saturating_add(RECOVERY_INTERVAL));
        if now < due {
            return;
        }
        self.recovery.due = Some(now.saturating_add(RECOVERY_INTERVAL));
        let written = self.recovery.shared.write_all();
        self.recovery.written.extend(written);
    }

    /// After the right buffer of `key` was reloaded: this session's copy of it is no longer
    /// needed (D044). A pending recovered copy is not this session's, and stays.
    pub(super) fn copy_reloaded(&mut self, key: &FileKey) {
        let path = key.path.as_path();
        if self.recovery.offered.contains_key(path) || !self.recovery.written.contains(path) {
            return;
        }
        // A copy that cannot be deleted is offered again at the next start: nothing is lost.
        let _ = self.delete_copy(path);
    }

    /// After the right buffer of `key` was saved, or a `!` entry saved without edits: its copy is
    /// no longer needed, and a `!` entry leaves the list (D044, D063).
    pub(super) fn copy_settled(&mut self, key: &FileKey) {
        if !key.recovered {
            self.copy_reloaded(key);
            return;
        }
        // As above: an undeleted copy is only offered again.
        let _ = self.delete_copy(&key.path);
        self.remove_recovered(&key.path);
    }

    /// `x` on the sidebar row of a recovered file: deletes its copy and the row leaves the list;
    /// on any other row it does nothing (D044). A copy that cannot be deleted keeps its row, and
    /// the status line says why.
    pub(super) fn discard_recovery(&mut self) {
        let Some(entry) = self.model.selected() else {
            return;
        };
        if entry.status != EntryStatus::Recovered {
            return;
        }
        let path = entry.path.clone();
        if let Err(error) = self.delete_copy(&path) {
            self.status.show(Message::Error(error.to_string()));
            return;
        }
        self.remove_recovered(&path);
    }

    /// Deletes the copy of `path` from the store; it is no longer this session's to delete.
    fn delete_copy(&mut self, path: &Path) -> Result<(), RecoveryError> {
        self.recovery.written.remove(path);
        let name = self.copy_name(path);
        match self.recovery.store.as_ref() {
            Some(store) => store.delete(&name),
            None => Ok(()),
        }
    }

    /// Drops the `!` entry of `path` and its buffers; the file's edits are protected again
    /// (D063). When it was open, the row the selection moves to opens in its place, the focus
    /// staying where it was.
    fn remove_recovered(&mut self, path: &Path) {
        let key = FileKey {
            path: path.to_path_buf(),
            recovered: true,
        };
        self.recovery.offered.remove(path);
        self.model.remove_recovered(path);
        self.files.remove(&key);
        self.disks.remove(&key);
        self.placeholders.remove(&key);
        self.settle_two_file_sidebar();
        if self.open.as_ref() == Some(&key) {
            self.open = None;
            let focus = self.focus;
            self.open_selected();
            self.set_focus(focus);
        }
    }

    /// A normal quit: the run ends, and the copies of this session's buffers, which the quit has
    /// settled, are deleted; a recovered copy that was neither saved nor discarded stays (D044,
    /// D063).
    pub(super) fn quit(&mut self) {
        self.exit_code = Some(0);
        self.recovery.shared.lock().buffers.clear();
        let written: Vec<PathBuf> = self.recovery.written.iter().cloned().collect();
        for path in written {
            if self.recovery.offered.contains_key(&path) {
                continue;
            }
            // A copy that cannot be deleted is offered again at the next start.
            let _ = self.delete_copy(&path);
        }
    }
}
