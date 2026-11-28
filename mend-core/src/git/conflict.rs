//! Unmerged files: their stages, the operation in progress and the pane labels (D042, D061,
//! D063).

use std::path::PathBuf;

use super::{GitError, GitRunner};

/// The operation that left the conflicts, found from its state in the git directory (D042).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// `git merge`, shown by `MERGE_HEAD`.
    Merge,
    /// `git rebase`, shown by its state directory.
    Rebase,
    /// `git cherry-pick`, shown by `CHERRY_PICK_HEAD`.
    CherryPick,
    /// `git revert`, shown by `REVERT_HEAD`.
    Revert,
}

/// One of the three versions of an unmerged file, in the order of the cycle (D042).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictSide {
    /// Stage 2: the current branch.
    Ours,
    /// Stage 3: the branch, commit or revert being applied.
    Theirs,
    /// Stage 1: the common ancestor.
    Ancestor,
}

/// A version of an unmerged file that exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictVersion {
    /// The file mode, as git prints it in octal (for example `0o100644`).
    pub mode: u32,
    /// The full object id.
    pub id: String,
}

/// One unmerged file, from a `u` line of `git status --porcelain=v2 -z`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmergedFile {
    /// The path relative to the repository root.
    pub path: PathBuf,
    /// The two-letter code of the conflict (`UU`, `AA`, `DU`, `UD`, ...).
    pub xy: String,
    /// Stage 1; `None` when there is no common version.
    pub ancestor: Option<ConflictVersion>,
    /// Stage 2; `None` when the current side deleted the file.
    pub ours: Option<ConflictVersion>,
    /// Stage 3; `None` when the other side deleted the file.
    pub theirs: Option<ConflictVersion>,
}

impl UnmergedFile {
    /// The versions that exist, in cycle order: ours, theirs, ancestor. An unmerged submodule
    /// has none to switch between.
    pub fn versions(&self) -> Vec<ConflictSide> {
        todo!("S015")
    }

    /// Whether the conflict is in a submodule, which is only summarised (D038, D063).
    pub fn is_submodule(&self) -> bool {
        todo!("S015")
    }
}

/// The titles of the three versions in the current operation (D042, D063).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictLabels {
    /// The title of the ours version.
    pub ours: String,
    /// The title of the theirs version.
    pub theirs: String,
    /// The title of the ancestor version.
    pub ancestor: String,
}

/// Reads the unmerged files from the `u` lines of the output of
/// `git status --porcelain=v2 -z`, skipping every other kind of line.
pub fn parse_unmerged(status: &[u8]) -> Result<Vec<UnmergedFile>, GitError> {
    let _ = status;
    todo!("S015")
}

/// The unmerged files under `paths`, relative to the repository root.
pub fn list_unmerged(runner: &GitRunner, paths: &[PathBuf]) -> Result<Vec<UnmergedFile>, GitError> {
    let _ = (runner, paths);
    todo!("S015")
}

/// The bytes of one version of an unmerged file, in working-tree form (D063).
pub fn read_conflict_version(
    runner: &GitRunner,
    file: &UnmergedFile,
    side: ConflictSide,
) -> Result<Vec<u8>, GitError> {
    let _ = (runner, file, side);
    todo!("S015")
}

/// The operation in progress in the repository the runner works in; `None` when there is none.
pub fn detect_operation(runner: &GitRunner) -> Result<Option<Operation>, GitError> {
    let _ = runner;
    todo!("S015")
}

/// The titles of the versions for the operation in progress (D042, D063).
pub fn conflict_labels(runner: &GitRunner) -> Result<ConflictLabels, GitError> {
    let _ = runner;
    todo!("S015")
}
