//! Listing the files that differ between the two sides of a comparison (D034, D064).

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::discover::{path_from_bytes, show_toplevel, trim_newline};
use super::{GitError, GitRunner};

/// How a file differs between the two sides, as git's one-letter status code (D011, D063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeStatus {
    /// `M`: modified.
    Modified,
    /// `A`: added.
    Added,
    /// `D`: deleted.
    Deleted,
    /// `R`: renamed.
    Renamed,
    /// `C`: copied.
    Copied,
    /// `T`: the kind of the file changed (regular file, symlink, submodule).
    TypeChanged,
    /// `?`: untracked.
    Untracked,
}

impl ChangeStatus {
    /// The one-letter code git and the sidebar use.
    pub fn code(self) -> char {
        match self {
            ChangeStatus::Modified => 'M',
            ChangeStatus::Added => 'A',
            ChangeStatus::Deleted => 'D',
            ChangeStatus::Renamed => 'R',
            ChangeStatus::Copied => 'C',
            ChangeStatus::TypeChanged => 'T',
            ChangeStatus::Untracked => '?',
        }
    }
}

/// One file that differs between the two sides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    /// How the file differs.
    pub status: ChangeStatus,
    /// The path on the right side, relative to the repository root, exactly as on disk.
    pub path: PathBuf,
    /// For a rename or copy, the path of its source on the left side.
    pub old_path: Option<PathBuf>,
    /// The file mode on the left side; `None` when there is no left side (untracked).
    pub old_mode: Option<u32>,
    /// The file mode on the right side.
    pub new_mode: Option<u32>,
    /// The full object id on the left side; `None` when there is no left side (untracked).
    pub old_id: Option<String>,
    /// Whether git treats the file as binary.
    pub binary: bool,
}

/// The listing of one review: the tracked entries, then the untracked files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewList {
    /// Every entry, tracked first, untracked (`?`) last.
    pub entries: Vec<ChangedFile>,
}

impl ReviewList {
    /// How many of the entries are untracked files.
    pub fn untracked_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.status == ChangeStatus::Untracked)
            .count()
    }
}

/// Lists the files that differ between `base` (an already resolved revision) and the working
/// tree, or the index when `staged`, plus the untracked files. `paths` limit the listing as
/// `git diff`'s paths do, relative to the runner's directory; none means the whole repository.
///
/// The tracked entries come from `git diff-index`, which never writes the index (D064); the
/// untracked ones from `git ls-files --others --exclude-standard` (D034, D063).
pub fn list_changes(
    runner: &GitRunner,
    base: &str,
    staged: bool,
    paths: &[PathBuf],
) -> Result<ReviewList, GitError> {
    let mut options = vec![
        "diff-index",
        "--no-color",
        "--no-ext-diff",
        "--no-relative",
        "-z",
        "--raw",
        "--numstat",
    ];
    if staged {
        options.push("--cached");
    }
    if let Some(option) = rename_option(runner)? {
        options.push(option);
    }
    // A base beginning with `-` is still a revision, never an option.
    options.push("--end-of-options");
    let mut args = os_args(&options, &[]);
    args.push(base.into());
    args.push("--".into());
    args.extend(paths.iter().map(|p| p.as_os_str().to_owned()));
    let mut entries = parse_raw_numstat(&runner.run(&args)?)?;
    if !staged {
        drop_unchanged_binaries(runner, &mut entries)?;
    }
    let mut entries: Vec<ChangedFile> = entries.into_iter().map(|entry| entry.file).collect();
    entries.extend(list_untracked(runner, paths)?);
    Ok(ReviewList { entries })
}

/// `fixed` followed by `paths`, as the arguments of one git call.
pub(super) fn os_args(fixed: &[&str], paths: &[PathBuf]) -> Vec<OsString> {
    fixed
        .iter()
        .map(OsString::from)
        .chain(paths.iter().map(|p| p.as_os_str().to_owned()))
        .collect()
}

/// The rename option `git diff` would derive from the user's `diff.renames`, which plumbing
/// ignores (D020, D064): unset or true gives `-M`, `copies` or `copy` gives `-C`, false none.
/// Git normalises the boolean spellings, so an empty value reads `false` and a bare key `true`.
pub(super) fn rename_option(runner: &GitRunner) -> Result<Option<&'static str>, GitError> {
    let read = ["config", "--get", "--type=bool-or-str", "diff.renames"];
    let value = match runner.run(read) {
        Ok(out) => String::from_utf8_lossy(trim_newline(&out)).to_ascii_lowercase(),
        // Exit status 1 means the key is not set.
        Err(GitError::Failed { status, .. }) if status.code() == Some(1) => String::new(),
        Err(err) => return Err(err),
    };
    Ok(match value.as_str() {
        "copies" | "copy" => Some("-C"),
        "false" => None,
        _ => Some("-M"),
    })
}

