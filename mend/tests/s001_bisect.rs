//! S001 acceptance tests for `scripts/bisect-skip-red.sh` (D062, D063).
//!
//! Each test builds a throwaway git repository with one commit and a stub `cargo` earlier on
//! `PATH` that records its arguments, so we can see what the helper ran.

mod common;

use common::{clear_git_repository_env, git_in, repo_root};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A throwaway repository plus a stub `cargo`, removed on drop.
struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    /// Creates the repository with a single commit whose full message is `message`.
    fn new(name: &str, message: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mend-s001-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).expect("create fixture directories");
        let fixture = Fixture { dir };
        fixture.git(&fixture.dir, &["init", "-q", "repo"]);
        fixture.git(
            &fixture.repo(),
            &["commit", "-q", "--allow-empty", "-m", message],
        );
        let stub = "#!/bin/sh\necho \"$@\" >> \"$STUB_LOG\"\nexit \"${STUB_EXIT:-0}\"\n";
        let stub_path = fixture.dir.join("bin/cargo");
        fs::write(&stub_path, stub).expect("write stub cargo");
        make_executable(&stub_path);
        fixture
    }

    /// The repository inside the fixture directory.
    fn repo(&self) -> PathBuf {
        self.dir.join("repo")
    }

    /// Runs `git` in `dir` with the fixed configuration and identity of D032, failing the test
    /// if it does not succeed.
    fn git(&self, dir: &Path, args: &[&str]) {
        let out = git_in(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
            .args(args)
            .output()
            .expect("git starts");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// Runs the helper inside the repository with the given arguments and stub exit status.
    fn run_helper(&self, args: &[&str], stub_exit: i32) -> Output {
        let script = repo_root().join("scripts/bisect-skip-red.sh");
        let path = format!(
            "{}:{}",
            self.dir.join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let mut cmd = Command::new(&script);
        clear_git_repository_env(&mut cmd)
            .args(args)
            .current_dir(self.repo())
            .env("PATH", path)
            .env("STUB_LOG", self.log_path())
            .env("STUB_EXIT", stub_exit.to_string())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap_or_else(|e| panic!("cannot run {}: {e}", script.display()))
    }

    fn log_path(&self) -> PathBuf {
        self.dir.join("cargo.log")
    }

    /// The argument lines the stub `cargo` recorded, empty if it never ran.
    fn cargo_calls(&self) -> Vec<String> {
        fs::read_to_string(self.log_path())
            .map(|s| s.lines().map(str::to_string).collect())
            .unwrap_or_default()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
}

#[test]
fn ac11_helper_is_executable() {
    use std::os::unix::fs::PermissionsExt;
    let script = repo_root().join("scripts/bisect-skip-red.sh");
    let meta = fs::metadata(&script).unwrap_or_else(|e| panic!("{}: {e}", script.display()));
    assert_ne!(
        meta.permissions().mode() & 0o111,
        0,
        "the helper is not executable"
    );
}

#[test]
fn ac11_red_commit_exits_125_without_running_any_command() {
    let fixture = Fixture::new(
        "ac11",
        "test: add tests (S001)\n\nBody.\n\nTDD: red\nCo-Authored-By: X <x@y.z>",
    );
    let out = fixture.run_helper(&[], 0);
    assert_eq!(
        out.status.code(),
        Some(125),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        fixture.cargo_calls().is_empty(),
        "cargo ran: {:?}",
        fixture.cargo_calls()
    );
}

#[test]
fn ac11_red_commit_skips_even_when_a_command_is_given() {
    let fixture = Fixture::new("ac11-args", "test: add tests\n\nTDD: red");
    let out = fixture.run_helper(&["cargo", "test", "-p", "mend-core"], 0);
    assert_eq!(out.status.code(), Some(125));
    assert!(
        fixture.cargo_calls().is_empty(),
        "cargo ran: {:?}",
        fixture.cargo_calls()
    );
}

#[test]
fn ac12_green_commit_runs_cargo_test_workspace_and_returns_its_status() {
    let fixture = Fixture::new("ac12-green", "feat: add things\n\nBody.\n\nTDD: green");
    let ok = fixture.run_helper(&[], 0);
    assert_eq!(
        ok.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_eq!(fixture.cargo_calls(), ["test --workspace"]);
    let failing = fixture.run_helper(&[], 1);
    assert_eq!(failing.status.code(), Some(1));
}

#[test]
fn ac12_commit_without_trailer_runs_cargo_test_workspace_and_returns_its_status() {
    let fixture = Fixture::new("ac12-plain", "docs: tweak readme\n\nNo trailer here.");
    let out = fixture.run_helper(&[], 7);
    assert_eq!(
        out.status.code(),
        Some(7),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        fixture.cargo_calls(),
        ["test --workspace"],
        "no clippy, no fmt"
    );
}

#[test]
fn ac12_trailer_text_outside_the_trailer_block_does_not_skip() {
    let fixture = Fixture::new(
        "ac12-body",
        "fix: mention trailers\n\nWe never write TDD: red here\nby hand in a body line.\n\nTDD: green",
    );
    let out = fixture.run_helper(&[], 0);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(fixture.cargo_calls(), ["test --workspace"]);
}

#[test]
fn ac13_given_arguments_replace_the_default_command() {
    let fixture = Fixture::new("ac13", "feat: add things\n\nTDD: green");
    let out = fixture.run_helper(&["cargo", "test", "-p", "mend-core", "sync"], 3);
    assert_eq!(
        out.status.code(),
        Some(3),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(fixture.cargo_calls(), ["test -p mend-core sync"]);
}
