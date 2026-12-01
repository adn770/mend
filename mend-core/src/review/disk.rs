//! Detecting changes made to a working-tree file on disk since mend last read or wrote it, and
//! what to do about them (D018, D058, D063). Story S019: only the decisions are returned; the
//! prompts, the refresh of the list and the cursor handling are other stories.

use std::fs;
use std::io::{self, Read};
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
    let last_line = new_line_count.max(1);
    ReloadPosition {
        cursor_line: cursor_line.clamp(1, last_line),
        first_visible_line: first_visible_line.clamp(1, last_line),
    }
}

/// A difference on disk already reported for a file with unsaved edits, kept so its message is
/// given once per detection while its title note lasts (D063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Detected {
    Changed,
    Deleted,
}

/// What [`DiskFile::inspect`] found; unlike [`DiskCheck`], different bytes come with the stamp
/// of the version they were read from.
enum Inspection {
    Unchanged,
    Changed { stamp: DiskStamp, bytes: Vec<u8> },
    Deleted,
    Unreadable { reason: String },
}

/// Where a recorded file is, and the path its messages name it by.
#[derive(Debug)]
enum Location {
    /// The file at `path` inside the working tree `root`, named by `path`.
    Tree { root: PathBuf, path: PathBuf },
    /// A file outside any tree, such as a `--no-index` right side (S059), named by its path.
    Alone(PathBuf),
}

impl Location {
    /// The path the file is read from and written to.
    fn full(&self) -> PathBuf {
        match self {
            Location::Tree { root, path } => root.join(path),
            Location::Alone(path) => path.clone(),
        }
    }

    /// The path messages name the file by.
    fn shown(&self) -> &Path {
        match self {
            Location::Tree { path, .. } | Location::Alone(path) => path,
        }
    }
}

/// A working-tree file, or a file outside any tree, with the stamp and bytes of when mend last
/// read or wrote it.
#[derive(Debug)]
pub struct DiskFile {
    location: Location,
    stamp: DiskStamp,
    bytes: Vec<u8>,
    detected: Option<Detected>,
    /// The file did not exist when last looked at, so its absence is no change.
    absent: bool,
}

impl DiskFile {
    /// Reads `root/path` and records its stamp and bytes.
    ///
    /// It does not reuse [`read_working_tree_file`](super::read_working_tree_file): the stamp must
    /// come from the opened file, so that it describes the same version as the bytes.
    pub fn read(root: &Path, path: &Path) -> io::Result<DiskFile> {
        DiskFile::read_at(Location::Tree {
            root: root.to_path_buf(),
            path: path.to_path_buf(),
        })
    }

    /// Reads the file at `path`, which belongs to no working tree, and records its stamp and
    /// bytes; its messages name it by `path` (S059; D048).
    pub fn read_alone(path: &Path) -> io::Result<DiskFile> {
        DiskFile::read_at(Location::Alone(path.to_path_buf()))
    }

    fn read_at(location: Location) -> io::Result<DiskFile> {
        let (stamp, bytes) = read_with_stamp(&location.full())?;
        Ok(DiskFile {
            location,
            stamp,
            bytes,
            detected: None,
            absent: false,
        })
    }

    /// The record of the file at `path`, which belongs to no working tree and did not exist when
    /// mend looked: while it still does not, it is unchanged, and once it exists it has changed
    /// unless it is empty (S059 AC18).
    pub fn absent(path: &Path) -> DiskFile {
        DiskFile {
            location: Location::Alone(path.to_path_buf()),
            // No file has this stamp, so a file made since is read and compared.
            stamp: DiskStamp {
                modified: SystemTime::UNIX_EPOCH,
                size: 0,
            },
            bytes: Vec::new(),
            detected: None,
            absent: true,
        }
    }

