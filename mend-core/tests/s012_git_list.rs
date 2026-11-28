//! S012: listing the review with `git diff-index`, plus the untracked files (D005, D007, D008,
//! D011, D020, D021, D022, D034, D038, D051, D063, D064).

#[allow(dead_code)]
mod common;

use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::{TempDir, TestEnv, TestRepo, git_in};
use mend_core::git::{ChangeStatus, ChangedFile, GitError, GitRunner, ReviewList, list_changes};

/// Paths as the call takes them.
fn p(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).collect()
}

/// Lists from `dir` against `base`, the working tree on the right.
fn list_from(dir: &Path, base: &str, staged: bool, paths: &[&str]) -> ReviewList {
    list_changes(&GitRunner::new(dir), base, staged, &p(paths)).expect("listing succeeds")
}

/// Lists the whole repository against `HEAD`, from its root, the working tree on the right.
fn list_head(repo: &TestRepo) -> ReviewList {
    list_from(&repo.root, "HEAD", false, &[])
}

/// One line per entry, sorted: `<code> <path>`, or `<code> <old> -> <path>` with a source.
fn show(list: &ReviewList) -> Vec<String> {
    let mut lines: Vec<String> = list
        .entries
        .iter()
        .map(|e| match &e.old_path {
            Some(old) => format!(
                "{} {} -> {}",
                e.status.code(),
                old.display(),
                e.path.display()
            ),
            None => format!("{} {}", e.status.code(), e.path.display()),
        })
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

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf-8").trim().to_string()
}

fn commit(repo: &TestRepo, message: &str) {
    repo.git(&["commit", "-q", "-m", message]);
}

fn commit_all(repo: &TestRepo, message: &str) {
    repo.git(&["commit", "-q", "-a", "-m", message]);
}

fn lines(n: usize) -> Vec<u8> {
    (1..=n)
        .map(|i| format!("line {i}\n"))
        .collect::<String>()
        .into_bytes()
}

/// A repository with `src/moved.rs` moved to `src/renamed.rs` (staged) and one line appended.
fn rename_repo(label: &str) -> TestRepo {
    let repo = TestRepo::new(label);
    repo.write("src/moved.rs", &lines(10));
    repo.git(&["add", "src/moved.rs"]);
    commit(&repo, "add moved");
    repo.git(&["mv", "src/moved.rs", "src/renamed.rs"]);
    let mut content = lines(10);
    content.extend_from_slice(b"appended\n");
    repo.write("src/renamed.rs", &content);
    repo
}

/// A repository where `src/orig.rs` is modified and copied to `src/copy.rs` (staged).
fn copy_repo(label: &str) -> TestRepo {
    let repo = TestRepo::new(label);
    repo.write("src/orig.rs", &lines(10));
    repo.git(&["add", "src/orig.rs"]);
    commit(&repo, "add orig");
    let mut content = lines(10);
    content.extend_from_slice(b"appended\n");
    repo.write("src/orig.rs", &content);
    repo.write("src/copy.rs", &content);
    repo.git(&["add", "src/copy.rs"]);
    repo
}

/// Gives `README` an older modification time than the index recorded, so a command that
/// refreshes the index would rewrite it.
fn touch_readme(repo: &TestRepo) {
    let file = fs::File::options()
        .write(true)
        .open(repo.root.join("README"))
        .expect("open README");
    file.set_modified(SystemTime::now() - Duration::from_secs(3600))
        .expect("set mtime");
}

/// Makes `dir` a repository with one commit, to nest inside another as a submodule.
fn nested_repo(dir: &Path) {
    fs::create_dir_all(dir).expect("create nested dir");
    git_in(dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("a"), b"1\n").expect("write");
    git_in(dir, &["add", "a"]);
    git_in(dir, &["commit", "-q", "-m", "nested"]);
}

// AC1: the command is immune to the user's presentation settings.

#[test]
fn ac1_presentation_settings_do_not_change_the_result() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac1-settings");
    repo.write("src/a.rs", b"one\n");
    repo.git(&["add", "src/a.rs"]);
    commit(&repo, "add a");
    repo.write("src/a.rs", b"two\n");
    repo.write("README", b"changed\n");
    let plain = list_from(&repo.root, "HEAD", false, &[]);
    assert_eq!(show(&plain), ["M README", "M src/a.rs"]);

    repo.git(&["config", "color.ui", "always"]);
    repo.git(&["config", "diff.external", "/usr/bin/false"]);
    repo.git(&["config", "diff.relative", "true"]);
    let from_src = list_from(&repo.root.join("src"), "HEAD", false, &[]);
    assert_eq!(from_src, plain);
}

