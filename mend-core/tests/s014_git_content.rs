//! S014: reading contents: filtered blobs, symlink targets, submodule summaries (D008, D034,
//! D038, D063, D064). Every expected value was checked against git itself.

#[allow(dead_code)]
mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{FakeGit, TempDir, TestEnv, TestRepo, git_in};
use mend_core::git::{
    ContentSource, GitError, GitRunner, SideKind, SubmoduleSummary, read_blob, read_index_blob,
    read_side, read_submodule_summary, read_working_tree_symlink,
};

/// The all-zero SHA-1 id: no object, a side that does not exist.
const ZERO_ID: &str = "0000000000000000000000000000000000000000";

/// A well-formed SHA-1 id of an object no test repository holds.
const MISSING_ID: &str = "0123456789012345678901234567890123456789";

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf-8").trim().to_string()
}

fn runner(repo: &TestRepo) -> GitRunner {
    GitRunner::new(&repo.root)
}

/// The full id of `rev` in `repo`, from git itself.
fn id(repo: &TestRepo, rev: &str) -> String {
    text(repo.git(&["rev-parse", rev]))
}

fn commit_all(repo: &TestRepo, message: &str) {
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", message]);
}

/// A repository whose `crlf.txt` is committed as `one\ntwo\n` under `eol=crlf`.
fn crlf_repo() -> TestRepo {
    let repo = TestRepo::new("crlf");
    repo.write(".gitattributes", b"crlf.txt text eol=crlf\n");
    repo.write("crlf.txt", b"one\ntwo\n");
    commit_all(&repo, "crlf");
    repo
}

/// A repository whose `filter.up.smudge` upper-cases its input and whose `*.up` files use it;
/// `f.up` is committed as `hello`.
fn smudge_repo() -> TestRepo {
    let repo = TestRepo::new("smudge");
    repo.git(&["config", "filter.up.smudge", "tr a-z A-Z"]);
    repo.write(".gitattributes", b"*.up filter=up\n");
    repo.write("f.up", b"hello");
    commit_all(&repo, "smudge");
    repo
}

/// A fake `git` that prints `fake-output`, with the runner that calls it.
fn fake() -> (TestEnv, FakeGit, GitRunner) {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_secs(5));
    (env, fake, runner)
}

/// A submodule `sub` in `repo`, added and committed with its source's first commit; returns the
/// working copy's directory and that commit's id. The source repository lives in `tmp`.
fn add_submodule(repo: &TestRepo, tmp: &TempDir) -> (PathBuf, String) {
    let source = tmp.path().join("source");
    fs::create_dir_all(&source).expect("create source");
    git_in(&source, &["init", "-q", "-b", "main"]);
    fs::write(source.join("f"), b"x\n").expect("write");
    git_in(&source, &["add", "f"]);
    git_in(&source, &["commit", "-q", "-m", "s1"]);
    let url = source.to_str().expect("utf-8 path").to_string();
    repo.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "-q",
        "add",
        &url,
        "sub",
    ]);
    let dir = repo.root.join("sub");
    let first = text(git_in(&dir, &["rev-parse", "HEAD"]));
    (dir, first)
}

/// Commits `content` to `f` inside the submodule; returns the new commit's id.
fn commit_in(dir: &Path, content: &str) -> String {
    fs::write(dir.join("f"), content).expect("write");
    git_in(dir, &["commit", "-q", "-a", "-m", content.trim()]);
    text(git_in(dir, &["rev-parse", "HEAD"]))
}

fn summary(repo: &TestRepo, base: &str, cached: bool) -> SubmoduleSummary {
    read_submodule_summary(&runner(repo), Path::new("sub"), base, cached).expect("summary")
}

// ---- AC1 ----

#[test]
fn ac1_revision_blob_is_in_working_tree_form() {
    let _env = TestEnv::new();
    let repo = crlf_repo();
    let blob = id(&repo, "HEAD:crlf.txt");
    // Plain `cat-file -p` still gives the stored text.
    assert_eq!(repo.git(&["cat-file", "-p", &blob]), b"one\ntwo\n");
    let bytes = read_blob(&runner(&repo), Path::new("crlf.txt"), &blob).expect("read");
    assert_eq!(bytes, b"one\r\ntwo\r\n");
}

