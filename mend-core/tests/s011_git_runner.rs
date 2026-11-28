//! S011: the git runner and repository discovery (D034, D022, D051, D063).

mod common;

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

use common::{FakeGit, TempDir, TestEnv, TestRepo, git_in, process_exists};
use mend_core::git::{GitError, GitRunner, discover_repository};

const NO_WORKING_TREE: &str = "no working tree (bare repository or inside .git)";

/// Gives `README` an older modification time than the index recorded, so a command that
/// refreshes the index would rewrite it.
fn make_index_stale(repo: &TestRepo) {
    let file = fs::File::options()
        .write(true)
        .open(repo.root.join("README"))
        .expect("open README");
    file.set_modified(SystemTime::now() - Duration::from_secs(3600))
        .expect("set mtime");
}

fn index_inode(repo: &TestRepo) -> u64 {
    fs::metadata(repo.root.join(".git/index"))
        .expect("index")
        .ino()
}

/// Runs `args` on another thread, so a test can watch the command while it runs and give up
/// on a call that never returns.
fn run_in_background(
    runner: GitRunner,
    args: &'static [&'static str],
) -> mpsc::Receiver<Result<Vec<u8>, GitError>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(runner.run(args));
    });
    rx
}

// AC1: fixed global options, no index lock taken or removed.

#[test]
fn ac1_runs_with_no_optional_locks_and_no_pager() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    let runner = GitRunner::new(fake.dir.clone());
    runner.run(["status", "--short"]).expect("fake git runs");
    assert_eq!(
        fake.args(),
        ["--no-optional-locks", "--no-pager", "status", "--short"]
    );
}

#[test]
fn ac1_status_succeeds_while_another_process_holds_the_index_lock() {
    let env = TestEnv::new();
    let repo = TestRepo::new("ac1-lock");
    make_index_stale(&repo);
    let lock = repo.root.join(".git/index.lock");
    fs::write(&lock, b"held by someone else").expect("create lock");
    let out = GitRunner::new(repo.root.clone()).run(["status"]);
    assert!(out.is_ok(), "status failed: {out:?}");
    assert_eq!(
        fs::read(&lock).expect("lock still exists"),
        b"held by someone else"
    );
    drop(env);
}

#[test]
fn ac1_status_never_takes_the_index_lock_to_refresh_a_stale_index() {
    let env = TestEnv::new();
    // Control: plain git refreshes a stale index by writing `index.lock` and renaming it over
    // the index, which gives the index a new inode.
    let control = TestRepo::new("ac1-control");
    make_index_stale(&control);
    let before = index_inode(&control);
    control.git(&["status"]);
    assert_ne!(
        index_inode(&control),
        before,
        "the scenario must make git refresh"
    );

    let repo = TestRepo::new("ac1-refresh");
    make_index_stale(&repo);
    let before = index_inode(&repo);
    GitRunner::new(repo.root.clone())
        .run(["status"])
        .expect("status");
    assert_eq!(
        index_inode(&repo),
        before,
        "the runner's git rewrote the index"
    );
    drop(env);
}

#[test]
fn ac1_status_leaves_no_lock_file_behind() {
    let env = TestEnv::new();
    let repo = TestRepo::new("ac1-nolock");
    GitRunner::new(repo.root.clone())
        .run(["status"])
        .expect("status");
    assert!(!repo.root.join(".git/index.lock").exists());
    drop(env);
}

// AC2: GIT_TERMINAL_PROMPT=0, locale variables untouched.

#[test]
fn ac2_child_has_terminal_prompt_disabled() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    GitRunner::new(fake.dir.clone())
        .run(["status"])
        .expect("run");
    assert_eq!(fake.env_var("GIT_TERMINAL_PROMPT").as_deref(), Some("0"));
}

