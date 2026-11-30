//! S046: loading an entry's two sides when its file is first shown, so that `mend .` shows a
//! review (AC10; D021, D034, D038, D052, D064). Every case runs against a throwaway repository.

#[allow(dead_code)]
mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use common::{TestEnv, TestRepo};
use mend_core::git::{ChangedFile, GitError, list_changes, resolve_base};
use mend_core::review::{
    EntryContent, EntryKind, LoadError, ReadOnlyReason, ReviewSides, load_entry,
};

/// The sides of a review of `repo` against `HEAD`.
fn sides(repo: &TestRepo, staged: bool) -> ReviewSides {
    let base = resolve_base(&repo.runner(), None, false).expect("HEAD resolves");
    ReviewSides {
        root: repo.root.clone(),
        base: base.id,
        staged,
    }
}

/// The listed entry of `path`.
fn entry(repo: &TestRepo, sides: &ReviewSides, path: &str) -> ChangedFile {
    let list = list_changes(&repo.runner(), &sides.base, sides.staged, &[]).expect("listing");
    list.entries
        .into_iter()
        .find(|e| e.path == Path::new(path))
        .unwrap_or_else(|| panic!("{path} is listed"))
}

fn load(repo: &TestRepo, staged: bool, path: &str) -> Result<EntryContent, LoadError> {
    let sides = sides(repo, staged);
    let change = entry(repo, &sides, path);
    load_entry(&repo.runner(), &sides, &change)
}

/// The two texts of a text comparison.
fn texts(content: EntryContent) -> (String, String) {
    match content {
        EntryContent::Text { left, right, .. } => (left.text, right.text),
        other => panic!("expected a text comparison, got {other:?}"),
    }
}

#[test]
fn ac10_a_modified_file_loads_head_on_the_left_and_the_working_tree_on_the_right() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-modified");
    repo.write("README", b"hello\nworld\n");
    let (left, right) = texts(load(&repo, false, "README").expect("loads"));
    assert_eq!(left, "hello\n");
    assert_eq!(right, "hello\nworld\n");
}

#[test]
fn ac10_a_working_tree_side_is_decoded() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-crlf");
    repo.write("README", b"hello\r\nthere\r\n");
    let content = load(&repo, false, "README").expect("loads");
    let EntryContent::Text { right, .. } = content else {
        panic!("expected a text comparison");
    };
    assert_eq!(right.text, "hello\nthere\n");
}

#[test]
fn ac10_under_staged_the_right_side_is_the_index() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-staged");
    repo.write("README", b"staged\n");
    repo.git(&["add", "README"]);
    repo.write("README", b"working tree\n");
    let (left, right) = texts(load(&repo, true, "README").expect("loads"));
    assert_eq!(left, "hello\n");
    assert_eq!(right, "staged\n");
}

#[test]
fn ac10_an_untracked_file_has_an_empty_left_side() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-untracked");
    repo.write("new.txt", b"new\n");
    let (left, right) = texts(load(&repo, false, "new.txt").expect("loads"));
    assert_eq!(left, "");
    assert_eq!(right, "new\n");
}

#[test]
fn ac10_a_staged_added_file_has_an_empty_left_side() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-added");
    repo.write("new.txt", b"new\n");
    repo.git(&["add", "new.txt"]);
    let (left, right) = texts(load(&repo, false, "new.txt").expect("loads"));
    assert_eq!(left, "");
    assert_eq!(right, "new\n");
}

#[test]
fn ac10_a_deleted_file_has_an_empty_right_side() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-deleted");
    fs::remove_file(repo.root.join("README")).expect("remove");
    let (left, right) = texts(load(&repo, false, "README").expect("loads"));
    assert_eq!(left, "hello\n");
    assert_eq!(right, "");
}

#[test]
fn ac10_a_renamed_file_reads_its_left_side_from_the_old_path() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-renamed");
    repo.git(&["mv", "README", "README.md"]);
    let (left, right) = texts(load(&repo, true, "README.md").expect("loads"));
    assert_eq!(left, "hello\n");
    assert_eq!(right, "hello\n");
}

