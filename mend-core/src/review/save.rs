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
//!
//! A path that no longer exists (a file deleted on disk, D018) is created the same way: the text
//! goes to a new temporary file in the path's directory, which is renamed to the path, so the path
//! never holds an empty or partial file. The new file has the permission bits of any newly
//! created file, `0666` without the bits of the process's umask (`0644` under the usual `022`),
//! and the process's owner and group.

use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::decode::{FileForm, encode};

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
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Resolve { path, source } => {
                write!(f, "cannot resolve {}: {source}", path.display())
            }
            SaveError::NotRegularFile { path } => {
                write!(f, "{} is not a regular file", path.display())
            }
            SaveError::Write {
                source,
                leftover: None,
            } => write!(f, "cannot write: {source}"),
            SaveError::Write {
                source,
                leftover: Some(temp),
            } => write!(
                f,
                "cannot write: {source}; temporary file {} could not be removed",
                temp.display()
            ),
        }
    }
}

impl std::error::Error for SaveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SaveError::Resolve { source, .. } | SaveError::Write { source, .. } => Some(source),
            SaveError::NotRegularFile { .. } => None,
        }
    }
}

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
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }
    fn set_owner(&self, path: &Path, uid: u32, gid: u32) -> io::Result<()> {
        std::os::unix::fs::chown(path, Some(uid), Some(gid))
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        File::open(dir)?.sync_all()
    }
}

/// A file with the text it holds on disk (the baseline) and how to write it back.
#[derive(Debug)]
pub struct SavedFile {
    path: PathBuf,
    baseline: String,
    form: FileForm,
}

impl SavedFile {
    /// A file at `path` whose last read or saved text is `baseline`.
    pub fn new(path: PathBuf, baseline: String, form: FileForm) -> Self {
        SavedFile {
            path,
            baseline,
            form,
        }
    }

    /// The form the file is written back in.
    pub fn form(&self) -> &FileForm {
        &self.form
    }

    /// Saves `text`; see the module documentation.
    pub fn save(&mut self, text: &str) -> Result<SaveOutcome, SaveError> {
        self.save_with(text, &SystemIo)
    }

    /// [`save`](SavedFile::save) with the failing operations supplied by `io`.
    pub fn save_with(&mut self, text: &str, io: &dyn SaveIo) -> Result<SaveOutcome, SaveError> {
        if text == self.baseline {
            return Ok(SaveOutcome::NotWritten);
        }
        let bytes = encode(text, &self.form);
        match resolve(&self.path)? {
            Target::Existing(target) => write_atomically(&target, &bytes, io)?,
            Target::Missing(target) => write_new_atomically(&target, &bytes, io)?,
        }
        self.baseline = text.to_string();
        Ok(SaveOutcome::Written)
    }
}

/// Where a save writes.
enum Target {
    /// The regular file the path resolves to.
    Existing(PathBuf),
    /// The path itself, which does not exist.
    Missing(PathBuf),
}

/// Follows `path` through any symlinks to a regular file; a path with nothing at it, not even a
/// broken link, is to be created.
fn resolve(path: &Path) -> Result<Target, SaveError> {
    let resolve_error = |source| SaveError::Resolve {
        path: path.to_path_buf(),
        source,
    };
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok(Target::Missing(path.to_path_buf()));
        }
        Err(e) => return Err(resolve_error(e)),
        Ok(_) => {}
    }
    let target = fs::canonicalize(path).map_err(resolve_error)?;
    let meta = fs::metadata(&target).map_err(resolve_error)?;
    if !meta.is_file() {
        return Err(SaveError::NotRegularFile { path: target });
    }
    Ok(Target::Existing(target))
}

/// Replaces the regular file `target` with `bytes` through a temporary file in its directory, or
/// in place when the temporary file cannot take the original's owner and group.
fn write_atomically(target: &Path, bytes: &[u8], io: &dyn SaveIo) -> Result<(), SaveError> {
    let original = fs::metadata(target).map_err(|e| write_error(e, None))?;
    let (temp_path, mut temp) = create_temp(target, 0o600).map_err(|e| write_error(e, None))?;
    let staged = stage(&mut temp, &temp_path, bytes, &original, io);
    drop(temp);
    match staged {
        Ok(Staged::Ready) => rename_into_place(&temp_path, target, io),
        Ok(Staged::OwnerRefused) => match fs::remove_file(&temp_path) {
            Ok(()) => write_in_place(target, bytes).map_err(|e| write_error(e, None)),
            Err(e) => Err(write_error(e, Some(&temp_path))),
        },
        Err(e) => Err(remove_temp(&temp_path, e)),
    }
}

/// Creates `target`, which does not exist, holding `bytes`, through a temporary file in its
/// directory renamed to it. The file is created with mode `0666` less the umask, as any new file,
/// and keeps that mode; owner and group are the process's.
fn write_new_atomically(target: &Path, bytes: &[u8], io: &dyn SaveIo) -> Result<(), SaveError> {
    let (temp_path, mut temp) = create_temp(target, 0o666).map_err(|e| write_error(e, None))?;
    let staged = io
        .write_temp(&mut temp, bytes)
        .and_then(|()| temp.sync_all());
    drop(temp);
    staged.map_err(|e| remove_temp(&temp_path, e))?;
    rename_into_place(&temp_path, target, io)
}

