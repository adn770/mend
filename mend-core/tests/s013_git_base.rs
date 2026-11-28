//! S013: resolving the left side: `--base`, `--merge-base`, the empty tree (D005, D007, D034,
//! D047, D051, D063). The error texts are the `Display` of the typed errors; the `mend: ` prefix
//! and the exit code `1` belong to S036 and S046.

#[allow(dead_code)]
mod common;

use std::path::Path;

use common::{TempDir, TestEnv, TestRepo, git_in};
use mend_core::git::{ChangeStatus, GitError, GitRunner, ResolvedBase, list_changes, resolve_base};

/// A well-formed SHA-1 id of an object no test repository holds.
const MISSING_ID: &str = "0123456789012345678901234567890123456789";

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf-8").trim().to_string()
}

/// The full id `rev` names in `repo`, from git itself.
fn full_id(repo: &TestRepo, rev: &str) -> String {
    text(repo.git(&["rev-parse", rev]))
}

/// Commits a change to `file` with `message`; returns the new commit's id.
fn commit(repo: &TestRepo, file: &str, content: &str, message: &str) -> String {
    repo.write(file, content.as_bytes());
    repo.git(&["add", file]);
    repo.git(&["commit", "-q", "-m", message]);
    full_id(repo, "HEAD")
}

fn resolve(
    repo: &TestRepo,
    base: Option<&str>,
    merge_base: bool,
) -> Result<ResolvedBase, GitError> {
    resolve_base(&GitRunner::new(&repo.root), base, merge_base)
}

fn ok(repo: &TestRepo, base: Option<&str>, merge_base: bool) -> ResolvedBase {
    resolve(repo, base, merge_base).expect("resolution succeeds")
}

/// A repository where `main` has two commits and `feature` (checked out) has two more on top.
fn main_behind_feature() -> TestRepo {
    let repo = TestRepo::new("behind");
    commit(&repo, "a", "1\n", "main 2");
    repo.git(&["switch", "-q", "-c", "feature"]);
    commit(&repo, "b", "1\n", "feature 1");
    commit(&repo, "b", "2\n", "feature 2");
    repo
}

/// A repository where `main` and the checked-out `feature` diverged: returns it with the fork
/// point's id.
fn diverged() -> (TestRepo, String) {
    let repo = TestRepo::new("diverged");
    let fork = full_id(&repo, "HEAD");
    repo.git(&["switch", "-q", "-c", "feature"]);
    commit(&repo, "f", "1\n", "feature work");
    repo.git(&["switch", "-q", "main"]);
    commit(&repo, "m", "1\n", "main moved on");
    repo.git(&["switch", "-q", "feature"]);
    (repo, fork)
}

/// A repository with a branch `other` that shares no history with `main`.
fn unrelated() -> TestRepo {
    let repo = TestRepo::new("unrelated");
    repo.git(&["switch", "-q", "--orphan", "other"]);
    commit(&repo, "o", "1\n", "unrelated root");
    repo.git(&["switch", "-q", "main"]);
    repo
}

/// A repository created by `git init` with the given extra arguments, in a new directory.
fn empty_repo(tmp: &TempDir, extra: &[&str]) -> std::path::PathBuf {
    let root = tmp.path().join("empty");
    std::fs::create_dir_all(&root).expect("create dir");
    let mut args = vec!["init", "-q", "-b", "main"];
    args.extend_from_slice(extra);
    git_in(&root, &args);
    root
}

fn resolve_in(dir: &Path, base: Option<&str>, merge_base: bool) -> Result<ResolvedBase, GitError> {
    resolve_base(&GitRunner::new(dir), base, merge_base)
}

#[test]
fn ac1_default_resolves_to_head_commit() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let got = ok(&repo, None, false);
    assert_eq!(got.id, full_id(&repo, "HEAD"));
    assert_eq!(got.id.len(), 40);
    assert_eq!(got.description, "HEAD");
}

