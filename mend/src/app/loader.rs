//! Where file contents come from: the [`Loader`] the application reads through, and the real one,
//! [`GitLoader`], whose worker thread reads each requested file's two sides with mend-core's
//! loading, so the loop keeps handling keys and shows `loading…` meanwhile (S046; D034). A panic
//! on the worker reaches the main thread at the next [`Loader::finished`], since only a
//! main-thread panic ends the terminal session (S045).

use std::any::Any;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};

use mend_core::git::{ChangedFile, GitError, GitRunner};
use mend_core::review::{EntryContent, EntryKind, LoadError, ReviewSides};

use crate::ui::summary::{Notice, Summary};

/// The text of both sides of a file once read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The path of the file in the review.
    pub path: PathBuf,
    /// The left side's text.
    pub left: String,
    /// The right side's text.
    pub right: String,
}

/// What the comparison area shows instead of the panes for a file that has no text to compare
/// (D021, D034, D038, D052).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placeholder {
    /// A binary, too large, submodule or unmerged summary.
    Summary(Summary),
    /// A short message, such as `git timed out`.
    Notice(Notice),
    /// Why the file could not be read, in git's or the system's words.
    Error(String),
}

/// A file whose reading ended without text to compare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unshown {
    /// The path of the file in the review.
    pub path: PathBuf,
    /// What is shown instead.
    pub placeholder: Placeholder,
}

/// Where the content of a file comes from. Reading never blocks the loop: [`Loader::start`]
/// begins it and [`Loader::finished`] hands over what has arrived since the last call (D034).
pub trait Loader {
    /// Starts reading both sides of the file at `path`.
    fn start(&mut self, path: &Path);

    /// The files whose reading has finished since the last call.
    fn finished(&mut self) -> Vec<Loaded>;

    /// The files whose reading ended without text since the last call; [`App::poll`](super::state::App::poll) asks
    /// right after [`Loader::finished`].
    fn unshown(&mut self) -> Vec<Unshown> {
        todo!("S046")
    }
}

/// What the worker does with one entry.
pub type LoadFn = Box<dyn FnMut(&ChangedFile) -> Result<EntryContent, LoadError> + Send>;

/// The outcome of reading one file, as the application takes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arrival {
    /// Text to compare.
    Text(Loaded),
    /// Something shown instead of the panes.
    Unshown(Unshown),
}

/// The application's view of what loading `path` gave: the decoded texts, a summary for a
/// binary, too large or submodule entry, `git timed out`, or the error's text (D021, D034, D038,
/// D052).
pub fn arrival(path: PathBuf, result: Result<EntryContent, LoadError>) -> Arrival {
    todo!("S046")
}

/// What the worker sends back: the path read and its outcome.
type Outcome = (PathBuf, Result<EntryContent, LoadError>);

/// Reads files on a worker thread, one at a time in the order they were started.
pub struct GitLoader {
    /// The review's entries by path, which tell the worker how to read each file.
    entries: HashMap<PathBuf, ChangedFile>,
    requests: Sender<ChangedFile>,
    outcomes: Receiver<Outcome>,
    /// The worker, until it has been joined.
    worker: Option<JoinHandle<()>>,
    /// Files that arrived without text, kept for [`Loader::unshown`].
    unshown: Vec<Unshown>,
}

impl GitLoader {
    /// A loader for the review's `entries`, each read by `load` on one worker thread.
    pub fn spawn(entries: Vec<ChangedFile>, mut load: LoadFn) -> io::Result<GitLoader> {
        todo!("S046")
    }

    /// A loader reading the review's `entries` from git with `runner`, which works in the
    /// repository root, and from the working tree of `sides`.
    pub fn for_review(
        entries: Vec<ChangedFile>,
        runner: GitRunner,
        sides: ReviewSides,
    ) -> io::Result<GitLoader> {
        todo!("S046")
    }
}

impl Loader for GitLoader {
    fn start(&mut self, path: &Path) {
        todo!("S046")
    }

    fn finished(&mut self) -> Vec<Loaded> {
        todo!("S046")
    }

    fn unshown(&mut self) -> Vec<Unshown> {
        todo!("S046")
    }
}

impl GitLoader {
    /// Joins the worker once it has ended. Its panic is raised again here with `panic!`, not
    /// `resume_unwind`, so the panic hook of S045 runs on this thread and ends the session.
    fn join_worker(&mut self) {
        todo!("S046")
    }
}

/// The text a panic was raised with, when it is a string.
fn panic_message(payload: &(dyn Any + Send)) -> &str {
    todo!("S046")
}

#[cfg(test)]
mod tests;
