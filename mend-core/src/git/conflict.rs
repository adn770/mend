//! Unmerged files: their stages, the operation in progress and the pane labels (D042, D061,
//! D063).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::content::{ContentSource, SideKind, read_side};
use super::discover::{hex_id, path_from_bytes, short_id, show_toplevel, trim_newline, verify};
use super::list::{malformed, nul_fields};
use super::{GitError, GitRunner};

/// The operation that left the conflicts, found from its state in the git directory (D042).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// `git merge`, shown by `MERGE_HEAD`.
    Merge,
    /// `git rebase`, shown by its state directory.
    Rebase,
    /// `git cherry-pick`, shown by `CHERRY_PICK_HEAD`.
    CherryPick,
    /// `git revert`, shown by `REVERT_HEAD`.
    Revert,
}

/// One of the three versions of an unmerged file, in the order of the cycle (D042).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictSide {
    /// Stage 2: the current branch.
    Ours,
    /// Stage 3: the branch, commit or revert being applied.
    Theirs,
    /// Stage 1: the common ancestor.
    Ancestor,
}

/// A version of an unmerged file that exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictVersion {
    /// The file mode, as git prints it in octal (for example `0o100644`).
    pub mode: u32,
    /// The full object id.
    pub id: String,
}

/// One unmerged file, from a `u` line of `git status --porcelain=v2 -z`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmergedFile {
    /// The path relative to the repository root.
    pub path: PathBuf,
    /// The two-letter code of the conflict (`UU`, `AA`, `DU`, `UD`, ...).
    pub xy: String,
    /// Stage 1; `None` when there is no common version.
    pub ancestor: Option<ConflictVersion>,
    /// Stage 2; `None` when the current side deleted the file.
    pub ours: Option<ConflictVersion>,
    /// Stage 3; `None` when the other side deleted the file.
    pub theirs: Option<ConflictVersion>,
}

impl UnmergedFile {
    /// The versions that exist, in cycle order: ours, theirs, ancestor. An unmerged submodule
    /// has none to switch between.
    pub fn versions(&self) -> Vec<ConflictSide> {
        if self.is_submodule() {
            return Vec::new();
        }
        [
            ConflictSide::Ours,
            ConflictSide::Theirs,
            ConflictSide::Ancestor,
        ]
        .into_iter()
        .filter(|&side| self.version(side).is_some())
        .collect()
    }

    /// Whether the conflict is in a submodule, which is only summarised (D038, D063).
    pub fn is_submodule(&self) -> bool {
        [&self.ancestor, &self.ours, &self.theirs]
            .into_iter()
            .flatten()
            .any(|v| v.mode & 0o170000 == SUBMODULE_MODE)
    }

    /// The version on `side`, if it exists.
    fn version(&self, side: ConflictSide) -> Option<&ConflictVersion> {
        match side {
            ConflictSide::Ours => self.ours.as_ref(),
            ConflictSide::Theirs => self.theirs.as_ref(),
            ConflictSide::Ancestor => self.ancestor.as_ref(),
        }
    }
}

/// The file type bits of a submodule entry (a gitlink).
const SUBMODULE_MODE: u32 = 0o160000;

/// The titles of the three versions in the current operation (D042, D063).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictLabels {
    /// The title of the ours version.
    pub ours: String,
    /// The title of the theirs version.
    pub theirs: String,
    /// The title of the ancestor version.
    pub ancestor: String,
}

/// Reads the unmerged files from the `u` lines of the output of
/// `git status --porcelain=v2 -z`, skipping every other kind of line.
pub fn parse_unmerged(status: &[u8]) -> Result<Vec<UnmergedFile>, GitError> {
    let mut files = Vec::new();
    let mut fields = nul_fields(status);
    while let Some(field) = fields.next() {
        match field.first() {
            Some(b'u') => files.push(parse_u_line(field)?),
            // A rename or copy carries its source path as the next field, which must not be
            // read as a line of its own.
            Some(b'2') => {
                fields
                    .next()
                    .ok_or_else(|| malformed("missing original path"))?;
            }
            Some(b'1' | b'?' | b'!' | b'#') => {}
            _ => return Err(malformed("status line")),
        }
    }
    Ok(files)
}

