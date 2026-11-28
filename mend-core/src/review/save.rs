//! Saving a buffer's text to its working-tree file: nothing when unchanged, otherwise atomically
//! through a temporary file, following symlinks to their target (D043, D048, D063).
//!
//! A save resolves the path through any chain of symlinks to a regular file, encodes the text
//! with the file's recorded form (S017), writes it to a new temporary file in the target's
//! directory, gives that file the original's owner, group and permission bits, and renames it
//! over the target, then syncs the target's directory so the new name is durable. Renaming the
//! resolved target, never the path itself, keeps symlinks intact.
//! When the owner and group cannot be given to the temporary file, the target is rewritten in
//! place instead, keeping its owner, group and hard links (D063).

use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::decode::FileForm;

/// What a successful [`SavedFile::save`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    /// The text equals the baseline; the file was not touched.
    NotWritten,
    /// The file now holds the text.
    Written,
}

/// Why a save failed.
#[derive(Debug)]
pub enum SaveError {
    /// The path, or a link on the way, cannot be resolved to a file (for example a broken link).
    Resolve {
        /// The path being resolved.
        path: PathBuf,
        /// The reason.
        source: io::Error,
    },
    /// The path resolves to something that is not a regular file.
    NotRegularFile {
        /// The resolved path.
        path: PathBuf,
    },
    /// Writing the file failed: reading the original's metadata, creating, writing, renaming or
    /// removing the temporary file, rewriting the original in place, or syncing the directory
    /// after the rename. In that last case the file already holds the new text, but the save
    /// still counts as failed (D043): the buffer stays unsaved and saving again rewrites it.
    Write {
        /// The reason.
        source: io::Error,
        /// The temporary file that could not be removed afterwards, if any.
        leftover: Option<PathBuf>,
    },
}

impl fmt::Display for SaveError {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S018")
    }
}

impl std::error::Error for SaveError {}

/// The operations of a save that can fail in ways a test cannot otherwise provoke.
pub trait SaveIo {
    /// Writes the new bytes to the temporary file.
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()>;
    /// Gives `path` the owner and group of the original file.
    fn set_owner(&self, path: &Path, uid: u32, gid: u32) -> io::Result<()>;
    /// Flushes the directory `dir` to disk, so a name just renamed into it is durable.
    fn sync_dir(&self, dir: &Path) -> io::Result<()>;
}

/// The real operations.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemIo;

impl SaveIo for SystemIo {
    fn write_temp(&self, _file: &mut dyn Write, _bytes: &[u8]) -> io::Result<()> {
        todo!("S018")
    }
    fn set_owner(&self, _path: &Path, _uid: u32, _gid: u32) -> io::Result<()> {
        todo!("S018")
    }
    fn sync_dir(&self, _dir: &Path) -> io::Result<()> {
        todo!("S018")
    }
}

/// A file with the text it holds on disk (the baseline) and how to write it back.
#[derive(Debug)]
pub struct SavedFile {
    _path: PathBuf,
    _baseline: String,
    _form: FileForm,
}

impl SavedFile {
    /// A file at `path` whose last read or saved text is `baseline`.
    pub fn new(_path: PathBuf, _baseline: String, _form: FileForm) -> Self {
        todo!("S018")
    }

    /// Saves `text`; see the module documentation.
    pub fn save(&mut self, _text: &str) -> Result<SaveOutcome, SaveError> {
        todo!("S018")
    }

    /// [`save`](SavedFile::save) with the failing operations supplied by `io`.
    pub fn save_with(&mut self, _text: &str, _io: &dyn SaveIo) -> Result<SaveOutcome, SaveError> {
        todo!("S018")
    }
}
