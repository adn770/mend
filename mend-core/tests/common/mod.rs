//! Shared helpers for tests that run `git` (AGENTS.md section 8, D032): a lock that serialises
//! tests touching the process environment, throwaway directories and repositories, and a fake
//! `git` script.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

static ENV_LOCK: Mutex<()> = Mutex::new(());
static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Holds the environment lock, sets the fixed git configuration and identity, and restores every
/// variable it touched when dropped.
pub struct TestEnv {
    saved: Vec<(String, Option<std::ffi::OsString>)>,
    saved_cwd: Option<PathBuf>,
    _lock: MutexGuard<'static, ()>,
}

impl TestEnv {
    pub fn new() -> Self {
        let lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut env = TestEnv {
            saved: Vec::new(),
            saved_cwd: None,
            _lock: lock,
        };
        for (k, v) in [
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
            ("GIT_AUTHOR_NAME", "Test Author"),
            ("GIT_AUTHOR_EMAIL", "author@example.com"),
            ("GIT_COMMITTER_NAME", "Test Committer"),
            ("GIT_COMMITTER_EMAIL", "committer@example.com"),
            ("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z"),
            ("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z"),
            ("LC_ALL", "C"),
        ] {
            env.set(k, v);
        }
        for k in [
            "LANG",
            "LC_MESSAGES",
            "GIT_TERMINAL_PROMPT",
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_CEILING_DIRECTORIES",
        ] {
            env.remove(k);
        }
        env
    }

    fn remember(&mut self, key: &str) {
        if !self.saved.iter().any(|(k, _)| k == key) {
            self.saved.push((key.to_string(), std::env::var_os(key)));
        }
    }

    pub fn set(&mut self, key: &str, value: impl AsRef<std::ffi::OsStr>) {
        self.remember(key);
        // SAFETY: every test that touches the environment holds ENV_LOCK for its whole run.
        unsafe { std::env::set_var(key, value) };
    }

    pub fn remove(&mut self, key: &str) {
        self.remember(key);
        // SAFETY: as in `set`.
        unsafe { std::env::remove_var(key) };
    }

    /// Changes the process's current directory until this value is dropped.
    pub fn set_current_dir(&mut self, dir: &Path) {
        if self.saved_cwd.is_none() {
            self.saved_cwd = Some(std::env::current_dir().expect("current dir"));
        }
        std::env::set_current_dir(dir).expect("set current dir");
    }
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        if let Some(cwd) = self.saved_cwd.take() {
            let _ = std::env::set_current_dir(cwd);
        }
        for (k, v) in self.saved.drain(..).rev() {
            // SAFETY: the lock is still held, it is released after this body.
            unsafe {
                match v {
                    Some(v) => std::env::set_var(&k, v),
                    None => std::env::remove_var(&k),
                }
            }
        }
    }
}

