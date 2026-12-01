//! The loader of a `--no-index` review: both sides were read when the review was loaded, so each
//! file is handed over as soon as it is asked for, and no git command ever runs. A refresh reads
//! both paths again as at start-up (S059; D021, D048, D063).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mend_core::git::{ChangedFile, ResolvedBase};
use mend_core::review::{EntryStatus, NoIndexEntry, ReadOnlyReason, decode, reload_no_index};

use super::{HeldRefresh, Loaded, Loader, NO_REFRESH, Placeholder, Refreshed, Relisted, Unshown};
use crate::app::startup::changed_file;
use crate::ui::summary::Summary;

/// The two paths of a `--no-index` run as given on the command line and the system temporary
/// folder: a refresh reads them again as at start-up (S059 AC15; D048).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoIndexPaths {
    /// The left side's path.
    pub old: PathBuf,
    /// The right side's path.
    pub new: PathBuf,
    /// The folder a right file inside of is a temporary copy.
    pub temp: PathBuf,
}

/// The entries of a `--no-index` review by path as read at start-up or at the last refresh: a
/// snapshot the loader hands to the application with every refresh, shared rather than copied
/// since it holds both sides' bytes (S059).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoIndexEntries(Rc<HashMap<PathBuf, NoIndexEntry>>);

impl NoIndexEntries {
    /// The snapshot of `entries`.
    pub fn new(entries: Vec<NoIndexEntry>) -> NoIndexEntries {
        NoIndexEntries(Rc::new(by_path(entries)))
    }

    /// The entry at `path`; `None` when the review does not list it.
    pub fn get(&self, path: &Path) -> Option<&NoIndexEntry> {
        self.0.get(path)
    }

    /// The paths the review lists.
    pub fn paths(&self) -> Vec<PathBuf> {
        self.0.keys().cloned().collect()
    }

    /// The one entry of two files; `None` when the review does not list exactly one.
    fn single(&self) -> Option<&NoIndexEntry> {
        self.0.values().next().filter(|_| self.0.len() == 1)
    }
}

/// The entries by path.
fn by_path(entries: Vec<NoIndexEntry>) -> HashMap<PathBuf, NoIndexEntry> {
    entries
        .into_iter()
        .map(|entry| (entry.path.clone(), entry))
        .collect()
}

/// Hands over the entries of a `--no-index` review, read beforehand by mend-core.
pub struct NoIndexLoader {
    /// The entries by path.
    entries: NoIndexEntries,
    /// The paths a refresh reads again; `None` when they are not known, and then the review
    /// cannot be refreshed.
    paths: Option<NoIndexPaths>,
    /// Files handed over at the next [`Loader::finished`].
    finished: Vec<Loaded>,
    /// Files without text, handed over at the next [`Loader::unshown`].
    unshown: Vec<Unshown>,
}

impl NoIndexLoader {
    /// A loader for the review's `entries`, read from `paths`, which a refresh reads again.
    pub fn new(entries: NoIndexEntries, paths: Option<NoIndexPaths>) -> NoIndexLoader {
        NoIndexLoader {
            entries,
            paths,
            finished: Vec::new(),
            unshown: Vec::new(),
        }
    }
}

impl Loader for NoIndexLoader {
    fn start(&mut self, path: &Path) {
        let Some(entry) = self.entries.get(path) else {
            return;
        };
        if entry.binary {
            self.unshown.push(Unshown {
                path: path.to_path_buf(),
                placeholder: Placeholder::Summary(binary_summary(entry)),
            });
            return;
        }
        let right = decode(&entry.right);
        // A side saving cannot write says why first; its text's own reason comes after (D048).
        let right_read_only = entry.note.map(ReadOnlyReason::NoIndex).or(right.read_only);
        self.finished.push(Loaded {
            path: path.to_path_buf(),
            left: decode(&entry.left).text,
            right: right.text,
            right_read_only,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.finished)
    }

    fn unshown(&mut self) -> Vec<Unshown> {
        std::mem::take(&mut self.unshown)
    }

    /// Reads both paths again as at start-up, but a left side that gives its contents only once,
    /// such as a pipe, which keeps them (S059 AC15). A left side that changed in any file counts
    /// as a moved left side, so that every file read has its left side read again; the new
    /// entries and the files whose right side changed come with the result.
    fn relist(&mut self) -> Result<Refreshed, String> {
        let Some(paths) = &self.paths else {
            return Err(NO_REFRESH.to_string());
        };
        let review = reload_no_index(&paths.old, &paths.new, &paths.temp, self.entries.single())
            .map_err(|error| error.to_string())?;
        let entries: Vec<ChangedFile> = review.entries.iter().map(changed_file).collect();
        let previous = std::mem::replace(&mut self.entries, NoIndexEntries::new(review.entries));
        let mut base_moved = false;
        let mut right_changed = Vec::new();
        for (path, before) in previous.0.iter() {
            let Some(now) = self.entries.get(path) else {
                continue;
            };
            base_moved |= now.left != before.left;
            if right_differs(before, now) {
                right_changed.push(path.clone());
            }
        }
        Ok(Refreshed {
            listing: Relisted {
                // There is no commit outside git: the left side is titled by each file's path
                // (D063), so its title stays empty.
                base: ResolvedBase {
                    id: String::new(),
                    description: String::new(),
                    title: String::new(),
                },
                entries,
                unmerged: Vec::new(),
            },
            base_moved,
            held: Some(HeldRefresh {
                entries: self.entries.clone(),
                right_changed,
            }),
        })
    }
}

/// Whether the right side of a file reads differently `now` than `before`.
fn right_differs(before: &NoIndexEntry, now: &NoIndexEntry) -> bool {
    before.right != now.right || before.note != now.note || before.binary != now.binary
}

/// The summary of a binary entry: both sizes, or one for an added or deleted file (D021).
fn binary_summary(entry: &NoIndexEntry) -> Summary {
    Summary::Binary {
        old: (entry.status != EntryStatus::Added).then_some(entry.left.len() as u64),
        new: (entry.status != EntryStatus::Deleted).then_some(entry.right.len() as u64),
    }
}
