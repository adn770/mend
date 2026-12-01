//! S053 tests of the real loader across a refresh: after `relist` the worker reads against the
//! review git lists now, so a moved `--base` gives the left text of its new commit and a file that
//! started differing can be read (AC1, AC7, AC10; D018, D047, D058). They run `git` in throwaway
//! repositories (D032).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mend_core::git::ChangeStatus;
use mend_core::review::ReviewSides;

use super::{GitLoader, Loaded, Loader};
use crate::app::startup::{SideRequest, relist_fn, reread_review};
use crate::app::test_repo::Repo;

/// How long a test waits for the worker before it fails; it only keeps a regression from hanging
/// the suite.
const WORKER_DEADLINE: Duration = Duration::from_secs(30);

/// Starts reading `path` and waits for its text, asking again rather than sleeping.
fn read(loader: &mut GitLoader, path: &str) -> Loaded {
    loader.start(Path::new(path));
    let deadline = Instant::now() + WORKER_DEADLINE;
    while Instant::now() < deadline {
        let unshown = loader.unshown();
        assert!(
            unshown.is_empty(),
            "{path} arrived without text: {unshown:?}"
        );
        if let Some(loaded) = loader.finished().pop() {
            return loaded;
        }
        std::thread::yield_now();
    }
    panic!("{path} did not arrive within {WORKER_DEADLINE:?}");
}

/// A repository whose `main` has two commits: the first with `f.txt` `one` and `g.txt` `old g`,
/// the second, checked out, with `f.txt` `two` and `g.txt` `g`; the branch `topic` points at the
/// second, and the working tree changes `f.txt` to `work`. Gives the first commit's id.
fn two_commits(repo: &Repo) -> String {
    repo.write("f.txt", "one\n");
    repo.write("g.txt", "old g\n");
    repo.git(&["add", "f.txt", "g.txt"]);
    repo.git(&["commit", "-q", "-m", "first"]);
    let first = repo.git(&["rev-parse", "HEAD"]);
    repo.write("f.txt", "two\n");
    repo.write("g.txt", "g\n");
    repo.git(&["commit", "-q", "-am", "second"]);
    repo.git(&["branch", "topic"]);
    repo.write("f.txt", "work\n");
    first
}

/// The loader of the review of `--base topic` against the working tree, as `main` builds it.
fn topic_loader(repo: &Repo) -> GitLoader {
    let request = SideRequest {
        base: Some("topic"),
        merge_base: false,
        staged: false,
    };
    let listing = reread_review(&repo.runner(), &request, false, &[]).expect("a listing");
    GitLoader::for_review(
        listing.entries,
        listing.unmerged,
        repo.runner(),
        ReviewSides {
            root: repo.root().to_path_buf(),
            base: listing.base.id,
            staged: false,
        },
        relist_fn(repo.runner(), &request, false, Vec::new()),
    )
    .expect("the worker starts")
}

#[test]
fn ac10_after_the_base_moved_the_worker_reads_the_left_side_of_its_new_commit() {
    let repo = Repo::new();
    let first = two_commits(&repo);
    let mut loader = topic_loader(&repo);
    assert_eq!(read(&mut loader, "f.txt").left, "two\n");

    repo.git(&["branch", "-f", "topic", &first]);
    let refreshed = loader.relist().expect("the review lists again");
    assert!(refreshed.base_moved);
    assert_eq!(refreshed.listing.base.id, first);
    let loaded = read(&mut loader, "f.txt");
    assert_eq!(loaded.left, "one\n", "the left side of the moved base");
    assert_eq!(loaded.right, "work\n");
}

#[test]
fn ac1_after_a_refresh_the_worker_reads_a_file_that_started_differing() {
    let repo = Repo::new();
    let first = two_commits(&repo);
    let mut loader = topic_loader(&repo);
    repo.git(&["branch", "-f", "topic", &first]);
    let refreshed = loader.relist().expect("the review lists again");
    let listed: Vec<(ChangeStatus, PathBuf)> = refreshed
        .listing
        .entries
        .iter()
        .map(|e| (e.status, e.path.clone()))
        .collect();
    assert_eq!(
        listed,
        [
            (ChangeStatus::Modified, PathBuf::from("f.txt")),
            (ChangeStatus::Modified, PathBuf::from("g.txt")),
        ]
    );
    let loaded = read(&mut loader, "g.txt");
    assert_eq!(
        (loaded.left.as_str(), loaded.right.as_str()),
        ("old g\n", "g\n")
    );
}

#[test]
fn ac10_a_refresh_with_the_base_in_place_does_not_report_it_moved() {
    let repo = Repo::new();
    two_commits(&repo);
    let mut loader = topic_loader(&repo);
    let refreshed = loader.relist().expect("the review lists again");
    assert!(!refreshed.base_moved);
    assert_eq!(read(&mut loader, "f.txt").left, "two\n");
}

#[test]
fn ac1_a_refresh_that_git_cannot_list_gives_git_s_message() {
    let repo = Repo::new();
    two_commits(&repo);
    let mut loader = topic_loader(&repo);
    repo.git(&["branch", "-D", "topic"]);
    let error = loader.relist().expect_err("topic no longer resolves");
    assert!(error.contains("topic"), "{error:?}");
    assert_eq!(
        read(&mut loader, "f.txt").left,
        "two\n",
        "the old list stays"
    );
}
