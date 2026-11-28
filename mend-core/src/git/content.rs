//! Reading one side of one entry when the file is first shown: filtered blobs, symlink targets
//! and submodule summaries (D034, D038, D063, D064).
//!
//! Each function runs at most one `git` command, for the one path it is given (D034).

use std::ffi::OsString;
use std::io;
use std::path::Path;

use super::discover::object_id;
use super::{GitError, GitRunner};

/// What one side of an entry is, for reading its content, by its git file mode (D038).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideKind {
    /// A regular file (`100644`, `100755`), read in working-tree form.
    File,
    /// A symlink (`120000`), whose content is its target text.
    Symlink,
}

impl SideKind {
    /// The kind of a side whose git file mode is `mode`; `None` for a mode that has no content to
    /// read, such as a submodule (`160000`), whose summary comes from [`read_submodule_summary`].
    pub fn from_mode(mode: u32) -> Option<SideKind> {
        match mode & TYPE_BITS {
            FILE_TYPE => Some(SideKind::File),
            SYMLINK_TYPE => Some(SideKind::Symlink),
            _ => None,
        }
    }
}

/// The object type bits of a git file mode.
const TYPE_BITS: u32 = 0o170000;
/// The object type of a regular file (`100644`, `100755`).
const FILE_TYPE: u32 = 0o100000;
/// The object type of a symlink (`120000`).
const SYMLINK_TYPE: u32 = 0o120000;
/// The object type of a submodule, a gitlink (`160000`).
const SUBMODULE_TYPE: u32 = 0o160000;

/// Whether the git file mode `mode` is a submodule's (a gitlink, `160000`), which has no content
/// to read and is only summarised (D038).
pub fn is_submodule_mode(mode: u32) -> bool {
    mode & TYPE_BITS == SUBMODULE_TYPE
}

/// Where git reads one side of an entry from. A working-tree side is not read through git: a
/// symlink with [`read_working_tree_symlink`], a regular file from disk (S017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentSource<'a> {
    /// The object with this full id, from a revision.
    Revision(&'a str),
    /// The index.
    Index,
    /// A side that does not exist: an added file's left side, a deleted file's right side.
    Absent,
}

/// The content of one side, read as what the entry is on that side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideContent {
    /// The file's bytes, or a symlink's target text.
    pub bytes: Vec<u8>,
    /// What the side is.
    pub kind: SideKind,
}

impl SideContent {
    /// Whether the side is a symlink, whose bytes are its target.
    pub fn is_symlink(&self) -> bool {
        self.kind == SideKind::Symlink
    }

    /// Whether the side's kind allows editing it as the right side: only a regular file does, a
    /// symlink is read-only (D038, D063). Other reasons a side is read-only, such as being
    /// absent, binary or not text, are decided elsewhere.
    pub fn is_editable(&self) -> bool {
        self.kind == SideKind::File
    }
}

/// The old and new commits of a submodule entry, and whether it has uncommitted changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmoduleSummary {
    /// The full id of the left commit; `None` for an added submodule.
    pub old: Option<String>,
    /// The full id of the right commit; `None` for a removed submodule.
    pub new: Option<String>,
    /// Whether the submodule has uncommitted changes.
    pub dirty: bool,
}

/// Reads the blob `object` in working-tree form (`git cat-file --filters --path=<path>`); the
/// all-zero id is a side that does not exist and gives empty content.
///
/// `object` must be a full id, as `diff-index` gives it (D064); anything else is an unknown
/// revision, so it can never reach git as an option.
pub fn read_blob(runner: &GitRunner, path: &Path, object: &str) -> Result<Vec<u8>, GitError> {
    // Git itself rejects the all-zero id, which `--raw` uses for a side that does not exist
    // (D008, D034); it is answered here without running git.
    if is_zero_id(object) {
        return Ok(Vec::new());
    }
    check_object_id(object)?;
    let mut path_arg = OsString::from("--path=");
    path_arg.push(path);
    cat_file(runner, &["--filters"], [path_arg, OsString::from(object)])
}

/// Reads the staged content of `path` in working-tree form (`git cat-file --filters :0:<path>`).
pub fn read_index_blob(runner: &GitRunner, path: &Path) -> Result<Vec<u8>, GitError> {
    cat_file(runner, &["--filters"], [index_entry(path)])
}

/// Reads the target text of the symlink at `path` in the working tree rooted at `root`, without
/// following it, so a link to a missing target still gives its target (D038). No git command
/// runs.
pub fn read_working_tree_symlink(root: &Path, path: &Path) -> io::Result<SideContent> {
    let target = std::fs::read_link(root.join(path))?;
    Ok(SideContent {
        bytes: target.into_os_string().into_encoded_bytes(),
        kind: SideKind::Symlink,
    })
}

