//! S059 tests of the `mend` binary under `--no-index`: start-up errors, exit codes, the empty
//! review, and that no git is needed (AC2, AC6, AC8, AC10, AC13; D048, D051, D061, D063).
//!
//! The binary runs with a null standard input and a piped standard output, so it never opens the
//! screen: a run that would open it ends with `mend: needs a terminal` and exit code 1 (D051).
//! Every message is on standard error, and nothing is on standard output (S046).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A throwaway directory under the system's temporary directory, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!("mend-s059-{}-{label}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create the temporary directory");
        TempDir(path)
    }

    /// Writes `bytes` to `rel`, creating its folders, and gives the full path.
    fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let full = self.0.join(rel);
        fs::create_dir_all(full.parent().expect("a parent")).expect("create the parent");
        fs::write(&full, bytes).expect("write the fixture");
        full
    }

    fn dir(&self, rel: &str) -> PathBuf {
        let full = self.0.join(rel);
        fs::create_dir_all(&full).expect("create the folder");
        full
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // A test may have made a file unreadable; make everything removable again.
        if let Ok(entries) = fs::read_dir(&self.0) {
            for entry in entries.flatten() {
                let _ = fs::set_permissions(entry.path(), fs::Permissions::from_mode(0o755));
            }
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `mend --no-index <old> <new>` with no user configuration and the C locale. `path` is the
/// `PATH` it runs with: `None` leaves it unset, as in an environment without git.
fn mend(home: &Path, path: Option<&str>, old: &Path, new: &Path) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mend"));
    command
        .env_clear()
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("LC_ALL", "C");
    if let Some(path) = path {
        command.env("PATH", path);
    }
    command
        .arg("--no-index")
        .arg(old)
        .arg(new)
        .current_dir(home)
        .stdin(Stdio::null())
        .output()
        .expect("mend starts")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The `PATH` of the test run, which has git.
fn usual_path() -> String {
    std::env::var("PATH").unwrap_or_default()
}

// ---- AC8: a path that cannot be read ends the run with exit code 1 ----

#[test]
fn ac8_a_missing_old_path_is_a_read_error_with_exit_code_1() {
    let temp = TempDir::new("missing-old");
    let new = temp.write("new.txt", b"hello\n");
    let missing = temp.0.join("missing.txt");
    let out = mend(&temp.0, Some(&usual_path()), &missing, &new);
    assert_eq!(
        stderr(&out),
        format!(
            "mend: cannot read {}: No such file or directory\n",
            missing.display()
        )
    );
    assert_eq!(stdout(&out), "", "nothing on standard output");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn ac8_a_missing_new_path_is_a_read_error_with_exit_code_1() {
    let temp = TempDir::new("missing-new");
    let old = temp.write("old.txt", b"hello\n");
    let missing = temp.0.join("missing.txt");
    let out = mend(&temp.0, Some(&usual_path()), &old, &missing);
    assert_eq!(
        stderr(&out),
        format!(
            "mend: cannot read {}: No such file or directory\n",
            missing.display()
        )
    );
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn ac8_a_missing_directory_is_a_read_error_with_exit_code_1() {
    let temp = TempDir::new("missing-dir");
    let old = temp.dir("old");
    let missing = temp.0.join("missing");
    let out = mend(&temp.0, Some(&usual_path()), &old, &missing);
    assert_eq!(
        stderr(&out),
        format!(
            "mend: cannot read {}: No such file or directory\n",
            missing.display()
        )
    );
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn ac8_an_unreadable_file_is_a_read_error_with_exit_code_1() {
    let temp = TempDir::new("unreadable");
    let old = temp.write("old.txt", b"hello\n");
    let new = temp.write("new.txt", b"other\n");
    fs::set_permissions(&new, fs::Permissions::from_mode(0o000)).expect("remove the permissions");
    if fs::read(&new).is_ok() {
        eprintln!("permissions are not enforced (root?): skipping the test");
        return;
    }
    let out = mend(&temp.0, Some(&usual_path()), &old, &new);
    assert_eq!(
        stderr(&out),
        format!("mend: cannot read {}: Permission denied\n", new.display())
    );
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn ac8_a_file_mixed_with_a_directory_is_a_usage_error_with_exit_code_2() {
    let temp = TempDir::new("mixed");
    let file = temp.write("file.txt", b"hello\n");
    let folder = temp.dir("folder");
    for (old, new) in [(&file, &folder), (&folder, &file)] {
        let out = mend(&temp.0, Some(&usual_path()), old, new);
        let line = stderr(&out);
        assert!(
            line.starts_with("mend: ") && line.ends_with('\n') && line.lines().count() == 1,
            "one `mend:` line: {line:?}"
        );
        assert_eq!(stdout(&out), "");
        assert_eq!(out.status.code(), Some(2), "{line:?}");
    }
}

// ---- AC10 and AC13: nothing to compare ends with `no changes` ----

#[test]
fn ac13_two_identical_files_print_no_changes_and_exit_with_0() {
    let temp = TempDir::new("same-files");
    let old = temp.write("old.txt", b"same\ntext\n");
    let new = temp.write("new.txt", b"same\ntext\n");
    let out = mend(&temp.0, Some(&usual_path()), &old, &new);
    assert_eq!(stdout(&out), "");
    assert_eq!(stderr(&out), "mend: no changes\n");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn ac13_two_files_that_differ_do_not_end_with_no_changes() {
    let temp = TempDir::new("differing-files");
    let old = temp.write("old.txt", b"same\ntext\n");
    let new = temp.write("new.txt", b"same\nother\n");
    let out = mend(&temp.0, Some(&usual_path()), &old, &new);
    // Without a terminal the run stops at the last start-up check, after the review (D051).
    assert_eq!(stderr(&out), "mend: needs a terminal\n");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn ac10_two_directories_without_differing_files_print_no_changes_and_exit_with_0() {
    let temp = TempDir::new("same-dirs");
    temp.write("old/a.txt", b"a\n");
    temp.write("new/a.txt", b"a\n");
    temp.write("old/sub/b.txt", b"b\n");
    temp.write("new/sub/b.txt", b"b\n");
    let out = mend(
        &temp.0,
        Some(&usual_path()),
        &temp.0.join("old"),
        &temp.0.join("new"),
    );
    assert_eq!(stdout(&out), "");
    assert_eq!(stderr(&out), "mend: no changes\n");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn ac10_two_empty_directories_print_no_changes_and_exit_with_0() {
    let temp = TempDir::new("empty-dirs");
    let old = temp.dir("old");
    let new = temp.dir("new");
    let out = mend(&temp.0, Some(&usual_path()), &old, &new);
    assert_eq!(stderr(&out), "mend: no changes\n");
    assert_eq!(out.status.code(), Some(0));
}

// ---- AC2: `.git` folders are skipped and `.gitignore` is not applied ----

#[test]
fn ac2_directories_that_differ_only_inside_dot_git_have_no_changes() {
    let temp = TempDir::new("dot-git");
    temp.write("old/a.txt", b"a\n");
    temp.write("new/a.txt", b"a\n");
    temp.write("old/.git/config", b"left\n");
    temp.write("new/.git/config", b"right\n");
    temp.write("old/sub/.git/HEAD", b"left\n");
    temp.write("new/sub/.git/HEAD", b"right\n");
    let out = mend(
        &temp.0,
        Some(&usual_path()),
        &temp.0.join("old"),
        &temp.0.join("new"),
    );
    assert_eq!(stderr(&out), "mend: no changes\n");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn ac2_a_file_named_by_dot_gitignore_still_counts_as_a_change() {
    let temp = TempDir::new("gitignore");
    temp.write("old/.gitignore", b"ignored.txt\n");
    temp.write("new/.gitignore", b"ignored.txt\n");
    temp.write("old/ignored.txt", b"left\n");
    temp.write("new/ignored.txt", b"right\n");
    let out = mend(
        &temp.0,
        Some(&usual_path()),
        &temp.0.join("old"),
        &temp.0.join("new"),
    );
    // The review has a file, so the run goes on to the terminal check.
    assert_eq!(stderr(&out), "mend: needs a terminal\n");
    assert_eq!(out.status.code(), Some(1));
}

// ---- AC6: no git command runs and git need not be installed ----

#[test]
fn ac6_identical_files_work_without_git_on_the_path() {
    let temp = TempDir::new("no-git-same");
    let old = temp.write("old.txt", b"same\n");
    let new = temp.write("new.txt", b"same\n");
    let out = mend(&temp.0, None, &old, &new);
    assert_eq!(stderr(&out), "mend: no changes\n");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn ac6_differing_files_reach_the_terminal_check_without_git_on_the_path() {
    let temp = TempDir::new("no-git-differ");
    let old = temp.write("old.txt", b"one\n");
    let new = temp.write("new.txt", b"two\n");
    let out = mend(&temp.0, None, &old, &new);
    assert_eq!(stderr(&out), "mend: needs a terminal\n");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn ac6_directories_work_without_git_on_the_path() {
    let temp = TempDir::new("no-git-dirs");
    temp.write("old/a.txt", b"one\n");
    temp.write("new/a.txt", b"two\n");
    let out = mend(&temp.0, None, &temp.0.join("old"), &temp.0.join("new"));
    assert_eq!(stderr(&out), "mend: needs a terminal\n");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn ac6_a_read_error_is_reported_without_git_on_the_path() {
    let temp = TempDir::new("no-git-missing");
    let old = temp.write("old.txt", b"one\n");
    let missing = temp.0.join("missing.txt");
    let out = mend(&temp.0, None, &old, &missing);
    assert_eq!(
        stderr(&out),
        format!(
            "mend: cannot read {}: No such file or directory\n",
            missing.display()
        )
    );
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn ac6_the_run_outside_any_repository_needs_no_repository() {
    // The temporary folder is not a git repository, and mend does not look for one.
    let temp = TempDir::new("no-repo");
    let old = temp.write("old.txt", b"one\n");
    let new = temp.write("new.txt", b"one\n");
    let out = mend(&temp.0, Some(&usual_path()), &old, &new);
    assert!(
        !stderr(&out).contains("not a git repository"),
        "{}",
        stderr(&out)
    );
    assert_eq!(out.status.code(), Some(0));
}