#[test]
fn ac1_runs_cat_file_with_filters_and_path() {
    let (_env, fake, runner) = fake();
    let bytes = read_blob(&runner, Path::new("dir/a b.txt"), "abc123").expect("read");
    assert_eq!(bytes, b"fake-output");
    let args = fake.args();
    let tail: Vec<&str> = args
        .iter()
        .rev()
        .take(4)
        .rev()
        .map(String::as_str)
        .collect();
    assert_eq!(
        tail,
        ["cat-file", "--filters", "--path=dir/a b.txt", "abc123"]
    );
}

#[test]
fn ac1_without_attributes_the_bytes_are_unchanged() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("plain");
    repo.write("plain.txt", b"one\r\ntwo\nthree");
    commit_all(&repo, "plain");
    let blob = id(&repo, "HEAD:plain.txt");
    let bytes = read_blob(&runner(&repo), Path::new("plain.txt"), &blob).expect("read");
    assert_eq!(bytes, b"one\r\ntwo\nthree");
}

// ---- AC2 ----

#[test]
fn ac2_smudge_filter_is_applied() {
    let _env = TestEnv::new();
    let repo = smudge_repo();
    let blob = id(&repo, "HEAD:f.up");
    assert_eq!(repo.git(&["cat-file", "-p", &blob]), b"hello");
    let bytes = read_blob(&runner(&repo), Path::new("f.up"), &blob).expect("read");
    assert_eq!(bytes, b"HELLO");
}

#[test]
fn ac2_smudge_filter_is_applied_to_the_index_too() {
    let _env = TestEnv::new();
    let repo = smudge_repo();
    repo.write("f.up", b"staged");
    repo.git(&["add", "f.up"]);
    let bytes = read_index_blob(&runner(&repo), Path::new("f.up")).expect("read");
    assert_eq!(bytes, b"STAGED");
}

// ---- AC3 ----

#[test]
fn ac3_index_differs_from_head_when_staged_content_differs() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("staged");
    repo.write("s.txt", b"old\n");
    commit_all(&repo, "s");
    let head_blob = id(&repo, "HEAD:s.txt");
    repo.write("s.txt", b"new\n");
    repo.git(&["add", "s.txt"]);
    repo.write("s.txt", b"worktree\n");
    let runner = runner(&repo);
    let staged = read_index_blob(&runner, Path::new("s.txt")).expect("index");
    let head = read_blob(&runner, Path::new("s.txt"), &head_blob).expect("head");
    assert_eq!(staged, b"new\n");
    assert_eq!(head, b"old\n");
}

#[test]
fn ac3_index_is_in_working_tree_form_like_git() {
    let _env = TestEnv::new();
    let repo = crlf_repo();
    repo.write("crlf.txt", b"three\nfour\n");
    repo.git(&["add", "crlf.txt"]);
    let staged = read_index_blob(&runner(&repo), Path::new("crlf.txt")).expect("index");
    assert_eq!(staged, b"three\r\nfour\r\n");
    assert_eq!(staged, repo.git(&["cat-file", "--filters", ":crlf.txt"]));
}

#[test]
fn ac3_runs_cat_file_with_filters_on_the_index_entry() {
    let (_env, fake, runner) = fake();
    read_index_blob(&runner, Path::new("src/staged.rs")).expect("read");
    let args = fake.args();
    let tail: Vec<&str> = args
        .iter()
        .rev()
        .take(3)
        .rev()
        .map(String::as_str)
        .collect();
    assert_eq!(tail, ["cat-file", "--filters", ":0:src/staged.rs"]);
}

// ---- AC4 ----

#[test]
fn ac4_zero_id_reads_as_empty_without_error() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("zero");
    let bytes = read_blob(&runner(&repo), Path::new("added.txt"), ZERO_ID).expect("no error");
    assert!(bytes.is_empty());
}

#[test]
fn ac4_zero_id_of_a_sha256_repository_is_empty_too() {
    let _env = TestEnv::new();
    let tmp = TempDir::new("sha256");
    let dir = tmp.path().to_path_buf();
    git_in(&dir, &["init", "-q", "--object-format=sha256"]);
    let zero = "0".repeat(64);
    let bytes = read_blob(&GitRunner::new(&dir), Path::new("x"), &zero).expect("no error");
    assert!(bytes.is_empty());
}

