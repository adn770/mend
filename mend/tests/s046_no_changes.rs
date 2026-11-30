//! S046 AC15 (D051, D063): the `mend` binary run in a repository without changes prints
//! `mend: no changes` on standard error, nothing on standard output, and exits with 0.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A throwaway directory under the system's temporary directory, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!("mend-s046-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create the temporary directory");
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `command` with no user configuration, a fixed identity and the C locale (D032).
fn isolated(mut command: Command, home: &Path) -> Command {
    command
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Test Author")
        .env("GIT_AUTHOR_EMAIL", "author@example.com")
        .env("GIT_COMMITTER_NAME", "Test Committer")
        .env("GIT_COMMITTER_EMAIL", "committer@example.com")
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .env("LC_ALL", "C");
    command
}

/// Runs `git args` in `repo`, failing the test if it does not succeed.
fn git(repo: &Path, home: &Path, args: &[&str]) {
    let mut command = isolated(Command::new("git"), home);
    let out = command
        .args(args)
        .current_dir(repo)
        .output()
        .expect("git starts");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Runs the `mend` binary with no arguments in `repo`.
fn mend(repo: &Path, home: &Path) -> Output {
    let mut command = isolated(Command::new(env!("CARGO_BIN_EXE_mend")), home);
    command
        .current_dir(repo)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("mend starts")
}

#[test]
fn ac15_no_changes_goes_to_standard_error_with_exit_code_0() {
    let temp = TempDir::new("no-changes");
    let repo = temp.0.join("repo");
    std::fs::create_dir_all(&repo).expect("create the repository directory");
    git(&repo, &temp.0, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("README"), "hello\n").expect("write README");
    git(&repo, &temp.0, &["add", "README"]);
    git(&repo, &temp.0, &["commit", "-q", "-m", "initial"]);

    let out = mend(&repo, &temp.0);

    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "",
        "nothing on stdout"
    );
    assert_eq!(String::from_utf8_lossy(&out.stderr), "mend: no changes\n");
    assert_eq!(out.status.code(), Some(0));
}
