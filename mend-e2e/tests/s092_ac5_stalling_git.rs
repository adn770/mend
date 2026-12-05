//! S092 AC5: the fake git of S091 lives once, in `test-support/stalling-git.sh`: it reads its
//! control folder from `MEND_TEST_STALL_DIR` and the real git from `MEND_TEST_REAL_GIT`; it runs
//! the real git, except for the walk's `git log -z`, which it records in `walks` and which, with
//! the file `stall` in the control folder, writes the first commits (as many as the file says,
//! 501 when it is empty) and then keeps its output open without a word (D072, S091).

mod common;

use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use common::real_git;

const SCRIPT: &str = include_str!("../../test-support/stalling-git.sh");

/// A control folder with the script written out as `git`, and a repository with the commits
/// `c1`, `c2`, `c3` (the last is the newest).
struct Fake {
    dir: PathBuf,
    git: PathBuf,
    real: PathBuf,
    repo: PathBuf,
}

impl Fake {
    fn new(name: &str) -> Fake {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("s092-ac5-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).expect("create bin");
        let git = bin.join("git");
        std::fs::write(&git, SCRIPT).expect("write the script as git");
        std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let real = real_git();
        let repo = dir.join("repo");
        std::fs::create_dir_all(&repo).expect("create repo");
        let fake = Fake {
            dir,
            git,
            real,
            repo,
        };
        fake.real_git(&["init", "-q", "-b", "main"]);
        for n in 1..=3 {
            fake.real_git(&["commit", "-q", "--allow-empty", "-m", &format!("c{n}")]);
        }
        fake
    }

    /// The command for `program` in the repository, with a configuration free of the user's.
    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(&self.repo)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test Author")
            .env("GIT_AUTHOR_EMAIL", "author@example.com")
            .env("GIT_COMMITTER_NAME", "Test Committer")
            .env("GIT_COMMITTER_EMAIL", "committer@example.com")
            .env("LC_ALL", "C");
        command
    }

    fn real_git(&self, args: &[&str]) {
        let status = self
            .command(&self.real)
            .args(args)
            .stdout(Stdio::null())
            .status()
            .expect("spawn the real git");
        assert!(status.success(), "git {args:?}");
    }

    /// The script run as `git` with the two variables set.
    fn fake(&self) -> Command {
        let mut command = self.command(&self.git);
        command
            .env("MEND_TEST_STALL_DIR", &self.dir)
            .env("MEND_TEST_REAL_GIT", &self.real);
        command
    }

    fn mode(&self, name: &str, contents: &str) {
        std::fs::write(self.dir.join(name), contents).expect("write mode");
    }

    fn walks(&self) -> usize {
        std::fs::read_to_string(self.dir.join("walks"))
            .map(|text| text.lines().count())
            .unwrap_or(0)
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_without_a_mode_the_script_runs_the_real_git() {
    let fake = Fake::new("passes");
    let out = fake.fake().args(["--version"]).output().expect("spawn");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("git version"));
    let out = fake
        .fake()
        .args(["log", "--format=%s", "-z"])
        .output()
        .expect("spawn");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"c3\0c2\0c1\0");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_walks_git_log_is_recorded_and_other_commands_are_not() {
    let fake = Fake::new("walks");
    assert_eq!(fake.walks(), 0);
    for _ in 0..2 {
        let out = fake
            .fake()
            .args(["log", "--format=%s", "-z"])
            .output()
            .expect("spawn");
        assert!(out.status.success());
    }
    assert_eq!(fake.walks(), 2, "one line per walk");
    let out = fake
        .fake()
        .args(["log", "--format=%s"])
        .output()
        .expect("spawn");
    assert_eq!(out.stdout, b"c3\nc2\nc1\n");
    assert_eq!(fake.walks(), 2, "a log without -z is not a walk");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_with_the_stall_mode_the_walk_writes_its_commits_and_then_goes_silent() {
    let fake = Fake::new("stall");
    fake.mode("stall", "2");
    let mut child = fake
        .fake()
        .args(["log", "--format=%s", "-z"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    let mut stdout = child.stdout.take().expect("stdout");
    // Read on a helper thread, so that a script that writes nothing fails the test instead of
    // hanging it.
    let (sent, read) = mpsc::channel();
    std::thread::spawn(move || {
        let mut first = [0u8; 6];
        let _ = sent.send(stdout.read_exact(&mut first).map(|()| first));
    });
    let read = read.recv_timeout(Duration::from_secs(10));
    // Silent, not ended: the process is still there with its output open.
    let silent = matches!(child.try_wait(), Ok(None));
    let _ = child.kill();
    let _ = child.wait();
    let first = read
        .expect("the first two commits are written within 10 s")
        .expect("the first two commits are written");
    assert_eq!(&first, b"c3\0c2\0");
    assert!(silent, "the git ended instead of keeping its output open");
    assert_eq!(fake.walks(), 1);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_stall_mode_leaves_other_commands_alone() {
    let fake = Fake::new("stall-other");
    fake.mode("stall", "");
    let out = fake
        .fake()
        .args(["log", "--format=%s"])
        .output()
        .expect("spawn");
    assert_eq!(out.stdout, b"c3\nc2\nc1\n");
}
