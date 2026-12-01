//! S057 tests of the real loader restoring a deleted file: `git restore --source=<base>
//! --worktree -- <path>` with the left side of the review as `<base>`, `HEAD`, the `--base`
//! revision or the merge-base commit under `--merge-base` (AC2, AC4, AC8; D041, D063). They run
//! `git` in throwaway repositories (D032). The restore command itself, with CRLF conversion and
//! the executable bit, is S016's.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use mend_core::git::ChangeStatus;
use mend_core::review::ReviewSides;

use super::{GitLoader, Loader};
use crate::app::startup::{SideRequest, relist_fn, reread_review};
use crate::app::test_repo::Repo;

/// The loader of the review under `request`, as `main` builds it.
fn loader(repo: &Repo, request: &SideRequest<'_>) -> GitLoader {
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

fn head_request() -> SideRequest<'static> {
    SideRequest {
        base: None,
        merge_base: false,
        staged: false,
    }
}

/// What the review lists now: status and path of each entry.
fn listed(loader: &mut GitLoader) -> Vec<(ChangeStatus, PathBuf)> {
    loader
        .relist()
        .expect("the review lists again")
        .listing
        .entries
        .into_iter()
        .map(|entry| (entry.status, entry.path))
        .collect()
}

fn deleted(path: &str) -> (ChangeStatus, PathBuf) {
    (ChangeStatus::Deleted, PathBuf::from(path))
}

fn worktree_text(repo: &Repo, rel: &str) -> String {
    fs::read_to_string(repo.root().join(rel)).expect("the file exists again")
}

#[test]
fn ac2_a_deleted_file_comes_back_from_head_and_leaves_the_review() {
    let repo = Repo::new();
    fs::remove_file(repo.root().join("f.txt")).expect("delete f.txt");
    let mut loader = loader(&repo, &head_request());
    assert_eq!(listed(&mut loader), [deleted("f.txt")]);

    loader
        .restore(Path::new("f.txt"))
        .expect("the file is restored");

    assert_eq!(worktree_text(&repo, "f.txt"), "base\n");
    assert!(listed(&mut loader).is_empty(), "nothing differs any more");
    // Only the working tree is written (D006, D041).
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "");
}

#[test]
fn ac2_under_base_the_content_is_the_one_of_that_revision() {
    let repo = Repo::new();
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.write("f.txt", "feature\n");
    repo.git(&["commit", "-q", "-am", "feature"]);
    fs::remove_file(repo.root().join("f.txt")).expect("delete f.txt");
    let request = SideRequest {
        base: Some("main"),
        merge_base: false,
        staged: false,
    };
    let mut loader = loader(&repo, &request);
    assert_eq!(listed(&mut loader), [deleted("f.txt")]);

    loader
        .restore(Path::new("f.txt"))
        .expect("the file is restored");

    // `main`'s content, not `HEAD`'s `feature`.
    assert_eq!(worktree_text(&repo, "f.txt"), "base\n");
    assert!(listed(&mut loader).is_empty(), "the file equals main now");
}

#[test]
fn ac2_under_merge_base_the_content_is_the_one_of_the_merge_base_commit() {
    let repo = Repo::new();
    repo.write("g.txt", "g1\n");
    repo.git(&["add", "g.txt"]);
    repo.git(&["commit", "-q", "-m", "add g"]);
    repo.git(&["branch", "feature"]);
    repo.write("g.txt", "g2\n");
    repo.git(&["commit", "-q", "-am", "main moves on"]);
    repo.git(&["checkout", "-q", "feature"]);
    fs::remove_file(repo.root().join("g.txt")).expect("delete g.txt");
    let request = SideRequest {
        base: Some("main"),
        merge_base: true,
        staged: false,
    };
    let mut loader = loader(&repo, &request);
    assert_eq!(listed(&mut loader), [deleted("g.txt")]);

    loader
        .restore(Path::new("g.txt"))
        .expect("the file is restored");

    // The merge-base commit holds `g1`; `main`'s tip holds `g2`.
    assert_eq!(worktree_text(&repo, "g.txt"), "g1\n");
    assert!(listed(&mut loader).is_empty());
}