// AC2: statuses for modified, added, deleted and intent-to-add files.

#[test]
fn ac2_statuses_of_modified_added_deleted_and_intent_to_add() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac2-statuses");
    repo.write("m", b"one\n");
    repo.write("d", b"one\n");
    repo.git(&["add", "m", "d"]);
    commit(&repo, "add m and d");
    repo.write("m", b"two\n");
    repo.write("a", b"new\n");
    repo.git(&["add", "a"]);
    fs::remove_file(repo.root.join("d")).expect("delete d");
    repo.write("n", b"intent\n");
    repo.git(&["add", "-N", "n"]);

    let list = list_head(&repo);
    assert_eq!(show(&list), ["A a", "A n", "D d", "M m"]);

    let mut paths: Vec<String> = list
        .entries
        .iter()
        .map(|e| e.path.display().to_string())
        .collect();
    paths.sort();
    let mut names: Vec<String> = text(repo.git(&["diff", "HEAD", "--name-only"]))
        .lines()
        .map(str::to_string)
        .collect();
    names.sort();
    assert_eq!(paths, names);
}

// AC3: renames.

#[test]
fn ac3_moved_and_edited_file_is_one_rename_entry() {
    let _env = TestEnv::new();
    let repo = rename_repo("ac3-rename");
    let list = list_head(&repo);
    assert_eq!(show(&list), ["R src/moved.rs -> src/renamed.rs"]);
    let e = entry(&list, "src/renamed.rs");
    assert_eq!(e.status, ChangeStatus::Renamed);
    assert_eq!(e.old_path.as_deref(), Some(Path::new("src/moved.rs")));
}

#[test]
fn ac3_renames_off_gives_a_delete_and_an_add() {
    let _env = TestEnv::new();
    let repo = rename_repo("ac3-renames-off");
    repo.git(&["config", "diff.renames", "false"]);
    let list = list_head(&repo);
    assert_eq!(show(&list), ["A src/renamed.rs", "D src/moved.rs"]);
    assert!(list.entries.iter().all(|e| e.old_path.is_none()));
}

// AC4: modes and the old object id.

#[test]
fn ac4_chmod_only_is_a_modification_with_both_modes_and_the_old_id() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac4-chmod");
    repo.write("run.sh", b"#!/bin/sh\n");
    repo.git(&["add", "run.sh"]);
    commit(&repo, "add run.sh");
    fs::set_permissions(repo.root.join("run.sh"), fs::Permissions::from_mode(0o755))
        .expect("chmod");
    let list = list_head(&repo);
    assert_eq!(show(&list), ["M run.sh"]);
    let e = entry(&list, "run.sh");
    assert_eq!(e.old_mode, Some(0o100644));
    assert_eq!(e.new_mode, Some(0o100755));
    assert_eq!(
        e.old_id,
        Some(text(repo.git(&["rev-parse", "HEAD:run.sh"])))
    );
    assert!(!e.binary);
}

#[test]
fn ac4_changed_symlink_has_mode_120000_on_both_sides() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac4-symlink");
    symlink("target-a", repo.root.join("link")).expect("symlink");
    repo.git(&["add", "link"]);
    commit(&repo, "add link");
    fs::remove_file(repo.root.join("link")).expect("remove link");
    symlink("target-b", repo.root.join("link")).expect("symlink");
    let list = list_head(&repo);
    assert_eq!(show(&list), ["M link"]);
    let e = entry(&list, "link");
    assert_eq!(e.old_mode, Some(0o120000));
    assert_eq!(e.new_mode, Some(0o120000));
    assert_eq!(e.old_id, Some(text(repo.git(&["rev-parse", "HEAD:link"]))));
}

