//! S016: restoring a deleted file (D006, D022, D041, D047, D061, D063). Every expected value was
//! checked against git itself.

#[allow(dead_code)]
mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{FakeGit, TestEnv, TestRepo};
use mend_core::git::{
    ChangeStatus, ChangedFile, GitError, GitRunner, ResolvedBase, RestoreError,
    discover_repository, list_changes, resolve_base, restore_deleted,
};

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf-8")
}

/// The resolved left side `HEAD`.
fn head(runner: &GitRunner) -> ResolvedBase {
    resolve_base(runner, None, false).expect("resolve HEAD")
}

/// The entry of `path` in the listing of the working tree against `base`, as run from `runner`.
fn entry_of(runner: &GitRunner, base: &str, path: &str) -> ChangedFile {
    let list = list_changes(runner, base, false, &[]).expect("list");
    list.entries
        .into_iter()
        .find(|e| e.path == Path::new(path))
        .unwrap_or_else(|| panic!("no entry for {path}"))
}

/// An entry built by hand, for refusals that must not reach git.
fn entry(status: ChangeStatus, path: &str) -> ChangedFile {
    ChangedFile {
        status,
        path: PathBuf::from(path),
        old_path: None,
        old_mode: Some(0o100644),
        new_mode: Some(0o100644),
        old_id: None,
        binary: false,
    }
}

/// A repository with `docs/readme.md` and `src/a.rs` committed.
fn repo(label: &str) -> TestRepo {
    let repo = TestRepo::new(label);
    repo.write("docs/readme.md", b"keep\n");
    repo.write("src/a.rs", b"fn a() {}\n");
    repo.commit_all("files");
    repo
}

fn restore_head(repo: &TestRepo, path: &str) -> Result<(), RestoreError> {
    let runner = repo.runner();
    let base = head(&runner);
    let e = entry_of(&runner, &base.id, path);
    restore_deleted(&runner, &repo.root, &base.id, false, &e)
}

/// A fake `git` that prints `fake-output`, with the runner that calls it.
fn fake() -> (TestEnv, FakeGit, GitRunner) {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_secs(5));
    (env, fake, runner)
}

const BASE: &str = "0123456789012345678901234567890123456789";

#[test]
fn ac1_restores_the_file_with_the_content_head_has() {
    let _env = TestEnv::new();
    let repo = repo("ac1");
    fs::remove_file(repo.root.join("docs/readme.md")).unwrap();
    restore_head(&repo, "docs/readme.md").expect("restore");
    assert_eq!(
        fs::read(repo.root.join("docs/readme.md")).unwrap(),
        b"keep\n"
    );
    assert_eq!(text(repo.git(&["status", "--porcelain"])), "");
}

#[test]
fn ac1_runs_git_restore_with_the_resolved_base_and_the_path() {
    let (_env, fake, runner) = fake();
    // The root differs from the runner's directory, so the call shows where it ran.
    let root = fake.dir.join("root");
    fs::create_dir(&root).unwrap();
    restore_deleted(
        &runner,
        &root,
        BASE,
        false,
        &entry(ChangeStatus::Deleted, "docs/readme.md"),
    )
    .expect("restore");
    assert_eq!(fake.cwd(), root.canonicalize().unwrap(), "runs in the root");
    let calls = fake.calls();
    assert_eq!(calls.len(), 1, "one git command: {calls:?}");
    let call = calls[0].split_once('|').unwrap().1;
    let source = format!("restore --source={BASE} --worktree -- ");
    let at = call
        .find(&source)
        .unwrap_or_else(|| panic!("no restore command in {call}"));
    let path = &call[at + source.len()..];
    assert_eq!(path, "docs/readme.md", "root-relative pathspec, no :(top)");
}

