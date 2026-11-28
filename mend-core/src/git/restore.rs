//! Restoring a deleted file from the comparison's left side (D041).

use std::ffi::OsStr;
use std::fmt;
use std::path::Path;

use super::{ChangeStatus, ChangedFile, GitError, GitRunner};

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
    runner: &GitRunner,
    root: &Path,
    base: &str,
    staged: bool,
    entry: &ChangedFile,
) -> Result<(), RestoreError> {
    // Both refusals come before any process starts; `--staged` first (D006, D061).
    if staged {
        return Err(RestoreError::Staged);
    }
    if entry.status != ChangeStatus::Deleted {
        return Err(RestoreError::NotDeleted);
    }
    let source = format!("--source={base}");
    let args: [&OsStr; 6] = [
        OsStr::new("--literal-pathspecs"),
        OsStr::new("restore"),
        OsStr::new(&source),
        OsStr::new("--worktree"),
        OsStr::new("--"),
        entry.path.as_os_str(),
    ];
    runner
        .in_dir(root)
        .run(args)
        .map(drop)
        .map_err(RestoreError::Git)
}
