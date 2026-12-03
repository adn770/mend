//! S086 AC6: a walk read on a worker thread is stopped from another, so that mend never leaves
//! git running after it exits, even while git computes without sending anything (D076).

#[allow(dead_code)]
mod common;

use std::time::{Duration, Instant};

use common::{FakeGit, TempDir, TestEnv, process_exists};
use mend_core::git::{CommitWalk, GitError, GitRunner};

#[test]
fn ac6_stopping_a_walk_ends_the_page_being_read_and_its_git() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    // git starts and sends nothing for 60 seconds, far beyond the timeout of 30.
    fake.make_slow();
    let dir = TempDir::new("stopcwd");
    let runner = GitRunner::new(dir.path()).with_timeout(Duration::from_secs(30));
    let mut walk = CommitWalk::new(None, &[]);
    let stopper = walk.stopper();
    let reader = std::thread::spawn(move || walk.next_page(&runner));
    let pid = fake.wait_for_pid("pid", Duration::from_secs(5));
    assert!(process_exists(&pid), "git {pid} is gone before the stop");
    let stopped = Instant::now();
    stopper.stop();
    let page = reader.join().expect("the reader ends");
    assert!(
        stopped.elapsed() < Duration::from_secs(5),
        "the page took {:?} to end",
        stopped.elapsed()
    );
    assert!(matches!(page, Err(GitError::Stopped)), "{page:?}");
    assert!(!process_exists(&pid), "git {pid} still runs after the stop");
}

#[test]
fn ac6_a_stopped_walk_starts_no_git() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    let dir = TempDir::new("stopcwd");
    let mut walk = CommitWalk::new(None, &[]);
    walk.stopper().stop();
    let page = walk.next_page(&GitRunner::new(dir.path()));
    assert!(matches!(page, Err(GitError::Stopped)), "{page:?}");
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
}