#[test]
fn ac4_changed_submodule_has_mode_160000_on_both_sides() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac4-submodule");
    nested_repo(&repo.root.join("sub"));
    repo.git(&["add", "sub"]);
    commit(&repo, "add sub");
    let sub = repo.root.join("sub");
    fs::write(sub.join("a"), b"2\n").expect("write");
    git_in(&sub, &["commit", "-q", "-a", "-m", "second"]);
    let list = list_head(&repo);
    assert_eq!(show(&list), ["M sub"]);
    let e = entry(&list, "sub");
    assert_eq!(e.old_mode, Some(0o160000));
    assert_eq!(e.new_mode, Some(0o160000));
    assert_eq!(e.old_id, Some(text(repo.git(&["rev-parse", "HEAD:sub"]))));
}

// AC5: --staged and bases other than HEAD.

#[test]
fn ac5_staged_lists_the_index_side_only() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac5-staged");
    repo.write("staged", b"one\n");
    repo.write("unstaged", b"one\n");
    repo.git(&["add", "staged", "unstaged"]);
    commit(&repo, "add both");
    repo.write("staged", b"two\n");
    repo.git(&["add", "staged"]);
    repo.write("unstaged", b"two\n");
    repo.write("new-staged", b"new\n");
    repo.git(&["add", "new-staged"]);

    let staged = list_from(&repo.root, "HEAD", true, &[]);
    assert_eq!(show(&staged), ["A new-staged", "M staged"]);
    let cached = text(repo.git(&["diff", "--cached", "--name-only", "HEAD"]));
    let names: Vec<&str> = cached.lines().collect();
    assert_eq!(names, ["new-staged", "staged"]);

    let worktree = list_head(&repo);
    assert_eq!(show(&worktree), ["A new-staged", "M staged", "M unstaged"]);
}

#[test]
fn ac5_other_base_compares_that_base_with_the_working_tree_or_the_index() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac5-base");
    let base = text(repo.git(&["rev-parse", "HEAD"]));
    repo.write("later", b"one\n");
    repo.git(&["add", "later"]);
    commit(&repo, "add later");
    repo.write("README", b"edited in the working tree\n");

    let worktree = list_from(&repo.root, &base, false, &[]);
    assert_eq!(show(&worktree), ["A later", "M README"]);
    let index = list_from(&repo.root, &base, true, &[]);
    assert_eq!(show(&index), ["A later"]);
}

#[test]
fn ac5_staged_conflicted_file_is_left_to_the_unmerged_listing() {
    // `git diff --cached` shows a conflicted file only as unmerged; unmerged files come from
    // `git status` (S015), so the index side lists nothing for it.
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac5-conflict");
    repo.git(&["switch", "-q", "-c", "other"]);
    repo.write("README", b"other\n");
    commit_all(&repo, "other");
    repo.git(&["switch", "-q", "main"]);
    repo.write("README", b"main\n");
    commit_all(&repo, "main");
    let merge = std::process::Command::new("git")
        .current_dir(&repo.root)
        .args(["merge", "-q", "other"])
        .output()
        .expect("spawn git");
    assert!(!merge.status.success(), "the merge conflicts");

    assert!(list_from(&repo.root, "HEAD", true, &[]).entries.is_empty());
    assert_eq!(show(&list_head(&repo)), ["M README"]);
}

// AC6: path arguments.

fn paths_repo(label: &str) -> TestRepo {
    let repo = TestRepo::new(label);
    for f in ["src/a.rs", "src/b.rs", "docs/x.md", "top.txt"] {
        repo.write(f, b"one\n");
    }
    repo.git(&["add", "."]);
    commit(&repo, "add files");
    for f in ["src/a.rs", "src/b.rs", "docs/x.md", "top.txt"] {
        repo.write(f, b"two\n");
    }
    repo
}

#[test]
fn ac6_paths_name_files_or_folders_and_repeat() {
    let _env = TestEnv::new();
    let repo = paths_repo("ac6-paths");
    let all = list_from(&repo.root, "HEAD", false, &[]);
    assert_eq!(
        show(&all),
        ["M docs/x.md", "M src/a.rs", "M src/b.rs", "M top.txt"]
    );
    let some = list_from(&repo.root, "HEAD", false, &["src/a.rs", "docs"]);
    assert_eq!(show(&some), ["M docs/x.md", "M src/a.rs"]);
    let dot = list_from(&repo.root, "HEAD", false, &["."]);
    assert_eq!(show(&dot), show(&all));
}

