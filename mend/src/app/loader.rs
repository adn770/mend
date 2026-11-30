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
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use mend_core::git::{ChangedFile, GitError, GitRunner, ResolvedBase, UnmergedFile};
use mend_core::review::{EntryContent, EntryKind, LoadError, ReadOnlyReason, ReviewSides};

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
    /// Why the right side cannot be edited: it is not valid UTF-8 or mixes line endings (D043,
    /// S047). `None` when it may be edited.
    pub right_read_only: Option<ReadOnlyReason>,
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
        Vec::new()
    }

    /// Reads the review again for a refresh: resolves the left side afresh and lists the changed
    /// and the unmerged files, and points later reads at the new left side and the new list
    /// (S053; D018, D047, D058). The error is the text to show. A loader that cannot list the
    /// review again says so.
    fn relist(&mut self) -> Result<Refreshed, String> {
        Err(NO_REFRESH.to_string())
    }
}

/// What a refresh reads again from git: the left side resolved afresh, the changed files and the
/// unmerged ones (S053; D018, D042, D047, D058).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relisted {
    /// The left side as it resolves now, so that a moved `--base` is picked up (D047).
    pub base: ResolvedBase,
    /// The files under review, without the untracked ones when `--untracked` is not given.
    pub entries: Vec<ChangedFile>,
    /// The unmerged files (D042).
    pub unmerged: Vec<UnmergedFile>,
}

/// What a loader answers to a refresh: the review listed again, and whether the left side now
/// resolves to another commit than the one files were read against until then (D047).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refreshed {
    /// The review as git lists it now.
    pub listing: Relisted,
    /// The left side moved, so the files already read have another left text.
    pub base_moved: bool,
}

/// What a loader that cannot list the review again answers to a refresh.
const NO_REFRESH: &str = "cannot refresh this review";

/// How a refresh lists the review again: resolves the left side and lists the files (S053).
pub type RelistFn = Box<dyn FnMut() -> Result<Relisted, GitError>>;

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
    let placeholder = match result {
        Ok(EntryContent::Text { left, right, .. }) => {
            return Arrival::Text(Loaded {
                path,
                left: left.text,
                right_read_only: right.read_only,
                right: right.text,
            });
        }
        Ok(EntryContent::Submodule { summary, .. }) => {
            Placeholder::Summary(Summary::Submodule(summary))
        }
        Ok(EntryContent::Summary(entry)) => match entry.kind {
            EntryKind::BinarySummary { old_size, new_size } => {
                Placeholder::Summary(Summary::Binary {
                    old: old_size,
                    new: new_size,
                })
            }
            EntryKind::TooLarge { old_size, new_size } => Placeholder::Summary(Summary::TooLarge {
                old: old_size,
                new: new_size,
            }),
            EntryKind::UnmergedSummary => Placeholder::Summary(Summary::Unmerged),
            // mend-core summarises only the kinds above; the others always come with text.
            EntryKind::SubmoduleSummary | EntryKind::Symlink { .. } | EntryKind::Text { .. } => {
                Placeholder::Error(format!("cannot show {}", path.display()))
            }
        },
        Err(LoadError::Git(GitError::TimedOut)) => Placeholder::Notice(Notice::GitTimedOut),
        Err(error) => Placeholder::Error(error.to_string()),
    };
    Arrival::Unshown(Unshown { path, placeholder })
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
    /// How a refresh lists the review again, and the sides the worker reads with, whose left
    /// side it moves; `None` for a loader that cannot refresh.
    relister: Option<Relister>,
}

/// What a [`GitLoader`] refreshes through.
struct Relister {
    relist: RelistFn,
    /// The sides the worker reads each file with.
    sides: Arc<Mutex<ReviewSides>>,
}

