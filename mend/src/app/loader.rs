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

use mend_core::git::{
    ChangedFile, ConflictLabels, ConflictSide, GitError, GitRunner, ResolvedBase, RestoreError,
    UnmergedFile, conflict_labels, read_conflict_version, restore_deleted,
};
use mend_core::review::{EntryContent, EntryKind, LoadError, ReadOnlyReason, ReviewSides, decode};

use crate::ui::summary::{Notice, Summary};

mod history;
mod no_index;

pub use no_index::{NoIndexEntries, NoIndexLoader, NoIndexPaths};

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

/// The three versions of an unmerged file and the titles that name them (S056; D042, D063).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictVersions {
    /// Ours (stage 2), in working-tree form; `None` when the current side deleted the file.
    pub ours: Option<String>,
    /// Theirs (stage 3); `None` when the other side deleted the file.
    pub theirs: Option<String>,
    /// The common ancestor (stage 1); `None` when the sides added the file independently.
    pub ancestor: Option<String>,
    /// The versions that exist but git failed to read, with git's message; their text is
    /// `None` (D063).
    pub unreadable: Vec<(ConflictSide, String)>,
    /// The titles of the versions for the operation in progress; the plain side names when git
    /// failed to read them (D063).
    pub labels: ConflictLabels,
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

    /// The versions of the unmerged file at `path`, whose [`Loaded`] has arrived; `None` for a file
    /// that is not unmerged, or when its conflict is not shown (`--staged`). For an unmerged file
    /// the application takes the left pane's text from these versions, not from
    /// [`Loaded::left`] (S056; D042).
    fn conflict_versions(&mut self, _path: &Path) -> Option<ConflictVersions> {
        None
    }

    /// Reads the review again for a refresh: resolves the left side afresh and lists the changed
    /// and the unmerged files, and points later reads at the new left side and the new list
    /// (S053; D018, D047, D058). The error is the text to show. A loader that cannot list the
    /// review again says so.
    fn relist(&mut self) -> Result<Refreshed, String> {
        Err(NO_REFRESH.to_string())
    }

    /// Restores the deleted file at `path` to the working tree from the review's left side with
    /// `git restore --source=<base> --worktree -- <path>`; the error is git's message (S057;
    /// D041, D063). A loader that cannot reach git says so.
    fn restore(&mut self, _path: &Path) -> Result<(), String> {
        Err(NO_RESTORE.to_string())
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

/// What a loader answers to a refresh: the review listed again, whether the left side now
/// resolves to another commit than the one files were read against until then (D047), and for a
/// review whose sides the loader holds, what changed in them (S059 AC15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refreshed {
    /// The review as git lists it now.
    pub listing: Relisted,
    /// The left side moved, so the files already read have another left text.
    pub base_moved: bool,
    /// The sides held by the loader, as a `--no-index` review's are; `None` for a git review,
    /// whose right side is checked on disk instead (D018).
    pub held: Option<HeldRefresh>,
}

/// What a refresh read again of a review whose both sides the loader holds rather than reads from
/// git or the working tree: a `--no-index` review (S059 AC15; D048).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldRefresh {
    /// The review's entries as read now.
    pub entries: NoIndexEntries,
    /// The files whose right side changed: they are read again when shown.
    pub right_changed: Vec<PathBuf>,
}

/// What a loader that cannot list the review again answers to a refresh.
const NO_REFRESH: &str = "cannot refresh this review";

/// What a loader that cannot reach git answers to a restore.
const NO_RESTORE: &str = "cannot restore files in this review";

/// What a restore of a path the review does not list answers.
const NOT_LISTED: &str = "no such file in this review";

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
    /// The unmerged files and the versions the worker has read of them (S056).
    conflicts: Arc<Mutex<Conflicts>>,
}

/// What a [`GitLoader`] knows of the unmerged files, shared with its worker (S056; D042).
#[derive(Default)]
struct Conflicts {
    /// The unmerged files by path.
    unmerged: HashMap<PathBuf, UnmergedFile>,
    /// The versions read of each unmerged file, stored before its text is sent, so they are
    /// there when the text arrives.
    versions: HashMap<PathBuf, ConflictVersions>,
}