#[test]
fn ac6_paths_are_relative_to_the_current_directory_and_results_to_the_root() {
    let _env = TestEnv::new();
    let repo = paths_repo("ac6-cwd");
    let src = repo.root.join("src");
    assert_eq!(
        show(&list_from(&src, "HEAD", false, &["."])),
        ["M src/a.rs", "M src/b.rs"]
    );
    assert_eq!(
        show(&list_from(&src, "HEAD", false, &["a.rs"])),
        ["M src/a.rs"]
    );
    assert_eq!(
        show(&list_from(&src, "HEAD", false, &["../docs"])),
        ["M docs/x.md"]
    );
    // The same listing from the root has the same root-relative paths.
    assert_eq!(
        show(&list_from(&src, "HEAD", false, &[])).len(),
        4,
        "no paths means the whole repository, from anywhere inside it"
    );
}

#[test]
fn ac1_ac6_relative_diff_setting_in_a_subdirectory_still_gives_root_relative_paths() {
    let _env = TestEnv::new();
    let repo = paths_repo("ac6-relative");
    repo.git(&["config", "diff.relative", "true"]);
    let src = repo.root.join("src");
    assert_eq!(
        show(&list_from(&src, "HEAD", false, &["."])),
        ["M src/a.rs", "M src/b.rs"]
    );
}

#[test]
fn ac1_base_beginning_with_a_dash_is_a_revision_not_an_option() {
    let _env = TestEnv::new();
    let repo = paths_repo("ac1-dash-base");
    let out = repo.root.join("written-by-git");
    let base = format!("--output={}", out.display());
    let result = list_changes(&GitRunner::new(&repo.root), &base, false, &[]);
    assert!(matches!(result, Err(GitError::Failed { .. })), "{result:?}");
    assert!(!out.exists(), "the base was read as an option");
}

// AC7: a path outside the repository.

#[test]
fn ac7_path_outside_the_repository_is_a_typed_error_with_gits_message() {
    let _env = TestEnv::new();
    let repo = paths_repo("ac7-outside");
    let outside = TempDir::new("ac7-elsewhere");
    for arg in [
        outside.path().to_path_buf(),
        PathBuf::from("../../elsewhere"),
    ] {
        let result = list_changes(&GitRunner::new(&repo.root), "HEAD", false, &[arg]);
        match result {
            Err(err @ GitError::Failed { .. }) => {
                assert!(
                    err.to_string().contains("outside repository"),
                    "message was: {err}"
                );
            }
            other => panic!("expected GitError::Failed, got {other:?}"),
        }
    }
}

// AC8: untracked files.

fn untracked_repo(label: &str) -> TestRepo {
    let repo = TestRepo::new(label);
    repo.write(".gitignore", b"*.log\n");
    repo.git(&["add", ".gitignore"]);
    commit(&repo, "ignore logs");
    repo.write("u.txt", b"untracked\n");
    repo.write("dir/v.txt", b"untracked\n");
    repo.write("build.log", b"ignored\n");
    repo
}

#[test]
fn ac8_untracked_files_are_listed_with_no_left_side_and_ignored_ones_never() {
    let _env = TestEnv::new();
    let repo = untracked_repo("ac8-untracked");
    let list = list_head(&repo);
    assert_eq!(show(&list), ["? dir/v.txt", "? u.txt"]);
    for e in &list.entries {
        assert_eq!(e.status, ChangeStatus::Untracked);
        assert_eq!(e.old_mode, None);
        assert_eq!(e.old_id, None);
        assert_eq!(e.old_path, None);
    }
    // Untracked files are listed whichever side is on the right.
    let staged = list_from(&repo.root, "HEAD", true, &[]);
    assert_eq!(show(&staged), ["? dir/v.txt", "? u.txt"]);
}

#[test]
fn ac8_path_arguments_limit_untracked_files_too() {
    let _env = TestEnv::new();
    let repo = untracked_repo("ac8-paths");
    assert_eq!(
        show(&list_from(&repo.root, "HEAD", false, &["dir"])),
        ["? dir/v.txt"]
    );
    assert_eq!(
        show(&list_from(&repo.root.join("dir"), "HEAD", false, &["."])),
        ["? dir/v.txt"]
    );
}

