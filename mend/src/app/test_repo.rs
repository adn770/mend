//! A throwaway git repository for the unit tests that run `git`, with a fixed configuration and
//! identity (AGENTS.md section 8, D032). Every such test of this crate's unit tests uses it, so
//! that one lock keeps them from changing the process environment under each other.

use std::fs;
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

/// A throwaway repository with one commit on `main` holding `f.txt`; holds the environment lock
/// and restores the environment when dropped.
pub(crate) struct Repo {
    root: PathBuf,
    saved: Vec<(&'static str, Option<std::ffi::OsString>)>,
    _lock: MutexGuard<'static, ()>,
}

impl Repo {
    pub(crate) fn new() -> Repo {
        let lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut saved = Vec::new();
        for (key, value) in FIXED {
            saved.push((key, std::env::var_os(key)));
            // SAFETY: every test using a repository holds ENV_LOCK for its whole run.
            unsafe { std::env::set_var(key, value) };
        }
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let tmp = std::env::temp_dir().join(format!("mend-git-{}-{n}", std::process::id()));
        fs::create_dir_all(&tmp).expect("create temp dir");
        let root = tmp.canonicalize().expect("canonicalize").join("repo");
        fs::create_dir_all(&root).expect("create repo dir");
        let repo = Repo {
            root,
            saved,
            _lock: lock,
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
        for (key, value) in self.saved.drain(..).rev() {
            // SAFETY: the lock is still held, it is released after this body.
            unsafe {
                match value {
                    Some(value) => std::env::set_var(key, value),
                    None => std::env::remove_var(key),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
