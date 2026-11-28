//! Running the `git` command: fixed global options, environment, cancellation, typed errors and
//! repository discovery (D034, D022, D051). Nothing here parses git's output.

use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::Duration;

/// How long a git command may run before it is killed.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// Why a git call failed.
#[derive(Debug)]
pub enum GitError {
    /// No `git` executable could be started.
    GitNotFound,
    /// The command ran longer than the timeout and was killed.
    TimedOut,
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
    /// Another I/O failure while running the command.
    Io(io::Error),
}

impl fmt::Display for GitError {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S011")
    }
}

impl std::error::Error for GitError {}

/// Runs git commands in one directory.
pub struct GitRunner;

impl GitRunner {
    /// A runner for `dir` with the default timeout.
    pub fn new(_dir: impl Into<PathBuf>) -> Self {
        todo!("S011")
    }

    /// The same runner with another timeout.
    pub fn with_timeout(self, _timeout: Duration) -> Self {
        todo!("S011")
    }

    /// Runs `git` with `args` and returns its standard output.
    pub fn run<I, S>(&self, _args: I) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        todo!("S011")
    }
}

/// Finds the root of the working tree that contains `dir`, as an absolute path.
pub fn discover_repository(_dir: &Path) -> Result<PathBuf, GitError> {
    todo!("S011")
}
