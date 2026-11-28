//! The recovery store: copies of unsaved buffers kept in the user's state folder so a previous
//! run's edits can be offered back (D044, D048, D063).

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

use super::decode::{FileForm, encode};
use super::save::{SaveError, SaveIo, SystemIo, is_temp_name, write_private_atomically};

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

impl RecoveryError {
    fn io(path: &Path, source: io::Error) -> Self {
        RecoveryError::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    fn refused(path: &Path, why: &str) -> Self {
        Self::io(path, io::Error::new(io::ErrorKind::InvalidInput, why))
    }
}

impl fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecoveryError::Save(e) => write!(f, "{e}"),
            RecoveryError::Io { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for RecoveryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RecoveryError::Save(e) => Some(e),
            RecoveryError::Io { source, .. } => Some(source),
        }
    }
}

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
    /// The copies (or folders of copies) that could not be read, sorted by path, so the caller
    /// can name them in a message.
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

/// The root of the store: `$XDG_STATE_HOME/mend/recovery` when that variable is an absolute path,
/// otherwise `~/.local/state/mend/recovery` from `home`; `None` when `home` is unset or empty.
pub fn recovery_root(xdg_state_home: Option<&OsStr>, home: Option<&OsStr>) -> Option<PathBuf> {
    // An empty or relative XDG_STATE_HOME is invalid by the XDG specification and ignored (D063).
    let state = match xdg_state_home.map(Path::new) {
        Some(xdg) if xdg.is_absolute() => xdg.to_path_buf(),
        _ => match home {
            Some(home) if !home.is_empty() => Path::new(home).join(".local").join("state"),
            _ => return None,
        },
    };
    Some(state.join("mend").join("recovery"))
}

/// The subfolder name for the absolute path `path`: its last component, a hyphen and the first 16
/// hexadecimal digits of the SHA-256 of the path's bytes.
///
/// The caller passes an absolute path, as AC2 and D063 name it; the path is hashed as given, not
/// resolved. A path without a last component (`/`) gives a name made of the hyphen and the digits.
pub fn recovery_dir_name(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let digest = Sha256::digest(path.as_os_str().as_bytes());
    let hex: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
    format!("{name}-{hex}")
}

/// The start-up message for `count` recovered files.
pub fn recovered_message(count: usize) -> String {
    if count == 1 {
        "1 recovered file".to_string()
    } else {
        format!("{count} recovered files")
    }
}

/// The copies of one repository (or one `--no-index` comparison) inside the root.
#[derive(Debug, Clone)]
pub struct RecoveryStore {
    dir: PathBuf,
}

impl RecoveryStore {
    /// The store of the repository at the absolute path `repo`, under `root`; the subfolder is
    /// named by [`recovery_dir_name`]. Nothing is created until a copy is written.
    pub fn new(root: &Path, repo: &Path) -> Self {
        RecoveryStore {
            dir: root.join(recovery_dir_name(repo)),
        }
    }

    /// The store of a `--no-index` comparison, named from the right side's absolute path, which
    /// may be a file or a directory (D048). It names the subfolder exactly as [`new`] does; copies
    /// are then named by the right file's name, or by their path relative to the right directory.
    ///
    /// [`new`]: RecoveryStore::new
    pub fn for_no_index(root: &Path, right: &Path) -> Self {
        Self::new(root, right)
    }

    /// The subfolder holding this store's copies.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Writes the copy of `rel` holding what a save of `text` with `form` would write, creating
    /// its folders with mode `0700` and the copy with mode `0600`.
    ///
    /// `rel` must be a relative path of plain names, and no folder on the way inside the
    /// subfolder may be a symlink: either is refused, so a copy never lands outside the root.
    pub fn write(&self, rel: &Path, text: &str, form: &FileForm) -> Result<(), RecoveryError> {
        self.write_with(rel, text, form, &SystemIo)
    }

    /// [`write`](RecoveryStore::write) with the failing operations supplied by `io`.
    pub fn write_with(
        &self,
        rel: &Path,
        text: &str,
        form: &FileForm,
        io: &dyn SaveIo,
    ) -> Result<(), RecoveryError> {
        let target = self.copy_path(rel)?;
        create_private_dirs(&self.dir)?;
        self.inner_dirs(rel, true)?;
        write_private_atomically(&target, &encode(text, form), io).map_err(RecoveryError::Save)
    }

