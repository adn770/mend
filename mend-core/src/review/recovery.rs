//! The recovery store: copies of unsaved buffers kept in the user's state folder so a previous
//! run's edits can be offered back (D044, D048, D063).

use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use super::decode::FileForm;
use super::save::{SaveError, SaveIo};

/// Why a recovery operation failed.
#[derive(Debug)]
pub enum RecoveryError {
    /// Writing a copy failed; the previous copy, if any, is intact.
    Save(SaveError),
    /// Reading, listing, creating a folder or deleting failed at `path`, or `path` was refused
    /// because it would lead outside the store's subfolder.
    Io {
        /// The path that failed or was refused.
        path: PathBuf,
        /// The reason.
        source: io::Error,
    },
}

impl fmt::Display for RecoveryError {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S020")
    }
}

impl std::error::Error for RecoveryError {}

/// A copy found in the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredFile {
    /// The file's path relative to the repository (or to the right directory under `--no-index`).
    pub path: PathBuf,
    /// The bytes a save would have written.
    pub content: Vec<u8>,
}

/// What [`RecoveryStore::list`] found: the copies it could read and those it could not.
#[derive(Debug, Default)]
pub struct RecoveryListing {
    /// The copies read, sorted by path.
    pub copies: Vec<RecoveredFile>,
    /// The copies (or folders of copies) that could not be read, sorted by path.
    pub unreadable: Vec<UnreadableCopy>,
}

/// A copy, or a folder holding copies, that the listing could not read.
#[derive(Debug)]
pub struct UnreadableCopy {
    /// Its path relative to the store's subfolder, as [`RecoveredFile::path`].
    pub path: PathBuf,
    /// Why it could not be read.
    pub error: io::Error,
}

/// The root of the store, from `XDG_STATE_HOME` or `home`; `None` when neither is usable.
pub fn recovery_root(_xdg_state_home: Option<&OsStr>, _home: Option<&OsStr>) -> Option<PathBuf> {
    todo!("S020")
}

/// The subfolder name for the absolute path `path`: its last component, a hyphen and 16 hex
/// digits of the SHA-256 of the path.
pub fn recovery_dir_name(_path: &Path) -> String {
    todo!("S020")
}

/// The start-up message for `count` recovered files.
pub fn recovered_message(_count: usize) -> String {
    todo!("S020")
}

/// The copies of one repository (or one `--no-index` comparison) inside the root.
#[derive(Debug, Clone)]
pub struct RecoveryStore {
    dir: PathBuf,
}

impl RecoveryStore {
    /// The store of the repository at the absolute path `repo`, under `root`.
    pub fn new(_root: &Path, _repo: &Path) -> Self {
        todo!("S020")
    }

    /// The store of a `--no-index` comparison, named from the right side's absolute path.
    pub fn for_no_index(_root: &Path, _right: &Path) -> Self {
        todo!("S020")
    }

    /// The subfolder holding this store's copies.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Writes the copy of `rel` holding what a save of `text` with `form` would write.
    pub fn write(&self, _rel: &Path, _text: &str, _form: &FileForm) -> Result<(), RecoveryError> {
        todo!("S020")
    }

    /// [`write`](RecoveryStore::write) with the failing operations supplied by `io`.
    pub fn write_with(
        &self,
        _rel: &Path,
        _text: &str,
        _form: &FileForm,
        _io: &dyn SaveIo,
    ) -> Result<(), RecoveryError> {
        todo!("S020")
    }

    /// Deletes the copy of `rel`; a copy that does not exist is not an error.
    pub fn delete(&self, _rel: &Path) -> Result<(), RecoveryError> {
        todo!("S020")
    }

    /// The copies found, sorted by path, and those that could not be read.
    pub fn list(&self) -> Result<RecoveryListing, RecoveryError> {
        todo!("S020")
    }

    /// [`list`](RecoveryStore::list) with each copy read by `read`, given the copy's full path.
    pub fn list_with(
        &self,
        _read: &dyn Fn(&Path) -> io::Result<Vec<u8>>,
    ) -> Result<RecoveryListing, RecoveryError> {
        todo!("S020")
    }

    /// How many copies [`list`](RecoveryStore::list) gives.
    pub fn count(&self) -> Result<usize, RecoveryError> {
        todo!("S020")
    }
}
