//! The `--no-index` source of a review: two files or two directories given on the command line,
//! as `git difftool` passes them (D048, D061, D063). No git command runs.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use super::model::EntryStatus;

/// Why a side is read-only or shows no content (D048, D063); the text goes in the pane title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoIndexNote {
    /// A regular file inside the temporary folder.
    TemporaryCopy,
    /// A symlink whose target does not exist.
    BrokenLink,
    /// A symlink to a directory.
    LinkToDirectory,
    /// A symlink to something that is not a regular file or a directory.
    LinkToSpecialFile,
    /// A fifo, socket or device inside a compared directory: never read, shown with no content.
    SpecialFile,
}

impl NoIndexNote {
    /// The exact note shown in the title.
    pub fn text(self) -> &'static str {
        todo!("S022")
    }
}

/// One row of a `--no-index` review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoIndexEntry {
    /// `M`, `A` or `D`.
    pub status: EntryStatus,
    /// The path relative to the directory roots; for two files, the right-hand path (the
    /// left-hand one when the right is `/dev/null`).
    pub path: PathBuf,
    /// The left side's path: the file as given, or the root joined with `path`.
    pub left_path: PathBuf,
    /// The right side's path, likewise.
    pub right_path: PathBuf,
    /// The left bytes (a symlink's target text); empty when the left is absent, `/dev/null` or a
    /// special file.
    pub left: Vec<u8>,
    /// The right bytes (the target's bytes when a link is followed); empty when absent or a
    /// special file.
    pub right: Vec<u8>,
    /// Whether a NUL byte occurs in the first 8000 bytes of a side (D021).
    pub binary: bool,
    /// The file saving writes, or `None` when the right side is read-only.
    pub editable_path: Option<PathBuf>,
    /// The reason for a read-only right side, when it is one of the notes.
    pub note: Option<NoIndexNote>,
    /// The note for the left side, which is always read-only: only `SpecialFile` (D063).
    pub left_note: Option<NoIndexNote>,
}

/// The review of two files or two directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoIndexReview {
    /// The entries, sorted by path.
    pub entries: Vec<NoIndexEntry>,
    /// Whether the sidebar is shown (false for two files).
    pub sidebar: bool,
}

/// Why the two sources cannot be loaded.
#[derive(Debug)]
pub enum NoIndexError {
    /// A path does not exist or cannot be read: `cannot read <path>: <reason>`, exit code 1.
    Read {
        /// The path as given.
        path: PathBuf,
        /// The reason.
        source: io::Error,
    },
    /// A file against a directory: a usage error, exit code 2.
    FileAgainstDirectory {
        /// The left path as given.
        left: PathBuf,
        /// The right path as given.
        right: PathBuf,
    },
}

impl NoIndexError {
    /// The process exit code: 1 for a read error, 2 for a usage error (D061).
    pub fn exit_code(&self) -> i32 {
        todo!("S022")
    }
}

impl fmt::Display for NoIndexError {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S022")
    }
}

impl std::error::Error for NoIndexError {}

/// Loads the review of `left` against `right`: two files, or two directories. `temp_dir` is the
/// system temporary folder, given so that tests need not change the environment.
pub fn load_no_index(
    _left: &Path,
    _right: &Path,
    _temp_dir: &Path,
) -> Result<NoIndexReview, NoIndexError> {
    todo!("S022")
}