/// Reads one `u <XY> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>` line; the path is the
/// rest of the line, spaces included.
fn parse_u_line(line: &[u8]) -> Result<UnmergedFile, GitError> {
    let mut parts = line.splitn(11, |&b| b == b' ');
    let mut next = || parts.next().ok_or_else(|| malformed("unmerged line"));
    let text = |bytes: &[u8]| {
        std::str::from_utf8(bytes)
            .map(str::to_string)
            .map_err(|_| malformed("unmerged line"))
    };
    let _tag = next()?;
    let xy = text(next()?)?;
    let _sub = next()?;
    let modes = [next()?, next()?, next()?];
    let _worktree_mode = next()?;
    let ids = [next()?, next()?, next()?];
    let path = next()?;
    if path.is_empty() {
        return Err(malformed("missing path"));
    }
    let [ancestor, ours, theirs] = [0, 1, 2].map(|i| parse_stage(modes[i], ids[i]));
    Ok(UnmergedFile {
        path: path_from_bytes(path)?,
        xy,
        ancestor: ancestor?,
        ours: ours?,
        theirs: theirs?,
    })
}

/// One stage's version from its mode and id; mode `000000` means the stage does not exist.
fn parse_stage(mode: &[u8], id: &[u8]) -> Result<Option<ConflictVersion>, GitError> {
    let mode = std::str::from_utf8(mode)
        .ok()
        .and_then(|m| u32::from_str_radix(m, 8).ok())
        .ok_or_else(|| malformed("file mode"))?;
    if mode == 0 {
        return Ok(None);
    }
    Ok(Some(ConflictVersion {
        mode,
        id: hex_id(id)?,
    }))
}

/// Lists the unmerged files limited to `paths` (relative to the runner's directory, none means
/// the whole repository), whatever the comparison under review.
///
/// Only the index and the working tree are consulted, so the result does not depend on
/// `--staged` or `--base` (D042). Paths in the result are relative to the repository root.
pub fn list_unmerged(runner: &GitRunner, paths: &[PathBuf]) -> Result<Vec<UnmergedFile>, GitError> {
    let mut args: Vec<OsString> = [
        "status",
        "--porcelain=v2",
        "-z",
        "--untracked-files=no",
        "--no-renames",
        "--",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    args.extend(paths.iter().map(|p| p.as_os_str().to_owned()));
    parse_unmerged(&runner.run(args)?)
}

/// Reads one version of an unmerged file in working-tree form; an absent version is empty.
///
/// A regular file is read with `git cat-file --filters`, a symlink as its target text (as S014
/// reads any side). A submodule has no content to read and also gives empty content; it is
/// shown as a summary instead (D063).
pub fn read_conflict_version(
    runner: &GitRunner,
    file: &UnmergedFile,
    side: ConflictSide,
) -> Result<Vec<u8>, GitError> {
    let Some(version) = file.version(side) else {
        return Ok(Vec::new());
    };
    let Some(kind) = SideKind::from_mode(version.mode) else {
        return Ok(Vec::new());
    };
    // The path is relative to the root, which is where attributes must be looked up.
    let root = runner.in_dir(show_toplevel(runner)?);
    let content = read_side(
        &root,
        &file.path,
        kind,
        ContentSource::Revision(&version.id),
    )?;
    Ok(content.bytes)
}

/// The state each operation leaves in the git directory, in the order they are checked: a
/// rebase first, since the picks it runs may leave a cherry-pick's state too.
const STATE: [(&str, Operation); 5] = [
    ("rebase-merge", Operation::Rebase),
    ("rebase-apply/rebasing", Operation::Rebase),
    ("MERGE_HEAD", Operation::Merge),
    ("CHERRY_PICK_HEAD", Operation::CherryPick),
    ("REVERT_HEAD", Operation::Revert),
];

/// The operation in progress in the repository the runner works in, also inside a linked
/// worktree; `None` when there is none.
///
/// Git is asked where each state file lives (`git rev-parse --git-path`), since a linked
/// worktree keeps them outside its own `.git`. `rebase-apply` alone may be `git am`, so the
/// apply backend is recognised by its `rebasing` marker.
pub fn detect_operation(runner: &GitRunner) -> Result<Option<Operation>, GitError> {
    let mut args = vec!["rev-parse", "--path-format=absolute"];
    for (name, _) in STATE {
        args.push("--git-path");
        args.push(name);
    }
    let out = runner.run(args)?;
    let lines: Vec<&[u8]> = trim_newline(&out).split(|&b| b == b'\n').collect();
    if lines.len() != STATE.len() {
        return Err(malformed("git-path output"));
    }
    for (line, (_, operation)) in lines.into_iter().zip(STATE) {
        if Path::new(&path_from_bytes(line)?).exists() {
            return Ok(Some(operation));
        }
    }
    Ok(None)
}

/// The ours label of every operation but a rebase, and of none.
const OURS: &str = "ours (HEAD)";

impl Operation {
    /// The state file naming the commit being applied, and the role its version plays.
    fn theirs(self) -> (&'static str, &'static str) {
        match self {
            Operation::Merge => ("MERGE_HEAD", "theirs"),
            Operation::Rebase => ("REBASE_HEAD", "theirs: your commit"),
            Operation::CherryPick => ("CHERRY_PICK_HEAD", "theirs: picked"),
            Operation::Revert => ("REVERT_HEAD", "theirs: reverted"),
        }
    }

    /// The ours label: in a rebase, ours is the upstream the user's commits are replayed on.
    fn ours(self) -> &'static str {
        match self {
            Operation::Rebase => "ours: upstream (HEAD)",
            _ => OURS,
        }
    }
}

