//! S056 tests of the real loader on unmerged files: the versions it reads from the object ids of
//! S015 with the labels of the operation in progress, what it makes of a version or labels git
//! fails to read, and what `--staged` and `--base` make of an unmerged file (AC2, AC3, AC11,
//! AC17; D042, D063). They run `git` in throwaway repositories (D032).
//!
//! Every conflict below has `ours` on the current side, `theirs` on the other and `base` in the
//! common ancestor, each text one line ended by a newline, unless a test says otherwise. The
//! expected labels were checked against git 2.56: `REBASE_HEAD`, `CHERRY_PICK_HEAD` and
//! `REVERT_HEAD` are shown with the output of `git rev-parse --short`, and a merge's `MERGE_HEAD`
//! with the branch name `topic`.

use std::path::Path;
use std::time::{Duration, Instant};

use mend_core::git::{ConflictLabels, ConflictSide, GitError};
use mend_core::review::ReviewSides;

use super::{ConflictVersions, GitLoader, Loader, Placeholder, versions_from};
use crate::app::startup::{SideRequest, relist_fn, reread_review};
use crate::app::test_repo::Repo;
use crate::ui::summary::Summary;

/// How long a test waits for the worker before it fails; it only keeps a regression from hanging
/// the suite.
const WORKER_DEADLINE: Duration = Duration::from_secs(30);

/// A repository whose `main` holds `f.txt` `base`, with the branch `topic` changing it to
/// `theirs` and `main` changing it to `ours`; `main` is checked out.
fn diverged(repo: &Repo) {
    repo.git(&["checkout", "-q", "-b", "topic"]);
    repo.write("f.txt", "theirs\n");
    repo.git(&["commit", "-q", "-am", "theirs"]);
    repo.git(&["checkout", "-q", "main"]);
    repo.write("f.txt", "ours\n");
    repo.git(&["commit", "-q", "-am", "ours"]);
}

/// The loader of the review of `request`, told of the unmerged files as `main` builds it.
fn loader_of(repo: &Repo, request: &SideRequest<'_>) -> GitLoader {
    let listing = reread_review(&repo.runner(), request, false, &[]).expect("a listing");
    GitLoader::for_review(
        listing.entries,
        listing.unmerged,
        repo.runner(),
        ReviewSides {
            root: repo.root().to_path_buf(),
            base: listing.base.id,
            staged: request.staged,
        },
        relist_fn(repo.runner(), request, false, Vec::new()),
    )
    .expect("the worker starts")
}

const HEAD: SideRequest<'static> = SideRequest {
    base: None,
    merge_base: false,
    staged: false,
};

fn labels(ours: &str, theirs: &str) -> ConflictLabels {
    ConflictLabels {
        ours: ours.to_string(),
        theirs: theirs.to_string(),
        ancestor: "ancestor".to_string(),
    }
}

/// Reads the file at `path` and waits for its text, which an unmerged file also gives.
fn wait_for_text(loader: &mut GitLoader, path: &str) {
    loader.start(Path::new(path));
    let deadline = Instant::now() + WORKER_DEADLINE;
    while Instant::now() < deadline {
        if !loader.finished().is_empty() {
            return;
        }
        assert!(loader.unshown().is_empty(), "{path} arrived without text");
        std::thread::yield_now();
    }
    panic!("{path} did not arrive within {WORKER_DEADLINE:?}");
}

#[test]
fn ac2_the_loader_reads_ours_theirs_and_the_ancestor_of_a_merge_conflict() {
    let repo = Repo::new();
    diverged(&repo);
    repo.run(&["merge", "topic"]);
    let mut loader = loader_of(&repo, &HEAD);
    wait_for_text(&mut loader, "f.txt");
    assert_eq!(
        loader.conflict_versions(Path::new("f.txt")),
        Some(ConflictVersions {
            ours: Some("ours\n".to_string()),
            theirs: Some("theirs\n".to_string()),
            ancestor: Some("base\n".to_string()),
            unreadable: Vec::new(),
            labels: labels("ours (HEAD)", "theirs (MERGE_HEAD topic)"),
        })
    );
}

#[test]
fn ac2_a_file_that_is_not_unmerged_has_no_versions() {
    let repo = Repo::new();
    diverged(&repo);
    repo.run(&["merge", "topic"]);
    repo.write("g.txt", "plain\n");
    repo.git(&["add", "g.txt"]);
    let mut loader = loader_of(&repo, &HEAD);
    wait_for_text(&mut loader, "g.txt");
    assert_eq!(loader.conflict_versions(Path::new("g.txt")), None);
}