    /// Records that mend wrote `bytes` to the file: its stamp is taken now.
    pub fn record_write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.stamp = stamp_of(&fs::metadata(self.full_path())?)?;
        self.bytes = bytes.to_vec();
        self.detected = None;
        self.absent = false;
        Ok(())
    }

    /// The recorded stamp.
    pub fn stamp(&self) -> DiskStamp {
        self.stamp
    }

    /// The bytes last read or written, which describe the same version as the stamp.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Compares the file on disk with what was last read or written (D058).
    ///
    /// The file is read only when its stamp differs from the recorded one. Identical bytes under
    /// a new stamp record that stamp; different bytes leave the recorded state as it was.
    pub fn check(&mut self) -> DiskCheck {
        match self.inspect() {
            Inspection::Unchanged => DiskCheck::Unchanged,
            Inspection::Changed { bytes, .. } => DiskCheck::Changed { bytes },
            Inspection::Deleted => DiskCheck::Deleted,
            Inspection::Unreadable { reason } => DiskCheck::Unreadable { reason },
        }
    }

    /// The check, keeping the stamp of the version whose bytes differ.
    fn inspect(&mut self) -> Inspection {
        let full = self.full_path();
        let stamp = match fs::metadata(&full).and_then(|m| stamp_of(&m)) {
            Ok(stamp) => stamp,
            Err(e) if self.absent && e.kind() == io::ErrorKind::NotFound => {
                return Inspection::Unchanged;
            }
            Err(e) => return missing_or_unreadable(&e),
        };
        // Once the file exists, its absence would be a deletion.
        self.absent = false;
        if stamp == self.stamp {
            return Inspection::Unchanged;
        }
        match read_with_stamp(&full) {
            Ok((stamp, bytes)) if bytes == self.bytes => {
                self.stamp = stamp;
                Inspection::Unchanged
            }
            Ok((stamp, bytes)) => Inspection::Changed { stamp, bytes },
            Err(e) => missing_or_unreadable(&e),
        }
    }

    /// Checks the file and says what to do, given whether the buffer has unsaved edits (D018).
    ///
    /// A silent reload records the new stamp and bytes as the last ones mend read. A file deleted
    /// on disk without unsaved edits gives `Proceed` with no message: the refresh deals with it
    /// like any other change (D063, S053).
    pub fn decide(&mut self, moment: CheckMoment, unsaved_edits: bool) -> DiskReport {
        match self.inspect() {
            Inspection::Unreadable { reason } => {
                let text = format!("cannot read {}: {reason}", self.location.shown().display());
                report(DiskDecision::Proceed, Some(error(text)))
            }
            Inspection::Deleted if unsaved_edits => self.differs(Detected::Deleted, moment),
            Inspection::Unchanged | Inspection::Deleted => {
                self.detected = None;
                report(DiskDecision::Proceed, None)
            }
            Inspection::Changed { stamp, bytes } if !unsaved_edits => {
                self.reload_silently(stamp, bytes)
            }
            Inspection::Changed { .. } => self.differs(Detected::Changed, moment),
        }
    }

    /// Whether the last check found the file, which has unsaved edits, deleted on disk; the
    /// prompt before saving it then says so instead of `changed on disk` (D063).
    pub fn deleted_on_disk(&self) -> bool {
        self.detected == Some(Detected::Deleted)
    }

    /// The pane-title note `changed on disk` while a file with unsaved edits differs on disk.
    pub fn title_note(&self) -> Option<&'static str> {
        (self.detected == Some(Detected::Changed)).then_some("changed on disk")
    }

    fn full_path(&self) -> PathBuf {
        self.location.full()
    }

    fn reload_silently(&mut self, stamp: DiskStamp, bytes: Vec<u8>) -> DiskReport {
        self.stamp = stamp;
        self.bytes.clone_from(&bytes);
        self.detected = None;
        let message = StatusMessage {
            level: MessageLevel::Info,
            text: format!("reloaded {}", self.location.shown().display()),
        };
        report(
            DiskDecision::ReloadSilently {
                bytes,
                stamp,
                message,
            },
            None,
        )
    }

    /// A file with unsaved edits differs on disk: warn when shown, ask before saving, and give
    /// the message only on a new detection.
    fn differs(&mut self, detected: Detected, moment: CheckMoment) -> DiskReport {
        let message = (self.detected != Some(detected)).then(|| {
            let path = self.location.shown().display();
            error(match detected {
                Detected::Changed => format!("{path} changed on disk"),
                Detected::Deleted => format!("{path} was deleted on disk"),
            })
        });
        self.detected = Some(detected);
        let decision = match moment {
            CheckMoment::Shown => DiskDecision::WarnChangedOnDisk,
            CheckMoment::BeforeSave => DiskDecision::AskOverwriteReloadCancel,
        };
        report(decision, message)
    }
}

fn report(decision: DiskDecision, message: Option<StatusMessage>) -> DiskReport {
    DiskReport { decision, message }
}

fn error(text: String) -> StatusMessage {
    StatusMessage {
        level: MessageLevel::Error,
        text,
    }
}

fn stamp_of(metadata: &fs::Metadata) -> io::Result<DiskStamp> {
    Ok(DiskStamp {
        modified: metadata.modified()?,
        size: metadata.len(),
    })
}

/// Reads a file with the stamp of the opened file, so both describe the same version.
fn read_with_stamp(path: &Path) -> io::Result<(DiskStamp, Vec<u8>)> {
    let mut file = fs::File::open(path)?;
    let stamp = stamp_of(&file.metadata()?)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok((stamp, bytes))
}

fn missing_or_unreadable(e: &io::Error) -> Inspection {
    if e.kind() == io::ErrorKind::NotFound {
        Inspection::Deleted
    } else {
        Inspection::Unreadable {
            reason: e.to_string(),
        }
    }
}