#[test]
fn ac2_terminal_prompt_is_disabled_even_if_the_caller_enabled_it() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    env.set("GIT_TERMINAL_PROMPT", "1");
    GitRunner::new(fake.dir.clone())
        .run(["status"])
        .expect("run");
    assert_eq!(fake.env_var("GIT_TERMINAL_PROMPT").as_deref(), Some("0"));
}

#[test]
fn ac2_locale_variables_reach_git_as_the_caller_set_them() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    env.set("LANG", "ca_ES.UTF-8");
    env.set("LC_ALL", "fr_FR.UTF-8");
    env.set("LC_MESSAGES", "de_DE.UTF-8");
    GitRunner::new(fake.dir.clone())
        .run(["status"])
        .expect("run");
    assert_eq!(fake.env_var("LANG").as_deref(), Some("ca_ES.UTF-8"));
    assert_eq!(fake.env_var("LC_ALL").as_deref(), Some("fr_FR.UTF-8"));
    assert_eq!(fake.env_var("LC_MESSAGES").as_deref(), Some("de_DE.UTF-8"));
}

#[test]
fn ac2_locale_variables_the_caller_did_not_set_stay_unset() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    env.remove("LC_ALL");
    GitRunner::new(fake.dir.clone())
        .run(["status"])
        .expect("run");
    assert_eq!(fake.env_var("LANG"), None);
    assert_eq!(fake.env_var("LC_ALL"), None);
    assert_eq!(fake.env_var("LC_MESSAGES"), None);
}

// AC3: the rest of the environment and the repository configuration are honoured.

#[test]
fn ac3_caller_environment_is_inherited_unchanged() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    env.set("MEND_TEST_CUSTOM", "some value");
    GitRunner::new(fake.dir.clone())
        .run(["status"])
        .expect("run");
    assert_eq!(
        fake.env_var("MEND_TEST_CUSTOM").as_deref(),
        Some("some value")
    );
    assert_eq!(
        fake.env_var("GIT_CONFIG_GLOBAL").as_deref(),
        Some("/dev/null")
    );
    assert_eq!(fake.env_var("GIT_CONFIG_NOSYSTEM").as_deref(), Some("1"));
    assert_eq!(
        fake.env_var("GIT_AUTHOR_NAME").as_deref(),
        Some("Test Author")
    );
}

fn rename_listing(repo: &TestRepo) -> Vec<u8> {
    GitRunner::new(repo.root.clone())
        .run(["diff", "--no-color", "-z", "--raw", "--cached", "HEAD"])
        .expect("diff")
}

fn repo_with_staged_rename(label: &str) -> TestRepo {
    let repo = TestRepo::new(label);
    repo.git(&["mv", "README", "MOVED"]);
    repo
}

#[test]
fn ac3_repository_config_changes_what_git_does() {
    let env = TestEnv::new();
    let repo = repo_with_staged_rename("ac3-repo");
    repo.git(&["config", "diff.renames", "true"]);
    let with = rename_listing(&repo);
    repo.git(&["config", "diff.renames", "false"]);
    let without = rename_listing(&repo);
    assert!(String::from_utf8_lossy(&with).contains("R100"), "{with:?}");
    assert!(
        !String::from_utf8_lossy(&without).contains("R100"),
        "{without:?}"
    );
    drop(env);
}

#[test]
fn ac3_global_config_from_the_environment_changes_what_git_does() {
    let mut env = TestEnv::new();
    let repo = repo_with_staged_rename("ac3-global");
    let cfg = repo.root.join("../global.cfg");
    fs::write(&cfg, "[diff]\n\trenames = false\n").expect("write config");
    env.set("GIT_CONFIG_GLOBAL", &cfg);
    let listing = rename_listing(&repo);
    assert!(
        !String::from_utf8_lossy(&listing).contains("R100"),
        "{listing:?}"
    );
}

// AC4: raw bytes, nothing decoded or trimmed.

