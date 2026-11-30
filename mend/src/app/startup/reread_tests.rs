//! S053 tests of what a refresh reads again from git: the changed files, the unmerged files and
//! the left side (AC1, AC9, AC10; D018, D042, D047, D058). They run `git` in throwaway
//! repositories with a fixed configuration and identity (AGENTS.md section 8, D032).

use std::path::{Path, PathBuf};

use mend_core::git::ChangeStatus;

use super::{SideRequest, relist_fn, reread_review};
use crate::app::test_repo::Repo;

const HEAD: SideRequest<'static> = SideRequest {
    base: None,
    merge_base: false,
    staged: false,
};

fn names(entries: &[mend_core::git::ChangedFile]) -> Vec<(ChangeStatus, &Path)> {
    entries
        .iter()
        .map(|e| (e.status, e.path.as_path()))
        .collect()
}

#[test]
fn ac1_a_file_that_starts_differing_is_listed_and_one_that_stops_leaves() {
    let repo = Repo::new();
    let read = |untracked| reread_review(&repo.runner(), &HEAD, untracked, &[]);
    assert!(read(true).expect("a listing").entries.is_empty());

    repo.write("f.txt", "changed\n");
    let listing = read(true).expect("a listing");
    assert_eq!(
        names(&listing.entries),
        [(ChangeStatus::Modified, Path::new("f.txt"))]
    );

    repo.git(&["checkout", "-q", "--", "f.txt"]);
    assert!(read(true).expect("a listing").entries.is_empty());
}

#[test]
fn ac1_untracked_files_are_listed_only_with_untracked() {
    let repo = Repo::new();
    repo.write("new.txt", "new\n");
    let with = reread_review(&repo.runner(), &HEAD, true, &[]).expect("a listing");
    assert_eq!(
        names(&with.entries),
        [(ChangeStatus::Untracked, Path::new("new.txt"))]
    );
    let without = reread_review(&repo.runner(), &HEAD, false, &[]).expect("a listing");
    assert!(without.entries.is_empty(), "{:?}", without.entries);
}

#[test]
fn ac1_the_paths_of_the_command_line_limit_the_listing() {
    let repo = Repo::new();
    repo.write("f.txt", "changed\n");
    repo.write("g.txt", "other\n");
    let only = [PathBuf::from("g.txt")];
    let listing = reread_review(&repo.runner(), &HEAD, true, &only).expect("a listing");
    assert_eq!(
        names(&listing.entries),
        [(ChangeStatus::Untracked, Path::new("g.txt"))]
    );
}

#[test]
fn ac10_a_moved_base_branch_is_resolved_again() {
    let repo = Repo::new();
    let first = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["branch", "topic"]);
    let request = SideRequest {
        base: Some("topic"),
        ..HEAD
    };
    let before = reread_review(&repo.runner(), &request, true, &[]).expect("a listing");
    assert_eq!(before.base.id, first);

    repo.write("f.txt", "second\n");
    repo.git(&["commit", "-q", "-am", "second"]);
    let second = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["branch", "-f", "topic", &second]);
    let after = reread_review(&repo.runner(), &request, true, &[]).expect("a listing");
    assert_eq!(after.base.id, second);
    let short = repo.git(&["rev-parse", "--short", &second]);
    assert_eq!(after.base.title, format!("topic ({short})"));
    assert!(after.entries.is_empty(), "the working tree equals the base");
}

