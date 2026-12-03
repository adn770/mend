//! Running the `git` command: fixed global options, environment, cancellation, typed errors,
//! repository discovery (D034, D022, D051), listing the files under review (D064), reading
//! their content, and the unmerged files with their versions and conflict labels (D042).

mod base;
mod conflict;
mod content;
mod discover;
mod history;
mod list;
mod restore;
mod runner;

use std::fmt;
use std::io;
use std::process::ExitStatus;

pub use base::{NO_COMMITS_TITLE, ResolvedBase, resolve_base};
pub use conflict::{
    ConflictLabels, ConflictSide, ConflictVersion, Operation, UnmergedFile, conflict_labels,
    detect_operation, list_unmerged, parse_unmerged, read_conflict_version,
};
pub use content::{
    ContentSource, SideContent, SideKind, SubmoduleSummary, is_submodule_mode, read_blob,
    read_index_blob, read_side, read_size, read_submodule_summary, read_working_tree_symlink,
};
pub use discover::discover_repository;
pub use history::{
    COMMIT_PAGE_SIZE, Commit, CommitFile, CommitFiles, CommitPage, CommitWalk, WalkStopper,
    list_commit_files,
};
pub use list::{ChangeStatus, ChangedFile, ReviewList, list_changes};
pub use restore::{RestoreError, restore_deleted};
pub use runner::{DEFAULT_TIMEOUT, GitRunner};

/// Why a git call failed.
#[derive(Debug)]
pub enum GitError {
    /// No `git` executable could be started.
    GitNotFound,
    /// The command ran longer than the timeout and was killed.
    TimedOut,
    /// The command was stopped from another thread and killed (D076).
    Stopped,
    /// The command exited non-zero; `stderr` is git's text, unchanged.
    Failed {
        /// The exit status of the command.
        status: ExitStatus,
        /// Git's standard error output, byte for byte.
        stderr: Vec<u8>,
    },
    /// The directory is not inside a git repository.
    NotARepository,
    /// The repository has no working tree (bare repository or inside `.git`).
    NoWorkingTree,
    /// The revision names nothing git can resolve.
    UnknownRevision(String),
    /// The revision resolves, but not to a commit (a tree or a blob).
    NotACommit(String),
    /// The revision and `HEAD` have no common ancestor.
    NoCommonAncestor(String),
    /// Git's output did not have the expected form; the text says which part.
    UnexpectedOutput(String),
    /// Another I/O failure while running the command.
    Io(io::Error),
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitError::GitNotFound => f.write_str("git not found"),
            GitError::TimedOut => f.write_str("git timed out"),
            GitError::Stopped => f.write_str("git stopped"),
            // Git's own wording, in the user's locale; only the final newline is dropped so
            // the message prints as one line.
            GitError::Failed { status, stderr } => {
                let text = String::from_utf8_lossy(stderr);
                let text = text.strip_suffix('\n').unwrap_or(&text);
                if text.is_empty() {
                    // Git said nothing; the status is all there is to tell.
                    write!(f, "git failed ({status})")
                } else {
                    f.write_str(text)
                }
            }
            GitError::NotARepository => {
                f.write_str("not a git repository (use --no-index to compare files)")
            }
            GitError::NoWorkingTree => {
                f.write_str("no working tree (bare repository or inside .git)")
            }
            GitError::UnknownRevision(rev) => write!(f, "unknown revision '{rev}'"),
            GitError::NotACommit(rev) => write!(f, "not a commit: '{rev}'"),
            GitError::NoCommonAncestor(rev) => write!(f, "no common ancestor of '{rev}' and HEAD"),
            GitError::UnexpectedOutput(what) => write!(f, "unexpected git output: {what}"),
            GitError::Io(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for GitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            GitError::Io(err) => Some(err),
            _ => None,
        }
    }
}