#[test]
fn ac1_merge_base_without_base_resolves_the_default() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    assert_eq!(ok(&repo, None, true), ok(&repo, None, false));
}

#[test]
fn ac1_head_on_a_missing_object_is_an_error() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    // A detached HEAD naming an object the repository does not hold: not an unborn HEAD, so
    // not the empty tree.
    std::fs::write(
        repo.root.join(".git/HEAD"),
        format!("{MISSING_ID}\n").as_bytes(),
    )
    .expect("write HEAD");
    let got = resolve(&repo, None, false);
    assert!(matches!(got, Err(GitError::Failed { .. })), "got {got:?}");
}

#[test]
fn ac2_base_branch_resolves_to_its_tip() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let got = ok(&repo, Some("main"), false);
    assert_eq!(got.id, full_id(&repo, "main"));
    assert_ne!(got.id, full_id(&repo, "HEAD"));
    let short = text(repo.git(&["rev-parse", "--short", "main"]));
    assert_eq!(short.len(), 7);
    assert_eq!(got.title, format!("main ({short})"));
}

#[test]
fn ac2_base_lightweight_tag() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    repo.git(&["tag", "light", "main"]);
    let got = ok(&repo, Some("light"), false);
    assert_eq!(got.id, full_id(&repo, "main"));
    let short = text(repo.git(&["rev-parse", "--short", "main"]));
    assert_eq!(got.title, format!("light ({short})"));
}

#[test]
fn ac2_base_annotated_tag_resolves_to_the_commit() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    repo.git(&["tag", "-a", "v1", "-m", "release", "main"]);
    let tag_object = full_id(&repo, "v1");
    let commit_id = full_id(&repo, "main");
    assert_ne!(tag_object, commit_id, "the tag has an object of its own");
    let got = ok(&repo, Some("v1"), false);
    assert_eq!(got.id, commit_id);
    let short = text(repo.git(&["rev-parse", "--short", &commit_id]));
    assert_eq!(got.title, format!("v1 ({short})"));
}

#[test]
fn ac2_base_commit_id() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let id = full_id(&repo, "main");
    let got = ok(&repo, Some(&id), false);
    assert_eq!(got.id, id);
    let short = text(repo.git(&["rev-parse", "--short", &id]));
    assert_eq!(got.title, format!("{id} ({short})"));
}

#[test]
fn ac3_merge_base_is_the_fork_point() {
    let _env = TestEnv::new();
    let (repo, fork) = diverged();
    let got = ok(&repo, Some("main"), true);
    assert_eq!(got.id, fork);
    assert_eq!(got.id, text(repo.git(&["merge-base", "main", "HEAD"])));
    assert_ne!(got.id, full_id(&repo, "main"), "not the tip of main");
    let short = text(repo.git(&["rev-parse", "--short", &fork]));
    assert_eq!(got.title, format!("merge-base(main) ({short})"));
}

#[test]
fn ac4_merge_base_without_common_ancestor_is_a_typed_error() {
    let _env = TestEnv::new();
    let repo = unrelated();
    let err = resolve(&repo, Some("other"), true).expect_err("no common ancestor");
    assert!(
        matches!(&err, GitError::NoCommonAncestor(rev) if rev == "other"),
        "got {err:?}"
    );
}

#[test]
fn ac5_unknown_revision_is_a_typed_error() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let err = resolve(&repo, Some("mian"), false).expect_err("unknown");
    assert!(
        matches!(&err, GitError::UnknownRevision(rev) if rev == "mian"),
        "got {err:?}"
    );
    assert_eq!(err.to_string(), "unknown revision 'mian'");
}

#[test]
fn ac5_missing_full_object_id_is_unknown() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let err = resolve(&repo, Some(MISSING_ID), false).expect_err("missing object");
    assert!(
        matches!(&err, GitError::UnknownRevision(rev) if rev == MISSING_ID),
        "got {err:?}"
    );
}