/// Replaces `target`, which need not exist, with `bytes` through a temporary file in its directory
/// renamed over it, leaving a file with mode `0600` whatever the umask (D044).
pub(super) fn write_private_atomically(
    target: &Path,
    bytes: &[u8],
    io: &dyn SaveIo,
) -> Result<(), SaveError> {
    let (temp_path, mut temp) = create_temp(target, 0o600).map_err(|e| write_error(e, None))?;
    let staged = io
        .write_temp(&mut temp, bytes)
        .and_then(|()| temp.sync_all())
        .and_then(|()| fs::set_permissions(&temp_path, fs::Permissions::from_mode(0o600)));
    drop(temp);
    staged.map_err(|e| remove_temp(&temp_path, e))?;
    rename_into_place(&temp_path, target, io)
}

/// Renames the staged temporary file over `target` and syncs its directory.
fn rename_into_place(temp_path: &Path, target: &Path, io: &dyn SaveIo) -> Result<(), SaveError> {
    fs::rename(temp_path, target).map_err(|e| remove_temp(temp_path, e))?;
    // The target already holds the new bytes; a failure here means the new name may not survive
    // a crash, and is reported as a failed write so the caller does not count it as done.
    io.sync_dir(target.parent().unwrap_or(Path::new(".")))
        .map_err(|e| write_error(e, None))
}

/// Whether `name` is the name [`create_temp`] gives a temporary file
/// (`.<name>.mend-save-<pid>-<n>.tmp`), so a write interrupted before its rename can be told
/// apart from a real file.
pub(super) fn is_temp_name(name: &OsStr) -> bool {
    let Some(rest) = name
        .as_bytes()
        .strip_prefix(b".")
        .and_then(|r| r.strip_suffix(b".tmp"))
    else {
        return false;
    };
    const MARK: &[u8] = b".mend-save-";
    let Some(at) = rest.windows(MARK.len()).rposition(|w| w == MARK) else {
        return false;
    };
    let digits = |s: &[u8]| !s.is_empty() && s.iter().all(u8::is_ascii_digit);
    match rest[at + MARK.len()..]
        .split(|&b| b == b'-')
        .collect::<Vec<_>>()[..]
    {
        [pid, n] => digits(pid) && digits(n),
        _ => false,
    }
}

/// Removes the temporary file of a failed save and builds the error for `source`, naming the
/// temporary file if it could not be removed (D063).
fn remove_temp(temp_path: &Path, source: io::Error) -> SaveError {
    let leftover = fs::remove_file(temp_path).err().map(|_| temp_path);
    write_error(source, leftover)
}

fn write_error(source: io::Error, leftover: Option<&Path>) -> SaveError {
    SaveError::Write {
        source,
        leftover: leftover.map(Path::to_path_buf),
    }
}

/// How far the temporary file got.
enum Staged {
    /// It holds the bytes, the owner and the permission bits, ready to be renamed.
    Ready,
    /// It holds the bytes but may not take the original's owner and group.
    OwnerRefused,
}

fn stage(
    temp: &mut File,
    temp_path: &Path,
    bytes: &[u8],
    original: &fs::Metadata,
    io: &dyn SaveIo,
) -> io::Result<Staged> {
    io.write_temp(temp, bytes)?;
    temp.sync_all()?;
    match io.set_owner(temp_path, original.uid(), original.gid()) {
        Ok(()) => {}
        // Only a refusal (EPERM, EACCES) means the file belongs to somebody else; any other
        // failure aborts the save rather than risk an in-place rewrite.
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Ok(Staged::OwnerRefused),
        Err(e) => return Err(e),
    }
    // After the owner change, which may clear set-id bits, so the final bits are the original's.
    fs::set_permissions(
        temp_path,
        fs::Permissions::from_mode(original.permissions().mode() & 0o7777),
    )?;
    Ok(Staged::Ready)
}

/// Truncates `target` and writes `bytes` into it, keeping its inode, owner, group and links.
fn write_in_place(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).truncate(true).open(target)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// The most bytes of the target's name kept in a temporary file's name, so that with the
/// prefix and suffix the name stays well below the usual 255-byte limit.
const TEMP_NAME_PART_MAX: usize = 128;

/// Creates a new temporary file next to `target`, with an obviously temporary name, asking for
/// the permission bits `mode` (which the umask may narrow): `0600` keeps it private.
fn create_temp(target: &Path, mode: u32) -> io::Result<(PathBuf, File)> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = target.parent().unwrap_or(Path::new("."));
    let mut name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut end = name.len().min(TEMP_NAME_PART_MAX);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name.truncate(end);
    loop {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp_path = dir.join(format!(".{name}.mend-save-{}-{n}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temp_path)
        {
            Ok(file) => return Ok((temp_path, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}