#[test]
fn ac4_absent_sides_are_empty_and_run_no_git() {
    let (_env, fake, runner) = fake();
    for kind in [SideKind::File, SideKind::Symlink] {
        let side =
            read_side(&runner, Path::new("gone"), kind, ContentSource::Absent).expect("no error");
        assert!(side.bytes.is_empty());
    }
    let zero = read_side(
        &runner,
        Path::new("gone"),
        SideKind::File,
        ContentSource::Revision(ZERO_ID),
    )
    .expect("no error");
    assert!(zero.bytes.is_empty());
    assert!(fake.calls().is_empty(), "calls: {:?}", fake.calls());
}

// ---- AC5 ----

#[test]
fn ac5_missing_object_is_a_typed_error_with_git_message() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("missing");
    let err = read_blob(&runner(&repo), Path::new("README"), MISSING_ID).expect_err("must fail");
    match &err {
        GitError::Failed { stderr, .. } => assert!(!stderr.is_empty()),
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(err.to_string().contains(MISSING_ID), "{err}");
}

#[test]
fn ac5_path_missing_from_the_index_is_a_typed_error() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("nopath");
    let err = read_index_blob(&runner(&repo), Path::new("nope")).expect_err("must fail");
    assert!(matches!(err, GitError::Failed { .. }), "{err:?}");
    assert!(err.to_string().contains("nope"), "{err}");
}

#[test]
fn ac5_a_slow_command_times_out_and_reading_again_runs_git_again() {
    let (_env, fake, _) = fake();
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_millis(300));
    fake.make_slow();
    let err = read_blob(&runner, Path::new("a"), "abc").expect_err("must time out");
    assert!(matches!(err, GitError::TimedOut), "{err:?}");
    assert_eq!(err.to_string(), "git timed out");
    assert_eq!(fake.calls().len(), 1);
    fake.make_fast();
    let bytes = read_blob(&runner, Path::new("a"), "abc").expect("second read");
    assert_eq!(bytes, b"fake-output");
    assert_eq!(fake.calls().len(), 2);
}

#[test]
fn ac5_a_slow_index_read_times_out_too() {
    let (_env, fake, _) = fake();
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_millis(300));
    fake.make_slow();
    let err = read_index_blob(&runner, Path::new("a")).expect_err("must time out");
    assert_eq!(err.to_string(), "git timed out");
}

// ---- AC6 ----

/// A repository with `run.sh` and `link -> run.sh`, committed.
fn link_repo() -> TestRepo {
    let repo = TestRepo::new("link");
    repo.write("run.sh", b"#!/bin/sh\n");
    symlink("run.sh", repo.root.join("link")).expect("symlink");
    commit_all(&repo, "link");
    repo
}

#[test]
fn ac6_revision_symlink_is_its_target_without_newline() {
    let _env = TestEnv::new();
    let repo = link_repo();
    let blob = id(&repo, "HEAD:link");
    let bytes = read_blob(&runner(&repo), Path::new("link"), &blob).expect("read");
    assert_eq!(bytes, b"run.sh");
}

#[test]
fn ac6_index_symlink_is_its_target() {
    let _env = TestEnv::new();
    let repo = link_repo();
    fs::remove_file(repo.root.join("link")).expect("remove");
    symlink("other.txt", repo.root.join("link")).expect("symlink");
    repo.git(&["add", "link"]);
    let bytes = read_index_blob(&runner(&repo), Path::new("link")).expect("read");
    assert_eq!(bytes, b"other.txt");
}

#[test]
fn ac6_changed_link_reads_left_from_head_and_right_from_the_link() {
    let _env = TestEnv::new();
    let repo = link_repo();
    let blob = id(&repo, "HEAD:link");
    fs::remove_file(repo.root.join("link")).expect("remove");
    symlink("other.txt", repo.root.join("link")).expect("symlink");
    let runner = runner(&repo);
    let left = read_side(
        &runner,
        Path::new("link"),
        SideKind::Symlink,
        ContentSource::Revision(&blob),
    )
    .expect("left");
    let right = read_working_tree_symlink(&repo.root, Path::new("link")).expect("right");
    assert_eq!(left.bytes, b"run.sh");
    assert_eq!(right.bytes, b"other.txt");
    assert!(left.is_symlink() && right.is_symlink());
}

