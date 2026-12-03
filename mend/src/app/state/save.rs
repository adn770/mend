//! Saving the right buffers and checking their files on disk: `save` and `save-all`, the check of
//! a file when it is shown and just before it is written, the overwrite, reload or cancel prompt,
//! and saving before quitting (S051; D006, D017, D018, D043, D055, D058, D063).

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};

use mend_core::keymap::{Action, CommandStep, KeyCode, KeyEvent, Modifiers};
use mend_core::review::{
    CheckMoment, DecodedFile, DiskDecision, DiskFile, FileForm, MessageLevel, SaveOutcome,
    SavedFile, StatusMessage, decode, encode,
};

use super::file::FileView;
use super::{App, FileKey, Loaded};
use crate::ui::status::{Bar, Message};

/// A working-tree file as mend last read or wrote it: its stamp and bytes, for the checks on
/// disk, and its text and form, for writing it back (D018, D043).
pub(super) struct Disk {
    /// The full path the file is written to.
    full: PathBuf,
    file: DiskFile,
    saved: SavedFile,
}

impl Disk {
    /// Reads `root/path`, giving the record and what it decodes to.
    ///
    /// A symlink is refused, so it cannot be saved: the review shows a link's own text, its
    /// target path as git records it, and writing that text through the link would replace the
    /// target's content. Following links to edit their targets is `--no-index`'s (D048, D063).
    fn read(place: &DiskPlace) -> Result<(Disk, DecodedFile), String> {
        let full = place.full();
        let meta = fs::symlink_metadata(&full).map_err(|e| e.to_string())?;
        if !meta.is_file() {
            return Err("not a regular file".to_string());
        }
        let file = match place {
            DiskPlace::Tree { root, path } => DiskFile::read(root, path),
            DiskPlace::File { path, .. } => DiskFile::read_alone(path),
        }
        .map_err(|e| e.to_string())?;
        let decoded = decode(file.bytes());
        let saved = baseline(&full, &decoded);
        Ok((Disk { full, file, saved }, decoded))
    }

    /// The record of the `--no-index` file at `path`, which does not exist: saving creates it
    /// (S059 AC18).
    fn absent(path: &Path) -> (Disk, DecodedFile) {
        let full = path.to_path_buf();
        let file = DiskFile::absent(path);
        let decoded = decode(&[]);
        let saved = baseline(&full, &decoded);
        (Disk { full, file, saved }, decoded)
    }

    /// The form a save writes the file with: its line endings, BOM and final newline (D043).
    pub(super) fn form(&self) -> &FileForm {
        self.saved.form()
    }

    /// Takes `decoded` as the text the file holds, the baseline a save compares with.
    fn set_baseline(&mut self, decoded: &DecodedFile) {
        self.saved = baseline(&self.full, decoded);
    }
}

/// Where the right side of a row is read from and saved to (D006, D048).
enum DiskPlace {
    /// The file at `path` inside the working tree `root`.
    Tree { root: PathBuf, path: PathBuf },
    /// A `--no-index` file saving writes, a followed link's target; `missing` when nothing was at
    /// it, so that saving creates it (S059 AC18).
    File { path: PathBuf, missing: bool },
}

impl DiskPlace {
    /// The path the file is read from and written to.
    fn full(&self) -> PathBuf {
        match self {
            DiskPlace::Tree { root, path } => root.join(path),
            DiskPlace::File { path, .. } => path.clone(),
        }
    }
}

/// The record a save of the file at `full` compares with and writes through: `decoded` is what
/// the file holds.
fn baseline(full: &Path, decoded: &DecodedFile) -> SavedFile {
    SavedFile::new(
        full.to_path_buf(),
        decoded.text.clone(),
        decoded.form.clone(),
    )
}