    /// Deletes the copy of `rel`; a copy that does not exist is not an error. `rel` is refused as
    /// in [`write`](RecoveryStore::write).
    pub fn delete(&self, rel: &Path) -> Result<(), RecoveryError> {
        let target = self.copy_path(rel)?;
        if !self.inner_dirs(rel, false)? {
            return Ok(());
        }
        match fs::remove_file(&target) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(RecoveryError::io(&target, e)),
            _ => Ok(()),
        }
    }

    /// The copies found, sorted by path; empty when the subfolder does not exist. Only regular
    /// files count: symlinks are not followed, and the temporary files a write interrupted before
    /// its rename leaves behind are skipped.
    ///
    /// A copy, or a folder of copies, that cannot be read does not hide the others: it is named
    /// in [`RecoveryListing::unreadable`] with its reason. One that disappears while the listing
    /// runs (another mend saved or discarded it) is skipped silently. Only a failure to read the
    /// store's subfolder itself fails the listing.
    pub fn list(&self) -> Result<RecoveryListing, RecoveryError> {
        self.list_with(&|path: &Path| fs::read(path))
    }

    /// [`list`](RecoveryStore::list) with each copy read by `read`, given the copy's full path.
    pub fn list_with(
        &self,
        read: &dyn Fn(&Path) -> io::Result<Vec<u8>>,
    ) -> Result<RecoveryListing, RecoveryError> {
        let found = self.copy_paths()?;
        let mut listing = RecoveryListing {
            copies: Vec::with_capacity(found.copies.len()),
            unreadable: found.unreadable,
        };
        for path in found.copies {
            match read(&self.dir.join(&path)) {
                Ok(content) => listing.copies.push(RecoveredFile { path, content }),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(error) => listing.unreadable.push(UnreadableCopy { path, error }),
            }
        }
        listing.unreadable.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(listing)
    }

    /// How many copies [`list`](RecoveryStore::list) gives: the readable ones, so the start-up
    /// message counts what can be offered. It fails only when `list` does.
    pub fn count(&self) -> Result<usize, RecoveryError> {
        Ok(self.list()?.copies.len())
    }

    /// The paths of the copies, sorted, and the folders inside the subfolder that could not be
    /// read; fails only when the subfolder itself cannot be read.
    fn copy_paths(&self) -> Result<Found, RecoveryError> {
        let mut found = Found::default();
        match fs::read_dir(&self.dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(RecoveryError::io(&self.dir, e)),
            Ok(entries) => collect_copies(&self.dir, entries, Path::new(""), &mut found),
        }
        found.copies.sort();
        Ok(found)
    }

    /// Checks every folder of `rel` below the subfolder: a symlink or a non-folder on the way is
    /// refused, so nothing outside the root is reached. A missing folder is created with mode
    /// `0700` when `create` is set; otherwise the walk stops and gives `false`.
    fn inner_dirs(&self, rel: &Path, create: bool) -> Result<bool, RecoveryError> {
        let mut dir = self.dir.clone();
        for name in rel.parent().into_iter().flat_map(Path::components) {
            dir.push(name);
            match fs::symlink_metadata(&dir) {
                Ok(meta) if meta.is_dir() => {}
                Ok(_) => return Err(RecoveryError::refused(&dir, "not a folder of the store")),
                Err(e) if e.kind() == io::ErrorKind::NotFound && create => {
                    create_private_dir(&dir)?
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
                Err(e) => return Err(RecoveryError::io(&dir, e)),
            }
        }
        Ok(true)
    }

    /// Where the copy of `rel` lives; `rel` must be a relative path of plain names, so the copy
    /// cannot leave the subfolder whatever the caller passes.
    fn copy_path(&self, rel: &Path) -> Result<PathBuf, RecoveryError> {
        let plain = rel.components().all(|c| matches!(c, Component::Normal(_)));
        if !plain || rel.as_os_str().is_empty() {
            return Err(RecoveryError::refused(rel, "not a plain relative path"));
        }
        Ok(self.dir.join(rel))
    }
}

/// Creates `dir` and every missing ancestor with mode `0700`, whatever the umask; folders that
/// already exist are left as they are. This covers the root and the store's subfolder, which the
/// user may place behind a symlink.
fn create_private_dirs(dir: &Path) -> Result<(), RecoveryError> {
    if dir.is_dir() {
        return Ok(());
    }
    if let Some(parent) = dir.parent() {
        create_private_dirs(parent)?;
    }
    create_private_dir(dir)
}

/// Creates the folder `dir` with mode `0700`, whatever the umask; a folder already there is kept.
fn create_private_dir(dir: &Path) -> Result<(), RecoveryError> {
    match DirBuilder::new().mode(0o700).create(dir) {
        // The umask may have removed bits the store needs, so the mode is set explicitly.
        Ok(()) => fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
            .map_err(|e| RecoveryError::io(dir, e)),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && dir.is_dir() => Ok(()),
        Err(e) => Err(RecoveryError::io(dir, e)),
    }
}

/// What a walk of the subfolder found: the copies' paths and what could not be read.
#[derive(Default)]
struct Found {
    copies: Vec<PathBuf>,
    unreadable: Vec<UnreadableCopy>,
}

/// Adds the path of every copy among `entries` (those of `dir`) and below to `found`, relative to
/// the store's subfolder (`rel` is `dir`'s): regular files only, without following symlinks,
/// skipping temporary files. What cannot be read is recorded and the walk goes on; what vanished
/// meanwhile is skipped.
fn collect_copies(dir: &Path, entries: fs::ReadDir, rel: &Path, found: &mut Found) {
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                record_unreadable(found, rel, e);
                continue;
            }
        };
        let name = entry.file_name();
        let path = rel.join(&name);
        let kind = match entry.file_type() {
            Ok(kind) => kind,
            Err(e) => {
                record_unreadable(found, &path, e);
                continue;
            }
        };
        if kind.is_dir() {
            match fs::read_dir(dir.join(&name)) {
                Ok(inner) => collect_copies(&dir.join(&name), inner, &path, found),
                Err(e) => record_unreadable(found, &path, e),
            }
        } else if kind.is_file() && !is_temp_name(&name) {
            found.copies.push(path);
        }
    }
}

/// Records `path` as unreadable for `error`, unless it vanished during the walk.
fn record_unreadable(found: &mut Found, path: &Path, error: io::Error) {
    if error.kind() != io::ErrorKind::NotFound {
        found.unreadable.push(UnreadableCopy {
            path: path.to_path_buf(),
            error,
        });
    }
}
