//! S059 tests of what a `--no-index` review holds at start: two directories without a differing
//! file, or two files with equal contents, are an empty review that ends with `mend: no changes`
//! (AC10, AC13; D048, D051, D063); the recovery store is named from the right side's absolute path
//! (AC16; D044), and recovered copies keep an empty review open (AC18).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use mend_core::review::{NoIndexReview, load_no_index};

use mend_core::review::RecoveryStore;

use super::{no_index_review_state, no_index_store};
use crate::cli::{ReviewState, StartUp, check_startup};

/// A throwaway directory, removed on drop.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("mend-s059-state-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).expect("create the temporary directory");
        Dir(path.canonicalize().expect("canonicalize the directory"))
    }

    fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let full = self.0.join(rel);
        fs::create_dir_all(full.parent().expect("a parent")).expect("create the parent");
        fs::write(&full, bytes).expect("write the fixture");
        full
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn review(left: &Path, right: &Path, temp: &Path) -> NoIndexReview {
    load_no_index(left, right, temp).expect("both sources load")
}

const EMPTY: ReviewState = ReviewState::Empty {
    untracked: 0,
    recovery_copies: false,
};

#[test]
fn ac13_two_identical_files_are_an_empty_review() {
    let dir = Dir::new();
    let old = dir.write("old.txt", b"same\ntext\n");
    let new = dir.write("new.txt", b"same\ntext\n");
    let elsewhere = dir.0.join("elsewhere");
    assert_eq!(
        no_index_review_state(&review(&old, &new, &elsewhere), false),
        EMPTY
    );
}

#[test]
fn ac13_two_files_that_differ_are_a_review_with_files() {
    let dir = Dir::new();
    let old = dir.write("old.txt", b"same\ntext\n");
    let new = dir.write("new.txt", b"same\nother\n");
    let elsewhere = dir.0.join("elsewhere");
    assert_eq!(
        no_index_review_state(&review(&old, &new, &elsewhere), false),
        ReviewState::Files
    );
}

#[test]
fn ac13_two_empty_files_are_an_empty_review() {
    let dir = Dir::new();
    let old = dir.write("old.txt", b"");
    let new = dir.write("new.txt", b"");
    let elsewhere = dir.0.join("elsewhere");
    assert_eq!(
        no_index_review_state(&review(&old, &new, &elsewhere), false),
        EMPTY
    );
}

#[test]
fn ac13_an_added_file_is_a_review_with_files() {
    let dir = Dir::new();
    let new = dir.write("new.txt", b"hello\n");
    let elsewhere = dir.0.join("elsewhere");
    assert_eq!(
        no_index_review_state(&review(Path::new("/dev/null"), &new, &elsewhere), false),
        ReviewState::Files
    );
}

#[test]
fn ac10_two_directories_without_a_differing_file_are_an_empty_review() {
    let dir = Dir::new();
    dir.write("left/a.txt", b"a\n");
    dir.write("right/a.txt", b"a\n");
    dir.write("left/sub/b.txt", b"b\n");
    dir.write("right/sub/b.txt", b"b\n");
    let elsewhere = dir.0.join("elsewhere");
    let review = review(&dir.0.join("left"), &dir.0.join("right"), &elsewhere);
    assert_eq!(no_index_review_state(&review, false), EMPTY);
}

#[test]
fn ac10_two_empty_directories_are_an_empty_review() {
    let dir = Dir::new();
    fs::create_dir_all(dir.0.join("left")).expect("create left");
    fs::create_dir_all(dir.0.join("right")).expect("create right");
    let elsewhere = dir.0.join("elsewhere");
    let review = review(&dir.0.join("left"), &dir.0.join("right"), &elsewhere);
    assert_eq!(no_index_review_state(&review, false), EMPTY);
}

