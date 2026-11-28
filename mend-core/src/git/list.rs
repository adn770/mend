//! Listing the files that differ between the two sides of a comparison (D034, D064).

use std::path::PathBuf;

use super::{GitError, GitRunner};

/// How a file differs between the two sides, as git's one-letter status code (D011, D063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeStatus {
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
    /// `T`: the kind of the file changed (regular file, symlink, submodule).
    TypeChanged,
    /// `?`: untracked.
    Untracked,
}

impl ChangeStatus {
    /// The one-letter code git and the sidebar use.
    pub fn code(self) -> char {
        todo!("S012")
    }
}

/// One file that differs between the two sides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    /// How the file differs.
    pub status: ChangeStatus,
    /// The path on the right side, relative to the repository root, exactly as on disk.
    pub path: PathBuf,
    /// For a rename or copy, the path of its source on the left side.
    pub old_path: Option<PathBuf>,
    /// The file mode on the left side; `None` when there is no left side (untracked).
    pub old_mode: Option<u32>,
    /// The file mode on the right side.
    pub new_mode: Option<u32>,
    /// The full object id on the left side; `None` when there is no left side (untracked).
    pub old_id: Option<String>,
    /// Whether git treats the file as binary.
    pub binary: bool,
}

/// The listing of one review: the tracked entries, then the untracked files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewList {
    /// Every entry, tracked first, untracked (`?`) last.
    pub entries: Vec<ChangedFile>,
}

impl ReviewList {
    /// How many of the entries are untracked files.
    pub fn untracked_count(&self) -> usize {
        todo!("S012")
    }
}

/// Lists the files that differ between `base` (an already resolved revision) and the working
/// tree, or the index when `staged`, plus the untracked files. `paths` limit the listing as
/// `git diff`'s paths do, relative to the runner's directory; none means the whole repository.
pub fn list_changes(
    runner: &GitRunner,
    base: &str,
    staged: bool,
    paths: &[PathBuf],
) -> Result<ReviewList, GitError> {
    let _ = (runner, base, staged, paths);
    todo!("S012")
}
