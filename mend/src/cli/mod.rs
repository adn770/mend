//! The command line: arguments, the rules between flags, exit codes and the one-line messages
//! printed before the screen opens (S036, D005, D007, D008, D022, D028, D047, D048, D051, D063).
//! Pure: nothing here opens the terminal or runs git.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use mend_core::config::{Config, KeymapName};

#[cfg(test)]
mod tests;

/// The left side of the comparison (D005, D047).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeftSide {
    /// `HEAD`, the default.
    Head,
    /// The revision given with `--base`.
    Rev(String),
    /// The merge-base of the `--base` revision and `HEAD` (`--merge-base`).
    MergeBase(String),
}

/// The right side of the comparison (D005, D007).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RightSide {
    /// The working tree, the default.
    WorkingTree,
    /// The index (`--staged`).
    Index,
}

/// What the run compares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A review of the repository's changes.
    Review {
        /// The left side.
        left: LeftSide,
        /// The right side.
        right: RightSide,
        /// Whether untracked files are included (`--untracked`).
        untracked: bool,
        /// The path arguments, in order.
        paths: Vec<PathBuf>,
    },
    /// Two files or directories compared outside git (`--no-index`).
    NoIndex {
        /// The old side.
        old: PathBuf,
        /// The new side.
        new: PathBuf,
    },
}

/// The parsed command line of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// What is compared.
    pub mode: Mode,
    /// `--keymap`, overriding the configured keymap.
    pub keymap: Option<KeymapName>,
    /// `--config`, the configuration file to read instead of the default one.
    pub config: Option<PathBuf>,
}

/// What a command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    /// Run mend.
    Run(Options),
    /// Print this help on standard output and exit with `0`.
    Help(String),
    /// Print this version on standard output and exit with `0`.
    Version(String),
}

impl Parsed {
    /// The exit code that ends the run right after parsing: `0` for help and version, `None`
    /// for a run.
    pub fn exit_code(&self) -> Option<i32> {
        todo!("S036")
    }
}

/// A reason to end the run: the exit code and the one line for standard error or output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exit {
    code: i32,
    line: String,
}

impl Exit {
    /// A usage error: exit code `2`, the line `mend: <message>`.
    pub fn usage(_message: &str) -> Exit {
        todo!("S036")
    }

    /// A runtime error: exit code `1`, the line `mend: <message>`.
    pub fn runtime(_message: &str) -> Exit {
        todo!("S036")
    }

    /// Nothing to review: exit code `0`, the line `mend: no changes`, with the untracked hint
    /// when `untracked` is not zero.
    pub fn no_changes(_untracked: usize) -> Exit {
        todo!("S036")
    }

    /// No terminal on standard input or output: exit code `1`.
    pub fn needs_terminal() -> Exit {
        todo!("S036")
    }

    /// The process exit code.
    pub fn code(&self) -> i32 {
        todo!("S036")
    }

    /// The single line, starting with `mend: ` and without a line end.
    pub fn line(&self) -> &str {
        todo!("S036")
    }
}

/// Parses the arguments after the program name.
pub fn parse<I, S>(_args: I) -> Result<Parsed, Exit>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString> + Clone,
{
    todo!("S036")
}

/// Reads the configuration: the file named with `--config` (which must be readable), else the
/// default file at `default_path` (which may be absent). Any problem is a usage error naming the
/// file, line and problem.
pub fn load_configuration(_options: &Options, _default_path: &Path) -> Result<Config, Exit> {
    todo!("S036")
}

/// The keymap of the run: `--keymap` when given, else the configured one.
pub fn effective_keymap(_options: &Options, _config: &Config) -> KeymapName {
    todo!("S036")
}

/// What the review turned out to hold, once the repository and revisions were resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewState {
    /// At least one file.
    Files,
    /// No files.
    Empty {
        /// How many untracked files exist (not listed without `--untracked`).
        untracked: usize,
        /// Whether recovery copies exist (D044).
        recovery_copies: bool,
    },
}

/// The outcome of each start-up stage, for choosing which problem is reported first. The caller
/// fills it in stage by stage and should not run a later stage once an earlier one failed (for
/// example, no git work after an options or configuration error): give the later stages any
/// value then, since `check_startup` reports the earlier problem and ignores them.
#[derive(Clone, Debug)]
pub struct StartUp {
    /// The options and their combinations.
    pub options: Result<(), Exit>,
    /// The configuration file.
    pub config: Result<(), Exit>,
    /// The repository, revisions and merge-base, then the review's contents.
    pub review: Result<ReviewState, Exit>,
    /// Whether standard input is a terminal.
    pub stdin_is_terminal: bool,
    /// Whether standard output is a terminal.
    pub stdout_is_terminal: bool,
}

/// The first problem of the start-up, in the order options, configuration, repository and
/// revisions, empty review, terminal; `None` when the screen can open.
pub fn check_startup(_startup: StartUp) -> Option<Exit> {
    todo!("S036")
}
