//! Reading one side of one entry when the file is first shown: filtered blobs, symlink targets
//! and submodule summaries (D034, D038, D063, D064).

use std::path::Path;

use super::{GitError, GitRunner};

/// The old and new commits of a submodule entry, and whether it has uncommitted changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmoduleSummary {
    /// The full id of the left commit; `None` for an added submodule.
    pub old: Option<String>,
    /// The full id of the right commit; `None` for a removed submodule.
    pub new: Option<String>,
    /// Whether the submodule has uncommitted changes.
    pub dirty: bool,
}

/// Reads the blob `object` in working-tree form.
pub fn read_blob(_runner: &GitRunner, _path: &Path, _object: &str) -> Result<Vec<u8>, GitError> {
    todo!("S014")
}

/// Reads the staged content of `path` in working-tree form.
pub fn read_index_blob(_runner: &GitRunner, _path: &Path) -> Result<Vec<u8>, GitError> {
    todo!("S014")
}

/// Reads the summary of the submodule at `path` against `base`, or the index with `cached`.
pub fn read_submodule_summary(
    _runner: &GitRunner,
    _path: &Path,
    _base: &str,
    _cached: bool,
) -> Result<SubmoduleSummary, GitError> {
    todo!("S014")
}
