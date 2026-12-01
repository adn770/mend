//! The `--no-index` source of a review: two files or two directories given on the command line,
//! as `git difftool` passes them (D048, D061, D063). No git command runs.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::model::EntryStatus;

/// Why a side is read-only or shows no content (D048, D063); the text goes in the pane title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoIndexNote {
    /// A regular file inside the temporary folder.
    TemporaryCopy,
    /// A symlink whose target does not exist.
    BrokenLink,
    /// A symlink to a directory.
    LinkToDirectory,
    /// A symlink to something that is not a regular file or a directory.
    LinkToSpecialFile,
    /// A fifo, socket or device inside a compared directory: never read, shown with no content.
    SpecialFile,
}

impl NoIndexNote {
    /// The exact note shown in the title.
    pub fn text(self) -> &'static str {
        match self {
            NoIndexNote::TemporaryCopy => "temporary copy",
            NoIndexNote::BrokenLink => "broken link",
            NoIndexNote::LinkToDirectory => "link to a directory",
            NoIndexNote::LinkToSpecialFile => "link to a special file",
            NoIndexNote::SpecialFile => "special file",
        }
    }
}

/// One row of a `--no-index` review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoIndexEntry {
    /// `M`, `A` or `D`.
    pub status: EntryStatus,
    /// The path relative to the directory roots; for two files, the right-hand path (the
    /// left-hand one when the right is `/dev/null`).
    pub path: PathBuf,
    /// The left side's path: the file as given, or the root joined with `path`.
    pub left_path: PathBuf,
    /// The right side's path, likewise.
    pub right_path: PathBuf,
    /// The left bytes (a symlink's target text); empty when the left is absent, `/dev/null` or a
    /// special file.
    pub left: Vec<u8>,
    /// The right bytes (the target's bytes when a link is followed); empty when absent or a
    /// special file.
    pub right: Vec<u8>,
    /// Whether a NUL byte occurs in the first 8000 bytes of a side (D021).
    pub binary: bool,
    /// The file saving writes, or `None` when the right side is read-only.
    pub editable_path: Option<PathBuf>,
    /// The reason for a read-only right side, when it is one of the notes.
    pub note: Option<NoIndexNote>,
    /// The note for the left side, which is always read-only: only `SpecialFile` (D063).
    pub left_note: Option<NoIndexNote>,
}

/// The review of two files or two directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoIndexReview {
    /// The entries, sorted by path.
    pub entries: Vec<NoIndexEntry>,
    /// Whether the sidebar is shown (false for two files).
    pub sidebar: bool,
}

/// Why the two sources cannot be loaded.
#[derive(Debug)]
pub enum NoIndexError {
    /// A path does not exist or cannot be read: `cannot read <path>: <reason>`, exit code 1.
    Read {
        /// The path as given.
        path: PathBuf,
        /// The reason.
        source: io::Error,
    },
    /// A file against a directory: a usage error, exit code 2.
    FileAgainstDirectory {
        /// The left path as given.
        left: PathBuf,
        /// The right path as given.
        right: PathBuf,
    },
}

impl NoIndexError {
    /// The process exit code: 1 for a read error, 2 for a usage error (D061).
    pub fn exit_code(&self) -> i32 {
        match self {
            NoIndexError::Read { .. } => 1,
            NoIndexError::FileAgainstDirectory { .. } => 2,
        }
    }

    fn read(path: &Path, source: io::Error) -> Self {
        NoIndexError::Read {
            path: path.to_path_buf(),
            source,
        }
    }
}

impl fmt::Display for NoIndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoIndexError::Read { path, source } => {
                write!(f, "cannot read {}: {}", path.display(), reason(source))
            }
            NoIndexError::FileAgainstDirectory { left, right } => write!(
                f,
                "cannot compare a file with a directory: {} and {}",
                left.display(),
                right.display()
            ),
        }
    }
}

impl std::error::Error for NoIndexError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            NoIndexError::Read { source, .. } => Some(source),
            NoIndexError::FileAgainstDirectory { .. } => None,
        }
    }
}

/// The io error's text without Rust's ` (os error N)` suffix, as the message reads (D061).
fn reason(err: &io::Error) -> String {
    let text = err.to_string();
    match text.rfind(" (os error ") {
        Some(at) if text.ends_with(')') => text[..at].to_string(),
        _ => text,
    }
}

