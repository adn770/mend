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
        match self {
            LoadError::Git(error) => error.fmt(f),
            LoadError::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<GitError> for LoadError {
    fn from(error: GitError) -> Self {
        LoadError::Git(error)
    }
}

impl From<io::Error> for LoadError {
    fn from(error: io::Error) -> Self {
        LoadError::Io(error)
    }
}

/// Loads the entry `change` of the review whose sides are `sides`, running git with `runner`,
/// which works in the repository root.
pub fn load_entry(
    runner: &GitRunner,
    sides: &ReviewSides,
    change: &ChangedFile,
) -> Result<EntryContent, LoadError> {
    let facts = EntryFacts::from_change(change, sides.staged);
    if is_submodule(&facts) {
        let summary = read_submodule_summary(runner, &change.path, &sides.base, sides.staged)?;
        return Ok(EntryContent::Submodule {
            summary,
            entry: classify(&facts),
        });
    }
    load_sides(
        runner,
        facts,
        LeftSource::of(change),
        RightSource::of(change, sides),
    )
}

/// Loads the file `change` of a commit, whose blob in the commit is `new_id` (`None` when the
/// commit deletes it), running git with `runner`, which works in the repository root: the left
/// side is the file's blob in the first parent (`change.old_id`, at the old path of a rename or
/// copy), the right side its blob in the commit, neither read from the working tree (D076). The
/// kind is decided as a review's: sizes first, so a binary or too large file is never read (D021,
/// D052).
pub fn load_commit_entry(
    runner: &GitRunner,
    change: &ChangedFile,
    new_id: Option<&str>,
) -> Result<EntryContent, LoadError> {
    let facts = EntryFacts::from_change(change, false);
    if is_submodule(&facts) {
        // A commit records its submodules' commits; there is no checkout to be dirty.
        let summary = SubmoduleSummary {
            old: change.old_id.clone().filter(|_| change.old_mode.is_some()),
            new: new_id
                .map(str::to_string)
                .filter(|_| change.new_mode.is_some()),
            dirty: false,
        };
        return Ok(EntryContent::Submodule {
            summary,
            entry: classify(&facts),
        });
    }
    load_sides(
        runner,
        facts,
        LeftSource::of(change),
        RightSource::of_commit(change, new_id),
    )
}

/// Reads the sides `left` and `right` of an entry whose git facts are `facts`: their sizes first,
/// so a file too large or binary is never read (D021, D052), then their text.
fn load_sides(
    runner: &GitRunner,
    mut facts: EntryFacts,
    left: LeftSource<'_>,
    right: RightSource<'_>,
) -> Result<EntryContent, LoadError> {
    facts.old.size = left.size(runner)?;
    facts.new.size = right.size(runner)?;
    let summary = classify(&facts);
    if matches!(
        summary.kind,
        EntryKind::TooLarge { .. } | EntryKind::BinarySummary { .. }
    ) {
        return Ok(EntryContent::Summary(summary));
    }
    let left = decode(&left.read(runner)?);
    let right = decode(&right.read(runner)?);
    facts.old = facts_of(facts.old, &left);
    facts.new = facts_of(facts.new, &right);
    Ok(EntryContent::Text {
        left,
        right,
        entry: classify(&facts),
    })
}

/// Whether either side of the entry is a submodule (D038).
fn is_submodule(facts: &EntryFacts) -> bool {
    facts
        .old_mode
        .into_iter()
        .chain(facts.new_mode)
        .any(is_submodule_mode)
}

/// `side` with the longest line of its decoded text.
fn facts_of(side: SideFacts, decoded: &DecodedFile) -> SideFacts {
    SideFacts {
        longest_line: longest_line_chars(&decoded.text),
        ..side
    }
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
        let kind = change.old_mode.and_then(SideKind::from_mode);
        match (kind, change.old_id.as_deref()) {
            (Some(kind), Some(id)) => LeftSource::Blob {
                path: change.old_path.as_deref().unwrap_or(&change.path),
                id,
                kind,
            },
            _ => LeftSource::Absent,
        }
    }

    fn size(&self, runner: &GitRunner) -> Result<Option<u64>, LoadError> {
        Ok(match self {
            LeftSource::Absent => None,
            LeftSource::Blob { path, id, .. } => {
                read_size(runner, path, ContentSource::Revision(id))?
            }
        })
    }

    fn read(&self, runner: &GitRunner) -> Result<Vec<u8>, LoadError> {
        match self {
            LeftSource::Absent => Ok(Vec::new()),
            LeftSource::Blob { path, id, kind } => {
                Ok(read_side(runner, path, *kind, ContentSource::Revision(id))?.bytes)
            }
        }
    }
}

