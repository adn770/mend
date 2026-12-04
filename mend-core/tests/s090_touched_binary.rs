//! S090: a binary file touched but not changed is hashed and dropped from the review listing,
//! with one `git hash-object --stdin-paths` call for all of them, never writing (D021, D034,
//! D064).

#[allow(dead_code)]
mod common;

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use common::{TempDir, TestEnv, TestRepo};
use mend_core::git::{
    ChangeStatus, ChangedFile, CommitWalk, GitRunner, ReviewList, list_changes, list_commit_files,
};

/// Bytes git calls binary: a NUL among them.
fn bin(tag: &str) -> Vec<u8> {
    format!("{tag}\0payload\n").into_bytes()
}

/// Gives `rel` an older modification time than the index recorded, so it is stale in the index
/// while its bytes stay as they were.
fn touch(repo: &TestRepo, rel: &str) {
    let file = fs::File::options()
        .write(true)
        .open(repo.root.join(rel))
        .expect("open file");
    file.set_modified(SystemTime::now() - Duration::from_secs(3600))
        .expect("set mtime");
}

fn list(repo: &TestRepo, staged: bool) -> ReviewList {
    list_changes(&repo.runner(), "HEAD", staged, &[]).expect("listing succeeds")
}

/// One line per entry, sorted: `<code> <path>`.
fn show(list: &ReviewList) -> Vec<String> {
    let mut lines: Vec<String> = list
        .entries
        .iter()
        .map(|e| format!("{} {}", e.status.code(), e.path.display()))
        .collect();
    lines.sort();
    lines
}

fn entry<'a>(list: &'a ReviewList, path: &str) -> &'a ChangedFile {
    list.entries
        .iter()
        .find(|e| e.path == Path::new(path))
        .unwrap_or_else(|| panic!("no entry for {path} in {:?}", show(list)))
}

/// A `git` first on `PATH` that records each call, its arguments separated by 0x1f and the call
/// by 0x1e, in `calls`, then runs the real git. When `MEND_REMOVE` names a file, that file is
/// removed right after a `diff-index` call, as a file vanishing between two commands. When
/// `MEND_HASH_HANG` is set, a `hash-object` call hangs instead of running, as git hashing large
/// files for longer than the runner's timeout.
struct LoggingGit {
    _tmp: TempDir,
    calls: PathBuf,
}

impl LoggingGit {
    fn install(env: &mut TestEnv) -> Self {
        let real = Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .expect("find git");
        let real = String::from_utf8(real.stdout).expect("utf-8");
        let tmp = TempDir::new("logging-git");
        let bin = tmp.path().join("bin");
        fs::create_dir_all(&bin).expect("create bin");
        let calls = tmp.path().join("calls");
        let script = format!(
            r#"#!/bin/sh
{{ for a in "$@"; do printf '%s\037' "$a"; done; printf '\036'; }} >> "{calls}"
case " $* " in
  *" diff-index "*)
    if [ -n "${{MEND_REMOVE-}}" ]; then
      out=$(mktemp)
      "{real}" "$@" > "$out"; rc=$?
      /bin/rm -f "$MEND_REMOVE"
      /bin/cat "$out"; /bin/rm -f "$out"
      exit $rc
    fi;;
  *" hash-object "*)
    if [ -n "${{MEND_HASH_HANG-}}" ]; then
      exec /bin/sleep 60
    fi;;
esac
exec "{real}" "$@"
"#,
            calls = calls.display(),
            real = real.trim(),
        );
        let git = bin.join("git");
        fs::write(&git, script).expect("write script");
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).expect("chmod");
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![bin];
        paths.extend(std::env::split_paths(&path));
        env.set("PATH", std::env::join_paths(paths).expect("join PATH"));
        LoggingGit { _tmp: tmp, calls }
    }

    /// The arguments of every call so far.
    fn calls(&self) -> Vec<Vec<String>> {
        let raw = fs::read(&self.calls).unwrap_or_default();
        String::from_utf8_lossy(&raw)
            .split('\u{1e}')
            .filter(|call| !call.is_empty())
            .map(|call| {
                call.split_terminator('\u{1f}')
                    .map(str::to_string)
                    .collect()
            })
            .collect()
    }

    /// The calls of `git hash-object` that hash files of the working tree, with `--stdin-paths`
    /// or `--path`. The call that hashes the empty tree (`-t tree --stdin`, D034) is not one.
    fn hash_calls(&self) -> Vec<Vec<String>> {
        self.calls()
            .into_iter()
            .filter(|call| call.iter().any(|a| a == "hash-object"))
            .filter(|call| {
                call.iter()
                    .any(|a| a == "--stdin-paths" || a.starts_with("--path"))
            })
            .collect()
    }
}