#[test]
fn ac6_working_tree_link_is_read_without_following_it() {
    let _env = TestEnv::new();
    let repo = link_repo();
    // `run.sh` holds a script; following the link would give its content, not its name.
    let side = read_working_tree_symlink(&repo.root, Path::new("link")).expect("readlink");
    assert_eq!(side.bytes, b"run.sh");
    assert!(side.is_symlink());
}

#[test]
fn ac6_link_to_a_missing_target_still_gives_its_target_text() {
    let _env = TestEnv::new();
    let tmp = TempDir::new("dangling");
    let link = tmp.path().join("dangling");
    symlink("no/such/target", &link).expect("symlink");
    assert!(!link.exists());
    let side = read_working_tree_symlink(tmp.path(), Path::new("dangling")).expect("readlink");
    assert_eq!(side.bytes, b"no/such/target");
}

#[test]
fn ac6_a_missing_link_is_an_error() {
    let _env = TestEnv::new();
    let tmp = TempDir::new("nolink");
    let err = read_working_tree_symlink(tmp.path(), Path::new("absent")).expect_err("must fail");
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound, "{err:?}");
}

// ---- AC7 ----

#[test]
fn ac7_changed_commit_gives_two_ids_and_not_dirty() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("sub-changed");
    let tmp = TempDir::new("sub-changed-src");
    let (dir, first) = add_submodule(&repo, &tmp);
    commit_all(&repo, "add sub");
    let second = commit_in(&dir, "y\n");
    let got = summary(&repo, "HEAD", false);
    assert_eq!(got.old.as_deref(), Some(first.as_str()));
    assert_eq!(got.new.as_deref(), Some(second.as_str()));
    assert_eq!(first.len(), 40);
    assert!(!got.dirty);
}

#[test]
fn ac7_modified_file_with_the_same_commit_gives_equal_ids_and_dirty() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("sub-dirty");
    let tmp = TempDir::new("sub-dirty-src");
    let (dir, first) = add_submodule(&repo, &tmp);
    commit_all(&repo, "add sub");
    fs::write(dir.join("f"), b"edited\n").expect("write");
    let got = summary(&repo, "HEAD", false);
    assert_eq!(got.old.as_deref(), Some(first.as_str()));
    assert_eq!(got.new.as_deref(), Some(first.as_str()));
    assert!(got.dirty);
}

#[test]
fn ac7_new_commit_and_edit_gives_different_ids_and_dirty() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("sub-both");
    let tmp = TempDir::new("sub-both-src");
    let (dir, first) = add_submodule(&repo, &tmp);
    commit_all(&repo, "add sub");
    let second = commit_in(&dir, "y\n");
    fs::write(dir.join("f"), b"edited\n").expect("write");
    let got = summary(&repo, "HEAD", false);
    assert_eq!(got.old.as_deref(), Some(first.as_str()));
    assert_eq!(got.new.as_deref(), Some(second.as_str()));
    assert!(got.dirty);
}

#[test]
fn ac7_runs_diff_index_with_submodule_short_for_the_path() {
    let (_env, fake, runner) = fake();
    let _ = read_submodule_summary(&runner, Path::new("vendor/lib"), "abc123", false);
    let args = fake.args();
    for want in [
        "diff-index",
        "-p",
        "--submodule=short",
        "abc123",
        "--",
        "vendor/lib",
    ] {
        assert!(args.iter().any(|a| a == want), "missing {want}: {args:?}");
    }
    assert!(!args.iter().any(|a| a == "--cached"), "{args:?}");
    assert_eq!(args.last().map(String::as_str), Some("vendor/lib"));
}

// ---- AC8 ----