impl GitLoader {
    /// A loader for the review's `entries`, each read by `load` on one worker thread.
    pub fn spawn(entries: Vec<ChangedFile>, mut load: LoadFn) -> io::Result<GitLoader> {
        let (requests, inbox) = mpsc::channel::<ChangedFile>();
        let (outbox, outcomes) = mpsc::channel::<Outcome>();
        let worker = thread::Builder::new()
            .name("mend-loader".to_string())
            .spawn(move || {
                for change in inbox {
                    let outcome = load(&change);
                    if outbox.send((change.path, outcome)).is_err() {
                        // The loader is gone: nobody wants the rest.
                        break;
                    }
                }
            })?;
        Ok(GitLoader {
            entries: entries
                .into_iter()
                .map(|entry| (entry.path.clone(), entry))
                .collect(),
            requests,
            outcomes,
            worker: Some(worker),
            unshown: Vec::new(),
            relister: None,
        })
    }

    /// A loader reading the review's `entries` from git with `runner`, which works in the
    /// repository root, and from the working tree of `sides`; a refresh lists the review again
    /// with `relist` and reads later files against the left side it resolves (D047).
    pub fn for_review(
        entries: Vec<ChangedFile>,
        runner: GitRunner,
        sides: ReviewSides,
        relist: RelistFn,
    ) -> io::Result<GitLoader> {
        let sides = Arc::new(Mutex::new(sides));
        let worker_sides = Arc::clone(&sides);
        let mut loader = GitLoader::spawn(
            entries,
            Box::new(move |change| {
                let sides = lock(&worker_sides).clone();
                mend_core::review::load_entry(&runner, &sides, change)
            }),
        )?;
        loader.relister = Some(Relister { relist, sides });
        Ok(loader)
    }
}

impl Loader for GitLoader {
    fn start(&mut self, path: &Path) {
        if let Some(entry) = self.entries.get(path) {
            // A send fails only once the worker has ended; `finished` then reports why.
            let _ = self.requests.send(entry.clone());
        }
    }

    fn finished(&mut self) -> Vec<Loaded> {
        let mut loaded = Vec::new();
        loop {
            match self.outcomes.try_recv() {
                Ok((path, outcome)) => match arrival(path, outcome) {
                    Arrival::Text(text) => loaded.push(text),
                    Arrival::Unshown(unshown) => self.unshown.push(unshown),
                },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.join_worker();
                    break;
                }
            }
        }
        loaded
    }

    fn unshown(&mut self) -> Vec<Unshown> {
        std::mem::take(&mut self.unshown)
    }

    fn relist(&mut self) -> Result<Refreshed, String> {
        let Some(relister) = self.relister.as_mut() else {
            return Err(NO_REFRESH.to_string());
        };
        let listing = (relister.relist)().map_err(|error| error.to_string())?;
        let base_moved = {
            let mut sides = lock(&relister.sides);
            let moved = sides.base != listing.base.id;
            sides.base.clone_from(&listing.base.id);
            moved
        };
        self.entries = listing
            .entries
            .iter()
            .map(|entry| (entry.path.clone(), entry.clone()))
            .collect();
        Ok(Refreshed {
            listing,
            base_moved,
        })
    }
}

/// The sides behind `sides`; a worker that panicked holding them left them whole, since it only
/// clones them.
fn lock(sides: &Mutex<ReviewSides>) -> MutexGuard<'_, ReviewSides> {
    sides.lock().unwrap_or_else(PoisonError::into_inner)
}

impl GitLoader {
    /// Joins the worker once it has ended. Its panic is raised again here with `panic!`, not
    /// `resume_unwind`, so the panic hook of S045 runs on this thread and ends the session.
    fn join_worker(&mut self) {
        if let Some(worker) = self.worker.take()
            && let Err(payload) = worker.join()
        {
            panic!("the loader thread panicked: {}", panic_message(&*payload));
        }
    }
}

/// The text a panic was raised with, when it is a string.
fn panic_message(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("(no message)")
}

#[cfg(test)]
mod relist_tests;
#[cfg(test)]
mod tests;