#[test]
fn ac8_untracked_files_from_a_subdirectory_without_paths_are_root_relative() {
    let _env = TestEnv::new();
    let repo = untracked_repo("ac8-subdir");
    repo.write("src/w.txt", b"untracked\n");
    assert_eq!(
        show(&list_from(&repo.root.join("src"), "HEAD", false, &[])),
        ["? dir/v.txt", "? src/w.txt", "? u.txt"]
    );
}

// AC9: binary files.

#[test]
fn ac9_nul_bytes_and_attributes_mark_binary_and_crlf_does_not() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac9-binary");
    repo.write(".gitattributes", b"fake.bin binary\nnodiff.dat -diff\n");
    for f in [
        "img.png",
        "fake.bin",
        "nodiff.dat",
        "crlf.txt",
        "plain.txt",
        "late.dat",
    ] {
        repo.write(f, b"first\n");
    }
    repo.git(&["add", "."]);
    commit(&repo, "add files");
    repo.write("img.png", b"\x89PNG\x00");
    repo.write("fake.bin", b"changed\n");
    repo.write("nodiff.dat", b"changed\n");
    repo.write("crlf.txt", b"a\r\nb\r\n");
    repo.write("plain.txt", b"changed\n");
    // A NUL after the first 8000 bytes does not make git treat the file as binary.
    let mut late = vec![b'a'; 8100];
    late.extend_from_slice(b"\x00\n");
    repo.write("late.dat", &late);

    let list = list_head(&repo);
    let binary: Vec<(String, bool)> = {
        let mut v: Vec<_> = list
            .entries
            .iter()
            .map(|e| (e.path.display().to_string(), e.binary))
            .collect();
        v.sort();
        v
    };
    let expect = |name: &str, bin: bool| (name.to_string(), bin);
    assert_eq!(
        binary,
        [
            expect("crlf.txt", false),
            expect("fake.bin", true),
            expect("img.png", true),
            expect("late.dat", false),
            expect("nodiff.dat", true),
            expect("plain.txt", false),
        ]
    );
}

#[test]
fn ac9_added_binary_file_is_binary() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac9-added");
    repo.write("new.png", b"\x89PNG\x00\x01");
    repo.git(&["add", "new.png"]);
    let list = list_head(&repo);
    assert_eq!(show(&list), ["A new.png"]);
    assert!(entry(&list, "new.png").binary);
}

#[test]
fn ac9_rename_records_are_read_correctly_and_keep_their_other_fields() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac9-rename");
    let mut data: Vec<u8> = (0..2000u32).map(|i| (i % 251) as u8 + 1).collect();
    data[10] = 0;
    repo.write("old.dat", &data);
    repo.write("old.txt", &lines(10));
    repo.write("zlast.txt", b"one\n");
    repo.git(&["add", "."]);
    commit(&repo, "add files");
    let text_id = text(repo.git(&["rev-parse", "HEAD:old.txt"]));
    repo.git(&["mv", "old.dat", "new.dat"]);
    repo.git(&["mv", "old.txt", "new.txt"]);
    data[1000] = 7;
    repo.write("new.dat", &data);
    let mut content = lines(10);
    content.extend_from_slice(b"appended\n");
    repo.write("new.txt", &content);
    // An entry after the renames must still be read from the right place.
    repo.write("zlast.txt", b"two\n");

    let list = list_head(&repo);
    assert_eq!(
        show(&list),
        [
            "M zlast.txt",
            "R old.dat -> new.dat",
            "R old.txt -> new.txt"
        ]
    );
    let t = entry(&list, "new.txt");
    assert!(!t.binary);
    assert_eq!(t.status, ChangeStatus::Renamed);
    assert_eq!(t.old_mode, Some(0o100644));
    assert_eq!(t.new_mode, Some(0o100644));
    assert_eq!(t.old_id, Some(text_id));
    assert!(entry(&list, "new.dat").binary);
    let last = entry(&list, "zlast.txt");
    assert!(!last.binary);
    assert_eq!(last.old_path, None);
}

#[test]
fn ac9_staged_binary_file_is_binary() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac9-staged");
    repo.write("img.png", b"first\n");
    repo.write("text.txt", b"first\n");
    repo.git(&["add", "."]);
    commit(&repo, "add files");
    repo.write("img.png", b"\x89PNG\x00");
    repo.write("text.txt", b"second\n");
    repo.git(&["add", "."]);
    let list = list_from(&repo.root, "HEAD", true, &[]);
    assert_eq!(show(&list), ["M img.png", "M text.txt"]);
    assert!(entry(&list, "img.png").binary);
    assert!(!entry(&list, "text.txt").binary);
}