/// What a [`GitLoader`] refreshes and restores through.
struct Relister {
    relist: RelistFn,
    /// Runs git in the repository root, for restoring a deleted file (S057).
    runner: GitRunner,
    /// The sides the worker reads each file with.
    sides: Arc<Mutex<ReviewSides>>,
}

impl GitLoader {
    /// A loader for the review's `entries`, each read by `load` on one worker thread, which knows
    /// of no unmerged file; the tests give their own `load`.
    #[cfg(test)]
    pub fn spawn(entries: Vec<ChangedFile>, load: LoadFn) -> io::Result<GitLoader> {
        GitLoader::spawn_sharing(entries, load, Arc::default())
    }

    /// A loader for the review's `entries`, each read by `load` on one worker thread, which
    /// shares `conflicts` with the loader.
    fn spawn_sharing(
        entries: Vec<ChangedFile>,
        mut load: LoadFn,
        conflicts: Arc<Mutex<Conflicts>>,
    ) -> io::Result<GitLoader> {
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
            conflicts,
        })
    }

    /// Whether the right side is the index (`--staged`), where an unmerged file is only
    /// summarised (D042).
    fn staged(&self) -> bool {
        self.relister
            .as_ref()
            .is_some_and(|relister| lock(&relister.sides).staged)
    }

    /// A loader reading the review's `entries` from git with `runner`, which works in the
    /// repository root, and from the working tree of `sides`; a refresh lists the review again
    /// with `relist` and reads later files against the left side it resolves (D047). The
    /// `unmerged` files have their versions read and, under `--staged`, are summarised (S056;
    /// D042).
    pub fn for_review(
        entries: Vec<ChangedFile>,
        unmerged: Vec<UnmergedFile>,
        runner: GitRunner,
        sides: ReviewSides,
        relist: RelistFn,
    ) -> io::Result<GitLoader> {
        let sides = Arc::new(Mutex::new(sides));
        let worker_sides = Arc::clone(&sides);
        let conflicts = Arc::new(Mutex::new(Conflicts {
            unmerged: by_path(unmerged),
            versions: HashMap::new(),
        }));
        let worker_conflicts = Arc::clone(&conflicts);
        let restorer = runner.clone();
        let mut loader = GitLoader::spawn_sharing(
            entries,
            Box::new(move |change| {
                let sides = lock(&worker_sides).clone();
                let content = mend_core::review::load_entry(&runner, &sides, change)?;
                let unmerged = lock(&worker_conflicts).unmerged.get(&change.path).cloned();
                if let Some(file) = unmerged.filter(|file| !file.is_submodule()) {
                    let versions = read_versions(&runner, &file);
                    lock(&worker_conflicts)
                        .versions
                        .insert(change.path.clone(), versions);
                }
                Ok(content)
            }),
            conflicts,
        )?;
        loader.relister = Some(Relister {
            relist,
            runner: restorer,
            sides,
        });
        Ok(loader)
    }
}

/// The files of `unmerged` by path.
fn by_path(unmerged: Vec<UnmergedFile>) -> HashMap<PathBuf, UnmergedFile> {
    unmerged
        .into_iter()
        .map(|file| (file.path.clone(), file))
        .collect()
}

/// Reads the versions of the unmerged `file` in working-tree form, with the labels of the
/// operation in progress; what git fails to read does not fail the file (D042, D063).
fn read_versions(runner: &GitRunner, file: &UnmergedFile) -> ConflictVersions {
    versions_from(
        &file.versions(),
        |side| {
            let bytes = read_conflict_version(runner, file, side)?;
            Ok(decode(&bytes).text)
        },
        || conflict_labels(runner),
    )
}