fn history_repo() -> TestRepo {
    // C1 f="base", branch `other` C2 f="other", back on main C3 f="head".
    let repo = TestRepo::new("history");
    repo.write("f.txt", b"base\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("f.txt", b"other\n");
    repo.commit_all("other");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("f.txt", b"head\n");
    repo.commit_all("head");
    repo
}

fn restore_from(repo: &TestRepo, rev: &str, merge_base: bool) -> Vec<u8> {
    let runner = repo.runner();
    let base = resolve_base(&runner, Some(rev), merge_base).expect("resolve");
    // The file is deleted after the listing's base is chosen: the entry comes from `HEAD`.
    fs::remove_file(repo.root.join("f.txt")).unwrap();
    let e = entry_of(&runner, &base.id, "f.txt");
    restore_deleted(&runner, &repo.root, &base.id, false, &e).expect("restore");
    fs::read(repo.root.join("f.txt")).unwrap()
}

#[test]
fn ac2_base_revision_gives_that_revisions_version() {
    let _env = TestEnv::new();
    let repo = history_repo();
    assert_eq!(restore_from(&repo, "other", false), b"other\n");
}

#[test]
fn ac2_merge_base_gives_the_merge_base_version() {
    let _env = TestEnv::new();
    let repo = history_repo();
    assert_eq!(restore_from(&repo, "other", true), b"base\n");
}

#[test]
fn ac2_base_other_than_head_shows_as_modified_against_head() {
    let _env = TestEnv::new();
    let repo = history_repo();
    restore_from(&repo, "other", false);
    assert_eq!(text(repo.git(&["status", "--porcelain"])), " M f.txt\n");
}

#[test]
fn ac3_attribute_converted_file_comes_back_with_crlf() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac3");
    repo.write(".gitattributes", b"crlf.txt text eol=crlf\n");
    repo.write("crlf.txt", b"one\ntwo\n");
    repo.commit_all("crlf");
    fs::remove_file(repo.root.join("crlf.txt")).unwrap();
    restore_head(&repo, "crlf.txt").expect("restore");
    assert_eq!(
        fs::read(repo.root.join("crlf.txt")).unwrap(),
        b"one\r\ntwo\r\n"
    );
}

#[test]
fn ac4_executable_file_comes_back_executable() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac4");
    repo.write("run.sh", b"#!/bin/sh\n");
    fs::set_permissions(repo.root.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    repo.commit_all("script");
    assert!(text(repo.git(&["ls-files", "-s", "run.sh"])).starts_with("100755 "));
    fs::remove_file(repo.root.join("run.sh")).unwrap();
    restore_head(&repo, "run.sh").expect("restore");
    let mode = fs::metadata(repo.root.join("run.sh"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o111, 0o111, "executable bits, mode {mode:o}");
}

#[test]
fn ac5_leaves_other_changes_and_the_index_alone() {
    let _env = TestEnv::new();
    let repo = repo("ac5");
    repo.write("src/a.rs", b"fn a() { edited }\n");
    repo.write("staged.txt", b"staged\n");
    repo.git(&["add", "staged.txt"]);
    repo.write("untracked.txt", b"loose\n");
    fs::remove_file(repo.root.join("docs/readme.md")).unwrap();
    let cached_before = repo.git(&["diff", "--cached"]);
    assert!(!cached_before.is_empty());
    restore_head(&repo, "docs/readme.md").expect("restore");
    assert_eq!(repo.git(&["diff", "--cached"]), cached_before);
    assert_eq!(
        fs::read(repo.root.join("src/a.rs")).unwrap(),
        b"fn a() { edited }\n"
    );
    assert_eq!(
        fs::read(repo.root.join("untracked.txt")).unwrap(),
        b"loose\n"
    );
    assert_eq!(
        fs::read(repo.root.join("docs/readme.md")).unwrap(),
        b"keep\n"
    );
}

#[test]
fn ac5_asks_for_no_confirmation() {
    let (_env, fake, runner) = fake();
    fake.set_mode("stdin");
    restore_deleted(
        &runner,
        &fake.dir,
        BASE,
        false,
        &entry(ChangeStatus::Deleted, "f"),
    )
    .expect("restore");
    assert_eq!(fake.stdin_read(), b"", "no answer is fed to git");
    assert_eq!(fake.calls().len(), 1, "{:?}", fake.calls());
}

#[test]
fn ac5_pattern_characters_in_the_path_match_only_that_file() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac5glob");
    for name in ["a*", "ab", "[ab]", "b", ":x", "x"] {
        repo.write(name, b"committed\n");
    }
    repo.commit_all("names");
    for name in ["ab", "b", "x"] {
        repo.write(name, b"edited\n");
    }
    for name in ["a*", "[ab]", ":x"] {
        fs::remove_file(repo.root.join(name)).unwrap();
        restore_head(&repo, name).expect("restore");
        assert_eq!(fs::read(repo.root.join(name)).unwrap(), b"committed\n");
    }
    for name in ["ab", "b", "x"] {
        assert_eq!(
            fs::read(repo.root.join(name)).unwrap(),
            b"edited\n",
            "{name} kept its edit"
        );
    }
}