#[test]
fn ac8_summary_against_another_resolved_base() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("sub-bases");
    let tmp = TempDir::new("sub-bases-src");
    let (dir, c1) = add_submodule(&repo, &tmp);
    commit_all(&repo, "sub at c1");
    let earlier = id(&repo, "HEAD");
    let c2 = commit_in(&dir, "y\n");
    commit_all(&repo, "sub at c2");
    let later = id(&repo, "HEAD");
    let c3 = commit_in(&dir, "z\n");
    let against_earlier = summary(&repo, &earlier, false);
    assert_eq!(against_earlier.old.as_deref(), Some(c1.as_str()));
    assert_eq!(against_earlier.new.as_deref(), Some(c3.as_str()));
    let against_later = summary(&repo, &later, false);
    assert_eq!(against_later.old.as_deref(), Some(c2.as_str()));
    assert_eq!(against_later.new.as_deref(), Some(c3.as_str()));
}

#[test]
fn ac8_summary_against_the_index_uses_the_staged_commit() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("sub-cached");
    let tmp = TempDir::new("sub-cached-src");
    let (dir, c1) = add_submodule(&repo, &tmp);
    commit_all(&repo, "sub at c1");
    let c2 = commit_in(&dir, "y\n");
    repo.git(&["add", "sub"]);
    let c3 = commit_in(&dir, "z\n");
    let staged = summary(&repo, "HEAD", true);
    assert_eq!(staged.old.as_deref(), Some(c1.as_str()));
    assert_eq!(staged.new.as_deref(), Some(c2.as_str()));
    assert!(!staged.dirty);
    // The working tree is a step ahead of the index.
    let worktree = summary(&repo, "HEAD", false);
    assert_eq!(worktree.new.as_deref(), Some(c3.as_str()));
}

#[test]
fn ac8_cached_run_passes_cached() {
    let (_env, fake, runner) = fake();
    let _ = read_submodule_summary(&runner, Path::new("sub"), "abc123", true);
    assert!(
        fake.args().iter().any(|a| a == "--cached"),
        "{:?}",
        fake.args()
    );
}

#[test]
fn ac8_added_submodule_has_no_old_commit() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("sub-added");
    let tmp = TempDir::new("sub-added-src");
    let (_dir, first) = add_submodule(&repo, &tmp);
    let staged = summary(&repo, "HEAD", true);
    assert_eq!(staged.old, None);
    assert_eq!(staged.new.as_deref(), Some(first.as_str()));
    assert!(!staged.dirty);
}

#[test]
fn ac8_removed_submodule_has_no_new_commit() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("sub-removed");
    let tmp = TempDir::new("sub-removed-src");
    let (_dir, first) = add_submodule(&repo, &tmp);
    commit_all(&repo, "add sub");
    repo.git(&["rm", "-q", "-f", "sub"]);
    for cached in [true, false] {
        let got = summary(&repo, "HEAD", cached);
        assert_eq!(got.old.as_deref(), Some(first.as_str()), "cached={cached}");
        assert_eq!(got.new, None, "cached={cached}");
        assert!(!got.dirty);
    }
}

// ---- AC9 ----

/// PNG signature, a NUL-filled length, CR LF and bytes that are not UTF-8.
const PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, b'I', b'H', b'D', b'R', 0xff,
    0xfe, 0,
];

#[test]
fn ac9_binary_revision_content_is_returned_unchanged() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("png");
    repo.write("pic.png", PNG);
    commit_all(&repo, "png");
    let blob = id(&repo, "HEAD:pic.png");
    let bytes = read_blob(&runner(&repo), Path::new("pic.png"), &blob).expect("read");
    assert_eq!(bytes, PNG);
}

#[test]
fn ac9_binary_index_content_is_returned_unchanged() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("png-index");
    repo.write("nul.bin", b"a\0b\r\nc\0");
    repo.git(&["add", "nul.bin"]);
    let bytes = read_index_blob(&runner(&repo), Path::new("nul.bin")).expect("read");
    assert_eq!(bytes, b"a\0b\r\nc\0");
}

#[test]
fn ac9_large_binary_is_not_limited() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("png-large");
    let big: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
    repo.write("big.bin", &big);
    commit_all(&repo, "big");
    let blob = id(&repo, "HEAD:big.bin");
    let bytes = read_blob(&runner(&repo), Path::new("big.bin"), &blob).expect("read");
    assert_eq!(bytes.len(), big.len());
    assert!(bytes == big);
}