#[test]
fn ac5_option_like_revision_is_unknown() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let err = resolve(&repo, Some("-foo"), false).expect_err("not an option");
    assert!(
        matches!(&err, GitError::UnknownRevision(rev) if rev == "-foo"),
        "got {err:?}"
    );
}

#[test]
fn ac5_unknown_revision_with_merge_base() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let err = resolve(&repo, Some("mian"), true).expect_err("unknown");
    assert!(
        matches!(&err, GitError::UnknownRevision(rev) if rev == "mian"),
        "got {err:?}"
    );
}

#[test]
fn ac6_resolution_does_not_depend_on_the_index() {
    let _env = TestEnv::new();
    let (repo, _fork) = diverged();
    let before = (
        ok(&repo, None, false),
        ok(&repo, Some("main"), false),
        ok(&repo, Some("main"), true),
    );
    // Stage a change: the right side may become the index, the left side stays the same.
    repo.write("f", b"staged\n");
    repo.git(&["add", "f"]);
    let after = (
        ok(&repo, None, false),
        ok(&repo, Some("main"), false),
        ok(&repo, Some("main"), true),
    );
    assert_eq!(before, after);
    // The same resolved id serves both the working tree and the index as right side.
    let runner = GitRunner::new(&repo.root);
    for staged in [false, true] {
        let list = list_changes(&runner, &after.2.id, staged, &[]).expect("listing");
        let changed: Vec<(String, ChangeStatus)> = list
            .entries
            .iter()
            .map(|e| (e.path.display().to_string(), e.status))
            .collect();
        assert_eq!(
            changed,
            [("f".to_string(), ChangeStatus::Added)],
            "staged={staged}"
        );
    }
}

#[test]
fn ac7_no_commits_resolves_to_the_empty_tree() {
    let _env = TestEnv::new();
    let tmp = TempDir::new("empty-sha1");
    let root = empty_repo(&tmp, &[]);
    let got = resolve_in(&root, None, false).expect("resolves");
    assert_eq!(got.id, "4b825dc642cb6eb9a060e54bf8d69288fbee4904");
    assert_eq!(
        got.id,
        text(git_in(&root, &["hash-object", "-t", "tree", "/dev/null"]))
    );
}

#[test]
fn ac7_no_commits_sha256_uses_the_repository_hash() {
    let _env = TestEnv::new();
    let tmp = TempDir::new("empty-sha256");
    let root = empty_repo(&tmp, &["--object-format=sha256"]);
    let got = resolve_in(&root, None, false).expect("resolves");
    let expected = text(git_in(&root, &["hash-object", "-t", "tree", "/dev/null"]));
    assert_eq!(got.id, expected);
    assert_ne!(got.id, "4b825dc642cb6eb9a060e54bf8d69288fbee4904");
    assert_eq!(got.id.len(), 64);
}

#[test]
fn ac8_resolving_again_sees_a_new_commit() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let first = ok(&repo, None, false);
    let new = commit(&repo, "c", "1\n", "another");
    let second = ok(&repo, None, false);
    assert_eq!(first.id, full_id(&repo, "HEAD~1"));
    assert_eq!(second.id, new);
}

#[test]
fn ac8_resolving_again_sees_a_moved_branch() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let first = ok(&repo, Some("main"), false);
    repo.git(&["branch", "-f", "main", "HEAD"]);
    let second = ok(&repo, Some("main"), false);
    assert_ne!(first.id, second.id);
    assert_eq!(second.id, full_id(&repo, "HEAD"));
    assert!(second.title.starts_with("main ("));
}