#[test]
fn ac4_stdout_is_returned_as_raw_bytes() {
    let env = TestEnv::new();
    let repo = TestRepo::new("ac4");
    let payload: &[u8] = b" \xff\x00\xfe\r\n\x80 trailing \n\n";
    repo.write("bin.dat", payload);
    repo.git(&["add", "bin.dat"]);
    repo.git(&["commit", "-q", "-m", "binary"]);
    let runner = GitRunner::new(repo.root.clone());
    let blob = runner
        .run(["cat-file", "blob", "HEAD:bin.dat"])
        .expect("cat-file");
    assert_eq!(blob, payload);
    let names = runner.run(["ls-files", "-z"]).expect("ls-files");
    assert_eq!(names, b"README\0bin.dat\0");
    drop(env);
}

// AC5: timeout.

#[test]
fn ac5_a_slow_command_times_out_with_the_exact_message() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    fake.make_slow();
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_millis(300));
    let err = runner.run(["status"]).expect_err("must time out");
    assert!(matches!(err, GitError::TimedOut), "{err:?}");
    assert_eq!(err.to_string(), "git timed out");
}

#[test]
fn ac5_no_child_process_is_left_running_after_a_timeout() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    fake.make_slow();
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_secs(2));
    let result = run_in_background(runner, &["status"]);
    // The pid is read while the command still runs, before the timeout fires.
    let pid = fake.wait_for_pid("pid", Duration::from_secs(2));
    assert!(
        process_exists(&pid),
        "the fake must be running before the timeout"
    );
    let outcome = result
        .recv_timeout(Duration::from_secs(10))
        .expect("call returns");
    assert!(matches!(outcome, Err(GitError::TimedOut)), "{outcome:?}");
    assert!(!process_exists(&pid), "process {pid} still running");
}

#[test]
fn ac5_a_process_started_by_git_is_killed_by_the_timeout_too() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    fake.set_mode("grandchild");
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_secs(2));
    let result = run_in_background(runner, &["status"]);
    let gpid = fake.wait_for_pid("gpid", Duration::from_secs(2));
    assert!(
        process_exists(&gpid),
        "the grandchild must be running before the timeout"
    );
    let outcome = result
        .recv_timeout(Duration::from_secs(10))
        .expect("call returns");
    assert!(matches!(outcome, Err(GitError::TimedOut)), "{outcome:?}");
    assert!(!process_exists(&gpid), "grandchild {gpid} still running");
}

#[test]
fn ac5_a_git_that_closes_its_output_and_keeps_running_still_times_out() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    fake.set_mode("closed");
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_secs(2));
    let started = Instant::now();
    let result = run_in_background(runner, &["status"]);
    // The pid is read while the command still runs, before the timeout fires.
    let pid = fake.wait_for_pid("pid", Duration::from_secs(2));
    let outcome = result
        .recv_timeout(Duration::from_secs(10))
        .expect("the call must return once the timeout passes");
    assert!(matches!(outcome, Err(GitError::TimedOut)), "{outcome:?}");
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(!process_exists(&pid), "process {pid} still running");
}

#[test]
fn ac5_a_process_left_holding_the_output_after_git_succeeds_is_not_a_timeout() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    fake.set_mode("linger");
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_secs(5));
    let outcome = run_in_background(runner, &["status"])
        .recv_timeout(Duration::from_secs(20))
        .expect("call returns");
    assert_eq!(outcome.expect("git succeeded"), b"fake-output");
}

#[test]
fn ac5_an_identical_call_after_a_timeout_runs_from_scratch() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    fake.make_slow();
    let runner = GitRunner::new(fake.dir.clone()).with_timeout(Duration::from_millis(300));
    assert!(matches!(runner.run(["status"]), Err(GitError::TimedOut)));
    fake.make_fast();
    // Generous, so a slow shell start-up cannot turn the second call into a timeout.
    let runner = runner.with_timeout(Duration::from_secs(5));
    assert_eq!(runner.run(["status"]).expect("second call"), b"fake-output");
}

#[test]
fn ac5_the_default_timeout_is_ten_seconds() {
    assert_eq!(mend_core::git::DEFAULT_TIMEOUT, Duration::from_secs(10));
}