#[test]
fn ac9_deleted_binary_file_is_binary() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac9-deleted");
    repo.write("img.png", b"\x89PNG\x00");
    repo.write("text.txt", b"text\n");
    repo.git(&["add", "."]);
    commit(&repo, "add files");
    fs::remove_file(repo.root.join("img.png")).expect("delete");
    fs::remove_file(repo.root.join("text.txt")).expect("delete");
    let list = list_head(&repo);
    assert_eq!(show(&list), ["D img.png", "D text.txt"]);
    assert!(entry(&list, "img.png").binary);
    assert!(!entry(&list, "text.txt").binary);
}

// AC10: paths exactly as on disk.

const ODD_NAMES: [&str; 4] = [
    "sp ace.txt",
    "tab\there.txt",
    "qu\"ote.txt",
    "new\nline.txt",
];

#[test]
fn ac10_unusual_paths_are_returned_exactly_as_on_disk() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac10-names");
    for name in ODD_NAMES {
        repo.write(name, b"one\n");
        repo.git(&["add", "--", name]);
    }
    commit(&repo, "add odd names");
    for name in ODD_NAMES {
        repo.write(name, b"two\n");
    }
    for name in ODD_NAMES {
        repo.write(&format!("u {name}"), b"untracked\n");
    }
    let list = list_head(&repo);
    let mut got: Vec<(char, Vec<u8>)> = list
        .entries
        .iter()
        .map(|e| (e.status.code(), e.path.as_os_str().as_bytes().to_vec()))
        .collect();
    got.sort();
    let mut want: Vec<(char, Vec<u8>)> = ODD_NAMES
        .iter()
        .map(|n| ('M', n.as_bytes().to_vec()))
        .chain(
            ODD_NAMES
                .iter()
                .map(|n| ('?', format!("u {n}").into_bytes())),
        )
        .collect();
    want.sort();
    assert_eq!(got, want);
}

// AC11: a repository with no commit.

#[test]
fn ac11_no_commit_empty_tree_base_lists_every_staged_file_as_added() {
    let _env = TestEnv::new();
    let tmp = TempDir::new("ac11-empty");
    let root = tmp.path().join("repo");
    fs::create_dir_all(root.join("d")).expect("create repo dir");
    git_in(&root, &["init", "-q", "-b", "main"]);
    fs::write(root.join("f"), b"one\n").expect("write");
    fs::write(root.join("d/g"), b"two\n").expect("write");
    git_in(&root, &["add", "f", "d/g"]);
    let empty_tree = text(git_in(&root, &["hash-object", "-t", "tree", "/dev/null"]));
    let list = list_from(&root, &empty_tree, true, &[]);
    assert_eq!(show(&list), ["A d/g", "A f"]);
    for e in &list.entries {
        assert_eq!(e.status, ChangeStatus::Added);
    }
}

// AC12: nothing to list.

#[test]
fn ac12_no_differences_is_an_empty_list_not_an_error() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac12-clean");
    assert!(list_head(&repo).entries.is_empty());
    assert!(list_from(&repo.root, "HEAD", true, &[]).entries.is_empty());
}

// AC13: type changes.

#[test]
fn ac13_regular_file_replaced_by_a_symlink_is_t_with_a_symlink_right_side() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac13-to-link");
    repo.write("f", b"one\n");
    repo.git(&["add", "f"]);
    commit(&repo, "add f");
    fs::remove_file(repo.root.join("f")).expect("remove");
    symlink("README", repo.root.join("f")).expect("symlink");
    let list = list_head(&repo);
    assert_eq!(show(&list), ["T f"]);
    let e = entry(&list, "f");
    assert_eq!(e.status, ChangeStatus::TypeChanged);
    assert_eq!(e.old_mode, Some(0o100644));
    assert_eq!(e.new_mode, Some(0o120000));
}