/// Loads the review of `left` against `right`: two files, or two directories. `temp_dir` is the
/// system temporary folder, given so that tests need not change the environment.
pub fn load_no_index(
    left: &Path,
    right: &Path,
    temp_dir: &Path,
) -> Result<NoIndexReview, NoIndexError> {
    load(left, right, temp_dir, None)
}

/// The review of `left` against `right`; a left stream keeps its bytes from `previous` when given
/// (see [`reload_no_index`]).
fn load(
    left: &Path,
    right: &Path,
    temp_dir: &Path,
    previous: Option<&NoIndexEntry>,
) -> Result<NoIndexReview, NoIndexError> {
    let left_is_dir = is_directory(left)?;
    let right_is_dir = is_directory(right)?;
    match (left_is_dir, right_is_dir) {
        (false, false) => Ok(NoIndexReview {
            entries: vec![load_files(left, right, temp_dir, previous)?],
            sidebar: false,
        }),
        (true, true) => Ok(NoIndexReview {
            entries: load_directories(left, right, temp_dir)?,
            sidebar: true,
        }),
        _ => Err(NoIndexError::FileAgainstDirectory {
            left: left.to_path_buf(),
            right: right.to_path_buf(),
        }),
    }
}

/// The right side of a `--no-index` review at one path: what it shows and where saving writes, if
/// anywhere (S059 AC18; D048, D063).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoIndexRight {
    /// The bytes shown: the file's, a followed link's target's, or a link's own target text;
    /// empty for a special file or a path with nothing at it.
    pub bytes: Vec<u8>,
    /// The file saving writes, created when it does not exist; `None` when the side is
    /// read-only.
    pub editable_path: Option<PathBuf>,
    /// The reason for a read-only side, when it is one of the notes.
    pub note: Option<NoIndexNote>,
    /// Nothing was at the path when it was read: saving an editable side creates the file.
    pub missing: bool,
}

/// Reads the right-hand file at `path` as a `--no-index` review reads its right files (links
/// followed to regular files, special files never read, temporary copies read-only); a path with
/// nothing at it is an empty, missing side that saving creates (S059 AC18; D048, D063).
pub fn read_no_index_right(path: &Path, temp_dir: &Path) -> Result<NoIndexRight, NoIndexError> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            // Saving creates the file, unless it would be a temporary copy (D048).
            let temporary = in_folder(path, temp_dir);
            Ok(NoIndexRight {
                bytes: Vec::new(),
                editable_path: (!temporary).then(|| path.to_path_buf()),
                note: temporary.then_some(NoIndexNote::TemporaryCopy),
                missing: true,
            })
        }
        Err(e) => Err(NoIndexError::read(path, e)),
        Ok(meta) if !meta.is_symlink() && !meta.is_file() && !meta.is_dir() => {
            Ok(NoIndexRight::special())
        }
        Ok(_) => read_right(path, temp_dir),
    }
}

/// Loads the review of `left` against `right` again, for a refresh: as [`load_no_index`], except
/// that a left file given on the command line that is neither a regular file nor a directory,
/// such as the pipe of a shell's `<(cmd)`, is not read again, since it gives its contents only
/// once: it keeps the bytes it had in `previous`, the entry of two files as last read (S059 AC15;
/// D048).
pub fn reload_no_index(
    left: &Path,
    right: &Path,
    temp_dir: &Path,
    previous: Option<&NoIndexEntry>,
) -> Result<NoIndexReview, NoIndexError> {
    load(left, right, temp_dir, previous)
}

/// The path git passes for the missing side of an added or deleted file (D048).
const DEV_NULL: &str = "/dev/null";

/// How many leading bytes are searched for a NUL byte to call a file binary (D021).
const BINARY_PROBE: usize = 8000;

fn is_dev_null(path: &Path) -> bool {
    path == Path::new(DEV_NULL)
}

/// Whether a command-line path is a directory, following links; `/dev/null` is a file, and so
/// is a link whose target is missing, which the right side shows as a broken link (D063).
fn is_directory(path: &Path) -> Result<bool, NoIndexError> {
    if is_dev_null(path) {
        return Ok(false);
    }
    match fs::metadata(path) {
        Ok(meta) => Ok(meta.is_dir()),
        Err(_) if fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink()) => Ok(false),
        Err(e) => Err(NoIndexError::read(path, e)),
    }
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(BINARY_PROBE).any(|&b| b == 0)
}

/// Whether `path`, given on the command line, gives its contents only once: neither a regular file
/// nor a directory, such as a pipe (D048).
fn is_stream(path: &Path) -> bool {
    !is_dev_null(path) && fs::metadata(path).is_ok_and(|meta| !meta.is_file() && !meta.is_dir())
}