// AC6: non-zero exit gives a typed error with status and stderr unchanged.

#[test]
fn ac6_failing_command_carries_status_and_stderr_verbatim() {
    let env = TestEnv::new();
    let repo = TestRepo::new("ac6");
    let direct = std::process::Command::new("git")
        .current_dir(&repo.root)
        .args(["rev-list", "nope", "--"])
        .output()
        .expect("spawn git");
    let err = GitRunner::new(repo.root.clone())
        .run(["rev-list", "nope", "--"])
        .expect_err("fails");
    match &err {
        GitError::Failed { status, stderr } => {
            assert_eq!(status.code(), Some(128));
            assert_eq!(stderr, &direct.stderr);
            assert!(String::from_utf8_lossy(stderr).starts_with("fatal: bad revision 'nope'"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(
        err.to_string().contains("fatal: bad revision 'nope'"),
        "{err}"
    );
    drop(env);
}

#[test]
fn ac6_stderr_follows_the_callers_locale_untouched() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    env.set("LC_ALL", "ca_ES.UTF-8");
    // A localized message, with a byte that is not UTF-8, as git might print it.
    let localized: &[u8] = "fatal: revisió incorrecta «nope»\n".as_bytes();
    let mut stderr = localized.to_vec();
    stderr.extend_from_slice(b"\xff\n");
    fake.fail_with(128, &stderr);
    let err = GitRunner::new(fake.dir.clone())
        .run(["rev-list", "nope", "--"])
        .expect_err("fails");
    match &err {
        GitError::Failed {
            status,
            stderr: got,
        } => {
            assert_eq!(status.code(), Some(128));
            assert_eq!(got, &stderr);
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    assert!(
        err.to_string()
            .starts_with("fatal: revisió incorrecta «nope»"),
        "{err}"
    );
}

#[test]
fn ac6_a_failure_without_stderr_still_has_a_message_with_the_exit_status() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    fake.fail_with(3, b"");
    let err = GitRunner::new(fake.dir.clone())
        .run(["status"])
        .expect_err("fails");
    assert!(matches!(&err, GitError::Failed { .. }), "{err:?}");
    assert_eq!(err.to_string(), "git failed (exit status: 3)");
}

// AC7: git cannot be started.

#[test]
fn ac7_empty_path_gives_git_not_found() {
    let mut env = TestEnv::new();
    let tmp = TempDir::new("ac7");
    env.set("PATH", "");
    let err = GitRunner::new(tmp.path().to_path_buf())
        .run(["status"])
        .expect_err("no git");
    assert!(matches!(err, GitError::GitNotFound), "{err:?}");
    assert!(err.to_string().contains("git"), "{err}");
}

#[test]
fn ac7_git_not_found_is_distinct_from_a_failing_command() {
    let mut env = TestEnv::new();
    let tmp = TempDir::new("ac7b");
    env.set("PATH", "");
    let err = discover_repository(tmp.path()).expect_err("no git");
    assert!(matches!(err, GitError::GitNotFound), "{err:?}");
}

// AC8: discovery returns the repository root as an absolute path.

#[test]
fn ac8_discovery_from_the_root_returns_the_root() {
    let env = TestEnv::new();
    let repo = TestRepo::new("ac8-root");
    let found = discover_repository(&repo.root).expect("discover");
    assert!(found.is_absolute());
    assert_eq!(found, repo.root);
    drop(env);
}

#[test]
fn ac8_discovery_from_a_deep_subdirectory_returns_the_root() {
    let env = TestEnv::new();
    let repo = TestRepo::new("ac8-deep");
    let deep = repo.root.join("src/deep");
    fs::create_dir_all(&deep).expect("mkdir");
    let found = discover_repository(&deep).expect("discover");
    assert!(found.is_absolute());
    assert_eq!(found, repo.root);
    drop(env);
}

#[test]
fn ac8_discovery_from_a_relative_directory_returns_an_absolute_root() {
    let mut env = TestEnv::new();
    let repo = TestRepo::new("ac8-rel");
    let deep = repo.root.join("src/deep");
    fs::create_dir_all(&deep).expect("mkdir");
    env.set_current_dir(repo.root.parent().expect("parent"));
    let found = discover_repository(Path::new("repo/src/deep")).expect("discover");
    assert!(found.is_absolute(), "{found:?}");
    assert_eq!(found, repo.root);
}

#[test]
fn ac8_discovery_works_in_a_linked_worktree_whose_dot_git_is_a_file() {
    let env = TestEnv::new();
    let repo = TestRepo::new("ac8-wt");
    let wt = repo.root.parent().expect("parent").join("wt");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "side",
        wt.to_str().expect("utf8"),
    ]);
    assert!(wt.join(".git").is_file());
    let sub = wt.join("sub");
    fs::create_dir_all(&sub).expect("mkdir");
    assert_eq!(discover_repository(&sub).expect("discover"), wt);
    drop(env);
}

// AC9: outside any repository.

#[test]
fn ac9_discovery_outside_a_repository_is_not_a_repository() {
    let mut env = TestEnv::new();
    let tmp = TempDir::new("ac9");
    let plain = tmp.path().join("plain");
    fs::create_dir_all(&plain).expect("mkdir");
    env.set("GIT_CEILING_DIRECTORIES", tmp.path());
    let err = discover_repository(&plain).expect_err("not a repo");
    assert!(matches!(err, GitError::NotARepository), "{err:?}");
    assert_eq!(
        err.to_string(),
        "not a git repository (use --no-index to compare files)"
    );
}

// AC10: commands run in the directory the caller names.

#[test]
fn ac10_command_runs_in_the_named_directory() {
    let env = TestEnv::new();
    let repo = TestRepo::new("ac10");
    repo.write("src/a.txt", b"a\n");
    repo.git(&["add", "src/a.txt"]);
    repo.git(&["commit", "-q", "-m", "add a"]);
    let at_src = GitRunner::new(repo.root.join("src"));
    assert_eq!(
        at_src.run(["rev-parse", "--show-prefix"]).expect("prefix"),
        b"src/\n"
    );
    // A path argument resolves relative to that directory, as `git diff`'s paths do.
    assert_eq!(
        at_src.run(["ls-files", "-z", "--", "a.txt"]).expect("ls"),
        b"a.txt\0"
    );
    let at_root = GitRunner::new(repo.root.clone());
    assert_eq!(
        at_root.run(["ls-files", "-z", "--", "a.txt"]).expect("ls"),
        b""
    );
    drop(env);
}

// AC11: no working tree.

#[test]
fn ac11_bare_repository_has_no_working_tree() {
    let env = TestEnv::new();
    let tmp = TempDir::new("ac11-bare");
    let bare = tmp.path().join("bare.git");
    fs::create_dir_all(&bare).expect("mkdir");
    git_in(&bare, &["init", "-q", "--bare"]);
    let err = discover_repository(&bare).expect_err("no work tree");
    assert!(matches!(err, GitError::NoWorkingTree), "{err:?}");
    assert!(err.to_string().contains(NO_WORKING_TREE), "{err}");
    drop(env);
}

#[test]
fn ac11_inside_dot_git_has_no_working_tree() {
    let env = TestEnv::new();
    let repo = TestRepo::new("ac11-dotgit");
    for dir in [repo.root.join(".git"), repo.root.join(".git/refs")] {
        let err = discover_repository(&dir).expect_err("no work tree");
        assert!(matches!(err, GitError::NoWorkingTree), "{dir:?}: {err:?}");
    }
    drop(env);
}

// AC12: git's standard input is closed.

/// Puts a pipe holding `data` (its writer already closed) on this process's standard input
/// until dropped, so a child that inherited it would read `data`.
struct StdinFromPipe {
    saved: i32,
}

unsafe extern "C" {
    fn dup(fd: i32) -> i32;
    fn dup2(from: i32, to: i32) -> i32;
    fn close(fd: i32) -> i32;
}

impl StdinFromPipe {
    fn new(data: &[u8]) -> Self {
        use std::io::Write;
        use std::os::fd::AsRawFd;
        let (reader, mut writer) = std::io::pipe().expect("pipe");
        writer.write_all(data).expect("fill pipe");
        drop(writer);
        // SAFETY: plain descriptor calls on descriptors this process owns; the caller holds the
        // environment lock, so no other test of this binary spawns a child meanwhile.
        let saved = unsafe { dup(0) };
        assert!(saved >= 0, "dup stdin");
        assert!(unsafe { dup2(reader.as_raw_fd(), 0) } == 0, "dup2 pipe");
        StdinFromPipe { saved }
    }
}

impl Drop for StdinFromPipe {
    fn drop(&mut self) {
        // SAFETY: restores the descriptor saved in `new`.
        unsafe {
            dup2(self.saved, 0);
            close(self.saved);
        }
    }
}

#[test]
fn ac12_git_reads_nothing_from_the_callers_standard_input() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    fake.set_mode("stdin");
    let stdin = StdinFromPipe::new(b"typed at mend's terminal\n");
    let out = GitRunner::new(fake.dir.clone()).run(["status"]);
    drop(stdin);
    assert_eq!(out.expect("fake git runs"), b"fake-output");
    assert_eq!(
        fake.stdin_read(),
        b"",
        "git read the caller's standard input"
    );
}

// AC13: a failed discovery is `NotARepository` only when git, in the C locale, says so.

const IN_WORK_TREE: &str = "--no-optional-locks --no-pager rev-parse --is-inside-work-tree";
const NOT_A_REPO_C: &[u8] =
    b"fatal: not a git repository (or any of the parent directories): .git\n";

#[test]
fn ac13_a_localized_not_a_repository_failure_is_not_a_repository() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    env.set("LC_ALL", "ca_ES.UTF-8");
    fake.fail_by_locale(
        128,
        "fatal: no és un dipòsit git (ni cap dels directoris pare): .git\n".as_bytes(),
        NOT_A_REPO_C,
    );
    let err = discover_repository(&fake.dir).expect_err("not a repo");
    assert!(matches!(err, GitError::NotARepository), "{err:?}");
}

