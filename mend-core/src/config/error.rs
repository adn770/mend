//! The configuration error: the file, the line when there is one, and the problem (D028, D051).

use std::fmt;
use std::path::{Path, PathBuf};

/// A configuration error: the file, the line when there is one, and the problem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {
    path: PathBuf,
    line: Option<usize>,
    message: String,
    kind: ErrorKind,
}

/// Whether the file could not be read or its contents are invalid; they display differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ErrorKind {
    Read,
    Invalid,
}

impl ConfigError {
    /// A file that cannot be read, with the reason (D051, D063).
    pub(super) fn read(path: &Path, reason: String) -> ConfigError {
        ConfigError {
            path: path.to_path_buf(),
            line: None,
            message: reason,
            kind: ErrorKind::Read,
        }
    }

    /// Invalid contents: the problem, at `line` when it is known.
    pub(super) fn invalid(path: &Path, line: Option<usize>, message: String) -> ConfigError {
        ConfigError {
            path: path.to_path_buf(),
            line,
            message,
            kind: ErrorKind::Invalid,
        }
    }

    /// The configuration file the error is about.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The 1-based line of the problem; `None` for a file that cannot be read.
    pub fn line(&self) -> Option<usize> {
        self.line
    }

    /// The problem, naming the setting.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.display();
        match (self.kind, self.line) {
            (ErrorKind::Read, _) => write!(f, "cannot read config {path}: {}", self.message),
            (ErrorKind::Invalid, Some(line)) => write!(f, "{path}:{line}: {}", self.message),
            (ErrorKind::Invalid, None) => write!(f, "{path}: {}", self.message),
        }
    }
}

impl std::error::Error for ConfigError {}