#[test]
fn ac13_symlink_replaced_by_a_regular_file_is_t_with_a_regular_right_side() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac13-to-file");
    symlink("README", repo.root.join("l")).expect("symlink");
    repo.git(&["add", "l"]);
    commit(&repo, "add l");
    fs::remove_file(repo.root.join("l")).expect("remove");
    repo.write("l", b"now a file\n");
    let list = list_head(&repo);
    assert_eq!(show(&list), ["T l"]);
    let e = entry(&list, "l");
    assert_eq!(e.old_mode, Some(0o120000));
    assert_eq!(e.new_mode, Some(0o100644));
}

#[test]
fn ac13_regular_file_replaced_by_a_submodule_is_t_with_a_submodule_right_side() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac13-to-sub");
    repo.write("f", b"one\n");
    repo.git(&["add", "f"]);
    commit(&repo, "add f");
    fs::remove_file(repo.root.join("f")).expect("remove");
    nested_repo(&repo.root.join("f"));
    let list = list_head(&repo);
    assert_eq!(show(&list), ["T f"]);
    let e = entry(&list, "f");
    assert_eq!(e.old_mode, Some(0o100644));
    assert_eq!(e.new_mode, Some(0o160000));
}

// AC14: copies.

#[test]
fn ac14_copy_with_copies_enabled_has_its_source_and_compares_with_it() {
    let _env = TestEnv::new();
    let repo = copy_repo("ac14-copy");
    repo.git(&["config", "diff.renames", "copies"]);
    let list = list_head(&repo);
    assert_eq!(
        show(&list),
        ["C src/orig.rs -> src/copy.rs", "M src/orig.rs"]
    );
    let e = entry(&list, "src/copy.rs");
    assert_eq!(e.status, ChangeStatus::Copied);
    assert_eq!(e.old_path.as_deref(), Some(Path::new("src/orig.rs")));
    assert_eq!(e.old_mode, Some(0o100644));
    assert_eq!(e.new_mode, Some(0o100644));
    assert_eq!(
        e.old_id,
        Some(text(repo.git(&["rev-parse", "HEAD:src/orig.rs"])))
    );
    assert!(!e.binary);
}

// AC15: binary untracked files.

#[test]
fn ac15_untracked_binary_by_attributes_or_by_a_nul_in_the_first_8000_bytes() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac15-binary");
    repo.write(".gitattributes", b"attr.txt binary\nnodiff.txt -diff\n");
    repo.git(&["add", ".gitattributes"]);
    commit(&repo, "add attributes");
    repo.write("nul.dat", b"ab\x00cd\n");
    repo.write("attr.txt", b"plain text\n");
    repo.write("nodiff.txt", b"plain text\n");
    repo.write("text.txt", b"plain text\n");
    repo.write("crlf.txt", b"a\r\nb\r\n");
    let mut late = vec![b'a'; 8100];
    late.extend_from_slice(b"\x00\n");
    repo.write("late.dat", &late);

    let list = list_head(&repo);
    let mut got: Vec<(String, bool)> = list
        .entries
        .iter()
        .map(|e| (e.path.display().to_string(), e.binary))
        .collect();
    got.sort();
    let expect = |name: &str, bin: bool| (name.to_string(), bin);
    assert_eq!(
        got,
        [
            expect("attr.txt", true),
            expect("crlf.txt", false),
            expect("late.dat", false),
            expect("nodiff.txt", true),
            expect("nul.dat", true),
            expect("text.txt", false),
        ]
    );
}

#[test]
fn ac15_unreadable_untracked_file_is_listed_and_not_binary() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac15-unreadable");
    repo.write("locked.dat", b"ab\x00cd\n");
    repo.write("other.txt", b"text\n");
    let locked = repo.root.join("locked.dat");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");
    if fs::File::open(&locked).is_ok() {
        // Running as root: the file stays readable and the case cannot be shown.
        return;
    }
    let list = list_head(&repo);
    assert_eq!(show(&list), ["? locked.dat", "? other.txt"]);
    assert!(!entry(&list, "locked.dat").binary);
}

// AC16: untracked files are always listed and counted.

#[test]
fn ac16_untracked_files_are_counted_from_the_same_listing() {
    let _env = TestEnv::new();
    let repo = untracked_repo("ac16-count");
    repo.write("changed", b"one\n");
    repo.git(&["add", "changed"]);
    let list = list_head(&repo);
    assert_eq!(show(&list), ["? dir/v.txt", "? u.txt", "A changed"]);
    assert_eq!(list.untracked_count(), 2);
    let limited = list_from(&repo.root, "HEAD", false, &["dir"]);
    assert_eq!(limited.untracked_count(), 1);
    let clean = TestRepo::new("ac16-clean");
    assert_eq!(list_head(&clean).untracked_count(), 0);
}