/// A malformed piece of git's output.
pub(super) fn malformed(what: &str) -> GitError {
    GitError::UnexpectedOutput(what.to_string())
}

/// The NUL-terminated fields of git's `-z` output, without the empty field after the last NUL.
pub(super) fn nul_fields(out: &[u8]) -> impl Iterator<Item = &[u8]> {
    let body = out.strip_suffix(b"\0").unwrap_or(out);
    // Splitting nothing would still give one empty field; empty output has none.
    let body = if body.is_empty() { None } else { Some(body) };
    body.into_iter().flat_map(|body| body.split(|&b| b == 0))
}

/// The next field, read as a path; a missing or empty one is malformed output.
fn next_path<'a>(fields: &mut impl Iterator<Item = &'a [u8]>) -> Result<PathBuf, GitError> {
    match fields.next() {
        Some(field) if !field.is_empty() => path_from_bytes(field),
        _ => Err(malformed("missing path")),
    }
}

/// The fields of a `--raw` header `<old mode> <new mode> <old id> <new id> <status>`.
struct RawHeader {
    /// `None` for an unmerged entry.
    status: Option<ChangeStatus>,
    /// Absent when all zeros: there is no left side.
    old_mode: Option<u32>,
    /// Absent when all zeros: there is no right side.
    new_mode: Option<u32>,
    /// Absent when all zeros: there is no left side.
    old_id: Option<String>,
    /// Absent when all zeros: there is no right side, or it is the working tree.
    new_id: Option<String>,
}

/// Whether `entry`, listed against the working tree, may be a binary file touched but not
/// changed: modified, binary, the same mode on both sides and an all-zero worktree id (D064).
fn maybe_touched_binary(entry: &RawEntry) -> bool {
    let file = &entry.file;
    file.status == ChangeStatus::Modified
        && file.binary
        && entry.new_id.is_none()
        && file.old_id.is_some()
        && file.old_mode == file.new_mode
}

/// Whether `git hash-object --stdin-paths` reads `path` back unchanged from its line: it ends
/// a path at a newline, strips a carriage return before it and unquotes a line starting with
/// `"`. Other paths are hashed alone with `--path` (D064).
fn fits_stdin_paths(path: &[u8]) -> bool {
    !path.contains(&b'\n') && !path.ends_with(b"\r") && !path.starts_with(b"\"")
}

/// Drops the binary files touched but not changed from `entries`, telling them apart by
/// hashing their content as `git add` would, without writing anything (D064). A file that
/// cannot be hashed keeps its entry: when the one `--stdin-paths` call fails, as it does for a
/// single file gone or unreadable, its files are hashed again one by one, so only those that
/// still fail keep their entries. A call that times out keeps the entries of all its files.
fn drop_unchanged_binaries(
    runner: &GitRunner,
    entries: &mut Vec<RawEntry>,
) -> Result<(), GitError> {
    let candidates: Vec<usize> = (0..entries.len())
        .filter(|&i| maybe_touched_binary(&entries[i]))
        .collect();
    if candidates.is_empty() {
        return Ok(());
    }
    let path_of = |i: usize| entries[i].file.path.as_os_str();
    let (batch, mut alone): (Vec<usize>, Vec<usize>) = candidates
        .into_iter()
        .partition(|&i| fits_stdin_paths(path_of(i).as_encoded_bytes()));
    // The listed paths are relative to the root, where hash-object must run.
    let root = runner.in_dir(show_toplevel(runner)?);
    let mut hashed: Vec<(usize, String)> = Vec::new();
    if !batch.is_empty() {
        let mut input = Vec::new();
        for &i in &batch {
            input.extend_from_slice(path_of(i).as_encoded_bytes());
            input.push(b'\n');
        }
        match root.run_with_input(["hash-object", "--stdin-paths"], input) {
            Ok(out) => hashed.extend(batch.into_iter().zip(object_ids(&out))),
            Err(GitError::Failed { .. }) if batch.len() > 1 => alone.extend(batch),
            Err(err) => cannot_hash(err)?,
        }
    }
    for i in alone {
        match hash_alone(&root, path_of(i)) {
            Ok(id) => hashed.extend(id.map(|id| (i, id))),
            Err(err) => cannot_hash(err)?,
        }
    }
    let unchanged: HashSet<usize> = hashed
        .into_iter()
        .filter(|(i, id)| entries[*i].file.old_id.as_deref() == Some(id.as_str()))
        .map(|(i, _)| i)
        .collect();
    let mut index = 0;
    entries.retain(|_| {
        index += 1;
        !unchanged.contains(&(index - 1))
    });
    Ok(())
}

