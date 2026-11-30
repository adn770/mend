//! Loading one entry of a review when its file is first shown: its kind, decided from git's facts
//! and the sides' sizes, then both sides' text, or the summary that replaces them (D021, D034,
//! D038, D052, D064; S046).

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::git::{
    ChangeStatus, ChangedFile, ContentSource, GitError, GitRunner, SideKind, SubmoduleSummary,
    is_submodule_mode, read_side, read_size, read_submodule_summary, read_working_tree_symlink,
};

use super::decode::{DecodedFile, decode};
use super::kind::{
    ClassifiedEntry, EntryFacts, EntryKind, SideFacts, classify, longest_line_chars,
    working_tree_size,
};

/// Where the two sides of a review come from, resolved once at start (D005, D007, D047).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewSides {
    /// The root of the working tree; listed paths are relative to it.
    pub root: PathBuf,
    /// The full id of the resolved left side (S013).
    pub base: String,
    /// Whether the right side is the index (`--staged`) rather than the working tree.
    pub staged: bool,
}

/// What one entry shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryContent {
    /// A text comparison (also a symlink, whose sides are its target text).
    Text {
        /// The left side, decoded.
        left: DecodedFile,
        /// The right side, decoded.
        right: DecodedFile,
        /// The entry's kind, decided with both sides' sizes and longest lines.
        entry: ClassifiedEntry,
    },
    /// A binary, too large or unmerged summary; the kind holds the sizes.
    Summary(ClassifiedEntry),
    /// A submodule summary.
    Submodule {
        /// The old and new commits.
        summary: SubmoduleSummary,
        /// The entry's kind.
        entry: ClassifiedEntry,
    },
}

/// Why an entry could not be loaded.
#[derive(Debug)]
pub enum LoadError {
    /// A git command failed or timed out.
    Git(GitError),
    /// A working-tree side could not be read.
    Io(io::Error),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S046")
    }
}

impl std::error::Error for LoadError {}

impl From<GitError> for LoadError {
    fn from(error: GitError) -> Self {
        todo!("S046")
    }
}

impl From<io::Error> for LoadError {
    fn from(error: io::Error) -> Self {
        todo!("S046")
    }
}

/// Loads the entry `change` of the review whose sides are `sides`, running git with `runner`,
/// which works in the repository root.
pub fn load_entry(
    runner: &GitRunner,
    sides: &ReviewSides,
    change: &ChangedFile,
) -> Result<EntryContent, LoadError> {
    todo!("S046")
}

/// `side` with the longest line of its decoded text.
fn facts_of(side: SideFacts, decoded: &DecodedFile) -> SideFacts {
    todo!("S046")
}

/// The left side of an entry: a blob of the resolved base, at the old path of a rename or copy.
enum LeftSource<'a> {
    /// No left side: an added or untracked file.
    Absent,
    /// The blob `id` at `path`, of the kind `kind`.
    Blob {
        path: &'a Path,
        id: &'a str,
        kind: SideKind,
    },
}

impl<'a> LeftSource<'a> {
    fn of(change: &'a ChangedFile) -> Self {
        todo!("S046")
    }

    fn size(&self, runner: &GitRunner) -> Result<Option<u64>, LoadError> {
        todo!("S046")
    }

    fn read(&self, runner: &GitRunner) -> Result<Vec<u8>, LoadError> {
        todo!("S046")
    }
}

/// The size of the working-tree file at `path` under `root`, which must be a regular file: a
/// named pipe or a device would block the reading, and with it every later file (D034). It is
/// read from the file system without following a symlink.
fn regular_file_size(root: &Path, path: &Path) -> io::Result<u64> {
    todo!("S046")
}

/// The right side of an entry: the index under `--staged`, else the working tree.
enum RightSource<'a> {
    /// No right side: a deleted file.
    Absent,
    /// The staged entry at `path`.
    Index { path: &'a Path, kind: SideKind },
    /// The file or symlink at `path` under `root`.
    WorkingTree {
        root: &'a Path,
        path: &'a Path,
        kind: SideKind,
    },
}

impl<'a> RightSource<'a> {
    fn of(change: &'a ChangedFile, sides: &'a ReviewSides) -> Self {
        todo!("S046")
    }

    fn size(&self, runner: &GitRunner) -> Result<Option<u64>, LoadError> {
        todo!("S046")
    }

    fn read(&self, runner: &GitRunner) -> Result<Vec<u8>, LoadError> {
        todo!("S046")
    }
}
