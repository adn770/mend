//! S092 AC3 tests: a second `Repo` on a thread that already holds one works instead of hanging;
//! the environment lock is taken once per thread and the environment is restored when the
//! thread's last `Repo` is dropped; a `Repo` on another thread waits for the first thread's to
//! be gone (D032).
//!
//! Each test body runs on a helper thread under [`within`], so that the hang AC3 describes shows
//! as a failure of the test instead of stopping the run. The restore check takes [`ENV_LOCK`]
//! itself, which only works once the last `Repo` of the thread has released it.

use std::sync::mpsc;
use std::time::Duration;

use super::{ENV_LOCK, FIXED, Repo};

/// How long a body may take before the test calls it hung: well above the time its first `Repo`
/// may queue for the lock behind the other git unit tests of a loaded run.
const HUNG: Duration = Duration::from_secs(60);

/// How long a thread that must be waiting is watched for.
const WAITING: Duration = Duration::from_millis(300);

/// Runs `body` on its own thread, and fails the test when it has not ended after [`HUNG`] (a
/// deadlock) or when it panicked.
fn within<F: FnOnce() + Send + 'static>(body: F) {
    let (done, ended) = mpsc::channel::<()>();
    let handle = std::thread::spawn(move || {
        // Dropped when the body ends, by return or by panic.
        let _done = done;
        body();
    });
    if let Err(mpsc::RecvTimeoutError::Timeout) = ended.recv_timeout(HUNG) {
        panic!("the body did not end within {HUNG:?}: a second Repo on one thread hangs");
    }
    if let Err(panic) = handle.join() {
        std::panic::resume_unwind(panic);
    }
}

/// The values of the variables a `Repo` fixes, read now.
fn environment() -> Vec<Option<std::ffi::OsString>> {
    FIXED.iter().map(|(key, _)| std::env::var_os(key)).collect()
}

/// The environment of a process with no `Repo` alive, read under the lock.
fn baseline() -> Vec<Option<std::ffi::OsString>> {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    environment()
}

/// Checks that the environment is what `before` says, once the lock is free: taking it here
/// shows that the thread's last `Repo` released it, and keeps another test from fixing the
/// environment again before it is read.
fn restored(before: &[Option<std::ffi::OsString>]) {
    let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(environment(), before, "restored after both are dropped");
}

fn assert_fixed(what: &str) {
    for (key, value) in FIXED {
        assert_eq!(
            std::env::var(key).as_deref(),
            Ok(value),
            "{key} is fixed {what}"
        );
    }
}

#[test]
fn ac3_two_repos_alive_at_once_on_one_thread_are_each_usable_with_git() {
    within(|| {
        let first = Repo::new();
        let second = Repo::new();
        assert_ne!(first.root(), second.root());
        first.write("only-first.txt", "1\n");
        second.write("only-second.txt", "2\n");
        first.git(&["add", "only-first.txt"]);
        second.git(&["add", "only-second.txt"]);
        first.git(&["commit", "-q", "-m", "first"]);
        second.git(&["commit", "-q", "-m", "second"]);
        assert_eq!(first.git(&["log", "-1", "--format=%s"]), "first");
        assert_eq!(second.git(&["log", "-1", "--format=%s"]), "second");
        assert_eq!(first.git(&["ls-files"]), "f.txt\nonly-first.txt");
        assert_eq!(second.git(&["ls-files"]), "f.txt\nonly-second.txt");
    });
}

#[test]
fn ac3_the_environment_is_fixed_while_either_repo_lives_and_restored_after_both_first_first() {
    within(|| {
        let before = baseline();
        let first = Repo::new();
        let second = Repo::new();
        assert_fixed("with two repositories");
        drop(first);
        assert_fixed("while the second lives");
        second.git(&["status"]);
        drop(second);
        restored(&before);
    });
}

#[test]
fn ac3_the_environment_is_fixed_while_either_repo_lives_and_restored_after_both_second_first() {
    within(|| {
        let before = baseline();
        let first = Repo::new();
        let second = Repo::new();
        drop(second);
        assert_fixed("while the first lives");
        first.git(&["status"]);
        drop(first);
        restored(&before);
    });
}

#[test]
fn ac3_a_repo_on_another_thread_waits_until_the_first_threads_repos_are_gone() {
    within(|| {
        let first = Repo::new();
        let second = Repo::new();
        let (got, gets) = mpsc::channel();
        let other = std::thread::spawn(move || {
            let repo = Repo::new();
            got.send(()).expect("report the repository");
            drop(repo);
        });
        assert!(gets.recv_timeout(WAITING).is_err(), "waits for two repos");
        drop(first);
        assert!(gets.recv_timeout(WAITING).is_err(), "waits for the last");
        drop(second);
        gets.recv_timeout(HUNG)
            .expect("the other thread gets its repository after the last is dropped");
        other.join().expect("the other thread ends");
    });
}
