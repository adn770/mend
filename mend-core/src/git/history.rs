//! The commit walk of history mode and a commit's files (D076, D034, D064).

use std::path::PathBuf;
use std::time::SystemTime;

use super::{ChangedFile, GitError, GitRunner};

/// How many commits one page of the walk holds (D076).
pub const COMMIT_PAGE_SIZE: usize = 500;

/// One commit of the walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// The full object id.
    pub id: String,
    /// The short id git chooses.
    pub short_id: String,
    /// The full ids of the parents, in order; none for a root commit.
    pub parents: Vec<String>,
    /// The author's name.
    pub author_name: String,
    /// The author's email.
    pub author_email: String,
    /// When the author made the commit.
    pub author_date: SystemTime,
    /// The committer's name.
    pub committer_name: String,
    /// The committer's email.
    pub committer_email: String,
    /// When the committer made the commit.
    pub committer_date: SystemTime,
    /// The first line of the message.
    pub subject: String,
    /// The whole message, with replacement characters for bytes that are not UTF-8.
    pub message: String,
    /// The branches, then the tags, pointing at the commit.
    pub names: Vec<String>,
}

/// One page of the walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitPage {
    /// Up to [`COMMIT_PAGE_SIZE`] commits, in git's default order.
    pub commits: Vec<Commit>,
    /// Whether commits remain after this page.
    pub more: bool,
}

/// A walk over the commits of a repository, read page by page from one running `git log`.
#[derive(Debug)]
pub struct CommitWalk {
    range: Option<String>,
    paths: Vec<PathBuf>,
}

impl CommitWalk {
    /// A walk over `range` limited to `paths`.
    pub fn new(range: Option<&str>, paths: &[PathBuf]) -> CommitWalk {
        CommitWalk {
            range: range.map(str::to_string),
            paths: paths.to_vec(),
        }
    }

    /// Reads the next page.
    pub fn next_page(&mut self, runner: &GitRunner) -> Result<CommitPage, GitError> {
        let _ = (&self.range, &self.paths, runner);
        todo!("S084")
    }
}

/// One file a commit changes against its first parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFile {
    /// The file as a review lists it.
    pub file: ChangedFile,
    /// The full id of its blob in the commit; `None` for a deleted file.
    pub new_id: Option<String>,
}

/// The files of one commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFiles {
    /// The files that match the paths, in git's order.
    pub files: Vec<CommitFile>,
    /// How many files the commit changes in all, whatever the paths.
    pub total: usize,
}

/// Lists the files `commit` changes against its first parent, limited to `paths`.
pub fn list_commit_files(
    runner: &GitRunner,
    commit: &Commit,
    paths: &[PathBuf],
) -> Result<CommitFiles, GitError> {
    let _ = (runner, commit, paths);
    todo!("S084")
}
