//! Detecting changes made to a working-tree file on disk since mend last read or wrote it, and
//! what to do about them (D018, D058, D063). Story S019: only the decisions are returned; the
//! prompts, the refresh of the list and the cursor handling are other stories.

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A file's modification time and size when mend last read or wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskStamp {
    /// The modification time, with the precision the file system gives.
    pub modified: SystemTime,
    /// The size in bytes.
    pub size: u64,
}

/// What a raw check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskCheck {
    /// Same stamp, or a new stamp with the same bytes (the stamp is then recorded).
    Unchanged,
    /// Different bytes, which are the new bytes (to be decoded by S017).
    Changed {
        /// The bytes now on disk.
        bytes: Vec<u8>,
    },
    /// The file no longer exists.
    Deleted,
    /// The file exists but cannot be read.
    Unreadable {
        /// The reason, as the operating system words it.
        reason: String,
    },
}

/// When a file is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckMoment {
    /// The file is shown in the comparison.
    Shown,
    /// Just before the file is saved.
    BeforeSave,
}

/// How serious a status message is (D050).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageLevel {
    /// Information, which replaces the key hints until the next key press (D050).
    Info,
    /// An error, which stays until dismissed (D050).
    Error,
}

/// A message for the status line (D050).
///
/// Not specific to disk checks: it lives here because this story is the first to give messages
/// from `mend-core`, and moves to a shared module when another one needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusMessage {
    /// The level.
    pub level: MessageLevel,
    /// The text.
    pub text: String,
}

/// What to do after a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskDecision {
    /// Nothing to do: go on.
    ///
    /// Also given when the file cannot be read, the buffer being kept (D063), even just before
    /// saving a buffer with unsaved edits: whether the disk differs is unknown, so there is
    /// nothing to ask about, and the save then reports its own error if it cannot write.
    Proceed,
    /// Replace the buffer with the new bytes, without asking.
    ReloadSilently {
        /// The bytes now on disk.
        bytes: Vec<u8>,
        /// The new stamp.
        stamp: DiskStamp,
        /// The information message `reloaded <path>`.
        message: StatusMessage,
    },
    /// Warn that the file differs on disk; the buffer is untouched.
    ///
    /// Given both for a file **changed** and for a file **deleted** on disk; the report's message
    /// says which.
    WarnChangedOnDisk,
    /// Ask: overwrite (go on and write), reload (drop mend's edits) or cancel (do nothing).
    AskOverwriteReloadCancel,
}

/// The result of [`DiskFile::decide`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskReport {
    /// What to do.
    pub decision: DiskDecision,
    /// A message to show, given once per detection.
    pub message: Option<StatusMessage>,
}

/// The cursor line and first visible line to restore after a silent reload, 1-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReloadPosition {
    /// The cursor line.
    pub cursor_line: usize,
    /// The first visible line.
    pub first_visible_line: usize,
}

/// Keeps the cursor and scroll lines of a reloaded file, clamped to its last line (D058).
///
/// Lines are 1-based; an empty new text counts as one line, so the result is never 0.
pub fn reload_position(
    cursor_line: usize,
    first_visible_line: usize,
    new_line_count: usize,
) -> ReloadPosition {
    todo!("S019")
}

/// A working-tree file with the stamp and bytes of when mend last read or wrote it.
#[derive(Debug)]
pub struct DiskFile {
    #[allow(dead_code)]
    root: PathBuf,
}

impl DiskFile {
    /// Reads `root/path` and records its stamp and bytes.
    pub fn read(_root: &Path, _path: &Path) -> io::Result<DiskFile> {
        todo!("S019")
    }

    /// Records that mend wrote `bytes` to the file: its stamp is taken now.
    pub fn record_write(&mut self, _bytes: &[u8]) -> io::Result<()> {
        todo!("S019")
    }

    /// The recorded stamp.
    pub fn stamp(&self) -> DiskStamp {
        todo!("S019")
    }

    /// Compares the file on disk with what was last read or written (D058).
    pub fn check(&mut self) -> DiskCheck {
        todo!("S019")
    }

    /// Checks the file and says what to do, given whether the buffer has unsaved edits (D018).
    pub fn decide(&mut self, _moment: CheckMoment, _unsaved_edits: bool) -> DiskReport {
        todo!("S019")
    }

    /// The pane-title note `changed on disk` while a file with unsaved edits differs on disk.
    pub fn title_note(&self) -> Option<&'static str> {
        todo!("S019")
    }
}