#[test]
fn ac13_a_failed_discovery_runs_once_more_with_lc_all_c() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    env.set("LC_ALL", "ca_ES.UTF-8");
    fake.fail_by_locale(128, b"fatal: missatge localitzat\n", NOT_A_REPO_C);
    let _ = discover_repository(&fake.dir);
    assert_eq!(
        fake.calls(),
        [
            format!("LC_ALL=ca_ES.UTF-8|{IN_WORK_TREE}"),
            format!("LC_ALL=C|{IN_WORK_TREE}"),
        ]
    );
}

#[test]
fn ac13_another_failure_is_the_failed_command_with_the_first_runs_text() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    env.set("LC_ALL", "ca_ES.UTF-8");
    let localized = "fatal: s'ha detectat una propietat dubtosa al dipòsit a '/x'\n".as_bytes();
    fake.fail_by_locale(
        128,
        localized,
        b"fatal: detected dubious ownership in repository at '/x'\n",
    );
    let err = discover_repository(&fake.dir).expect_err("fails");
    match &err {
        GitError::Failed { status, stderr } => {
            assert_eq!(status.code(), Some(128));
            assert_eq!(stderr, localized);
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn ac13_a_successful_discovery_runs_git_only_once() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    // The fake answers `fake-output`, not `true`: a success that is not a working tree.
    let err = discover_repository(&fake.dir).expect_err("no working tree");
    assert!(matches!(err, GitError::NoWorkingTree), "{err:?}");
    assert_eq!(fake.calls(), [format!("LC_ALL=C|{IN_WORK_TREE}")]);
}
