//! The configuration error: the file, the line when there is one, and the problem (D028, D051).

use std::fmt;
use std::path::Path;

/// A configuration error: the file, the line when there is one, and the problem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {}

impl ConfigError {
    /// The configuration file the error is about.
    pub fn path(&self) -> &Path {
        todo!("S032")
    }

    /// The 1-based line of the problem; `None` for a file that cannot be read.
    pub fn line(&self) -> Option<usize> {
        todo!("S032")
    }

    /// The problem, naming the setting.
    pub fn message(&self) -> &str {
        todo!("S032")
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S032")
    }
}

impl std::error::Error for ConfigError {}