/// Reads the summary of the submodule at `path` with `git diff-index -p --submodule=short`
/// against `base`, or against the index with `cached` (D038, D064).
///
/// The path is literal, not a pattern, and no `ignore` setting hides the submodule's change or
/// its dirty marker. Output without any `Subproject commit` line (an unchanged submodule) is
/// unexpected output.
pub fn read_submodule_summary(
    runner: &GitRunner,
    path: &Path,
    base: &str,
    cached: bool,
) -> Result<SubmoduleSummary, GitError> {
    let mut args: Vec<OsString> = [
        "--literal-pathspecs",
        "diff-index",
        "--no-color",
        "--no-ext-diff",
        "--no-relative",
        "--ignore-submodules=none",
        "-p",
        "--submodule=short",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    if cached {
        args.push(OsString::from("--cached"));
    }
    args.push(OsString::from(base));
    args.push(OsString::from("--"));
    args.push(path.as_os_str().to_owned());
    parse_submodule_summary(&runner.run(args)?)
}

/// Reads one side of an entry from git as what it is on that side: a regular file's content in
/// working-tree form (D034), or a symlink's target text, unfiltered as git checks it out (D038).
pub fn read_side(
    runner: &GitRunner,
    path: &Path,
    kind: SideKind,
    source: ContentSource<'_>,
) -> Result<SideContent, GitError> {
    let bytes = match (source, kind) {
        (ContentSource::Absent, _) => Vec::new(),
        (ContentSource::Revision(object), SideKind::File) => read_blob(runner, path, object)?,
        (ContentSource::Index, SideKind::File) => read_index_blob(runner, path)?,
        (ContentSource::Revision(object), SideKind::Symlink) if is_zero_id(object) => Vec::new(),
        (ContentSource::Revision(object), SideKind::Symlink) => {
            check_object_id(object)?;
            cat_file(runner, &["blob"], [OsString::from(object)])?
        }
        (ContentSource::Index, SideKind::Symlink) => {
            cat_file(runner, &["blob"], [index_entry(path)])?
        }
    };
    Ok(SideContent { bytes, kind })
}

/// Reads the stored size in bytes of one side with `git cat-file -s`, without reading its content
/// or applying any filter (D052, D063); `None` for a side that does not exist, including the
/// all-zero id.
///
/// `ContentSource::Revision` must hold a full id, as for [`read_blob`].
pub fn read_size(
    runner: &GitRunner,
    path: &Path,
    source: ContentSource<'_>,
) -> Result<Option<u64>, GitError> {
    let out = match source {
        ContentSource::Absent => return Ok(None),
        ContentSource::Revision(object) if is_zero_id(object) => return Ok(None),
        ContentSource::Revision(object) => {
            check_object_id(object)?;
            cat_file(runner, &["-s"], [OsString::from(object)])?
        }
        ContentSource::Index => cat_file(runner, &["-s"], [index_entry(path)])?,
    };
    std::str::from_utf8(&out)
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .map(Some)
        .ok_or_else(|| GitError::UnexpectedOutput("object size from cat-file -s".to_string()))
}

/// Runs `git cat-file <options> <operands>`.
fn cat_file<const N: usize>(
    runner: &GitRunner,
    options: &[&str],
    operands: [OsString; N],
) -> Result<Vec<u8>, GitError> {
    let args = std::iter::once(OsString::from("cat-file"))
        .chain(options.iter().map(OsString::from))
        .chain(operands);
    runner.run(args)
}

/// The stage-0 index entry of `path`; the explicit stage keeps a path such as `1:x` from being
/// read as a stage number.
fn index_entry(path: &Path) -> OsString {
    let mut entry = OsString::from(":0:");
    entry.push(path);
    entry
}

/// Accepts only a hexadecimal object id, the only form ids from git take.
fn check_object_id(object: &str) -> Result<(), GitError> {
    if !object.is_empty() && object.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(GitError::UnknownRevision(object.to_string()))
    }
}

/// Whether `object` is the all-zero id of either hash function, which names no object.
fn is_zero_id(object: &str) -> bool {
    matches!(object.len(), 40 | 64) && object.bytes().all(|b| b == b'0')
}

/// The prefix of the lines `--submodule=short` prints for a submodule's commits.
const SUBPROJECT: &[u8] = b"Subproject commit ";

/// The dirty marker git appends to the new commit's line.
const DIRTY: &[u8] = b"-dirty";

/// Reads the old (`-`) and new (`+`) `Subproject commit` lines of a `diff-index -p` output.
fn parse_submodule_summary(out: &[u8]) -> Result<SubmoduleSummary, GitError> {
    let mut summary = SubmoduleSummary {
        old: None,
        new: None,
        dirty: false,
    };
    for line in out.split(|&b| b == b'\n') {
        let Some((&sign, rest)) = line.split_first() else {
            continue;
        };
        let Some(rest) = rest.strip_prefix(SUBPROJECT) else {
            continue;
        };
        match sign {
            b'-' => summary.old = Some(object_id(rest)?),
            b'+' => {
                let (id, dirty) = match rest.strip_suffix(DIRTY) {
                    Some(id) => (id, true),
                    None => (rest, false),
                };
                summary.new = Some(object_id(id)?);
                summary.dirty = dirty;
            }
            _ => {}
        }
    }
    if summary.old.is_none() && summary.new.is_none() {
        return Err(GitError::UnexpectedOutput(
            "no submodule commit in diff-index output".to_string(),
        ));
    }
    Ok(summary)
}