#[test]
fn ac2_a_file_in_a_directory_is_restored_by_its_path() {
    let repo = Repo::new();
    fs::create_dir(repo.root().join("sub")).expect("create sub");
    repo.write("sub/x.txt", "x\n");
    repo.git(&["add", "sub/x.txt"]);
    repo.git(&["commit", "-q", "-m", "add sub/x.txt"]);
    fs::remove_dir_all(repo.root().join("sub")).expect("delete sub");
    let mut loader = loader(&repo, &head_request());
    assert_eq!(listed(&mut loader), [deleted("sub/x.txt")]);

    loader
        .restore(Path::new("sub/x.txt"))
        .expect("the file is restored");

    assert_eq!(worktree_text(&repo, "sub/x.txt"), "x\n");
}

/// Restores write access to a directory when dropped, so the repository can be removed.
struct Writable(PathBuf);

impl Drop for Writable {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

#[test]
fn ac8_a_failing_restore_gives_git_s_message_and_leaves_the_file_deleted() {
    let repo = Repo::new();
    fs::create_dir(repo.root().join("sub")).expect("create sub");
    repo.write("sub/x.txt", "x\n");
    repo.git(&["add", "sub/x.txt"]);
    repo.git(&["commit", "-q", "-m", "add sub/x.txt"]);
    fs::remove_file(repo.root().join("sub/x.txt")).expect("delete sub/x.txt");
    let mut loader = loader(&repo, &head_request());
    // A directory without write permission cannot receive the file.
    let sub = repo.root().join("sub");
    let _writable = Writable(sub.clone());
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o555)).expect("chmod sub");
    if fs::write(sub.join("probe"), "").is_ok() {
        // Running as root: the test below covers git's message without permissions.
        eprintln!(
            "SKIPPED ac8_a_failing_restore_gives_git_s_message_and_leaves_the_file_deleted: \
             permissions are not enforced (root?)"
        );
        return;
    }

    let error = loader
        .restore(Path::new("sub/x.txt"))
        .expect_err("git cannot write the file");

    assert!(error.contains("Permission denied"), "{error:?}");
    assert!(!sub.join("x.txt").exists(), "nothing was written");
    assert_eq!(listed(&mut loader), [deleted("sub/x.txt")]);
}

#[test]
fn ac8_git_s_message_comes_back_whoever_runs_the_tests() {
    // Unlike the permission test above, this failure does not depend on who runs the suite: the
    // loader is pointed at a left side git cannot read, so git itself refuses.
    let repo = Repo::new();
    fs::remove_file(repo.root().join("f.txt")).expect("delete f.txt");
    let request = head_request();
    let listing = reread_review(&repo.runner(), &request, false, &[]).expect("a listing");
    let missing = "0".repeat(40);
    let mut loader = GitLoader::for_review(
        listing.entries,
        listing.unmerged,
        repo.runner(),
        ReviewSides {
            root: repo.root().to_path_buf(),
            base: missing.clone(),
            staged: false,
        },
        relist_fn(repo.runner(), &request, false, Vec::new()),
    )
    .expect("the worker starts");

    let error = loader
        .restore(Path::new("f.txt"))
        .expect_err("git cannot read the left side");

    assert!(
        error.contains("unable to read tree"),
        "git's own message: {error:?}"
    );
    assert!(error.contains(&missing), "{error:?}");
    assert!(!repo.root().join("f.txt").exists(), "nothing was written");
    assert_eq!(listed(&mut loader), [deleted("f.txt")]);
}

#[test]
fn ac3_a_file_made_again_since_the_listing_is_not_overwritten() {
    let repo = Repo::new();
    fs::remove_file(repo.root().join("f.txt")).expect("delete f.txt");
    let mut loader = loader(&repo, &head_request());
    // The user writes the file again after the review was listed (D041: nothing on disk is
    // overwritten).
    repo.write("f.txt", "mine\n");

    let error = loader
        .restore(Path::new("f.txt"))
        .expect_err("the file is no longer deleted");

    assert_eq!(error, "only deleted files can be restored");
    assert_eq!(worktree_text(&repo, "f.txt"), "mine\n");
}