/// A unique temporary directory, removed on drop. The path is canonical.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("mend-test-{}-{n}-{label}", std::process::id()));
        fs::create_dir_all(&path).expect("create temp dir");
        let path = path.canonicalize().expect("canonicalize temp dir");
        TempDir { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// A throwaway repository with one commit on `main`, in `<tmp>/repo`.
pub struct TestRepo {
    _tmp: TempDir,
    pub root: PathBuf,
}

impl TestRepo {
    /// Creates the repository; `TestEnv` must be alive so the fixed identity applies.
    pub fn new(label: &str) -> Self {
        let tmp = TempDir::new(label);
        let root = tmp.path().join("repo");
        fs::create_dir_all(&root).expect("create repo dir");
        let repo = TestRepo { _tmp: tmp, root };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.write("README", b"hello\n");
        repo.git(&["add", "README"]);
        repo.git(&["commit", "-q", "-m", "initial"]);
        repo
    }

    pub fn write(&self, rel: &str, bytes: &[u8]) {
        let p = self.root.join(rel);
        fs::create_dir_all(p.parent().expect("parent")).expect("create parent");
        fs::write(p, bytes).expect("write file");
    }

    /// Runs git in the repository root and asserts success.
    pub fn git(&self, args: &[&str]) -> Vec<u8> {
        git_in(&self.root, args)
    }

    /// Stages every change, new files included, and commits it.
    // s011 includes this module without allowing dead code and does not use it.
    #[allow(dead_code)]
    pub fn commit_all(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    /// A runner working in the repository root.
    #[allow(dead_code)]
    pub fn runner(&self) -> mend_core::git::GitRunner {
        mend_core::git::GitRunner::new(&self.root)
    }
}

/// Runs plain `git` in `dir` (no runner), asserting success; returns standard output.
pub fn git_in(dir: &Path, args: &[&str]) -> Vec<u8> {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("spawn git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

/// A fake `git` first (and only) on `PATH`. It records its arguments in `args` and its
/// environment in `env` inside the fake directory, then behaves as its mode says:
///
/// - none: prints `fake-output` and exits 0;
/// - `slow`: records its pid in `pid` and sleeps for a minute;
/// - `grandchild`: starts a background `sleep` whose pid goes to `gpid`, then acts as `slow`;
/// - `closed`: closes its standard output and error, then acts as `slow`;
/// - `linger`: starts a background `sleep` that keeps the output pipes open, prints
///   `fake-output` and exits 0;
/// - `fail`: writes the file `stderr` to standard error and exits with the code in `fail`;
///   when `LC_ALL` is `C` and the file `stderr-c` exists, it writes that file instead;
/// - `stdin`: copies its standard input to the file `stdin`, prints `fake-output` and exits 0.
///
/// Every call also appends a line `LC_ALL=<value or unset>|<arguments>` to `calls`, and writes
/// the directory it runs in to `cwd`.
pub struct FakeGit {
    _tmp: TempDir,
    pub dir: PathBuf,
}

const MODES: [&str; 6] = ["slow", "grandchild", "closed", "linger", "fail", "stdin"];

impl FakeGit {
    pub fn install(env: &mut TestEnv) -> Self {
        let tmp = TempDir::new("fakegit");
        let dir = tmp.path().to_path_buf();
        let bin = dir.join("bin");
        fs::create_dir_all(&bin).expect("create bin");
        // Pid files are written under a temporary name and renamed, so a reader never sees a
        // partly written one.
        let script = r#"#!/bin/sh
d="$MEND_FAKE_DIR"
printf '%s\n' "$@" > "$d/args"
/usr/bin/env > "$d/env"
/bin/pwd -P > "$d/cwd"
printf 'LC_ALL=%s|%s\n' "${LC_ALL-unset}" "$*" >> "$d/calls"
if [ -e "$d/fail" ]; then
  if [ "${LC_ALL-}" = C ] && [ -e "$d/stderr-c" ]; then /bin/cat "$d/stderr-c" >&2
  else /bin/cat "$d/stderr" >&2; fi
  exit "$(/bin/cat "$d/fail")"
fi
if [ -e "$d/stdin" ]; then /bin/cat > "$d/stdin-read"; printf 'fake-output'; exit 0; fi
if [ -e "$d/linger" ]; then
  /bin/sleep 60 &
  echo $! > "$d/gpid.tmp"; /bin/mv "$d/gpid.tmp" "$d/gpid"
  printf 'fake-output'
  exit 0
fi
if [ -e "$d/grandchild" ]; then
  /bin/sleep 60 &
  echo $! > "$d/gpid.tmp"; /bin/mv "$d/gpid.tmp" "$d/gpid"
fi
if [ -e "$d/closed" ]; then exec >&- 2>&-; fi
if [ -e "$d/slow" ] || [ -e "$d/grandchild" ] || [ -e "$d/closed" ]; then
  echo $$ > "$d/pid.tmp"; /bin/mv "$d/pid.tmp" "$d/pid"
  exec /bin/sleep 60
fi
printf 'fake-output'
"#;
        let git = bin.join("git");
        fs::write(&git, script).expect("write fake git");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).expect("chmod");
        }
        env.set("MEND_FAKE_DIR", &dir);
        env.set("PATH", &bin);
        FakeGit { _tmp: tmp, dir }
    }

    /// Switches to `mode` (one of the modes listed on the type).
    pub fn set_mode(&self, mode: &str) {
        self.make_fast();
        fs::write(self.dir.join(mode), b"").expect("write mode marker");
    }

    pub fn make_slow(&self) {
        self.set_mode("slow");
    }

    /// Back to printing `fake-output`.
    pub fn make_fast(&self) {
        for mode in MODES {
            let _ = fs::remove_file(self.dir.join(mode));
        }
    }

    /// Makes the fake write `stderr` to standard error and exit with `code`.
    pub fn fail_with(&self, code: i32, stderr: &[u8]) {
        self.make_fast();
        fs::write(self.dir.join("stderr"), stderr).expect("write fake stderr");
        fs::write(self.dir.join("fail"), code.to_string()).expect("write fail marker");
    }

    /// Makes the fake fail with `code`, writing `stderr` to standard error, or `stderr_c` when
    /// it runs with `LC_ALL=C`.
    pub fn fail_by_locale(&self, code: i32, stderr: &[u8], stderr_c: &[u8]) {
        self.fail_with(code, stderr);
        fs::write(self.dir.join("stderr-c"), stderr_c).expect("write fake C stderr");
    }

    /// Every call made so far, oldest first, as `LC_ALL=<value or unset>|<arguments>`.
    pub fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// What the fake read from its standard input in `stdin` mode.
    pub fn stdin_read(&self) -> Vec<u8> {
        fs::read(self.dir.join("stdin-read")).expect("fake git read no stdin")
    }

    /// The arguments the fake was last called with.
    pub fn args(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("args"))
            .expect("fake git was not run")
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The directory the fake last ran in, with symbolic links resolved.
    // s011 includes this module without allowing dead code and does not use it.
    #[allow(dead_code)]
    pub fn cwd(&self) -> PathBuf {
        PathBuf::from(
            fs::read_to_string(self.dir.join("cwd"))
                .expect("fake git was not run")
                .trim_end_matches('\n'),
        )
    }

    /// The value of environment variable `key` as the fake saw it, if set.
    pub fn env_var(&self, key: &str) -> Option<String> {
        let text = fs::read_to_string(self.dir.join("env")).expect("fake git was not run");
        let prefix = format!("{key}=");
        text.lines()
            .find_map(|l| l.strip_prefix(&prefix).map(str::to_string))
    }

    /// The pid the fake recorded in `name` (`pid` or `gpid`), waiting up to `within` for it.
    pub fn wait_for_pid(&self, name: &str, within: Duration) -> String {
        let path = self.dir.join(name);
        let deadline = Instant::now() + within;
        loop {
            if let Ok(text) = fs::read_to_string(&path) {
                return text.trim().to_string();
            }
            assert!(Instant::now() < deadline, "fake git wrote no {name} file");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Whether a process with this pid still exists.
pub fn process_exists(pid: &str) -> bool {
    Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("kill -0 {pid} 2>/dev/null"))
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