// AC17: listing never writes the index.

#[test]
fn ac17_touched_but_unchanged_file_is_not_listed_and_the_index_is_not_rewritten() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac17-touched");
    touch_readme(&repo);
    let index = repo.root.join(".git/index");
    let before = fs::metadata(&index).expect("index");
    let bytes = fs::read(&index).expect("read index");
    let list = list_head(&repo);
    assert!(list.entries.is_empty(), "listed: {:?}", show(&list));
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
fn ac17_listing_succeeds_with_the_index_lock_held_by_another_process() {
    let _env = TestEnv::new();
    let repo = TestRepo::new("ac17-lock");
    repo.write("changed", b"one\n");
    repo.git(&["add", "changed"]);
    commit(&repo, "add changed");
    repo.write("changed", b"two\n");
    let without_lock = list_head(&repo);
    touch_readme(&repo);
    let lock = repo.root.join(".git/index.lock");
    fs::write(&lock, b"held by someone else").expect("create lock");
    let with_lock = list_head(&repo);
    assert_eq!(show(&with_lock), ["M changed"]);
    assert_eq!(with_lock, without_lock);
    assert_eq!(
        fs::read(&lock).expect("lock still exists"),
        b"held by someone else"
    );
}

// AC18: the rename option follows `diff.renames`.

#[test]
fn ac18_unset_or_true_pairs_a_moved_file_as_a_rename() {
    let _env = TestEnv::new();
    for setting in [None, Some("true")] {
        let repo = rename_repo("ac18-true");
        if let Some(value) = setting {
            repo.git(&["config", "diff.renames", value]);
        }
        assert_eq!(
            show(&list_head(&repo)),
            ["R src/moved.rs -> src/renamed.rs"],
            "diff.renames = {setting:?}"
        );
        // Copies are not looked for.
        let copy = copy_repo("ac18-true-copy");
        if let Some(value) = setting {
            copy.git(&["config", "diff.renames", value]);
        }
        assert_eq!(
            show(&list_head(&copy)),
            ["A src/copy.rs", "M src/orig.rs"],
            "diff.renames = {setting:?}"
        );
    }
}

#[test]
fn ac18_copies_and_copy_also_report_copies() {
    let _env = TestEnv::new();
    for value in ["copies", "copy"] {
        let copy = copy_repo("ac18-copies");
        copy.git(&["config", "diff.renames", value]);
        assert_eq!(
            show(&list_head(&copy)),
            ["C src/orig.rs -> src/copy.rs", "M src/orig.rs"],
            "diff.renames = {value}"
        );
        let renamed = rename_repo("ac18-copies-rename");
        renamed.git(&["config", "diff.renames", value]);
        assert_eq!(
            show(&list_head(&renamed)),
            ["R src/moved.rs -> src/renamed.rs"],
            "diff.renames = {value}"
        );
    }
}

#[test]
fn ac18_false_lists_a_moved_file_as_a_delete_plus_an_add() {
    let _env = TestEnv::new();
    let repo = rename_repo("ac18-false");
    repo.git(&["config", "diff.renames", "false"]);
    assert_eq!(
        show(&list_head(&repo)),
        ["A src/renamed.rs", "D src/moved.rs"]
    );
}

#[test]
fn ac18_an_empty_value_is_false_and_a_bare_key_is_true() {
    let _env = TestEnv::new();
    let empty = rename_repo("ac18-empty");
    empty.git(&["config", "diff.renames", ""]);
    assert_eq!(
        show(&list_head(&empty)),
        ["A src/renamed.rs", "D src/moved.rs"]
    );
    let bare = rename_repo("ac18-bare");
    let config = bare.root.join(".git/config");
    let mut text = fs::read(&config).expect("read config");
    text.extend_from_slice(b"[diff]\n\trenames\n");
    fs::write(&config, text).expect("write config");
    assert_eq!(
        show(&list_head(&bare)),
        ["R src/moved.rs -> src/renamed.rs"]
    );
}