/// Hashes one file with `git hash-object --path=<path> -- <path>`, for a path that a
/// `--stdin-paths` line cannot carry (D064).
fn hash_alone(root: &GitRunner, path: &OsStr) -> Result<Option<String>, GitError> {
    let mut with_path = OsString::from("--path=");
    with_path.push(path);
    let args = [
        OsString::from("hash-object"),
        with_path,
        "--".into(),
        path.to_owned(),
    ];
    Ok(object_ids(&root.run(&args)?).into_iter().next())
}

/// Accepts a `git hash-object` error that only means its files could not be hashed (gone,
/// unreadable, or too slow to hash within the timeout), so their entries are kept (D064); any
/// other error is the listing's.
fn cannot_hash(err: GitError) -> Result<(), GitError> {
    match err {
        GitError::Failed { .. } | GitError::TimedOut => Ok(()),
        other => Err(other),
    }
}

/// The object ids `git hash-object` printed, one per line, in the order of its paths.
fn object_ids(out: &[u8]) -> Vec<String> {
    out.split(|&b| b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| String::from_utf8_lossy(line).into_owned())
        .collect()
}

/// One entry of `-z --raw --numstat` output.
pub(super) struct RawEntry {
    /// The file as a review lists it.
    pub(super) file: ChangedFile,
    /// The object id on the right side; `None` when all zeros (no right side, or the working
    /// tree).
    pub(super) new_id: Option<String>,
}

/// Reads the `-z --raw --numstat` output of `git diff-index`: every raw record, then every
/// numstat record, keeping each entry's object id on the right side. A raw entry without a
/// numstat record is a file touched but not changed and is dropped (D064); `-` for both counts
/// marks a binary file (D021).
pub(super) fn parse_raw_numstat(out: &[u8]) -> Result<Vec<RawEntry>, GitError> {
    let mut raw = Vec::new();
    let mut binary: HashMap<PathBuf, bool> = HashMap::new();
    let mut fields = nul_fields(out);
    while let Some(field) = fields.next() {
        if let Some(header) = field.strip_prefix(b":") {
            let header = parse_raw_header(header)?;
            let first = next_path(&mut fields)?;
            let (old_path, path) = match header.status {
                Some(ChangeStatus::Renamed | ChangeStatus::Copied) => {
                    (Some(first), next_path(&mut fields)?)
                }
                _ => (None, first),
            };
            // Unmerged entries (`U`, under `--cached`) are read from `git status` (S015).
            if let Some(status) = header.status {
                let file = ChangedFile {
                    status,
                    path,
                    old_path,
                    old_mode: header.old_mode,
                    new_mode: header.new_mode,
                    old_id: header.old_id,
                    binary: false,
                };
                raw.push(RawEntry {
                    file,
                    new_id: header.new_id,
                });
            }
        } else {
            let (path, is_binary) = parse_numstat(field, &mut fields)?;
            binary.insert(path, is_binary);
        }
    }
    Ok(raw
        .into_iter()
        .filter_map(|RawEntry { file, new_id }| {
            let binary = *binary.get(&file.path)?;
            Some(RawEntry {
                file: ChangedFile { binary, ..file },
                new_id,
            })
        })
        .collect())
}

/// Reads one numstat record starting with `field` (`<added>\t<deleted>\t<path>`): the path on
/// the right side and whether git counted it as binary (`-` for both counts, D021). A rename's or
/// copy's record has an empty path, then its old and new paths in the next `fields`.
fn parse_numstat<'a>(
    field: &'a [u8],
    fields: &mut impl Iterator<Item = &'a [u8]>,
) -> Result<(PathBuf, bool), GitError> {
    let mut parts = field.splitn(3, |&b| b == b'\t');
    let (Some(added), Some(deleted), Some(path)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(malformed("numstat record"));
    };
    let path = if path.is_empty() {
        next_path(fields)?;
        next_path(fields)?
    } else {
        path_from_bytes(path)?
    };
    Ok((path, added == b"-" && deleted == b"-"))
}

/// Reads a `--raw` header, the part of the record between its `:` and its first path.
fn parse_raw_header(header: &[u8]) -> Result<RawHeader, GitError> {
    let header = std::str::from_utf8(header).map_err(|_| malformed("raw header"))?;
    let [old_mode, new_mode, old_id, new_id, status] = header
        .split(' ')
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| malformed("raw header"))?;
    let id = |id: &str| (!id.bytes().all(|b| b == b'0')).then(|| id.to_string());
    let mode = |m: &str| match u32::from_str_radix(m, 8) {
        Ok(0) => Ok(None),
        Ok(m) => Ok(Some(m)),
        Err(_) => Err(malformed("file mode")),
    };
    // A rename's or copy's status carries its similarity score (`R097`).
    let status = match status.as_bytes().first() {
        Some(b'M') => Some(ChangeStatus::Modified),
        Some(b'A') => Some(ChangeStatus::Added),
        Some(b'D') => Some(ChangeStatus::Deleted),
        Some(b'R') => Some(ChangeStatus::Renamed),
        Some(b'C') => Some(ChangeStatus::Copied),
        Some(b'T') => Some(ChangeStatus::TypeChanged),
        Some(b'U') => None,
        _ => return Err(malformed("status")),
    };
    Ok(RawHeader {
        status,
        old_mode: mode(old_mode)?,
        new_mode: mode(new_mode)?,
        old_id: id(old_id),
        new_id: id(new_id),
    })
}