/// A repository with committed binary files `a.bin`, `b.bin` and a text file `t.txt`.
fn repo_with(label: &str) -> TestRepo {
    let repo = TestRepo::new(label);
    repo.write("a.bin", &bin("a"));
    repo.write("b.bin", &bin("b"));
    repo.write("t.txt", b"text\n");
    repo.commit_all("add files");
    repo
}

#[test]
fn ac1_touched_binary_file_is_not_listed_and_a_touched_text_file_still_is_not() {
    let _env = TestEnv::new();
    let repo = repo_with("ac1");
    touch(&repo, "a.bin");
    touch(&repo, "b.bin");
    touch(&repo, "t.txt");
    let listed = list(&repo, false);
    assert!(listed.entries.is_empty(), "listed: {:?}", show(&listed));
}

#[test]
fn ac1_touched_binary_does_not_hide_a_real_change_next_to_it() {
    let _env = TestEnv::new();
    let repo = repo_with("ac1-next");
    touch(&repo, "a.bin");
    repo.write("t.txt", b"changed\n");
    assert_eq!(show(&list(&repo, false)), ["M t.txt"]);
}

#[test]
fn ac2_binary_file_with_changed_bytes_is_still_listed_as_modified_and_binary() {
    let _env = TestEnv::new();
    let repo = repo_with("ac2-bytes");
    repo.write("a.bin", &bin("changed"));
    touch(&repo, "b.bin");
    let listed = list(&repo, false);
    assert_eq!(show(&listed), ["M a.bin"]);
    let a = entry(&listed, "a.bin");
    assert!(a.binary);
    assert_eq!(a.old_mode, Some(0o100644));
    assert_eq!(a.new_mode, Some(0o100644));
}

#[test]
fn ac2_same_size_binary_change_is_listed() {
    let _env = TestEnv::new();
    let repo = repo_with("ac2-same-size");
    let mut bytes = bin("a");
    bytes[0] = b'z';
    repo.write("a.bin", &bytes);
    assert_eq!(show(&list(&repo, false)), ["M a.bin"]);
}

#[test]
fn ac2_touched_binary_file_with_a_mode_change_is_listed_with_both_modes() {
    let _env = TestEnv::new();
    let repo = repo_with("ac2-mode");
    touch(&repo, "a.bin");
    touch(&repo, "b.bin");
    let path = repo.root.join("a.bin");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
    let listed = list(&repo, false);
    assert_eq!(show(&listed), ["M a.bin"]);
    let a = entry(&listed, "a.bin");
    assert!(a.binary);
    assert_eq!(a.old_mode, Some(0o100644));
    assert_eq!(a.new_mode, Some(0o100755));
}

#[test]
fn ac3_touched_binary_file_under_a_clean_filter_is_not_listed() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac3");
    repo.git(&["config", "filter.upper.clean", "tr a-z A-Z"]);
    repo.write(".gitattributes", b"*.dat filter=upper\n");
    // The committed blob is the filtered text, not the bytes on disk.
    repo.write("f.dat", b"lower\0case\n");
    repo.write("g.dat", b"other\0case\n");
    repo.commit_all("add filtered files");
    assert_eq!(
        repo.git(&["cat-file", "-p", "HEAD:f.dat"]),
        b"LOWER\0CASE\n"
    );
    touch(&repo, "f.dat");
    touch(&repo, "g.dat");
    let listed = list(&repo, false);
    assert!(listed.entries.is_empty(), "listed: {:?}", show(&listed));

    // A real change under the filter is listed.
    repo.write("g.dat", b"edited\0case\n");
    assert_eq!(show(&list(&repo, false)), ["M g.dat"]);
}