impl NoIndexRight {
    /// A link that is not followed: its target text, read-only, with the reason (D038, D063).
    fn link(path: &Path, note: NoIndexNote) -> Result<Self, NoIndexError> {
        Ok(NoIndexRight {
            bytes: link_text(path)?,
            editable_path: None,
            note: Some(note),
            missing: false,
        })
    }

    /// A special file: never read, so it shows no content and cannot be saved (D063).
    fn special() -> Self {
        NoIndexRight {
            bytes: Vec::new(),
            editable_path: None,
            note: Some(NoIndexNote::SpecialFile),
            missing: false,
        }
    }

    /// No right side: a deleted file, which saving never creates.
    fn absent() -> Self {
        NoIndexRight {
            bytes: Vec::new(),
            editable_path: None,
            note: None,
            missing: true,
        }
    }
}

/// The single entry of two files (D048, D063); a left stream keeps its bytes from `previous`
/// when given.
fn load_files(
    left: &Path,
    right: &Path,
    temp_dir: &Path,
    previous: Option<&NoIndexEntry>,
) -> Result<NoIndexEntry, NoIndexError> {
    let kept = previous.filter(|_| is_stream(left));
    let left_bytes = if is_dev_null(left) {
        Vec::new()
    } else if let Some(previous) = kept {
        previous.left.clone()
    } else {
        fs::read(left).map_err(|e| NoIndexError::read(left, e))?
    };
    let (status, path, side) = if is_dev_null(right) {
        (EntryStatus::Deleted, left, NoIndexRight::absent())
    } else {
        let status = if is_dev_null(left) {
            EntryStatus::Added
        } else {
            EntryStatus::Modified
        };
        (status, right, read_right(right, temp_dir)?)
    };
    Ok(NoIndexEntry::new(
        status,
        path.to_path_buf(),
        left.to_path_buf(),
        right.to_path_buf(),
        left_bytes,
        None,
        side,
    ))
}

impl NoIndexEntry {
    /// An entry from its paths and both sides, binary when either side is (D021).
    fn new(
        status: EntryStatus,
        path: PathBuf,
        left_path: PathBuf,
        right_path: PathBuf,
        left: Vec<u8>,
        left_note: Option<NoIndexNote>,
        right: NoIndexRight,
    ) -> Self {
        NoIndexEntry {
            status,
            path,
            left_path,
            right_path,
            binary: is_binary(&left) || is_binary(&right.bytes),
            left,
            right: right.bytes,
            editable_path: right.editable_path,
            note: right.note,
            left_note,
        }
    }
}

/// Reads a right-hand file, following a link to a regular file and classifying what saving may
/// write (D048, D063).
fn read_right(path: &Path, temp_dir: &Path) -> Result<NoIndexRight, NoIndexError> {
    let meta = fs::symlink_metadata(path).map_err(|e| NoIndexError::read(path, e))?;
    if !meta.is_symlink() {
        return regular_right(path, path.to_path_buf(), temp_dir);
    }
    match fs::metadata(path) {
        Err(_) => return NoIndexRight::link(path, NoIndexNote::BrokenLink),
        Ok(target) if target.is_dir() => {
            return NoIndexRight::link(path, NoIndexNote::LinkToDirectory);
        }
        Ok(target) if !target.is_file() => {
            return NoIndexRight::link(path, NoIndexNote::LinkToSpecialFile);
        }
        Ok(_) => {}
    }
    // Saving writes the link's target, never the link itself (D048).
    let target = fs::canonicalize(path).map_err(|e| NoIndexError::read(path, e))?;
    regular_right(path, target, temp_dir)
}

/// A regular right-hand file at `path`, saved to `target`: read-only when `target` lies in the
/// temporary folder, because it is a copy whose edits would be lost (D048).
fn regular_right(
    path: &Path,
    target: PathBuf,
    temp_dir: &Path,
) -> Result<NoIndexRight, NoIndexError> {
    let bytes = fs::read(path).map_err(|e| NoIndexError::read(path, e))?;
    let temporary = in_folder(&target, temp_dir);
    Ok(NoIndexRight {
        bytes,
        editable_path: (!temporary).then_some(target),
        note: temporary.then_some(NoIndexNote::TemporaryCopy),
        missing: false,
    })
}

