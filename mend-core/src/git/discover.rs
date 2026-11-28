//! Discovery of the repository that contains a directory (D022, D051).

use std::path::{Path, PathBuf};

use super::{GitError, GitRunner};

/// Finds the root of the working tree that contains `dir`, as an absolute path.
///
/// Git itself is asked, so a `.git` file (linked worktree, submodule) works like a directory.
///
/// When git fails, it is asked once more with `LC_ALL=C`; only if that run says
/// `fatal: not a git repository` is the error [`GitError::NotARepository`]. Any other failure,
/// such as a repository git refuses for dubious ownership, is [`GitError::Failed`] with the
/// first run's status and text, in the user's locale (D051).
pub fn discover_repository(dir: &Path) -> Result<PathBuf, GitError> {
    const IN_WORK_TREE: [&str; 2] = ["rev-parse", "--is-inside-work-tree"];
    let runner = GitRunner::new(dir);
    let inside = match runner.run(IN_WORK_TREE) {
        Ok(out) => out,
        Err(first @ GitError::Failed { .. }) => {
            // The first run's wording is in the user's locale; the C locale's is fixed.
            let again = runner.run_with_env(IN_WORK_TREE, &[("LC_ALL", "C")]);
            return Err(match again {
                Err(GitError::Failed { stderr, .. })
                    if stderr.starts_with(b"fatal: not a git repository") =>
                {
                    GitError::NotARepository
                }
                _ => first,
            });
        }
        Err(err) => return Err(err),
    };
    if trim_newline(&inside) != b"true" {
        return Err(GitError::NoWorkingTree);
    }
    show_toplevel(&runner)
}

/// The root of the working tree the runner's directory is in, as git prints it.
pub(super) fn show_toplevel(runner: &GitRunner) -> Result<PathBuf, GitError> {
    let top = runner.run(["rev-parse", "--show-toplevel"])?;
    path_from_bytes(trim_newline(&top))
}

/// `bytes` without the one newline git ends a line of `rev-parse` output with.
pub(super) fn trim_newline(bytes: &[u8]) -> &[u8] {
    bytes.strip_suffix(b"\n").unwrap_or(bytes)
}

/// The object id git printed as one line of hexadecimal digits.
pub(super) fn object_id(out: &[u8]) -> Result<String, GitError> {
    hex_id(trim_newline(out))
}

/// An object id given as hexadecimal digits, as git prints ids in any of its outputs.
pub(super) fn hex_id(bytes: &[u8]) -> Result<String, GitError> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return Err(GitError::UnexpectedOutput(format!(
            "object id {:?}",
            String::from_utf8_lossy(bytes)
        )));
    }
    // All bytes are ASCII hexadecimal digits, so this is valid UTF-8.
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

/// The full id `rev` resolves to, or `None` when git cannot resolve it.
///
/// With `--verify -q` git exits with 1 when the name resolves to nothing; other failures (a
/// broken repository, exit 128) are errors, not an unknown name.
pub(super) fn verify(runner: &GitRunner, rev: &str) -> Result<Option<String>, GitError> {
    match runner.run(["rev-parse", "--verify", "-q", "--end-of-options", rev]) {
        Ok(out) => object_id(&out).map(Some),
        Err(GitError::Failed { status, .. }) if status.code() == Some(1) => Ok(None),
        Err(err) => Err(err),
    }
}

/// Git's own abbreviation of `id`, honouring `core.abbrev` (D063).
pub(super) fn short_id(runner: &GitRunner, id: &str) -> Result<String, GitError> {
    object_id(&runner.run(["rev-parse", "--short", "--end-of-options", id])?)
}

/// The path git printed as `bytes`. On unix any bytes form a path; elsewhere a path must be
/// UTF-8.
pub(super) fn path_from_bytes(bytes: &[u8]) -> Result<PathBuf, GitError> {
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        Ok(PathBuf::from(OsStr::from_bytes(bytes)))
    }
    #[cfg(not(unix))]
    {
        String::from_utf8(bytes.to_vec())
            .map(PathBuf::from)
            .map_err(|err| GitError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, err)))
    }
}
