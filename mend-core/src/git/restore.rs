//! Restoring a deleted file from the comparison's left side (D041).

use std::fmt;
use std::path::Path;

use super::{ChangedFile, GitError, GitRunner};

/// Why a file was not restored.
#[derive(Debug)]
pub enum RestoreError {
    /// The entry's status is not deleted.
    NotDeleted,
    /// The comparison is `--staged`, where mend never writes (D006).
    Staged,
    /// Git failed; its message is carried unchanged.
    Git(GitError),
}

impl fmt::Display for RestoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RestoreError::NotDeleted => f.write_str("only deleted files can be restored"),
            RestoreError::Staged => f.write_str("not available with --staged"),
            RestoreError::Git(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for RestoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RestoreError::Git(err) => Some(err),
            RestoreError::NotDeleted | RestoreError::Staged => None,
        }
    }
}

/// Restores the deleted `entry` to the working tree from `base`, the resolved left side.
///
/// `root` is the repository root S011's discovery found; the one
/// `git restore --source=<base> --worktree -- <path>` runs there, with the entry's
/// root-relative path as a literal pathspec, so pattern characters in a name never match other
/// files. `base` is the comparison's resolved left side (the commit the file comes back from)
/// and `staged` says whether the comparison is `--staged`.
///
/// # Errors
///
/// [`RestoreError::Staged`] when `staged` is set, checked first, and
/// [`RestoreError::NotDeleted`] when the entry's status is not deleted; both are returned before
/// any git process starts. [`RestoreError::Git`] carries git's own error when the restore fails.
pub fn restore_deleted(
    _runner: &GitRunner,
    _root: &Path,
    _base: &str,
    _staged: bool,
    _entry: &ChangedFile,
) -> Result<(), RestoreError> {
    todo!("S016")
}