/// Whether `path` lies inside `folder`, comparing canonical paths since either may be named
/// through a link (`/var` is `/private/var` on macOS).
fn in_folder(path: &Path, folder: &Path) -> bool {
    // A path with nothing at it is placed by its nearest folder that exists.
    let canonical = |p: &Path| {
        fs::canonicalize(p).unwrap_or_else(|_| {
            p.parent()
                .zip(p.file_name())
                .and_then(|(parent, name)| fs::canonicalize(parent).ok().map(|dir| dir.join(name)))
                .unwrap_or_else(|| p.to_path_buf())
        })
    };
    canonical(path).starts_with(canonical(folder))
}

/// A link's target text as bytes, which is what a link shows (D038).
fn link_text(path: &Path) -> Result<Vec<u8>, NoIndexError> {
    fs::read_link(path)
        .map(|target| target.into_os_string().into_encoded_bytes())
        .map_err(|e| NoIndexError::read(path, e))
}

/// What a directory walk found at a relative path. A right-hand file or link is classified again
/// by `read_right`, which follows links to regular files.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Node {
    File,
    Link,
    /// A fifo, socket or device: never read, since reading one could block (D063).
    Special,
}

/// The entries of two directories: files that differ, or exist on one side only (D048, D063).
fn load_directories(
    left: &Path,
    right: &Path,
    temp_dir: &Path,
) -> Result<Vec<NoIndexEntry>, NoIndexError> {
    let left_nodes = walk(left)?;
    let right_nodes = walk(right)?;
    let mut paths: Vec<&PathBuf> = left_nodes.keys().chain(right_nodes.keys()).collect();
    // Git sorts paths by their bytes (D061), which differs from `Path`'s component order.
    paths.sort_by(|a, b| {
        a.as_os_str()
            .as_encoded_bytes()
            .cmp(b.as_os_str().as_encoded_bytes())
    });
    paths.dedup();
    let mut entries = Vec::new();
    for rel in paths {
        let left_path = left.join(rel);
        let right_path = right.join(rel);
        let left_node = left_nodes.get(rel).copied();
        let right_node = right_nodes.get(rel).copied();
        // Two special files have nothing to compare (D063).
        if left_node == Some(Node::Special) && right_node == Some(Node::Special) {
            continue;
        }
        let left_side = match left_node {
            Some(Node::File) => {
                Some(fs::read(&left_path).map_err(|e| NoIndexError::read(&left_path, e))?)
            }
            // A left link compares as its target text (D063).
            Some(Node::Link) => Some(link_text(&left_path)?),
            Some(Node::Special) => Some(Vec::new()),
            None => None,
        };
        let right_side = match right_node {
            Some(Node::Special) => Some(NoIndexRight::special()),
            Some(_) => Some(read_right(&right_path, temp_dir)?),
            None => None,
        };
        // A special file differs from whatever the other tree has, even an empty file.
        let special = left_node == Some(Node::Special) || right_node == Some(Node::Special);
        let status = match (&left_side, &right_side) {
            (Some(bytes), Some(side)) if !special && *bytes == side.bytes => continue,
            (Some(_), Some(_)) => EntryStatus::Modified,
            (None, _) => EntryStatus::Added,
            (_, None) => EntryStatus::Deleted,
        };
        let left_note = (left_node == Some(Node::Special)).then_some(NoIndexNote::SpecialFile);
        entries.push(NoIndexEntry::new(
            status,
            rel.clone(),
            left_path,
            right_path,
            left_side.unwrap_or_default(),
            left_note,
            right_side.unwrap_or_else(NoIndexRight::absent),
        ));
    }
    Ok(entries)
}

/// The files, links and special files under `root`, by path relative to it. `.git` is skipped whatever its
/// kind, and links are not descended into (D048, D063).
fn walk(root: &Path) -> Result<BTreeMap<PathBuf, Node>, NoIndexError> {
    let mut nodes = BTreeMap::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(rel) = pending.pop() {
        let dir = root.join(&rel);
        let read = fs::read_dir(&dir).map_err(|e| NoIndexError::read(&dir, e))?;
        for item in read {
            let item = item.map_err(|e| NoIndexError::read(&dir, e))?;
            if item.file_name() == ".git" {
                continue;
            }
            let kind = item
                .file_type()
                .map_err(|e| NoIndexError::read(&item.path(), e))?;
            let child = rel.join(item.file_name());
            if kind.is_symlink() {
                nodes.insert(child, Node::Link);
            } else if kind.is_dir() {
                pending.push(child);
            } else if kind.is_file() {
                nodes.insert(child, Node::File);
            } else {
                nodes.insert(child, Node::Special);
            }
        }
    }
    Ok(nodes)
}