// ---- AC10 ----

#[test]
fn ac10_each_read_runs_one_command_for_that_file() {
    let (_env, fake, runner) = fake();
    read_blob(&runner, Path::new("one.txt"), "abc").expect("blob");
    assert_eq!(fake.calls().len(), 1);
    assert!(
        fake.calls()[0].contains("--path=one.txt"),
        "{:?}",
        fake.calls()
    );
    read_index_blob(&runner, Path::new("two.txt")).expect("index");
    assert_eq!(fake.calls().len(), 2);
    assert!(fake.calls()[1].contains(":two.txt"), "{:?}", fake.calls());
    let _ = read_submodule_summary(&runner, Path::new("sub"), "abc", false);
    assert_eq!(fake.calls().len(), 3);
    assert!(fake.calls()[2].ends_with("-- sub"), "{:?}", fake.calls());
}

#[test]
fn ac10_a_side_read_runs_one_command_and_a_link_read_runs_none() {
    let (_env, fake, runner) = fake();
    let tmp = TempDir::new("side-calls");
    symlink("target", tmp.path().join("l")).expect("symlink");
    read_side(
        &runner,
        Path::new("a"),
        SideKind::File,
        ContentSource::Revision("abc"),
    )
    .expect("rev");
    assert_eq!(fake.calls().len(), 1);
    read_working_tree_symlink(tmp.path(), Path::new("l")).expect("link");
    assert_eq!(fake.calls().len(), 1, "readlink must not run git");
}

// ---- AC11 ----

/// A repository whose `x` is a regular file `text\n`, committed.
fn file_repo() -> TestRepo {
    let repo = TestRepo::new("file-to-link");
    repo.write("x", b"text\n");
    commit_all(&repo, "file");
    repo
}

#[test]
fn ac11_file_to_symlink_reads_each_side_as_what_it_is() {
    let _env = TestEnv::new();
    let repo = file_repo();
    let blob = id(&repo, "HEAD:x");
    fs::remove_file(repo.root.join("x")).expect("remove");
    symlink("target.txt", repo.root.join("x")).expect("symlink");
    let runner = runner(&repo);
    let left = read_side(
        &runner,
        Path::new("x"),
        SideKind::File,
        ContentSource::Revision(&blob),
    )
    .expect("left");
    let right = read_working_tree_symlink(&repo.root, Path::new("x")).expect("right");
    assert_eq!(left.bytes, b"text\n");
    assert!(!left.is_symlink());
    assert_eq!(right.bytes, b"target.txt");
    assert!(right.is_symlink());
    assert!(!right.is_editable());
}

#[test]
fn ac11_symlink_to_file_reads_the_target_then_the_file() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("link-to-file");
    symlink("target.txt", repo.root.join("x")).expect("symlink");
    commit_all(&repo, "link");
    let blob = id(&repo, "HEAD:x");
    fs::remove_file(repo.root.join("x")).expect("remove");
    repo.write("x", b"now a file\n");
    repo.git(&["add", "x"]);
    let runner = runner(&repo);
    let left = read_side(
        &runner,
        Path::new("x"),
        SideKind::Symlink,
        ContentSource::Revision(&blob),
    )
    .expect("left");
    let right = read_side(
        &runner,
        Path::new("x"),
        SideKind::File,
        ContentSource::Index,
    )
    .expect("right");
    assert_eq!(left.bytes, b"target.txt");
    assert!(left.is_symlink());
    assert_eq!(right.bytes, b"now a file\n");
    assert!(!right.is_symlink());
    assert!(right.is_editable());
}

#[test]
fn ac11_a_symlink_in_the_index_reads_as_one_line_without_newline() {
    let _env = TestEnv::new();
    let repo = file_repo();
    fs::remove_file(repo.root.join("x")).expect("remove");
    symlink("target.txt", repo.root.join("x")).expect("symlink");
    repo.git(&["add", "x"]);
    let right = read_side(
        &runner(&repo),
        Path::new("x"),
        SideKind::Symlink,
        ContentSource::Index,
    )
    .expect("right");
    assert_eq!(right.bytes, b"target.txt");
    assert!(right.is_symlink());
    assert!(!right.is_editable());
}