#[test]
fn ac4_all_touched_binary_files_are_hashed_by_one_stdin_paths_call() {
    let mut env = TestEnv::new();
    let repo = repo_with("ac4-one");
    repo.write("c.bin", &bin("c"));
    repo.commit_all("add c");
    touch(&repo, "a.bin");
    touch(&repo, "b.bin");
    touch(&repo, "c.bin");
    repo.write("t.txt", b"changed\n");
    let git = LoggingGit::install(&mut env);
    let listed = list(&repo, false);
    assert_eq!(show(&listed), ["M t.txt"]);
    let hashes = git.hash_calls();
    assert_eq!(hashes.len(), 1, "hash-object calls: {hashes:?}");
    assert!(hashes[0].iter().any(|a| a == "--stdin-paths"));
    assert!(!hashes[0].iter().any(|a| a == "-w" || a == "--write"));
}

#[test]
fn ac4_a_changed_binary_file_is_hashed_too_and_stays_listed() {
    let mut env = TestEnv::new();
    let repo = repo_with("ac4-changed");
    repo.write("a.bin", &bin("changed"));
    touch(&repo, "b.bin");
    let git = LoggingGit::install(&mut env);
    assert_eq!(show(&list(&repo, false)), ["M a.bin"]);
    let hashes = git.hash_calls();
    assert_eq!(hashes.len(), 1, "hash-object calls: {hashes:?}");
}

#[test]
fn ac4_no_touched_binary_file_means_no_hash_object_call() {
    let mut env = TestEnv::new();
    let repo = repo_with("ac4-none");
    touch(&repo, "t.txt");
    repo.write("t.txt", b"changed\n");
    let git = LoggingGit::install(&mut env);
    assert_eq!(show(&list(&repo, false)), ["M t.txt"]);
    assert!(git.hash_calls().is_empty());
}

#[test]
fn ac4_a_path_holding_a_newline_is_hashed_alone_with_path_and_dropped() {
    let mut env = TestEnv::new();
    let repo = repo_with("ac4-newline");
    let odd = "odd\nname.bin";
    repo.write(odd, &bin("odd"));
    repo.commit_all("add odd");
    touch(&repo, odd);
    touch(&repo, "a.bin");
    let git = LoggingGit::install(&mut env);
    let listed = list(&repo, false);
    assert!(listed.entries.is_empty(), "listed: {:?}", show(&listed));
    let hashes = git.hash_calls();
    assert_eq!(hashes.len(), 2, "hash-object calls: {hashes:?}");
    let stdin_call = hashes
        .iter()
        .find(|c| c.iter().any(|a| a == "--stdin-paths"))
        .expect("one call hashes the ordinary paths");
    assert!(!stdin_call.iter().any(|a| a.contains("odd")));
    let alone = hashes
        .iter()
        .find(|c| !c.iter().any(|a| a == "--stdin-paths"))
        .expect("one call hashes the newline path");
    assert!(alone.iter().any(|a| a == &format!("--path={odd}")));
    assert!(alone.iter().any(|a| a == odd));
    assert!(!alone.iter().any(|a| a == "-w" || a == "--write"));
}

#[test]
fn ac4_paths_git_would_read_back_changed_from_a_line_are_hashed_alone_and_dropped() {
    let mut env = TestEnv::new();
    let repo = repo_with("ac4-cr-quote");
    let cr = "cr.bin\r";
    let quoted = "\"quoted.bin";
    repo.write(cr, &bin("cr"));
    repo.write(quoted, &bin("quoted"));
    repo.commit_all("add odd names");
    touch(&repo, cr);
    touch(&repo, quoted);
    touch(&repo, "a.bin");
    let git = LoggingGit::install(&mut env);
    let listed = list(&repo, false);
    assert!(listed.entries.is_empty(), "listed: {:?}", show(&listed));
    let hashes = git.hash_calls();
    assert_eq!(hashes.len(), 3, "hash-object calls: {hashes:?}");
    for odd in [cr, quoted] {
        assert!(
            hashes
                .iter()
                .any(|c| c.iter().any(|a| a == &format!("--path={odd}"))
                    && c.iter().any(|a| a == odd)),
            "{odd:?} not hashed alone: {hashes:?}"
        );
    }
}