/// How a save of one file ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Saved {
    /// Written, or nothing needed writing.
    Done,
    /// The file changed on disk: the overwrite, reload or cancel prompt asks first.
    Asking,
    /// The buffer is read-only: nothing was written and the status line says why (D006, D063).
    ReadOnly,
    /// Nothing was written and the buffer keeps its unsaved edits, for the reason given; the
    /// action that saved shows it, once (D043).
    Failed(String),
}

impl Saved {
    /// The outcome of two saves together: the first failure wins, then a prompt asking.
    fn merge(self, other: Saved) -> Saved {
        match (self, other) {
            (failed @ Saved::Failed(_), _) | (_, failed @ Saved::Failed(_)) => failed,
            (Saved::ReadOnly, _) | (_, Saved::ReadOnly) => Saved::ReadOnly,
            (Saved::Asking, _) | (_, Saved::Asking) => Saved::Asking,
            (Saved::Done, Saved::Done) => Saved::Done,
        }
    }
}

/// The prompts for files changed or deleted on disk: the one open, those still to ask, and
/// whether to quit once all are answered (D017, D018, D055).
#[derive(Default)]
pub(super) struct DiskPrompts {
    /// The prompt open, by row.
    open: Option<(FileKey, OnDisk)>,
    /// The rows still to be asked about after the open prompt.
    queued: VecDeque<(FileKey, OnDisk)>,
    /// Quit once every queued prompt has been answered, unless one cancelled or failed.
    quit_after: bool,
}

/// What the prompt before saving says happened to a file on disk (D018, D063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OnDisk {
    /// Another program changed it.
    Changed,
    /// Another program deleted it.
    Deleted,
}

/// The answers of the prompt for a file changed or deleted on disk (D055).
enum Answer {
    Overwrite,
    Reload,
    Cancel,
}

impl App {
    /// Records the file that has just arrived as it is on disk, so that it can be checked and
    /// saved; the text shown is then what was recorded, so both describe the same version. Under
    /// `--staged`, or without a working tree, there is nothing to record (D006).
    ///
    /// A file that cannot be recorded (a symlink, a file that is not regular, one that cannot be
    /// read) keeps the buffer loaded and editable, since the design gives no read-only reason for
    /// it; each save of it then fails, saying why, and its edits stay until quitting discards
    /// them (D043).
    pub(super) fn record_on_disk(&mut self, key: &FileKey, loaded: &mut Loaded) {
        let Some(place) = self.disk_place(key) else {
            return;
        };
        let read = match &place {
            // Under `--no-index` a file with nothing at its place is created by saving (S059 AC18).
            DiskPlace::File {
                path,
                missing: true,
            } => Ok(Disk::absent(path)),
            _ => Disk::read(&place),
        };
        let record = read.map(|(disk, decoded)| {
            loaded.right = decoded.text;
            loaded.right_read_only = decoded.read_only;
            disk
        });
        self.disks.insert(key.clone(), record);
    }

    /// Where the right side of the row `key` is read from and saved to: the working tree and the
    /// row's path, or under `--no-index` the file saving writes, a followed link's target (D048).
    /// `None` when there is nothing to record: under `--staged`, without a working tree, or for a
    /// read-only `--no-index` side (D006).
    fn disk_place(&self, key: &FileKey) -> Option<DiskPlace> {
        if self.staged {
            return None;
        }
        match &self.no_index {
            Some(no_index) => no_index
                .with_file(&key.path, |file| {
                    let path = file.editable_path?.to_path_buf();
                    Some(DiskPlace::File {
                        path,
                        missing: file.missing,
                    })
                })
                .flatten(),
            None => self.root.clone().map(|root| DiskPlace::Tree {
                root,
                path: key.path.clone(),
            }),
        }
    }