// ---- Review fixes ----

#[test]
fn ac1_a_revision_symlink_is_not_filtered() {
    let _env = TestEnv::new();
    let repo = link_repo();
    // Git never runs filters on a symlink when it checks one out; its target is read raw.
    repo.git(&["config", "filter.up.smudge", "tr a-z A-Z"]);
    repo.write(".gitattributes", b"* filter=up\n");
    let blob = id(&repo, "HEAD:link");
    let side = read_side(
        &runner(&repo),
        Path::new("link"),
        SideKind::Symlink,
        ContentSource::Revision(&blob),
    )
    .expect("read");
    assert_eq!(side.bytes, b"run.sh");
}

#[test]
fn ac3_an_index_path_that_looks_like_a_stage_is_read_as_a_path() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("stage-like");
    repo.write("1:x", b"staged\n");
    repo.git(&["add", "1:x"]);
    let bytes = read_index_blob(&runner(&repo), Path::new("1:x")).expect("read");
    assert_eq!(bytes, b"staged\n");
}

#[test]
fn ac5_an_object_that_is_not_an_id_is_an_error_and_runs_no_git() {
    let (_env, fake, runner) = fake();
    let err = read_blob(&runner, Path::new("a"), "--help").expect_err("must fail");
    assert!(matches!(err, GitError::UnknownRevision(_)), "{err:?}");
    assert!(fake.calls().is_empty(), "calls: {:?}", fake.calls());
}

#[test]
fn ac5_a_slow_submodule_summary_times_out_too() {
    let (_env, fake, _) = fake();
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_millis(300));
    fake.make_slow();
    let err = read_submodule_summary(&runner, Path::new("sub"), "HEAD", false)
        .expect_err("must time out");
    assert_eq!(err.to_string(), "git timed out");
}

#[test]
fn ac7_an_unchanged_submodule_is_unexpected_output() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("sub-same");
    let tmp = TempDir::new("sub-same-src");
    add_submodule(&repo, &tmp);
    commit_all(&repo, "add sub");
    let err = read_submodule_summary(&runner(&repo), Path::new("sub"), "HEAD", false)
        .expect_err("must fail");
    assert!(matches!(err, GitError::UnexpectedOutput(_)), "{err:?}");
}

#[test]
fn ac7_the_path_is_literal_not_a_pattern() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("sub-glob");
    let tmp = TempDir::new("sub-glob-src");
    let (dir, _) = add_submodule(&repo, &tmp);
    commit_all(&repo, "add sub");
    commit_in(&dir, "y\n");
    // `s?b` names no entry; as a pattern it would match `sub`.
    let err = read_submodule_summary(&runner(&repo), Path::new("s?b"), "HEAD", false)
        .expect_err("must fail");
    assert!(matches!(err, GitError::UnexpectedOutput(_)), "{err:?}");
}

#[test]
fn ac7_ignore_settings_do_not_hide_the_change_or_the_dirty_marker() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("sub-ignore");
    let tmp = TempDir::new("sub-ignore-src");
    let (dir, first) = add_submodule(&repo, &tmp);
    commit_all(&repo, "add sub");
    repo.git(&["config", "diff.ignoreSubmodules", "all"]);
    repo.git(&["config", "submodule.sub.ignore", "all"]);
    repo.git(&["config", "-f", ".gitmodules", "submodule.sub.ignore", "all"]);
    fs::write(dir.join("f"), b"edited\n").expect("write");
    let got = summary(&repo, "HEAD", false);
    assert_eq!(got.old.as_deref(), Some(first.as_str()));
    assert_eq!(got.new.as_deref(), Some(first.as_str()));
    assert!(got.dirty);
}

#[test]
fn ac11_a_side_is_read_as_what_its_mode_says() {
    assert_eq!(SideKind::from_mode(0o100644), Some(SideKind::File));
    assert_eq!(SideKind::from_mode(0o100755), Some(SideKind::File));
    assert_eq!(SideKind::from_mode(0o120000), Some(SideKind::Symlink));
    // A submodule has no content to read, and neither has a missing side's mode.
    assert_eq!(SideKind::from_mode(0o160000), None);
    assert_eq!(SideKind::from_mode(0), None);
}
