//! The application over a `--no-index` review: no sidebar for two files, the paths as given for
//! titles, saving through links, temporary copies read-only, recovery copies named from the right
//! side (S059; D006, D044, D048, D061, D063).

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mend_core::config::Config;
use mend_core::git::ChangedFile;
use mend_core::keymap::Focus;
use mend_core::review::{
    NoIndexNote, NoIndexReview, NoIndexRight, ReadOnlyReason, ReviewModel, decode,
    read_no_index_right,
};

use super::{App, Loaded, Look, Setup};
use crate::app::loader::{NoIndexEntries, NoIndexLoader, NoIndexPaths};
use crate::app::startup::changed_file;
use crate::ui::screen::SidebarState;
use crate::ui::status::Message;

/// What an unavailable action says under `--no-index`, such as `restore-file` (D061).
pub(super) const NOT_AVAILABLE: &str = "not available with --no-index";

/// The paths and notes of each file of a `--no-index` review, by its path in the review, as the
/// loader read them at start-up or at the last refresh.
pub(super) struct NoIndex {
    entries: NoIndexEntries,
    /// The paths the review was read from; `None` when they are not known.
    paths: Option<NoIndexPaths>,
    /// The review compares two directories, whose files the sidebar lists (AC2); two files have
    /// no sidebar (AC1) but while a recovered copy is offered (AC17).
    sidebar: bool,
    /// The right sides of recovered copies whose files the review does not list, read when
    /// their `!` rows open (AC18).
    unlisted: HashMap<PathBuf, NoIndexRight>,
}

/// One file of a `--no-index` review, without its contents, borrowed from the review.
pub(super) struct NoIndexFile<'a> {
    /// The left side's path, as given or joined to the directory as given: its title.
    pub(super) left_path: &'a Path,
    /// The right side's path, likewise; the place under the right directory of a file the review
    /// does not list.
    pub(super) right_path: Cow<'a, Path>,
    /// The file saving writes, a followed link's target; `None` when the right side is
    /// read-only.
    pub(super) editable_path: Option<&'a Path>,
    /// Nothing was at the file saving writes when it was read, so saving creates it: only for a
    /// file the review does not list (AC18); a listed file that is gone is deleted on disk.
    pub(super) missing: bool,
    /// The left side's note, for a special file (D063).
    pub(super) left_note: Option<NoIndexNote>,
}

impl NoIndex {
    /// What `look` gives for the file at `path` in the review as last read, or for the place
    /// under the right directory of a recovered copy the review does not list; `None` for
    /// neither.
    pub(super) fn with_file<T>(
        &self,
        path: &Path,
        look: impl FnOnce(&NoIndexFile<'_>) -> T,
    ) -> Option<T> {
        if let Some(entry) = self.entries.get(path) {
            let file = NoIndexFile {
                left_path: &entry.left_path,
                right_path: Cow::Borrowed(entry.right_path.as_path()),
                editable_path: entry.editable_path.as_deref(),
                missing: false,
                left_note: entry.left_note,
            };
            return Some(look(&file));
        }
        let right = self.unlisted.get(path)?;
        let file = NoIndexFile {
            left_path: Path::new(""),
            right_path: Cow::Owned(self.unlisted_place(path)?),
            editable_path: right.editable_path.as_deref(),
            missing: right.missing,
            left_note: None,
        };
        Some(look(&file))
    }

    /// Where a file the review does not list would be under the right directory.
    fn unlisted_place(&self, path: &Path) -> Option<PathBuf> {
        let paths = self.paths.as_ref().filter(|_| self.sidebar)?;
        Some(paths.new.join(path))
    }

    /// The right side of `path`: the review's when it lists the file, else the file at its place
    /// under the right directory, read now with the review's rules (AC18).
    fn right(&mut self, path: &Path) -> Option<Result<NoIndexRight, String>> {
        if let Some(entry) = self.entries.get(path) {
            return Some(Ok(NoIndexRight {
                bytes: entry.right.clone(),
                editable_path: entry.editable_path.clone(),
                note: entry.note,
                missing: false,
            }));
        }
        let place = self.unlisted_place(path)?;
        let temp = self.paths.as_ref()?.temp.clone();
        Some(match read_no_index_right(&place, &temp) {
            Ok(right) => {
                self.unlisted.insert(path.to_path_buf(), right.clone());
                Ok(right)
            }
            Err(error) => Err(error.to_string()),
        })
    }

    /// The name of the recovery copy of a two-file review: the right file's name (S020 AC16).
    /// `None` in a review of directories, whose copies are named by their paths in the review.
    fn copy_name(&self) -> Option<PathBuf> {
        let paths = self.paths.as_ref().filter(|_| !self.sidebar)?;
        paths.new.file_name().map(PathBuf::from)
    }

    /// The row a copy offered from the store stands for: in a two-file review the one file, in a
    /// review of directories the copy's own path.
    fn recovered_path(&self, name: &Path) -> PathBuf {
        if !self.sidebar
            && let [path] = self.entries.paths().as_slice()
        {
            return path.clone();
        }
        name.to_path_buf()
    }
}

/// What a `--no-index` run starts the application from (S059).
pub struct NoIndexRun {
    /// The configuration.
    pub config: Config,
    /// The review as read at start-up.
    pub review: NoIndexReview,
    /// The paths the review was read from, read again by a refresh (AC15).
    pub paths: NoIndexPaths,
    /// The paths of the recovery copies a previous run left, listed as `!` rows (AC16; D044).
    pub recovered: Vec<PathBuf>,
    /// The terminal size.
    pub size: (u16, u16),
    /// The look the application draws with.
    pub look: Look,
}

impl App {
    /// The application at start over `run`: as [`App::for_no_index`], with the review's paths,
    /// which a refresh reads again, and the `!` rows of the recovered copies (S059 AC15, AC16).
    pub fn for_no_index_run(run: NoIndexRun) -> App {
        let NoIndexRun {
            config,
            review,
            paths,
            recovered,
            size,
            look,
        } = run;
        App::no_index(config, review, Some(paths), &recovered, size, look)
    }