/// The size of the working-tree file at `path` under `root`, which must be a regular file: a
/// named pipe or a device would block the reading, and with it every later file (D034). It is
/// read from the file system without following a symlink.
fn regular_file_size(root: &Path, path: &Path) -> io::Result<u64> {
    let file = root.join(path);
    let meta = std::fs::symlink_metadata(&file)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", file.display())))?;
    if !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{}: not a regular file", file.display()),
        ));
    }
    Ok(meta.len())
}

/// The right side of an entry: the index under `--staged`, else the working tree; in a commit,
/// the file's blob in the commit (D076).
enum RightSource<'a> {
    /// No right side: a deleted file.
    Absent,
    /// The blob `id` at `path`, of the kind `kind`.
    Blob {
        path: &'a Path,
        id: &'a str,
        kind: SideKind,
    },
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
        // An untracked file has no listed mode; it is read as a regular file.
        let kind = match change.new_mode {
            Some(mode) => SideKind::from_mode(mode),
            None => Some(SideKind::File),
        };
        let path = change.path.as_path();
        match kind {
            _ if change.status == ChangeStatus::Deleted => RightSource::Absent,
            None => RightSource::Absent,
            Some(kind) if sides.staged => RightSource::Index { path, kind },
            Some(kind) => RightSource::WorkingTree {
                root: &sides.root,
                path,
                kind,
            },
        }
    }

    /// The right side of the file `change` of a commit whose blob in the commit is `new_id`.
    fn of_commit(change: &'a ChangedFile, new_id: Option<&'a str>) -> Self {
        let kind = change.new_mode.and_then(SideKind::from_mode);
        match (kind, new_id) {
            (Some(kind), Some(id)) => RightSource::Blob {
                path: &change.path,
                id,
                kind,
            },
            _ => RightSource::Absent,
        }
    }

    fn size(&self, runner: &GitRunner) -> Result<Option<u64>, LoadError> {
        Ok(match self {
            RightSource::Absent => None,
            RightSource::Blob { path, id, .. } => {
                read_size(runner, path, ContentSource::Revision(id))?
            }
            RightSource::Index { path, .. } => read_size(runner, path, ContentSource::Index)?,
            RightSource::WorkingTree {
                root,
                path,
                kind: SideKind::File,
            } => Some(regular_file_size(root, path)?),
            RightSource::WorkingTree { root, path, .. } => Some(working_tree_size(root, path)?),
        })
    }

    fn read(&self, runner: &GitRunner) -> Result<Vec<u8>, LoadError> {
        Ok(match self {
            RightSource::Absent => Vec::new(),
            RightSource::Blob { path, id, kind } => {
                read_side(runner, path, *kind, ContentSource::Revision(id))?.bytes
            }
            RightSource::Index { path, kind } => {
                read_side(runner, path, *kind, ContentSource::Index)?.bytes
            }
            RightSource::WorkingTree {
                root,
                path,
                kind: SideKind::Symlink,
            } => read_working_tree_symlink(root, path)?.bytes,
            RightSource::WorkingTree { root, path, .. } => std::fs::read(root.join(path))?,
        })
    }
}