    /// The check of a file when it is shown: a file without unsaved edits that changed on disk is
    /// reloaded silently; one with unsaved edits is warned about and kept (D018, D058, D063).
    /// Says whether the file was reloaded.
    pub(super) fn check_shown(&mut self, key: &FileKey) -> bool {
        let unsaved = self.files.get(key).is_some_and(|view| view.unsaved);
        let Some(Ok(disk)) = self.disks.get_mut(key) else {
            return false;
        };
        let report = disk.file.decide(CheckMoment::Shown, unsaved);
        if let Some(message) = report.message {
            self.status.show(status_message(message));
        }
        if let DiskDecision::ReloadSilently { bytes, message, .. } = report.decision {
            self.reload(key, &bytes);
            self.status.show(status_message(message));
            return true;
        }
        false
    }

    /// The steps of a vim command line, in order. `:wq`, `:x`, `:wqa` and `:xa` quit only once
    /// their saves are done: after the prompts of files changed on disk have been answered, and
    /// not at all when a save failed or `:wq` met a read-only buffer (D006, D017, D055, D063).
    pub(super) fn run_steps(&mut self, steps: Vec<CommandStep>) {
        let mut steps = steps.into_iter().peekable();
        while let Some(step) = steps.next() {
            let saved = match step {
                CommandStep::Action(Action::Save) => self.save_current(),
                CommandStep::Action(Action::SaveAll) | CommandStep::SaveAllIfEdited => {
                    self.save_all()
                }
                CommandStep::SaveIfEdited => self.save_current_if_edited(),
                CommandStep::Action(action) => {
                    self.run(action);
                    Saved::Done
                }
                CommandStep::GoToLine(number) => {
                    self.go_to_line(number);
                    Saved::Done
                }
            };
            match saved {
                Saved::Done => {}
                Saved::Asking => {
                    self.disk_prompts.quit_after = steps
                        .peek()
                        .is_some_and(|step| *step == CommandStep::Action(Action::Quit));
                    break;
                }
                Saved::ReadOnly | Saved::Failed(_) => break,
            }
        }
    }

