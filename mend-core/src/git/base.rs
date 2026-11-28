//! Resolving the left side of the comparison to one commit (D005, D034, D047).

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

/// Resolves the left side: `HEAD` when `base` is `None`, else the commit `base` names, or with
/// `merge_base` the merge-base of `base` and `HEAD`.
pub fn resolve_base(
    _runner: &GitRunner,
    _base: Option<&str>,
    _merge_base: bool,
) -> Result<ResolvedBase, GitError> {
    todo!("S013")
}
