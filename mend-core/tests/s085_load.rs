//! S085 AC5: a commit's file loads as a review's entry does, its left side the blob of the first
//! parent and its right side the blob of the commit, never the working tree (D021, D052, D076).
//! Every case runs against a throwaway repository.

#[allow(dead_code)]
mod common;

use std::path::Path;

use common::{TestEnv, TestRepo};
use mend_core::git::{CommitFile, CommitWalk, list_commit_files};
use mend_core::review::{EntryContent, EntryKind, LoadError, load_commit_entry};

/// The file `path` of the commit at `HEAD` of `repo`.
fn head_file(repo: &TestRepo, path: &str) -> CommitFile {
    let runner = repo.runner();
    let page = CommitWalk::new(Some("HEAD"), &[])
        .next_page(&runner)
        .expect("the walk");
    let commit = page.commits.first().expect("a commit");
    list_commit_files(&runner, commit, &[])
        .expect("the commit's files")
        .files
        .into_iter()
        .find(|file| file.file.path == Path::new(path))
        .unwrap_or_else(|| panic!("{path} is listed"))
}

fn load(repo: &TestRepo, path: &str) -> Result<EntryContent, LoadError> {
    let file = head_file(repo, path);
    load_commit_entry(&repo.runner(), &file.file, file.new_id.as_deref())
}

/// The two texts of a text comparison.
fn texts(content: EntryContent) -> (String, String) {
    match content {
        EntryContent::Text { left, right, .. } => (left.text, right.text),
        other => panic!("expected a text comparison, got {other:?}"),
    }
}

#[test]
fn ac5_a_modified_file_compares_the_first_parent_with_the_commit_not_the_working_tree() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("commit-modified");
    repo.write("README", b"hello\ncommitted\n");
    repo.commit_all("change the readme");
    repo.write("README", b"working tree\n");
    let (left, right) = texts(load(&repo, "README").expect("loads"));
    assert_eq!(left, "hello\n");
    assert_eq!(right, "hello\ncommitted\n");
}

#[test]
fn ac5_a_renamed_file_reads_its_old_path_in_the_parent() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("commit-renamed");
    repo.write("old.txt", b"one\ntwo\nthree\nfour\nfive\n");
    repo.commit_all("add old");
    repo.git(&["mv", "old.txt", "new.txt"]);
    repo.write("new.txt", b"one\ntwo\nthree\nfour\nfive\nsix\n");
    repo.commit_all("rename old to new");
    let (left, right) = texts(load(&repo, "new.txt").expect("loads"));
    assert_eq!(left, "one\ntwo\nthree\nfour\nfive\n");
    assert_eq!(right, "one\ntwo\nthree\nfour\nfive\nsix\n");
}

#[test]
fn ac5_an_added_file_has_an_empty_left_side_and_a_deleted_one_an_empty_right_side() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("commit-added-deleted");
    repo.git(&["rm", "-q", "README"]);
    repo.write("added.txt", b"new\n");
    repo.commit_all("replace the readme");
    let (left, right) = texts(load(&repo, "added.txt").expect("loads"));
    assert_eq!((left.as_str(), right.as_str()), ("", "new\n"));
    let (left, right) = texts(load(&repo, "README").expect("loads"));
    assert_eq!((left.as_str(), right.as_str()), ("hello\n", ""));
}

#[test]
fn ac5_a_root_commits_file_has_an_empty_left_side() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("commit-root");
    let (left, right) = texts(load(&repo, "README").expect("loads"));
    assert_eq!((left.as_str(), right.as_str()), ("", "hello\n"));
}

#[test]
fn ac5_a_binary_file_is_summarised_with_both_sizes() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("commit-binary");
    repo.write("data.bin", b"\x00\x01\x02");
    repo.commit_all("add data");
    repo.write("data.bin", b"\x00\x01\x02\x03\x04");
    repo.commit_all("grow data");
    match load(&repo, "data.bin").expect("loads") {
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
