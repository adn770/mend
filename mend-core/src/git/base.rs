//! Resolving the left side of the comparison to one commit (D005, D034, D047).

use super::discover::object_id;
use super::{GitError, GitRunner};

/// The left side of a review, resolved once; later git calls receive [`ResolvedBase::id`], never
/// the name the user gave (D047).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedBase {
    /// The full object id of the commit, or of the empty tree in a repository without commits.
    pub id: String,
    /// What the left side is called: `HEAD` for the default (also without commits), the name
    /// given with `--base`, or `merge-base(<rev>)` with `--merge-base`.
    pub description: String,
    /// The text of the left pane's title, such as `main (a1b2c3d)` (D063).
    pub title: String,
}

/// The name of the default left side.
const HEAD: &str = "HEAD";

/// The title of the left side in a repository without commits (D063).
const NO_COMMITS_TITLE: &str = "(no commits)";

/// Resolves the left side: `HEAD` when `base` is `None`, else the commit `base` names, or with
/// `merge_base` the merge-base of `base` and `HEAD`.
///
/// `merge_base` without `base` is rejected by the command line (D047, S036); here it is
/// ignored and the default left side is resolved. Each call reads the repository afresh, so a
/// refresh resolves again by calling it again (D047).
pub fn resolve_base(
    runner: &GitRunner,
    base: Option<&str>,
    merge_base: bool,
) -> Result<ResolvedBase, GitError> {
    let Some(rev) = base else {
        return resolve_default(runner);
    };
    let commit = resolve_commit(runner, rev)?;
    let (id, description) = if merge_base {
        (
            find_merge_base(runner, rev, &commit)?,
            format!("merge-base({rev})"),
        )
    } else {
        (commit, rev.to_string())
    };
    let short = short_id(runner, &id)?;
    Ok(ResolvedBase {
        title: format!("{description} ({short})"),
        id,
        description,
    })
}

/// The commit `HEAD` points at, or the empty tree when there is no commit yet (D034).
fn resolve_default(runner: &GitRunner) -> Result<ResolvedBase, GitError> {
    let head_commit = format!("{HEAD}^{{commit}}");
    let (id, title) = match verify(runner, &head_commit)? {
        Some(id) => (id, HEAD.to_string()),
        // Only an unborn `HEAD` resolves to nothing at all; one that names a missing or
        // non-commit object is a broken repository, and git's own error says so.
        None if verify(runner, HEAD)?.is_none() => {
            (empty_tree(runner)?, NO_COMMITS_TITLE.to_string())
        }
        None => {
            let out = runner.run(["rev-parse", "--verify", "--end-of-options", &head_commit])?;
            (object_id(&out)?, HEAD.to_string())
        }
    };
    Ok(ResolvedBase {
        id,
        description: HEAD.to_string(),
        title,
    })
}

/// The full id of the commit `rev` names; a name that resolves to something else is not a
/// commit, and one that resolves to nothing is unknown (D051, D063).
fn resolve_commit(runner: &GitRunner, rev: &str) -> Result<String, GitError> {
    if let Some(id) = verify(runner, &format!("{rev}^{{commit}}"))? {
        return Ok(id);
    }
    // `^{commit}` fails alike for unknown names and for trees or blobs; resolving the bare name
    // tells them apart. A full id resolves even when no such object exists, so the id it gives
    // is checked with `^{object}` (not appended to `rev`, where `<rev>:<path>` would read it as
    // part of the path).
    let existing = match verify(runner, rev)? {
        Some(id) => verify(runner, &format!("{id}^{{object}}"))?,
        None => None,
    };
    match existing {
        Some(_) => Err(GitError::NotACommit(rev.to_string())),
        None => Err(GitError::UnknownRevision(rev.to_string())),
    }
}

/// The merge-base of `commit` (named `rev` by the user) and `HEAD` (D047).
fn find_merge_base(runner: &GitRunner, rev: &str, commit: &str) -> Result<String, GitError> {
    match runner.run(["merge-base", commit, HEAD]) {
        Ok(out) => object_id(&out),
        // `git merge-base` documents exit 1 with nothing printed when the commits share no
        // ancestor; real failures print to standard error, mostly with exit 128.
        Err(GitError::Failed { status, stderr })
            if status.code() == Some(1) && stderr.is_empty() =>
        {
            Err(GitError::NoCommonAncestor(rev.to_string()))
        }
        Err(err) => Err(err),
    }
}

/// The full id `rev` resolves to, or `None` when git cannot resolve it.
///
/// With `--verify -q` git exits with 1 when the name resolves to nothing; other failures (a
/// broken repository, exit 128) are errors, not an unknown name.
fn verify(runner: &GitRunner, rev: &str) -> Result<Option<String>, GitError> {
    match runner.run(["rev-parse", "--verify", "-q", "--end-of-options", rev]) {
        Ok(out) => object_id(&out).map(Some),
        Err(GitError::Failed { status, .. }) if status.code() == Some(1) => Ok(None),
        Err(err) => Err(err),
    }
}

/// Git's own abbreviation of `id`, honouring `core.abbrev` (D063).
fn short_id(runner: &GitRunner, id: &str) -> Result<String, GitError> {
    object_id(&runner.run(["rev-parse", "--short", id])?)
}

/// The id of the empty tree in the repository's hash function (D034). Standard input is
/// closed, so `--stdin` hashes empty content without naming a platform's null device.
fn empty_tree(runner: &GitRunner) -> Result<String, GitError> {
    object_id(&runner.run(["hash-object", "-t", "tree", "--stdin"])?)
}