#[test]
fn ac10_a_file_that_is_not_utf8_keeps_its_read_only_reason() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-latin1");
    repo.write("README", b"caf\xe9\n");
    let content = load(&repo, false, "README").expect("loads");
    let EntryContent::Text { right, .. } = content else {
        panic!("expected a text comparison");
    };
    assert_eq!(right.read_only, Some(ReadOnlyReason::NotUtf8));
}

#[test]
fn ac10_a_binary_file_is_a_summary_with_its_sizes() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-binary");
    repo.write("data.bin", b"\0\x01\x02");
    repo.commit_all("binary");
    repo.write("data.bin", b"\0\x01\x02\x03\x04");
    match load(&repo, false, "data.bin").expect("loads") {
        EntryContent::Summary(entry) => assert_eq!(
            entry.kind,
            EntryKind::BinarySummary {
                old_size: Some(3),
                new_size: Some(5),
            }
        ),
        other => panic!("expected a binary summary, got {other:?}"),
    }
}

#[test]
fn ac10_a_symlink_shows_its_targets() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-link");
    symlink("README", repo.root.join("link")).expect("symlink");
    repo.commit_all("link");
    fs::remove_file(repo.root.join("link")).expect("remove");
    symlink("missing", repo.root.join("link")).expect("symlink");
    match load(&repo, false, "link").expect("loads") {
        EntryContent::Text { left, right, entry } => {
            assert_eq!(left.text, "README");
            assert_eq!(right.text, "missing");
            assert_eq!(entry.kind, EntryKind::Symlink { read_only: true });
        }
        other => panic!("expected a symlink comparison, got {other:?}"),
    }
}

#[test]
fn ac10_a_long_line_turns_highlighting_off() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-long");
    repo.write("README", "x".repeat(10_001).as_bytes());
    match load(&repo, false, "README").expect("loads") {
        EntryContent::Text { entry, .. } => assert_eq!(
            entry.kind,
            EntryKind::Text {
                no_highlighting: true
            }
        ),
        other => panic!("expected a text comparison, got {other:?}"),
    }
}

#[test]
fn ac10_a_git_failure_is_an_error() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-gone");
    repo.write("README", b"changed\n");
    let sides = sides(&repo, false);
    let mut change = entry(&repo, &sides, "README");
    // An object the repository does not have.
    change.old_id = Some("1".repeat(40));
    let error = load_entry(&repo.runner(), &sides, &change).expect_err("fails");
    assert!(
        matches!(error, LoadError::Git(GitError::Failed { .. })),
        "{error:?}"
    );
}

#[test]
fn ac10_a_working_tree_side_that_is_not_a_regular_file_is_an_error_not_a_wait() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("load-fifo");
    repo.write("README", b"changed\n");
    let sides = sides(&repo, false);
    let change = entry(&repo, &sides, "README");
    // The listed file becomes a named pipe before it is shown: reading it would wait for a
    // writer forever and stall every later file of the loader (D034).
    fs::remove_file(repo.root.join("README")).expect("remove");
    let made = std::process::Command::new("mkfifo")
        .arg(repo.root.join("README"))
        .status()
        .expect("mkfifo starts");
    assert!(made.success(), "mkfifo failed");

    let (done, result) = std::sync::mpsc::channel();
    let runner = repo.runner();
    std::thread::spawn(move || {
        let _ = done.send(load_entry(&runner, &sides, &change).map(|_| ()));
    });
    // Far beyond any load; it only keeps a regression from hanging the suite.
    let outcome = result
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("loading returns instead of waiting on the pipe");
    let error = outcome.expect_err("a named pipe is not shown as text");
    assert!(matches!(error, LoadError::Io(_)), "{error:?}");
    assert!(
        error.to_string().contains("README"),
        "the error names the file: {error}"
    );
}