#[test]
fn ac9_later_calls_take_the_resolved_id() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let resolved = ok(&repo, Some("main"), false);
    // The branch moves after resolution; calls with the id still see the resolved commit.
    repo.git(&["branch", "-f", "main", "HEAD"]);
    assert_eq!(resolved.id, full_id(&repo, "HEAD~2"));
    let list = list_changes(&GitRunner::new(&repo.root), &resolved.id, false, &[])
        .expect("listing against the id");
    let paths: Vec<String> = list
        .entries
        .iter()
        .map(|e| e.path.display().to_string())
        .collect();
    assert_eq!(
        paths,
        ["b"],
        "still against the commit main had when resolved"
    );
    // The name, resolved again after the move, would give an empty listing: the id matters.
    let by_name = list_changes(&GitRunner::new(&repo.root), "main", false, &[]).expect("by name");
    assert!(by_name.entries.is_empty());
}

#[test]
fn ac10_short_id_honours_core_abbrev() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    repo.git(&["config", "core.abbrev", "10"]);
    let short = text(repo.git(&["rev-parse", "--short", "main"]));
    assert_eq!(short.len(), 10);
    let got = ok(&repo, Some("main"), false);
    assert_eq!(got.title, format!("main ({short})"));
    let merged = ok(&repo, Some("main"), true);
    let short_mb = text(repo.git(&["rev-parse", "--short", &merged.id]));
    assert_eq!(merged.title, format!("merge-base(main) ({short_mb})"));
}

#[test]
fn ac11_no_commits_title() {
    let _env = TestEnv::new();
    let tmp = TempDir::new("empty-title");
    let root = empty_repo(&tmp, &[]);
    let got = resolve_in(&root, None, false).expect("resolves");
    assert_eq!(got.title, "(no commits)");
    assert_eq!(got.description, "HEAD");
}

#[test]
fn ac12_base_naming_a_tree_is_not_a_commit() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let err = resolve(&repo, Some("HEAD^{tree}"), false).expect_err("a tree");
    assert!(
        matches!(&err, GitError::NotACommit(rev) if rev == "HEAD^{tree}"),
        "got {err:?}"
    );
    assert_eq!(err.to_string(), "not a commit: 'HEAD^{tree}'");
}

#[test]
fn ac12_base_naming_a_blob_is_not_a_commit() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let err = resolve(&repo, Some("HEAD:README"), false).expect_err("a blob");
    assert!(
        matches!(&err, GitError::NotACommit(rev) if rev == "HEAD:README"),
        "got {err:?}"
    );
    assert_eq!(err.to_string(), "not a commit: 'HEAD:README'");
}

#[test]
fn ac12_base_without_commits_is_an_unknown_revision() {
    let _env = TestEnv::new();
    let tmp = TempDir::new("empty-base");
    let root = empty_repo(&tmp, &[]);
    for rev in ["main", "HEAD"] {
        let err = resolve_in(&root, Some(rev), false).expect_err("no commits");
        assert!(
            matches!(&err, GitError::UnknownRevision(r) if r == rev),
            "got {err:?}"
        );
        assert_eq!(err.to_string(), format!("unknown revision '{rev}'"));
    }
}

#[test]
fn ac13_no_common_ancestor_message() {
    let _env = TestEnv::new();
    let repo = unrelated();
    let err = resolve(&repo, Some("other"), true).expect_err("no common ancestor");
    assert!(matches!(&err, GitError::NoCommonAncestor(rev) if rev == "other"));
    assert_eq!(err.to_string(), "no common ancestor of 'other' and HEAD");
}

#[test]
fn ac13_plain_base_of_unrelated_history_still_resolves() {
    let _env = TestEnv::new();
    let repo = unrelated();
    let got = ok(&repo, Some("other"), false);
    assert_eq!(got.id, full_id(&repo, "other"));
}

#[test]
fn ac14_base_head_shows_its_short_id() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    let short = text(repo.git(&["rev-parse", "--short", "HEAD"]));
    let got = ok(&repo, Some("HEAD"), false);
    assert_eq!(got.title, format!("HEAD ({short})"));
    assert_eq!(got.id, full_id(&repo, "HEAD"));
}

#[test]
fn ac14_default_title_is_plain_head() {
    let _env = TestEnv::new();
    let repo = main_behind_feature();
    assert_eq!(ok(&repo, None, false).title, "HEAD");
}