#[test]
fn ac6_file_in_a_removed_directory_comes_back_with_its_directory() {
    let _env = TestEnv::new();
    let repo = repo("ac6");
    repo.write("docs/deep/more/note.md", b"deep\n");
    repo.commit_all("deep");
    fs::remove_dir_all(repo.root.join("docs/deep")).unwrap();
    restore_head(&repo, "docs/deep/more/note.md").expect("restore");
    assert_eq!(
        fs::read(repo.root.join("docs/deep/more/note.md")).unwrap(),
        b"deep\n"
    );
}

#[test]
fn ac6_path_with_spaces_is_restored() {
    let _env = TestEnv::new();
    let repo = repo("ac6s");
    repo.write("my docs/read me.md", b"spaced\n");
    repo.commit_all("spaced");
    fs::remove_dir_all(repo.root.join("my docs")).unwrap();
    restore_head(&repo, "my docs/read me.md").expect("restore");
    assert_eq!(
        fs::read(repo.root.join("my docs/read me.md")).unwrap(),
        b"spaced\n"
    );
}

#[test]
fn ac7_restores_from_a_subdirectory_with_a_root_relative_path() {
    let _env = TestEnv::new();
    let repo = repo("ac7");
    fs::remove_file(repo.root.join("docs/readme.md")).unwrap();
    let runner = GitRunner::new(repo.root.join("src"));
    let root = discover_repository(&repo.root.join("src")).expect("discover");
    let base = head(&runner);
    let e = entry_of(&runner, &base.id, "docs/readme.md");
    restore_deleted(&runner, &root, &base.id, false, &e).expect("restore");
    assert_eq!(
        fs::read(repo.root.join("docs/readme.md")).unwrap(),
        b"keep\n"
    );
    assert!(!repo.root.join("src/docs").exists());
}

#[test]
fn ac7_file_in_the_current_subdirectory_is_not_looked_up_twice_below_it() {
    let _env = TestEnv::new();
    let repo = repo("ac7b");
    fs::remove_file(repo.root.join("src/a.rs")).unwrap();
    repo.write("src/other.rs", b"x\n");
    let runner = GitRunner::new(repo.root.join("src"));
    let root = discover_repository(&repo.root.join("src")).expect("discover");
    let base = head(&runner);
    let e = entry_of(&runner, &base.id, "src/a.rs");
    restore_deleted(&runner, &root, &base.id, false, &e).expect("restore");
    assert_eq!(
        fs::read(repo.root.join("src/a.rs")).unwrap(),
        b"fn a() {}\n"
    );
}

#[test]
fn ac8_other_statuses_are_refused_without_running_git() {
    for status in [
        ChangeStatus::Modified,
        ChangeStatus::Added,
        ChangeStatus::Renamed,
        ChangeStatus::Copied,
        ChangeStatus::TypeChanged,
        ChangeStatus::Untracked,
    ] {
        let (_env, fake, runner) = fake();
        let err = restore_deleted(&runner, &fake.dir, BASE, false, &entry(status, "f"))
            .expect_err(&format!("{status:?} must be refused"));
        assert!(
            matches!(err, RestoreError::NotDeleted),
            "{status:?}: {err:?}"
        );
        assert_eq!(err.to_string(), "only deleted files can be restored");
        assert!(
            fake.calls().is_empty(),
            "{status:?} ran git: {:?}",
            fake.calls()
        );
    }
}