#[test]
fn ac5_ac9_under_staged_the_loader_restores_nothing() {
    let repo = Repo::new();
    repo.git(&["rm", "-q", "f.txt"]);
    let request = SideRequest {
        base: None,
        merge_base: false,
        staged: true,
    };
    let mut loader = loader(&repo, &request);

    let error = loader
        .restore(Path::new("f.txt"))
        .expect_err("--staged never writes");

    assert_eq!(error, "not available with --staged");
    assert!(!repo.root().join("f.txt").exists(), "nothing was written");
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "f.txt");
}

#[test]
fn ac6_a_path_the_review_does_not_list_is_not_restored() {
    let repo = Repo::new();
    fs::remove_file(repo.root().join("f.txt")).expect("delete f.txt");
    let mut loader = loader(&repo, &head_request());

    let error = loader
        .restore(Path::new("other.txt"))
        .expect_err("other.txt is not in the review");

    assert_eq!(error, "no such file in this review");
    assert!(!repo.root().join("other.txt").exists());
    assert!(!repo.root().join("f.txt").exists(), "f.txt is left alone");
}

/// A repository where `<dir>/x.txt` is committed, then deleted with its folders.
fn deleted_under(dir: &str) -> Repo {
    let repo = Repo::new();
    fs::create_dir_all(repo.root().join(dir)).expect("create the folders");
    let file = format!("{dir}/x.txt");
    repo.write(&file, "x\n");
    repo.git(&["add", &file]);
    repo.git(&["commit", "-q", "-m", "add x.txt"]);
    let top = dir.split('/').next().expect("a folder");
    fs::remove_dir_all(repo.root().join(top)).expect("delete the folders");
    repo
}

#[test]
fn ac10_a_folder_now_a_file_is_named_and_left_alone() {
    let repo = deleted_under("sub");
    let mut loader = loader(&repo, &head_request());
    assert_eq!(listed(&mut loader), [deleted("sub/x.txt")]);
    // The user makes a file where the folder was, after the listing.
    repo.write("sub", "mine\n");

    let error = loader
        .restore(Path::new("sub/x.txt"))
        .expect_err("sub is not a folder");

    assert_eq!(error, "sub is not a folder");
    assert_eq!(worktree_text(&repo, "sub"), "mine\n", "sub is untouched");
    assert_eq!(listed(&mut loader), [deleted("sub/x.txt")]);
}

#[test]
fn ac10_a_symlink_to_a_folder_is_not_followed() {
    let repo = deleted_under("sub");
    let mut loader = loader(&repo, &head_request());
    let elsewhere = repo.root().join("elsewhere");
    fs::create_dir(&elsewhere).expect("create elsewhere");
    std::os::unix::fs::symlink("elsewhere", repo.root().join("sub")).expect("link sub");

    let error = loader
        .restore(Path::new("sub/x.txt"))
        .expect_err("sub is a symlink, not a folder");

    assert_eq!(error, "sub is not a folder");
    let link = fs::symlink_metadata(repo.root().join("sub")).expect("sub is still there");
    assert!(link.file_type().is_symlink(), "sub is still the link");
    assert!(
        !elsewhere.join("x.txt").exists(),
        "nothing written through it"
    );
    assert_eq!(listed(&mut loader), [deleted("sub/x.txt")]);
}

#[test]
fn ac10_the_first_part_that_is_not_a_folder_is_named_from_the_root() {
    let repo = deleted_under("a/b/c");
    let mut loader = loader(&repo, &head_request());
    fs::create_dir(repo.root().join("a")).expect("create a");
    repo.write("a/b", "mine\n");

    let error = loader
        .restore(Path::new("a/b/c/x.txt"))
        .expect_err("a/b is not a folder");

    assert_eq!(error, "a/b is not a folder");
    assert_eq!(worktree_text(&repo, "a/b"), "mine\n", "a/b is untouched");
    assert_eq!(listed(&mut loader), [deleted("a/b/c/x.txt")]);
}