    /// The application at start over `review`, the two files or directories of a `--no-index`
    /// run, at terminal `size`: no sidebar for two files, panes titled by the paths as given,
    /// saving writing the right side's editable path, `restore-file` unavailable (S059). Without
    /// the paths the review was read from, a refresh says it cannot refresh this review; a run
    /// starts with [`App::for_no_index_run`]; only tests start without the paths.
    #[cfg(test)]
    pub fn for_no_index(
        config: Config,
        review: NoIndexReview,
        size: (u16, u16),
        look: Look,
    ) -> App {
        App::no_index(config, review, None, &[], size, look)
    }

    /// The application at start over `review`, read from `paths` when they are known, with the
    /// `!` rows of the `recovered` copies.
    fn no_index(
        config: Config,
        review: NoIndexReview,
        paths: Option<NoIndexPaths>,
        recovered: &[PathBuf],
        size: (u16, u16),
        look: Look,
    ) -> App {
        let NoIndexReview { entries, sidebar } = review;
        let changes: Vec<ChangedFile> = entries.iter().map(changed_file).collect();
        let entries = NoIndexEntries::new(entries);
        let loader = NoIndexLoader::new(entries.clone(), paths.clone());
        let no_index = NoIndex {
            entries,
            paths,
            sidebar,
            unlisted: HashMap::new(),
        };
        let mut recovered: Vec<PathBuf> = recovered
            .iter()
            .map(|name| no_index.recovered_path(name))
            .collect();
        recovered.dedup();
        let mut model = ReviewModel::new();
        model.refresh(&changes, &[], &recovered, &[]);
        // Two files show the sidebar while a recovered copy is offered (AC17).
        let sidebar = sidebar || !recovered.is_empty();
        let setup = Setup {
            config,
            model,
            loader: Box::new(loader),
            size,
            look,
        };
        App::start(setup, sidebar, Some(no_index))
    }
}

impl App {
    /// The name the recovery copy of the row at `path` has in the store: the right file's name
    /// for two files, else the path itself (S020 AC16; D044).
    pub(super) fn copy_name(&self, path: &Path) -> PathBuf {
        self.no_index
            .as_ref()
            .and_then(NoIndex::copy_name)
            .unwrap_or_else(|| path.to_path_buf())
    }

    /// The row a copy named `name` in the store stands for (S059 AC17).
    pub(super) fn recovered_path(&self, name: &Path) -> PathBuf {
        match &self.no_index {
            Some(no_index) => no_index.recovered_path(name),
            None => name.to_path_buf(),
        }
    }

    /// Puts the right side of a `--no-index` file into the `!` row's `loaded`: the review's own,
    /// or the file at its place under the right directory (AC18). A side that cannot be read is
    /// reported and left empty.
    pub(super) fn recovered_right(&mut self, loaded: &mut Loaded) {
        let Some(right) = self.no_index.as_mut().and_then(|n| n.right(&loaded.path)) else {
            return;
        };
        match right {
            Ok(right) => {
                let decoded = decode(&right.bytes);
                loaded.right = decoded.text;
                loaded.right_read_only = right
                    .note
                    .map(ReadOnlyReason::NoIndex)
                    .or(decoded.read_only);
            }
            Err(error) => self.status.show(Message::Error(error)),
        }
    }

    /// Takes the `--no-index` review's `entries` as a refresh read them again (S059 AC15).
    pub(super) fn set_no_index_entries(&mut self, entries: NoIndexEntries) {
        if let Some(no_index) = self.no_index.as_mut() {
            no_index.entries = entries;
        }
    }

    /// Once no recovered copy is offered, two files have no sidebar again (AC1, AC17).
    pub(super) fn settle_two_file_sidebar(&mut self) {
        let two_files = self.no_index.as_ref().is_some_and(|n| !n.sidebar);
        if !two_files || !self.offered_paths().is_empty() {
            return;
        }
        self.sidebar = SidebarState::new(self.size.0, false);
        if self.focus == Focus::Sidebar {
            self.set_focus(Focus::RightPane);
        }
    }
}