#[test]
fn ac10_two_directories_with_a_differing_file_are_a_review_with_files() {
    let dir = Dir::new();
    dir.write("left/a.txt", b"a\n");
    dir.write("right/a.txt", b"changed\n");
    let elsewhere = dir.0.join("elsewhere");
    let review = review(&dir.0.join("left"), &dir.0.join("right"), &elsewhere);
    assert_eq!(no_index_review_state(&review, false), ReviewState::Files);
}

// ---- AC16: the recovery store is named from the right side's absolute path ----

#[test]
fn ac16_the_store_is_named_from_an_absolute_right_path() {
    let root = Path::new("/state/mend/recovery");
    let store = no_index_store(root, Path::new("/somewhere/else"), Path::new("/work/right"));
    let expected = RecoveryStore::for_no_index(root, Path::new("/work/right"));
    assert_eq!(store.dir(), expected.dir());
}

#[test]
fn ac16_a_relative_right_path_is_taken_from_the_current_directory() {
    let root = Path::new("/state/mend/recovery");
    let store = no_index_store(root, Path::new("/work"), Path::new("right"));
    let expected = RecoveryStore::for_no_index(root, Path::new("/work/right"));
    assert_eq!(store.dir(), expected.dir());
}

#[test]
fn ac16_the_same_right_path_names_the_same_store_and_another_one_another() {
    let root = Path::new("/state/mend/recovery");
    let cwd = Path::new("/work");
    let first = no_index_store(root, cwd, Path::new("right"));
    let again = no_index_store(root, cwd, Path::new("/work/right"));
    let other = no_index_store(root, cwd, Path::new("other/right"));
    assert_eq!(first.dir(), again.dir());
    assert_ne!(first.dir(), other.dir());
    assert!(first.dir().starts_with(root));
}

// ---- AC18: recovered copies keep a review open even when nothing differs ----

#[test]
fn ac18_two_identical_files_with_copies_are_an_empty_review_that_goes_on() {
    let dir = Dir::new();
    let temp = dir.write("tmp/.keep", b"");
    let old = dir.write("old.txt", b"same\n");
    let new = dir.write("new.txt", b"same\n");
    let review = review(&old, &new, temp.parent().expect("a parent"));
    let state = no_index_review_state(&review, true);
    assert_eq!(
        state,
        ReviewState::Empty {
            untracked: 0,
            recovery_copies: true
        }
    );
    let startup = StartUp {
        options: Ok(()),
        config: Ok(()),
        review: Ok(state),
        stdin_is_terminal: true,
        stdout_is_terminal: true,
    };
    assert_eq!(check_startup(startup), None, "the run goes on");
}

#[test]
fn ac18_two_directories_without_differences_but_with_copies_go_on() {
    let dir = Dir::new();
    let temp = dir.write("tmp/.keep", b"");
    dir.write("left/a.txt", b"same\n");
    dir.write("right/a.txt", b"same\n");
    let review = review(
        &dir.0.join("left"),
        &dir.0.join("right"),
        temp.parent().expect("a parent"),
    );
    assert_eq!(
        no_index_review_state(&review, true),
        ReviewState::Empty {
            untracked: 0,
            recovery_copies: true
        }
    );
}

#[test]
fn ac18_without_copies_an_empty_review_still_ends_with_no_changes() {
    let dir = Dir::new();
    let temp = dir.write("tmp/.keep", b"");
    let old = dir.write("old.txt", b"same\n");
    let new = dir.write("new.txt", b"same\n");
    let review = review(&old, &new, temp.parent().expect("a parent"));
    assert_eq!(no_index_review_state(&review, false), EMPTY);
}

#[test]
fn ac18_a_review_with_files_is_one_whether_or_not_there_are_copies() {
    let dir = Dir::new();
    let temp = dir.write("tmp/.keep", b"");
    let old = dir.write("old.txt", b"old\n");
    let new = dir.write("new.txt", b"new\n");
    let review = review(&old, &new, temp.parent().expect("a parent"));
    assert_eq!(no_index_review_state(&review, true), ReviewState::Files);
}