    /// Why the open file's right buffer cannot be saved, as the title notes word it: `commit` in
    /// history mode (Q299), `--staged`, or the file's own reason (D006, D043, D063, D076).
    fn read_only_reason(&self, view: &FileView) -> Option<&'static str> {
        if self.history.is_some() {
            Some("commit")
        } else if self.staged {
            Some("--staged")
        } else {
            view.right_read_only.map(|reason| reason.note())
        }
    }

    /// `save`: writes the open file if it has unsaved edits; a read-only buffer says why it is
    /// not written; an unedited `!` entry is settled without writing (D006, D017, D043, D063).
    pub(super) fn save_current(&mut self) -> Saved {
        let Some(key) = self.open.clone() else {
            return Saved::Done;
        };
        let Some(view) = self.files.get(&key) else {
            return Saved::Done;
        };
        if let Some(reason) = self.read_only_reason(view) {
            self.status
                .show(Message::Info(format!("read-only: {reason}")));
            return Saved::ReadOnly;
        }
        // Saving a `!` entry settles it even without edits: nothing to write, the copy goes and
        // the row leaves the list (D063).
        if key.recovered && !view.unsaved {
            self.copy_settled(&key);
            return Saved::Done;
        }
        self.save_current_if_edited()
    }

    /// `:x`'s save: writes the open file only if it has unsaved edits. A read-only buffer has
    /// none, so it is passed over without a message (D063).
    fn save_current_if_edited(&mut self) -> Saved {
        let Some(key) = self.open.clone() else {
            return Saved::Done;
        };
        if !self.files.get(&key).is_some_and(|view| view.unsaved) {
            return Saved::Done;
        }
        let saved = self.save_file(&key);
        self.show_failure(&saved);
        self.open_next_prompt();
        saved
    }

    /// Shows the error of a failed save; it stays until `esc` (D043).
    fn show_failure(&mut self, saved: &Saved) {
        if let Saved::Failed(error) = saved {
            self.status.show(Message::Error(error.clone()));
        }
    }

    /// `save-all`: attempts every file with unsaved edits; the first failure is shown once all
    /// are attempted, so it stays in the status line even when later files are saved (D017,
    /// D043, D063).
    pub(super) fn save_all(&mut self) -> Saved {
        let mut outcome = Saved::Done;
        for key in self.unsaved_keys() {
            outcome = outcome.merge(self.save_file(&key));
        }
        self.show_failure(&outcome);
        self.open_next_prompt();
        outcome
    }

    /// Saves all and then quits, as `s` in the quit prompt does; after a file changed on disk has
    /// been asked about, the quit follows unless an answer cancelled or a save failed.
    pub(super) fn save_all_and_quit(&mut self) {
        match self.save_all() {
            Saved::Done => self.run(Action::Quit),
            Saved::Asking => self.disk_prompts.quit_after = true,
            Saved::ReadOnly | Saved::Failed(_) => {}
        }
    }

    /// Checks the file just before writing it and writes it, or queues the prompt when it changed
    /// on disk (D018).
    fn save_file(&mut self, key: &FileKey) -> Saved {
        let path = key.path.as_path();
        let disk = match self.disks.get_mut(key) {
            Some(Ok(disk)) => disk,
            Some(Err(reason)) => {
                let reason = reason.clone();
                return save_failed(path, reason);
            }
            None => return save_failed(path, "not a working-tree file"),
        };
        let report = disk.file.decide(CheckMoment::BeforeSave, true);
        match report.decision {
            // Going on with a message happens only for a file that cannot be read: whether it
            // changed is unknown, so it is not written over without asking (D018, D063).
            DiskDecision::Proceed => match report.message {
                Some(message) => Saved::Failed(message.text),
                None => self.write(key),
            },
            // A buffer with unsaved edits is never reloaded silently; anything but going on asks.
            _ => {
                let on_disk = if disk.file.deleted_on_disk() {
                    OnDisk::Deleted
                } else {
                    OnDisk::Changed
                };
                if let Some(message) = report.message {
                    self.status.show(status_message(message));
                }
                self.disk_prompts.queued.push_back((key.clone(), on_disk));
                Saved::Asking
            }
        }
    }

    /// Writes the right buffer of the row `key` to its file and records the write; the file's
    /// recovery copy is no longer needed (D017, D043, D044).
    fn write(&mut self, key: &FileKey) -> Saved {
        let path = key.path.as_path();
        let (Some(view), Some(Ok(disk))) = (self.files.get_mut(key), self.disks.get_mut(key))
        else {
            return save_failed(path, "not a working-tree file");
        };
        let text = view.right.lines.to_string();
        match disk.saved.save(&text) {
            Ok(outcome) => {
                if outcome == SaveOutcome::Written {
                    // The file holds the text already; a stamp that cannot be taken only makes the
                    // next check read the file again.
                    let _ = disk.file.record_write(&encode(&text, disk.saved.form()));
                }
                view.mark_saved();
                let saved = Message::Info(format!("saved {}", path.display()));
                // An unmerged file says what is left to resolve instead (D042).
                let message = self.conflicts_saved(key, &text).unwrap_or(saved);
                self.status.show(message);
                self.copy_settled(key);
                Saved::Done
            }
            Err(error) => save_failed(path, error),
        }
    }

    /// Replaces the right buffer of the row `key` with `bytes` read from disk, dropping its edits
    /// and undo history, and with them the need for this session's recovery copy (D018, D044,
    /// D058).
    fn reload(&mut self, key: &FileKey, bytes: &[u8]) {
        let decoded = decode(bytes);
        if let Some(Ok(disk)) = self.disks.get_mut(key) {
            disk.set_baseline(&decoded);
        }
        if let Some(view) = self.files.get_mut(key) {
            view.reload_right(&decoded.text, decoded.read_only, self.clipboard.as_ref());
        }
        self.buffers_replaced(key);
        self.copy_reloaded(key);
    }

    /// The prompt shown in the status line for the first file changed on disk, if any (D018).
    pub(super) fn disk_prompt_bar(&self) -> Option<Bar> {
        self.disk_prompts.open.as_ref().map(|(key, on_disk)| {
            let path = key.path.to_string_lossy().into_owned();
            match on_disk {
                OnDisk::Changed => Bar::DiskChanged { path },
                OnDisk::Deleted => Bar::DiskDeleted { path },
            }
        })
    }

    /// Whether the prompt for a file changed on disk is open; it takes every key.
    pub(super) fn disk_prompt_open(&self) -> bool {
        self.disk_prompts.open.is_some()
    }

    /// Opens the prompt for the next file queued, if none is open.
    fn open_next_prompt(&mut self) {
        let prompts = &mut self.disk_prompts;
        if prompts.open.is_none() {
            prompts.open = prompts.queued.pop_front();
        }
    }

    /// A key of the prompt for a file changed on disk: `o` overwrites, `r` reloads, `c` or `esc`
    /// cancels; `enter` and every other key do nothing (D018, D055). Once every queued file has
    /// been answered, a pending quit goes on unless an answer cancelled or a save failed.
    pub(super) fn disk_prompt_key(&mut self, event: KeyEvent) {
        if event.modifiers != Modifiers::default() {
            return;
        }
        let answer = match event.code {
            KeyCode::Char('o') => Answer::Overwrite,
            KeyCode::Char('r') => Answer::Reload,
            KeyCode::Char('c') | KeyCode::Esc => Answer::Cancel,
            _ => return,
        };
        let Some((key, _)) = self.disk_prompts.open.take() else {
            return;
        };
        let carried_on = match answer {
            Answer::Overwrite => {
                // A file deleted on disk is created again by the atomic writer (D018, D063).
                let saved = self.write(&key);
                self.show_failure(&saved);
                saved == Saved::Done
            }
            Answer::Reload => {
                self.reload_from_disk(&key);
                true
            }
            Answer::Cancel => false,
        };
        if !carried_on {
            self.disk_prompts.quit_after = false;
        }
        self.open_next_prompt();
        if self.disk_prompts.open.is_none() && std::mem::take(&mut self.disk_prompts.quit_after) {
            self.run(Action::Quit);
        }
    }

    /// `r`: reads the file again, dropping mend's edits and undo history; a file deleted on disk
    /// goes back to the text last read or saved. Either way the status line then says
    /// `reloaded <path>` (D018, D063).
    fn reload_from_disk(&mut self, key: &FileKey) {
        let Some(place) = self.disk_place(key) else {
            return;
        };
        let path = key.path.as_path();
        match Disk::read(&place) {
            Ok((disk, decoded)) => {
                self.disks.insert(key.clone(), Ok(disk));
                if let Some(view) = self.files.get_mut(key) {
                    view.reload_right(&decoded.text, decoded.read_only, self.clipboard.as_ref());
                }
                self.buffers_replaced(key);
                self.copy_reloaded(key);
            }
            Err(reason) if place.full().exists() => {
                let text = format!("cannot read {}: {reason}", path.display());
                self.status.show(Message::Error(text));
                return;
            }
            Err(_) => {
                let Some(Ok(disk)) = self.disks.get_mut(key) else {
                    return;
                };
                // The buffer is clean again, so the deletion is no longer reported: edited anew,
                // the file is a new detection with its message (D063).
                let _ = disk.file.decide(CheckMoment::Shown, false);
                let last = disk.file.bytes().to_vec();
                self.reload(key, &last);
            }
        }
        self.status
            .show(Message::Info(format!("reloaded {}", path.display())));
    }
}

/// The outcome of a save of `path` that failed, saying why (D043).
fn save_failed(path: &Path, reason: impl std::fmt::Display) -> Saved {
    Saved::Failed(format!("cannot save {}: {reason}", path.display()))
}

/// A message of mend-core's checks as the status line shows it.
fn status_message(message: StatusMessage) -> Message {
    match message.level {
        MessageLevel::Info => Message::Info(message.text),
        MessageLevel::Error => Message::Error(message.text),
    }
}