/// The titles of the versions for the operation in progress (D042, D063).
///
/// A merge's theirs label names `MERGE_HEAD` by `git name-rev`, or by its short id when no name
/// is found; the others show the short id of the commit being applied. Every short id is git's
/// own abbreviation. Without an operation, or when its head file is missing (a rebase stopped
/// at `edit`, `break` or `exec` writes no `REBASE_HEAD`, yet a `git stash pop` can then
/// conflict), the labels are the plain `ours (HEAD)`, `theirs` and `ancestor`.
pub fn conflict_labels(runner: &GitRunner) -> Result<ConflictLabels, GitError> {
    let plain = ConflictLabels {
        ours: OURS.to_string(),
        theirs: "theirs".to_string(),
        ancestor: "ancestor".to_string(),
    };
    let Some(operation) = detect_operation(runner)? else {
        return Ok(plain);
    };
    let (head, role) = operation.theirs();
    let Some(id) = verify(runner, head)? else {
        return Ok(plain);
    };
    let shown = match operation {
        Operation::Merge => merge_head_name(runner, &id)?,
        _ => short_id(runner, &id)?,
    };
    Ok(ConflictLabels {
        ours: operation.ours().to_string(),
        theirs: format!("{role} ({head} {shown})"),
        ..plain
    })
}

/// The name `git name-rev` gives `MERGE_HEAD`, or the short id of `id` when it finds none.
fn merge_head_name(runner: &GitRunner, id: &str) -> Result<String, GitError> {
    let args = ["name-rev", "--name-only", "--no-undefined", "MERGE_HEAD"];
    match runner.run(args) {
        Ok(out) => {
            let name = trim_newline(&out);
            if name.is_empty() || name.contains(&b'\n') {
                return Err(malformed("name-rev output"));
            }
            Ok(String::from_utf8_lossy(name).into_owned())
        }
        // `--no-undefined` makes a commit without a name an error, rather than the name
        // `undefined`, which a branch could also have.
        Err(GitError::Failed { .. }) => short_id(runner, id),
        Err(err) => Err(err),
    }
}