/// The versions of an unmerged file whose `existing` sides are each read by `read`, with the
/// labels `labels` reads. A version `read` fails on is unreadable, keeping git's message, and
/// labels that fail to read are the plain `ours`, `theirs` and `ancestor`; neither fails the
/// file (D063).
fn versions_from(
    existing: &[ConflictSide],
    mut read: impl FnMut(ConflictSide) -> Result<String, GitError>,
    labels: impl FnOnce() -> Result<ConflictLabels, GitError>,
) -> ConflictVersions {
    let mut unreadable = Vec::new();
    let mut text = |side: ConflictSide| {
        if !existing.contains(&side) {
            return None;
        }
        read(side)
            .map_err(|err| unreadable.push((side, err.to_string())))
            .ok()
    };
    let ours = text(ConflictSide::Ours);
    let theirs = text(ConflictSide::Theirs);
    let ancestor = text(ConflictSide::Ancestor);
    let labels = labels().unwrap_or_else(|_| ConflictLabels {
        ours: "ours".to_string(),
        theirs: "theirs".to_string(),
        ancestor: "ancestor".to_string(),
    });
    ConflictVersions {
        ours,
        theirs,
        ancestor,
        unreadable,
        labels,
    }
}

impl Loader for GitLoader {
    fn start(&mut self, path: &Path) {
        // Under `--staged` an unmerged file is not among the entries: it is only summarised.
        if self.staged() && lock(&self.conflicts).unmerged.contains_key(path) {
            self.unshown.push(Unshown {
                path: path.to_path_buf(),
                placeholder: Placeholder::Summary(Summary::Unmerged),
            });
            return;
        }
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

    fn conflict_versions(&mut self, path: &Path) -> Option<ConflictVersions> {
        if self.staged() {
            return None;
        }
        lock(&self.conflicts).versions.get(path).cloned()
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
        let mut conflicts = lock(&self.conflicts);
        conflicts.unmerged = by_path(listing.unmerged.clone());
        // A file resolved since is no longer a conflict; one still unmerged keeps its versions
        // until it is read again.
        let Conflicts { unmerged, versions } = &mut *conflicts;
        versions.retain(|path, _| unmerged.contains_key(path));
        drop(conflicts);
        Ok(Refreshed {
            listing,
            base_moved,
            held: None,
        })
    }

    fn restore(&mut self, path: &Path) -> Result<(), String> {
        let Some(relister) = self.relister.as_ref() else {
            return Err(NO_RESTORE.to_string());
        };
        let Some(entry) = self.entries.get(path) else {
            return Err(NOT_LISTED.to_string());
        };
        let sides = lock(&relister.sides).clone();
        // The listing may be older than the disk: a file made again at the path since is no
        // longer deleted, and git would overwrite it (D041). `--staged` keeps its own refusal.
        if !sides.staged && sides.root.join(path).symlink_metadata().is_ok() {
            return Err(RestoreError::NotDeleted.to_string());
        }
        // Git would replace a part of the path that is no longer a folder, or write through a
        // symlink, so a restore under one is refused and nothing is touched (D041, Q232).
        if !sides.staged
            && let Some(part) = not_a_folder(&sides.root, path)
        {
            return Err(format!("{} is not a folder", part.display()));
        }
        restore_deleted(
            &relister.runner,
            &sides.root,
            &sides.base,
            sides.staged,
            entry,
        )
        .map_err(|error| error.to_string())
    }
}

/// The first part of the path above `path` that exists under `root` but is not a folder, a symlink
/// included since it is not followed, as a path relative to `root`.
fn not_a_folder(root: &Path, path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .skip(1)
        .filter(|part| !part.as_os_str().is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .find(|part| {
            root.join(part)
                .symlink_metadata()
                .is_ok_and(|meta| !meta.is_dir())
        })
        .map(Path::to_path_buf)
}

/// The value behind `mutex`; a worker that panicked holding it left it whole, since it only
/// clones from it or inserts one entry into it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
mod conflict_tests;
#[cfg(test)]
mod relist_tests;
#[cfg(test)]
mod restore_tests;
#[cfg(test)]
mod tests;