#[test]
fn ac2_an_add_add_conflict_has_no_ancestor() {
    let repo = Repo::new();
    repo.git(&["checkout", "-q", "-b", "topic"]);
    repo.write("n.txt", "B\n");
    repo.git(&["add", "n.txt"]);
    repo.git(&["commit", "-q", "-m", "theirs"]);
    repo.git(&["checkout", "-q", "main"]);
    repo.write("n.txt", "A\n");
    repo.git(&["add", "n.txt"]);
    repo.git(&["commit", "-q", "-m", "ours"]);
    repo.run(&["merge", "topic"]);
    let mut loader = loader_of(&repo, &HEAD);
    wait_for_text(&mut loader, "n.txt");
    let versions = loader
        .conflict_versions(Path::new("n.txt"))
        .expect("an unmerged file has versions");
    assert_eq!(versions.ours.as_deref(), Some("A\n"));
    assert_eq!(versions.theirs.as_deref(), Some("B\n"));
    assert_eq!(versions.ancestor, None);
}

#[test]
fn ac3_a_rebase_names_upstream_and_your_commit() {
    let repo = Repo::new();
    diverged(&repo);
    repo.git(&["checkout", "-q", "topic"]);
    repo.run(&["rebase", "main"]);
    let short = repo.git(&["rev-parse", "--short", "REBASE_HEAD"]);
    let mut loader = loader_of(&repo, &HEAD);
    wait_for_text(&mut loader, "f.txt");
    let versions = loader
        .conflict_versions(Path::new("f.txt"))
        .expect("an unmerged file has versions");
    assert_eq!(
        versions.labels,
        labels(
            "ours: upstream (HEAD)",
            &format!("theirs: your commit (REBASE_HEAD {short})")
        )
    );
    // In a rebase, ours is the upstream and theirs is the user's commit.
    assert_eq!(versions.ours.as_deref(), Some("ours\n"));
    assert_eq!(versions.theirs.as_deref(), Some("theirs\n"));
}

#[test]
fn ac3_a_cherry_pick_names_the_picked_commit() {
    let repo = Repo::new();
    diverged(&repo);
    repo.run(&["cherry-pick", "topic"]);
    let short = repo.git(&["rev-parse", "--short", "CHERRY_PICK_HEAD"]);
    let mut loader = loader_of(&repo, &HEAD);
    wait_for_text(&mut loader, "f.txt");
    let versions = loader
        .conflict_versions(Path::new("f.txt"))
        .expect("an unmerged file has versions");
    assert_eq!(
        versions.labels,
        labels(
            "ours (HEAD)",
            &format!("theirs: picked (CHERRY_PICK_HEAD {short})")
        )
    );
}

#[test]
fn ac3_a_revert_names_the_reverted_commit() {
    let repo = Repo::new();
    repo.write("f.txt", "one\n");
    repo.git(&["commit", "-q", "-am", "one"]);
    repo.write("f.txt", "two\n");
    repo.git(&["commit", "-q", "-am", "two"]);
    repo.run(&["revert", "--no-edit", "HEAD~1"]);
    let short = repo.git(&["rev-parse", "--short", "REVERT_HEAD"]);
    let mut loader = loader_of(&repo, &HEAD);
    wait_for_text(&mut loader, "f.txt");
    let versions = loader
        .conflict_versions(Path::new("f.txt"))
        .expect("an unmerged file has versions");
    assert_eq!(
        versions.labels,
        labels(
            "ours (HEAD)",
            &format!("theirs: reverted (REVERT_HEAD {short})")
        )
    );
}

#[test]
fn ac11_under_base_an_unmerged_file_still_offers_its_three_versions() {
    let repo = Repo::new();
    diverged(&repo);
    repo.run(&["merge", "topic"]);
    let request = SideRequest {
        base: Some("topic"),
        merge_base: false,
        staged: false,
    };
    let mut loader = loader_of(&repo, &request);
    wait_for_text(&mut loader, "f.txt");
    let versions = loader
        .conflict_versions(Path::new("f.txt"))
        .expect("an unmerged file has versions under --base");
    assert_eq!(versions.ours.as_deref(), Some("ours\n"));
    assert_eq!(versions.theirs.as_deref(), Some("theirs\n"));
    assert_eq!(versions.ancestor.as_deref(), Some("base\n"));
}

