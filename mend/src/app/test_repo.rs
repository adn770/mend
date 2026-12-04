//! A throwaway git repository for the unit tests that run `git`, with a fixed configuration and
//! identity (AGENTS.md section 8, D032). Every such test of this crate's unit tests uses it, so
//! that one lock keeps them from changing the process environment under each other. The lock is
//! taken once per thread: a test may hold several repositories at once (S092).

use std::cell::RefCell;
use std::fs;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use mend_core::git::GitRunner;

static ENV_LOCK: Mutex<()> = Mutex::new(());
static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// The environment variables git reads, fixed while a repository is used.
const FIXED: [(&str, &str); 9] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Test Author"),
    ("GIT_AUTHOR_EMAIL", "author@example.com"),
    ("GIT_COMMITTER_NAME", "Test Committer"),
    ("GIT_COMMITTER_EMAIL", "committer@example.com"),
    ("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z"),
    ("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z"),
    ("LC_ALL", "C"),
];

/// What a thread holding repositories holds: the environment lock, the environment it replaced
/// and how many of its repositories are alive.
struct Held {
    count: usize,
    saved: Vec<(&'static str, Option<std::ffi::OsString>)>,
    _lock: MutexGuard<'static, ()>,
}

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

/// One repository's share of its thread's hold on the environment: made on the thread, it stays
/// there, and dropping it releases the share also when making the repository panicked.
struct Share(PhantomData<MutexGuard<'static, ()>>);

impl Share {
    fn new() -> Share {
        hold();
        Share(PhantomData)
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        release();
    }
}

/// Counts one more repository on this thread; the first takes the environment lock and fixes
/// the environment.
fn hold() {
    HELD.with_borrow_mut(|held| match held {
        Some(held) => held.count += 1,
        None => {
            let lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let mut saved = Vec::new();
            for (key, value) in FIXED {
                saved.push((key, std::env::var_os(key)));
                // SAFETY: every test using a repository holds ENV_LOCK while one lives.
                unsafe { std::env::set_var(key, value) };
            }
            *held = Some(Held {
                count: 1,
                saved,
                _lock: lock,
            });
        }
    });
}

/// Counts one repository less on this thread; the last restores the environment and then
/// releases the lock.
fn release() {
    HELD.with_borrow_mut(|slot| {
        let Some(held) = slot else { return };
        held.count -= 1;
        if held.count > 0 {
            return;
        }
        for (key, value) in held.saved.drain(..).rev() {
            // SAFETY: the lock is still held, it is released below.
            unsafe {
                match value {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
        *slot = None;
    });
}

/// A throwaway repository with one commit on `main` holding `f.txt`. While any repository of
/// its thread lives, the thread holds the environment lock and the environment is fixed; the
/// last one dropped restores it. It stays on the thread that made it.
pub(crate) struct Repo {
    root: PathBuf,
    _share: Share,
}

impl Repo {
    pub(crate) fn new() -> Repo {
        let share = Share::new();
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let tmp = std::env::temp_dir().join(format!("mend-git-{}-{n}", std::process::id()));
        fs::create_dir_all(&tmp).expect("create temp dir");
        let root = tmp.canonicalize().expect("canonicalize").join("repo");
        fs::create_dir_all(&root).expect("create repo dir");
        let repo = Repo {
            root,
            _share: share,
        };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.write("f.txt", "base\n");
        repo.git(&["add", "f.txt"]);
        repo.git(&["commit", "-q", "-m", "initial"]);
        repo
    }

    /// The working tree's root.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn write(&self, rel: &str, text: &str) {
        fs::write(self.root.join(rel), text).expect("write file");
    }

    pub(crate) fn run(&self, args: &[&str]) -> Output {
        Command::new("git")
            .current_dir(&self.root)
            .args(args)
            .output()
            .expect("spawn git")
    }

    /// Runs git, asserting success; gives its standard output.
    pub(crate) fn git(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout)
            .expect("UTF-8")
            .trim()
            .to_string()
    }

    pub(crate) fn runner(&self) -> GitRunner {
        GitRunner::new(&self.root)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        if let Some(tmp) = self.root.parent() {
            let _ = fs::remove_dir_all(tmp);
        }
        // The share drops after this body, restoring the environment if this was the last.
    }
}

#[cfg(test)]
mod tests;