/// How many paths go to one `git check-attr` call, to stay far below the argument limit.
const CHECK_ATTR_BATCH: usize = 512;

/// How many leading bytes git looks at for a NUL byte to call a file binary (D021).
const BINARY_PROBE: u64 = 8000;

/// The untracked files under `paths`, not ignored, with status `?` and no left side (D008,
/// D063), each marked binary by git's attributes or a NUL in its first 8000 bytes (D021).
fn list_untracked(runner: &GitRunner, paths: &[PathBuf]) -> Result<Vec<ChangedFile>, GitError> {
    let fixed = [
        "ls-files",
        "--others",
        "--exclude-standard",
        "--full-name",
        "-z",
        "--",
    ];
    let args = if paths.is_empty() {
        // ls-files alone would list only the current directory; no paths means the whole
        // repository, as for the tracked entries (D022).
        os_args(&[&fixed[..], &[":/"]].concat(), &[])
    } else {
        os_args(&fixed, paths)
    };
    let out = runner.run(&args)?;
    let found = nul_fields(&out)
        .map(path_from_bytes)
        .collect::<Result<Vec<_>, _>>()?;
    if found.is_empty() {
        return Ok(Vec::new());
    }
    // Paths from `--full-name` are relative to the root, where check-attr must run.
    let root = show_toplevel(runner)?;
    let by_attributes = binary_by_attributes(&runner.in_dir(&root), &found)?;
    found
        .into_iter()
        .map(|path| {
            let binary = by_attributes.contains(&path) || has_nul_prefix(&root.join(&path));
            Ok(ChangedFile {
                status: ChangeStatus::Untracked,
                path,
                old_path: None,
                old_mode: None,
                new_mode: None,
                old_id: None,
                binary,
            })
        })
        .collect()
}

/// The `paths` (relative to the runner's directory) that `git check-attr binary diff` marks
/// binary: `binary` set or `diff` unset (D021, D063).
fn binary_by_attributes(
    runner: &GitRunner,
    paths: &[PathBuf],
) -> Result<HashSet<PathBuf>, GitError> {
    let mut binary = HashSet::new();
    for batch in paths.chunks(CHECK_ATTR_BATCH) {
        let args = os_args(&["check-attr", "-z", "binary", "diff", "--"], batch);
        let out = runner.run(&args)?;
        let fields: Vec<&[u8]> = nul_fields(&out).collect();
        for record in fields.chunks(3) {
            match record {
                [path, b"binary", b"set"] | [path, b"diff", b"unset"] => {
                    binary.insert(path_from_bytes(path)?);
                }
                [_, _, _] => {}
                _ => return Err(malformed("check-attr record")),
            }
        }
    }
    Ok(binary)
}

/// Whether the regular file at `path` has a NUL byte in its first 8000 bytes, as git checks.
/// Symlinks and directories (nested repositories) are not read. The probe is best effort: a file
/// that vanished since it was listed or cannot be read is not binary, so it stays in the list
/// and reading its content later reports the problem.
fn has_nul_prefix(path: &Path) -> bool {
    let read = || -> io::Result<bool> {
        if !fs::symlink_metadata(path)?.is_file() {
            return Ok(false);
        }
        let mut head = Vec::new();
        fs::File::open(path)?
            .take(BINARY_PROBE)
            .read_to_end(&mut head)?;
        Ok(head.contains(&0))
    };
    read().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ac1_malformed_output_is_unexpected_output_not_io() {
        for out in [
            &b":100644 100644 abc M\0f\0"[..],
            b":100644 100644 abc 000 X\0f\0",
            b":100644 100644 abc 000 M\0",
            b"1\t0\0",
        ] {
            let result = parse_raw_numstat(out).map(|entries| entries.len());
            assert!(
                matches!(result, Err(GitError::UnexpectedOutput(_))),
                "{out:?}: {result:?}"
            );
        }
    }

    #[test]
    fn ac12_empty_output_has_no_fields() {
        assert_eq!(nul_fields(b"").count(), 0);
        assert_eq!(
            nul_fields(b"a\0\0b\0").collect::<Vec<_>>(),
            [&b"a"[..], b"", b"b"]
        );
    }
}