#[test]
fn ac11_under_staged_an_unmerged_file_shows_only_the_summary() {
    let repo = Repo::new();
    diverged(&repo);
    repo.run(&["merge", "topic"]);
    let request = SideRequest {
        base: None,
        merge_base: false,
        staged: true,
    };
    let mut loader = loader_of(&repo, &request);
    loader.start(Path::new("f.txt"));
    let deadline = Instant::now() + WORKER_DEADLINE;
    let unshown = loop {
        assert!(Instant::now() < deadline, "no summary within the deadline");
        assert!(loader.finished().is_empty(), "an unmerged file has no text");
        if let Some(unshown) = loader.unshown().pop() {
            break unshown;
        }
        std::thread::yield_now();
    };
    assert_eq!(unshown.placeholder, Placeholder::Summary(Summary::Unmerged));
    assert_eq!(loader.conflict_versions(Path::new("f.txt")), None);
}

// ---- AC17: a version git fails to read does not fail the file ----

/// Removes the object `id` from the repository, so that git fails to read it.
fn remove_object(repo: &Repo, id: &str) {
    let (dir, file) = id.split_at(2);
    let path = repo.root().join(".git/objects").join(dir).join(file);
    std::fs::remove_file(&path).expect("the object is loose");
}

#[test]
fn ac17_a_version_git_fails_to_read_does_not_fail_the_file() {
    let repo = Repo::new();
    diverged(&repo);
    repo.run(&["merge", "topic"]);
    // Theirs, from `topic`; ours is also HEAD's, which listing the review reads.
    let id = repo.git(&["rev-parse", ":3:f.txt"]);
    let id = id.trim();
    remove_object(&repo, id);
    // What git says when it reads the version, as mend reads it.
    let said = repo.run(&["cat-file", "--filters", "--path=f.txt", id]);
    assert!(!said.status.success(), "the object is gone");
    let message = String::from_utf8_lossy(&said.stderr).trim_end().to_string();
    let mut loader = loader_of(&repo, &HEAD);
    wait_for_text(&mut loader, "f.txt");
    let versions = loader
        .conflict_versions(Path::new("f.txt"))
        .expect("an unmerged file has versions");
    assert_eq!(versions.theirs, None);
    assert_eq!(versions.unreadable, vec![(ConflictSide::Theirs, message)]);
    assert_eq!(versions.ours.as_deref(), Some("ours\n"));
    assert_eq!(versions.ancestor.as_deref(), Some("base\n"));
    assert_eq!(
        versions.labels,
        labels("ours (HEAD)", "theirs (MERGE_HEAD topic)")
    );
}

#[test]
fn ac17_labels_git_fails_to_read_are_the_plain_side_names() {
    let versions = versions_from(
        &[ConflictSide::Ours, ConflictSide::Theirs],
        |side| Ok(format!("{side:?}\n")),
        || Err(GitError::TimedOut),
    );
    assert_eq!(
        versions,
        ConflictVersions {
            ours: Some("Ours\n".to_string()),
            theirs: Some("Theirs\n".to_string()),
            ancestor: None,
            unreadable: Vec::new(),
            labels: ConflictLabels {
                ours: "ours".to_string(),
                theirs: "theirs".to_string(),
                ancestor: "ancestor".to_string(),
            },
        }
    );
}

#[test]
fn ac17_each_version_git_fails_to_read_keeps_its_message() {
    let versions = versions_from(
        &[
            ConflictSide::Ours,
            ConflictSide::Theirs,
            ConflictSide::Ancestor,
        ],
        |side| match side {
            ConflictSide::Theirs => Ok("theirs\n".to_string()),
            ConflictSide::Ours => Err(GitError::TimedOut),
            ConflictSide::Ancestor => Err(GitError::GitNotFound),
        },
        || Ok(labels("ours (HEAD)", "theirs")),
    );
    assert_eq!(versions.ours, None);
    assert_eq!(versions.theirs.as_deref(), Some("theirs\n"));
    assert_eq!(versions.ancestor, None);
    assert_eq!(
        versions.unreadable,
        vec![
            (ConflictSide::Ours, "git timed out".to_string()),
            (ConflictSide::Ancestor, "git not found".to_string()),
        ]
    );
    assert_eq!(versions.labels, labels("ours (HEAD)", "theirs"));
}