#[test]
fn ac8_modified_file_is_left_untouched() {
    let _env = TestEnv::new();
    let repo = repo("ac8");
    repo.write("src/a.rs", b"fn a() { edited }\n");
    let err = restore_head(&repo, "src/a.rs").expect_err("refused");
    assert_eq!(err.to_string(), "only deleted files can be restored");
    assert_eq!(
        fs::read(repo.root.join("src/a.rs")).unwrap(),
        b"fn a() { edited }\n"
    );
}

#[test]
fn ac9_staged_is_refused_without_running_git() {
    let (_env, fake, runner) = fake();
    let err = restore_deleted(
        &runner,
        &fake.dir,
        BASE,
        true,
        &entry(ChangeStatus::Deleted, "f"),
    )
    .expect_err("refused");
    assert!(matches!(err, RestoreError::Staged), "{err:?}");
    assert!(fake.calls().is_empty(), "ran git: {:?}", fake.calls());
}

#[test]
fn ac9_staged_leaves_the_file_missing() {
    let _env = TestEnv::new();
    let repo = repo("ac9");
    fs::remove_file(repo.root.join("docs/readme.md")).unwrap();
    let runner = repo.runner();
    let base = head(&runner);
    let e = entry_of(&runner, &base.id, "docs/readme.md");
    let err = restore_deleted(&runner, &repo.root, &base.id, true, &e).expect_err("refused");
    assert!(matches!(err, RestoreError::Staged), "{err:?}");
    assert!(!repo.root.join("docs/readme.md").exists());
}

#[test]
fn ac10_git_failure_is_a_typed_error_with_gits_message() {
    let _env = TestEnv::new();
    let repo = repo("ac10");
    fs::write(repo.root.join("src/a.rs"), b"fn a() { edited }\n").unwrap();
    let runner = repo.runner();
    let base = head(&runner);
    let err = restore_deleted(
        &runner,
        &repo.root,
        &base.id,
        false,
        &entry(ChangeStatus::Deleted, "nope.txt"),
    )
    .expect_err("git fails");
    assert!(
        matches!(err, RestoreError::Git(GitError::Failed { .. })),
        "{err:?}"
    );
    // Git's wording may vary with its version and locale; the quoted pathspec does not.
    let message = err.to_string();
    assert!(message.contains("pathspec 'nope.txt'"), "{message}");
    assert!(!repo.root.join("nope.txt").exists());
    assert_eq!(
        fs::read(repo.root.join("src/a.rs")).unwrap(),
        b"fn a() { edited }\n"
    );
    assert_eq!(text(repo.git(&["status", "--porcelain"])), " M src/a.rs\n");
}

#[test]
fn ac10_carries_whatever_message_git_gives() {
    let (_env, fake, runner) = fake();
    fake.fail_with(128, b"fatal: boom\n");
    let err = restore_deleted(
        &runner,
        &fake.dir,
        BASE,
        false,
        &entry(ChangeStatus::Deleted, "f"),
    )
    .expect_err("git fails");
    assert!(
        matches!(err, RestoreError::Git(GitError::Failed { .. })),
        "{err:?}"
    );
    assert_eq!(err.to_string(), "fatal: boom");
    let source = std::error::Error::source(&err).expect("git's error is the source");
    assert_eq!(source.to_string(), "fatal: boom");
}

#[test]
fn ac11_staged_refusal_message() {
    let (_env, fake, runner) = fake();
    let err = restore_deleted(
        &runner,
        &fake.dir,
        BASE,
        true,
        &entry(ChangeStatus::Deleted, "f"),
    )
    .expect_err("refused");
    assert_eq!(err.to_string(), "not available with --staged");
}

#[test]
fn ac11_staged_refusal_comes_before_the_status_refusal() {
    let (_env, fake, runner) = fake();
    let err = restore_deleted(
        &runner,
        &fake.dir,
        BASE,
        true,
        &entry(ChangeStatus::Modified, "f"),
    )
    .expect_err("refused");
    assert!(matches!(err, RestoreError::Staged), "{err:?}");
    assert_eq!(err.to_string(), "not available with --staged");
    assert!(fake.calls().is_empty(), "ran git: {:?}", fake.calls());
}