#[test]
fn ac4_a_changed_file_with_a_newline_in_its_path_stays_listed() {
    let _env = TestEnv::new();
    let repo = repo_with("ac4-newline-changed");
    let odd = "odd\nname.bin";
    repo.write(odd, &bin("odd"));
    repo.commit_all("add odd");
    repo.write(odd, &bin("odd changed"));
    assert_eq!(show(&list(&repo, false)), [format!("M {odd}")]);
}

fn touched_repo(label: &str) -> TestRepo {
    let repo = repo_with(label);
    touch(&repo, "a.bin");
    touch(&repo, "b.bin");
    touch(&repo, "t.txt");
    repo
}

#[test]
fn ac5_listing_with_touched_binary_and_text_files_does_not_write_the_index() {
    let _env = TestEnv::new();
    let repo = touched_repo("ac5-index");
    let index = repo.root.join(".git/index");
    let before = fs::metadata(&index).expect("index");
    let bytes = fs::read(&index).expect("read index");
    let listed = list(&repo, false);
    assert!(listed.entries.is_empty(), "listed: {:?}", show(&listed));
    let after = fs::metadata(&index).expect("index");
    assert_eq!(before.ino(), after.ino());
    assert_eq!(
        before.modified().expect("mtime"),
        after.modified().expect("mtime")
    );
    assert_eq!(bytes, fs::read(&index).expect("read index"));
    assert!(!repo.root.join(".git/index.lock").exists());

    // Control: the porcelain `git diff` does rewrite the index in this state.
    repo.git(&["diff", "--quiet"]);
    assert_ne!(
        bytes,
        fs::read(&index).expect("read index"),
        "the setup leaves nothing for an index refresh to write"
    );
}

#[test]
fn ac5_listing_succeeds_with_the_index_lock_held_by_another_process() {
    let _env = TestEnv::new();
    let repo = touched_repo("ac5-lock");
    repo.write("t.txt", b"changed\n");
    let lock = repo.root.join(".git/index.lock");
    fs::write(&lock, b"held by someone else").expect("create lock");
    assert_eq!(show(&list(&repo, false)), ["M t.txt"]);
    assert_eq!(
        fs::read(&lock).expect("lock still exists"),
        b"held by someone else"
    );
}

#[test]
fn ac6_a_binary_file_removed_after_diff_index_keeps_its_entry_and_the_listing_succeeds() {
    let mut env = TestEnv::new();
    let repo = repo_with("ac6");
    repo.write("t.txt", b"changed\n");
    touch(&repo, "a.bin");
    let git = LoggingGit::install(&mut env);
    env.set("MEND_REMOVE", repo.root.join("a.bin"));
    let listed = list_changes(&repo.runner(), "HEAD", false, &[]).expect("listing succeeds");
    assert_eq!(show(&listed), ["M a.bin", "M t.txt"]);
    assert!(entry(&listed, "a.bin").binary);
    assert!(!repo.root.join("a.bin").exists());
    let hashes = git.hash_calls();
    assert_eq!(hashes.len(), 1, "hash-object calls: {hashes:?}");
}

#[test]
fn ac6_an_unhashable_file_keeps_only_its_own_entry() {
    let mut env = TestEnv::new();
    let repo = repo_with("ac6-others");
    repo.write("c.bin", &bin("c"));
    repo.commit_all("add c");
    repo.write("t.txt", b"changed\n");
    touch(&repo, "a.bin");
    touch(&repo, "b.bin");
    touch(&repo, "c.bin");
    let git = LoggingGit::install(&mut env);
    env.set("MEND_REMOVE", repo.root.join("b.bin"));
    let listed = list_changes(&repo.runner(), "HEAD", false, &[]).expect("listing succeeds");
    assert_eq!(show(&listed), ["M b.bin", "M t.txt"]);
    assert!(entry(&listed, "b.bin").binary);
    let hashes = git.hash_calls();
    assert!(
        hashes
            .first()
            .is_some_and(|c| c.iter().any(|a| a == "--stdin-paths")),
        "hash-object calls: {hashes:?}"
    );
}