#[test]
fn ac10_the_default_left_side_follows_head() {
    let repo = Repo::new();
    repo.write("f.txt", "second\n");
    repo.git(&["commit", "-q", "-am", "second"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    let listing = reread_review(&repo.runner(), &HEAD, true, &[]).expect("a listing");
    assert_eq!(listing.base.id, head);
    assert_eq!(listing.base.title, "HEAD");
}

#[test]
fn ac9_a_conflicted_file_is_unmerged_until_git_add() {
    let repo = Repo::new();
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("f.txt", "theirs\n");
    repo.git(&["commit", "-q", "-am", "theirs"]);
    repo.git(&["checkout", "-q", "main"]);
    repo.write("f.txt", "ours\n");
    repo.git(&["commit", "-q", "-am", "ours"]);
    let merge = repo.run(&["merge", "other"]);
    assert!(!merge.status.success(), "the merge must conflict");

    let conflicted = reread_review(&repo.runner(), &HEAD, true, &[]).expect("a listing");
    let unmerged: Vec<&Path> = conflicted
        .unmerged
        .iter()
        .map(|u| u.path.as_path())
        .collect();
    assert_eq!(unmerged, [Path::new("f.txt")]);

    repo.write("f.txt", "resolved\n");
    repo.git(&["add", "f.txt"]);
    let resolved = reread_review(&repo.runner(), &HEAD, true, &[]).expect("a listing");
    assert!(resolved.unmerged.is_empty(), "{:?}", resolved.unmerged);
    assert_eq!(
        names(&resolved.entries),
        [(ChangeStatus::Modified, Path::new("f.txt"))]
    );
}

#[test]
fn ac10_a_merge_base_is_resolved_again_from_the_moved_branch() {
    let repo = Repo::new();
    let first = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["branch", "topic"]);
    repo.write("f.txt", "main\n");
    repo.git(&["commit", "-q", "-am", "main"]);
    let main = repo.git(&["rev-parse", "HEAD"]);
    let request = SideRequest {
        base: Some("topic"),
        merge_base: true,
        ..HEAD
    };
    let before = reread_review(&repo.runner(), &request, true, &[]).expect("a listing");
    assert_eq!(before.base.id, first);
    assert_eq!(
        names(&before.entries),
        [(ChangeStatus::Modified, Path::new("f.txt"))]
    );

    // `topic` catches up with `main`: the merge-base is now `main`'s commit.
    repo.git(&["branch", "-f", "topic", &main]);
    let after = reread_review(&repo.runner(), &request, true, &[]).expect("a listing");
    assert_eq!(after.base.id, main);
    assert!(after.entries.is_empty(), "{:?}", after.entries);
}

#[test]
fn ac1_a_staged_review_lists_the_index_again() {
    let repo = Repo::new();
    let staged = SideRequest {
        staged: true,
        ..HEAD
    };
    repo.write("f.txt", "changed\n");
    let unstaged = reread_review(&repo.runner(), &staged, true, &[]).expect("a listing");
    assert!(
        unstaged.entries.is_empty(),
        "a change only in the working tree is not staged: {:?}",
        unstaged.entries
    );
    repo.git(&["add", "f.txt"]);
    let listing = reread_review(&repo.runner(), &staged, true, &[]).expect("a listing");
    assert_eq!(
        names(&listing.entries),
        [(ChangeStatus::Modified, Path::new("f.txt"))]
    );
}

#[test]
fn ac10_the_relist_function_resolves_the_request_afresh_on_every_call() {
    let repo = Repo::new();
    let first = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["branch", "topic"]);
    repo.write("g.txt", "new\n");
    let request = SideRequest {
        base: Some("topic"),
        ..HEAD
    };
    let mut relist = relist_fn(repo.runner(), &request, false, Vec::new());
    let before = relist().expect("a listing");
    assert_eq!(before.base.id, first);
    assert!(before.entries.is_empty(), "untracked files are left out");

    repo.write("f.txt", "second\n");
    repo.git(&["commit", "-q", "-am", "second"]);
    let second = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["branch", "-f", "topic", &second]);
    repo.write("f.txt", "work\n");
    let after = relist().expect("a listing");
    assert_eq!(after.base.id, second);
    assert_eq!(
        names(&after.entries),
        [(ChangeStatus::Modified, Path::new("f.txt"))]
    );
}

#[test]
fn ac1_the_relist_function_keeps_the_paths_and_untracked_of_the_command_line() {
    let repo = Repo::new();
    repo.write("f.txt", "changed\n");
    repo.write("g.txt", "other\n");
    repo.write("h.txt", "more\n");
    let mut relist = relist_fn(repo.runner(), &HEAD, true, vec![PathBuf::from("g.txt")]);
    let listing = relist().expect("a listing");
    assert_eq!(
        names(&listing.entries),
        [(ChangeStatus::Untracked, Path::new("g.txt"))]
    );
}