#[test]
fn ac6_a_hash_that_times_out_keeps_the_entries_and_the_listing_succeeds() {
    let mut env = TestEnv::new();
    let repo = repo_with("ac6-timeout");
    repo.write("t.txt", b"changed\n");
    touch(&repo, "a.bin");
    touch(&repo, "b.bin");
    let git = LoggingGit::install(&mut env);
    env.set("MEND_HASH_HANG", "1");
    let runner = repo.runner().with_timeout(Duration::from_secs(2));
    let listed = list_changes(&runner, "HEAD", false, &[]).expect("listing succeeds");
    assert_eq!(show(&listed), ["M a.bin", "M b.bin", "M t.txt"]);
    let hashes = git.hash_calls();
    assert_eq!(hashes.len(), 1, "hash-object calls: {hashes:?}");
}

/// A repository whose files cover every kind of entry the hashing leaves alone: a binary
/// rename, a text copy, an added binary file, a deleted binary file, all staged.
fn kinds_repo(label: &str) -> TestRepo {
    let repo = TestRepo::new(label);
    repo.write("moved.bin", &bin("moved"));
    repo.write("gone.bin", &bin("gone"));
    let orig: String = (1..=10).map(|i| format!("line {i}\n")).collect();
    repo.write("orig.txt", orig.as_bytes());
    repo.commit_all("add files");
    repo.git(&["mv", "moved.bin", "renamed.bin"]);
    repo.git(&["rm", "-q", "gone.bin"]);
    repo.write("new.bin", &bin("new"));
    let changed = format!("{orig}appended\n");
    repo.write("orig.txt", changed.as_bytes());
    repo.write("copy.txt", changed.as_bytes());
    repo.git(&["add", "new.bin", "orig.txt", "copy.txt"]);
    repo
}

#[test]
fn ac7_renames_copies_added_and_deleted_files_are_listed_without_hashing() {
    let mut env = TestEnv::new();
    let repo = kinds_repo("ac7-kinds");
    repo.git(&["config", "diff.renames", "copies"]);
    let git = LoggingGit::install(&mut env);
    let listed = list(&repo, false);
    let codes: Vec<(char, bool)> = {
        let mut v: Vec<_> = listed
            .entries
            .iter()
            .map(|e| (e.status.code(), e.binary))
            .collect();
        v.sort();
        v
    };
    assert_eq!(
        codes,
        [
            ('A', true),
            ('C', false),
            ('D', true),
            ('M', false),
            ('R', true)
        ],
        "{:?}",
        show(&listed)
    );
    assert!(entry(&listed, "renamed.bin").status == ChangeStatus::Renamed);
    assert!(git.hash_calls().is_empty(), "{:?}", git.hash_calls());
}

#[test]
fn ac7_staged_listing_does_not_hash_even_with_touched_binary_files() {
    let mut env = TestEnv::new();
    let repo = repo_with("ac7-staged");
    repo.write("a.bin", &bin("changed"));
    repo.git(&["add", "a.bin"]);
    touch(&repo, "b.bin");
    let git = LoggingGit::install(&mut env);
    let listed = list(&repo, true);
    assert_eq!(show(&listed), ["M a.bin"]);
    assert!(entry(&listed, "a.bin").binary);
    assert!(git.hash_calls().is_empty(), "{:?}", git.hash_calls());
}

#[test]
fn ac7_history_listings_do_not_hash() {
    let mut env = TestEnv::new();
    let repo = repo_with("ac7-history");
    repo.write("a.bin", &bin("changed"));
    repo.git(&["mv", "b.bin", "c.bin"]);
    repo.commit_all("change a, move b");
    let git = LoggingGit::install(&mut env);
    let runner: GitRunner = repo.runner();
    let mut walk = CommitWalk::new(None, &[]);
    let page = walk.next_page(&runner).expect("page");
    assert_eq!(page.commits.len(), 3);
    for commit in &page.commits {
        list_commit_files(&runner, commit, &[]).expect("files");
    }
    let newest = list_commit_files(&runner, &page.commits[0], &[]).expect("files");
    let files: Vec<_> = newest
        .files
        .iter()
        .map(|f| (f.file.status.code(), f.file.binary))
        .collect();
    assert!(files.contains(&('M', true)), "{files:?}");
    assert!(git.hash_calls().is_empty(), "{:?}", git.hash_calls());
}
