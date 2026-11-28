//! S022: `--no-index` sources, two files or two directories (D017, D021, D038, D048, D061, D063).
//!
//! No git is needed: the trees are plain temporary directories. The system temporary folder is
//! an argument, so the tests pass their own directory for it instead of changing the environment.
//! `TempDir` paths are canonical, so expected editable paths are plain joins. A row is written
//! `<code> <path>` in the assertions.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

#[allow(dead_code)]
mod common;

use common::{FakeGit, TempDir, TestEnv};
use mend_core::review::{NoIndexEntry, NoIndexError, NoIndexNote, NoIndexReview, load_no_index};

/// Writes `bytes` at `root/rel`, creating the parents.
fn put(root: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().expect("parent")).expect("create parent");
    fs::write(&p, bytes).expect("write file");
    p
}

/// Makes the directory `root/rel`.
fn dir(root: &Path, rel: &str) -> PathBuf {
    let p = root.join(rel);
    fs::create_dir_all(&p).expect("create dir");
    p
}

/// A symlink `root/rel` with the text `target`.
fn link(root: &Path, rel: &str, target: impl AsRef<Path>) -> PathBuf {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().expect("parent")).expect("create parent");
    symlink(target, &p).expect("create symlink");
    p
}

/// `left/` and `right/` under a new temporary root, with a separate folder standing for the
/// system temporary folder, which holds neither.
struct Trees {
    root: TempDir,
    temp: TempDir,
}

impl Trees {
    fn new(label: &str) -> Self {
        let root = TempDir::new(label);
        dir(root.path(), "left");
        dir(root.path(), "right");
        let temp = TempDir::new("systmp");
        Trees { root, temp }
    }

    fn left(&self) -> PathBuf {
        self.root.path().join("left")
    }

    fn right(&self) -> PathBuf {
        self.root.path().join("right")
    }

    fn load(&self) -> NoIndexReview {
        load_no_index(&self.left(), &self.right(), self.temp.path()).expect("load")
    }
}

fn rows(review: &NoIndexReview) -> Vec<String> {
    review
        .entries
        .iter()
        .map(|e| format!("{} {}", e.status.code(), e.path.display()))
        .collect()
}

fn entry<'a>(review: &'a NoIndexReview, path: &str) -> &'a NoIndexEntry {
    review
        .entries
        .iter()
        .find(|e| e.path == Path::new(path))
        .unwrap_or_else(|| panic!("no entry {path}: {:?}", rows(review)))
}

fn load_files(left: &Path, right: &Path, temp: &Path) -> NoIndexReview {
    load_no_index(left, right, temp).expect("load files")
}

/// 9000 bytes of `a`, with a NUL at each of `nuls`.
fn bytes_with_nul(len: usize, nuls: &[usize]) -> Vec<u8> {
    let mut v = vec![b'a'; len];
    for &n in nuls {
        v[n] = 0;
    }
    v
}

// AC1

#[test]
fn ac1_two_files_give_one_entry_without_sidebar() {
    let t = TempDir::new("ac1");
    let l = put(t.path(), "old.txt", b"one\n");
    let r = put(t.path(), "new.txt", b"two\n");
    let review = load_files(&l, &r, Path::new("/nonexistent-tmp"));
    assert!(!review.sidebar);
    assert_eq!(review.entries.len(), 1);
    let e = &review.entries[0];
    assert_eq!(e.left_path, l);
    assert_eq!(e.right_path, r);
    assert_eq!(e.left, b"one\n");
    assert_eq!(e.right, b"two\n");
}

#[test]
fn ac1_identical_files_still_give_one_entry() {
    let t = TempDir::new("ac1same");
    let l = put(t.path(), "a.txt", b"same\n");
    let r = put(t.path(), "b.txt", b"same\n");
    let review = load_files(&l, &r, Path::new("/nonexistent-tmp"));
    assert!(!review.sidebar);
    assert_eq!(review.entries.len(), 1);
}

#[test]
fn ac1_two_directories_show_the_sidebar() {
    let t = Trees::new("ac1dir");
    put(&t.left(), "a.txt", b"1\n");
    put(&t.right(), "a.txt", b"2\n");
    assert!(t.load().sidebar);
}

// AC2

#[test]
fn ac2_dev_null_on_the_left_is_an_added_file() {
    let t = TempDir::new("ac2l");
    let r = put(t.path(), "new.txt", b"hello\n");
    let review = load_files(Path::new("/dev/null"), &r, Path::new("/nonexistent-tmp"));
    assert_eq!(review.entries.len(), 1);
    let e = &review.entries[0];
    assert_eq!(e.status.code(), 'A');
    assert_eq!(e.left_path, Path::new("/dev/null"));
    assert!(e.left.is_empty());
    assert_eq!(e.right, b"hello\n");
    assert_eq!(e.editable_path.as_deref(), Some(r.as_path()));
}

#[test]
fn ac2_dev_null_on_the_right_is_a_deleted_file() {
    let t = TempDir::new("ac2r");
    let l = put(t.path(), "old.txt", b"bye\n");
    let review = load_files(&l, Path::new("/dev/null"), Path::new("/nonexistent-tmp"));
    assert_eq!(review.entries.len(), 1);
    let e = &review.entries[0];
    assert_eq!(e.status.code(), 'D');
    assert_eq!(e.left, b"bye\n");
    assert_eq!(e.right_path, Path::new("/dev/null"));
    assert!(e.right.is_empty());
    assert_eq!(e.editable_path, None);
}

// AC3

#[test]
fn ac3_missing_right_file_is_a_read_error_with_exit_1() {
    let t = TempDir::new("ac3a");
    let l = put(t.path(), "old.txt", b"x\n");
    let missing = t.path().join("nope.txt");
    let err = load_no_index(&l, &missing, t.path()).expect_err("must fail");
    assert_eq!(err.exit_code(), 1);
    assert!(matches!(err, NoIndexError::Read { .. }));
    assert_eq!(
        err.to_string(),
        format!(
            "cannot read {}: No such file or directory",
            missing.display()
        )
    );
}

#[test]
fn ac3_missing_left_file_is_a_read_error_with_the_path_as_given() {
    let t = TempDir::new("ac3b");
    let r = put(t.path(), "new.txt", b"x\n");
    let err = load_no_index(Path::new("nope-s022.txt"), &r, t.path()).expect_err("must fail");
    assert_eq!(err.exit_code(), 1);
    assert_eq!(
        err.to_string(),
        "cannot read nope-s022.txt: No such file or directory"
    );
}

#[test]
fn ac3_missing_directory_is_a_read_error() {
    let t = Trees::new("ac3c");
    let missing = t.root.path().join("gone");
    let err = load_no_index(&t.left(), &missing, t.temp.path()).expect_err("must fail");
    assert_eq!(err.exit_code(), 1);
    assert_eq!(
        err.to_string(),
        format!(
            "cannot read {}: No such file or directory",
            missing.display()
        )
    );
}

#[test]
fn ac3_unreadable_file_is_a_read_error_with_the_reason() {
    let t = TempDir::new("ac3d");
    let l = put(t.path(), "old.txt", b"x\n");
    let r = put(t.path(), "new.txt", b"y\n");
    fs::set_permissions(&r, fs::Permissions::from_mode(0o000)).expect("chmod");
    if fs::read(&r).is_ok() {
        // The process is not subject to permissions (root): nothing to provoke here;
        // `ac3_a_path_through_a_file_is_a_read_error_with_the_reason` covers the reason.
        eprintln!("skipped: permissions are not enforced for this process");
        return;
    }
    let err = load_no_index(&l, &r, t.path()).expect_err("must fail");
    assert_eq!(err.exit_code(), 1);
    assert_eq!(
        err.to_string(),
        format!("cannot read {}: Permission denied", r.display())
    );
}

#[test]
fn ac3_a_path_through_a_file_is_a_read_error_with_the_reason() {
    let t = TempDir::new("ac3e");
    let l = put(t.path(), "old.txt", b"x\n");
    put(t.path(), "plain", b"y\n");
    let r = t.path().join("plain/new.txt");
    let err = load_no_index(&l, &r, t.path()).expect_err("must fail");
    assert_eq!(err.exit_code(), 1);
    assert_eq!(
        err.to_string(),
        format!("cannot read {}: Not a directory", r.display())
    );
}

// AC4

#[test]
fn ac4_file_against_directory_is_a_usage_error_with_exit_2() {
    let t = TempDir::new("ac4a");
    let f = put(t.path(), "file.txt", b"x\n");
    let d = dir(t.path(), "d");
    let err = load_no_index(&f, &d, t.path()).expect_err("must fail");
    assert_eq!(err.exit_code(), 2);
    assert!(matches!(err, NoIndexError::FileAgainstDirectory { .. }));
}

#[test]
fn ac4_directory_against_file_is_a_usage_error_with_exit_2() {
    let t = TempDir::new("ac4b");
    let f = put(t.path(), "file.txt", b"x\n");
    let d = dir(t.path(), "d");
    let err = load_no_index(&d, &f, t.path()).expect_err("must fail");
    assert_eq!(err.exit_code(), 2);
    assert!(!matches!(err, NoIndexError::Read { .. }));
}

// AC5

#[test]
fn ac5_difftool_layout_lists_deleted_modified_added_sorted_by_path() {
    let t = Trees::new("ac5");
    put(&t.left(), "del.txt", b"gone\n");
    put(&t.left(), "src/a.rs", b"fn a() {}\n");
    put(&t.right(), "src/a.rs", b"fn a() { 1 }\n");
    put(&t.right(), "new.txt", b"new\n");
    // The story's scenario lists `D del.txt`, `M src/a.rs`, `A new.txt`, which is not path
    // order (`new.txt` sorts before `src/a.rs`); AC5 says sorted by path.
    assert_eq!(rows(&t.load()), ["D del.txt", "A new.txt", "M src/a.rs"]);
}

#[test]
fn ac5_identical_files_are_not_listed() {
    let t = Trees::new("ac5same");
    put(&t.left(), "same.txt", b"same\n");
    put(&t.right(), "same.txt", b"same\n");
    put(&t.left(), "sub/diff.txt", b"1\n");
    put(&t.right(), "sub/diff.txt", b"2\n");
    assert_eq!(rows(&t.load()), ["M sub/diff.txt"]);
}

#[test]
fn ac5_entries_carry_paths_under_each_root_and_their_contents() {
    let t = Trees::new("ac5paths");
    put(&t.left(), "d/f.txt", b"old\n");
    put(&t.right(), "d/f.txt", b"new\n");
    let review = t.load();
    let e = entry(&review, "d/f.txt");
    assert_eq!(e.status.code(), 'M');
    assert_eq!(e.left_path, t.left().join("d/f.txt"));
    assert_eq!(e.right_path, t.right().join("d/f.txt"));
    assert_eq!(e.left, b"old\n");
    assert_eq!(e.right, b"new\n");
}

#[test]
fn ac5_an_empty_file_only_on_the_right_is_listed_as_added() {
    let t = Trees::new("ac5empty");
    put(&t.right(), "empty", b"");
    let review = t.load();
    assert_eq!(rows(&review), ["A empty"]);
    assert!(review.entries[0].left.is_empty());
    assert!(review.entries[0].right.is_empty());
}

#[test]
fn ac5_a_file_whose_content_differs_in_one_byte_is_modified() {
    let t = Trees::new("ac5byte");
    put(&t.left(), "f", b"abc");
    put(&t.right(), "f", b"abd");
    assert_eq!(rows(&t.load()), ["M f"]);
}

// AC6

#[test]
fn ac6_git_directories_are_skipped_at_any_depth_in_both_trees() {
    let t = Trees::new("ac6git");
    put(&t.left(), ".git/config", b"left\n");
    put(&t.right(), ".git/config", b"right\n");
    put(&t.right(), ".git/only-right", b"x\n");
    put(&t.left(), "sub/.git/HEAD", b"l\n");
    put(&t.right(), "sub/deep/.git/HEAD", b"r\n");
    put(&t.left(), "sub/keep.txt", b"1\n");
    put(&t.right(), "sub/keep.txt", b"2\n");
    assert_eq!(rows(&t.load()), ["M sub/keep.txt"]);
}

#[test]
fn ac6_gitignore_is_not_applied() {
    let t = Trees::new("ac6ignore");
    put(&t.left(), ".gitignore", b"ignored.txt\n");
    put(&t.right(), ".gitignore", b"ignored.txt\n");
    put(&t.left(), "ignored.txt", b"a\n");
    put(&t.right(), "ignored.txt", b"b\n");
    assert_eq!(rows(&t.load()), ["M ignored.txt"]);
}

#[test]
fn ac6_a_gitignore_file_is_itself_listed_when_it_differs() {
    let t = Trees::new("ac6file");
    put(&t.right(), ".gitignore", b"*.o\n");
    assert_eq!(rows(&t.load()), ["A .gitignore"]);
}

#[test]
fn ac6_a_directory_only_named_like_git_is_not_skipped() {
    let t = Trees::new("ac6name");
    put(&t.right(), ".github/ci.yml", b"x\n");
    put(&t.right(), "git/notes", b"y\n");
    assert_eq!(rows(&t.load()), ["A .github/ci.yml", "A git/notes"]);
}

// AC7

#[test]
fn ac7_a_nul_at_offset_7999_makes_a_directory_file_binary() {
    let t = Trees::new("ac7a");
    put(&t.left(), "f", b"text\n");
    put(&t.right(), "f", &bytes_with_nul(9000, &[7999]));
    assert!(entry(&t.load(), "f").binary);
}

#[test]
fn ac7_a_nul_at_offset_8000_does_not() {
    let t = Trees::new("ac7b");
    put(&t.left(), "f", b"text\n");
    put(&t.right(), "f", &bytes_with_nul(9000, &[8000]));
    assert!(!entry(&t.load(), "f").binary);
}

#[test]
fn ac7_the_limit_holds_for_a_file_of_exactly_8000_bytes() {
    let t = Trees::new("ac7c");
    put(&t.right(), "bin", &bytes_with_nul(8000, &[7999]));
    put(&t.right(), "txt", &bytes_with_nul(8001, &[8000]));
    let review = t.load();
    assert!(entry(&review, "bin").binary);
    assert!(!entry(&review, "txt").binary);
}

#[test]
fn ac7_a_nul_at_the_start_makes_a_file_binary_and_plain_text_is_not() {
    let t = Trees::new("ac7d");
    put(&t.right(), "bin", b"\0abc");
    put(&t.right(), "txt", b"abc\n");
    let review = t.load();
    assert!(entry(&review, "bin").binary);
    assert!(!entry(&review, "txt").binary);
}

#[test]
fn ac7_a_binary_file_only_on_the_left_is_binary() {
    let t = Trees::new("ac7e");
    put(&t.left(), "gone", &bytes_with_nul(9000, &[7999]));
    let review = t.load();
    assert_eq!(rows(&review), ["D gone"]);
    assert!(review.entries[0].binary);
}

// AC8

#[test]
fn ac8_the_left_side_is_never_editable() {
    let t = Trees::new("ac8left");
    put(&t.left(), "gone", b"x\n");
    let review = t.load();
    assert_eq!(rows(&review), ["D gone"]);
    assert_eq!(review.entries[0].editable_path, None);
}

#[test]
fn ac8_a_right_symlink_to_a_file_is_followed_and_the_target_is_editable() {
    let t = Trees::new("ac8dir");
    let work = TempDir::new("ac8work");
    let target = put(work.path(), "src/a.rs", b"fn a() { 1 }\n");
    put(&t.left(), "src/a.rs", b"fn a() {}\n");
    link(&t.right(), "src/a.rs", &target);
    let review = t.load();
    let e = entry(&review, "src/a.rs");
    assert_eq!(e.status.code(), 'M');
    assert_eq!(e.right, b"fn a() { 1 }\n");
    assert_eq!(e.editable_path.as_deref(), Some(target.as_path()));
    assert_eq!(e.note, None);
    // The link stays as it is.
    let l = t.right().join("src/a.rs");
    assert!(fs::symlink_metadata(&l).expect("meta").is_symlink());
    assert_eq!(fs::read_link(&l).expect("read link"), target);
}

#[test]
fn ac8_a_right_symlink_to_a_file_is_followed_in_file_mode() {
    let t = TempDir::new("ac8file");
    let work = TempDir::new("ac8filework");
    let target = put(work.path(), "real.txt", b"real\n");
    let l = put(t.path(), "old.txt", b"old\n");
    let r = link(t.path(), "new.txt", &target);
    let review = load_files(&l, &r, t.path().join("elsewhere").as_path());
    let e = &review.entries[0];
    assert_eq!(e.right, b"real\n");
    assert_eq!(e.editable_path.as_deref(), Some(target.as_path()));
    assert!(fs::symlink_metadata(&r).expect("meta").is_symlink());
}

#[test]
fn ac8_a_relative_right_symlink_resolves_to_its_target() {
    let t = Trees::new("ac8rel");
    put(&t.root.path().join("right"), "real/a.txt", b"real\n");
    link(&t.right(), "a.txt", "real/a.txt");
    let review = t.load();
    let e = entry(&review, "a.txt");
    assert_eq!(e.right, b"real\n");
    assert_eq!(
        e.editable_path.as_deref(),
        Some(t.right().join("real/a.txt").as_path())
    );
}

// AC9

#[test]
fn ac9_a_regular_right_file_in_the_temporary_folder_is_a_read_only_copy() {
    let tmp = TempDir::new("ac9tmp");
    let l = put(tmp.path(), "left/f.txt", b"old\n");
    let r = put(tmp.path(), "right/f.txt", b"new\n");
    let review = load_files(&l, &r, tmp.path());
    let e = &review.entries[0];
    assert_eq!(e.editable_path, None);
    assert_eq!(e.note, Some(NoIndexNote::TemporaryCopy));
    assert_eq!(NoIndexNote::TemporaryCopy.text(), "temporary copy");
}

#[test]
fn ac9_a_regular_right_file_elsewhere_is_editable() {
    let t = TempDir::new("ac9else");
    let tmp = TempDir::new("ac9other");
    let l = put(t.path(), "old.txt", b"old\n");
    let r = put(t.path(), "new.txt", b"new\n");
    let review = load_files(&l, &r, tmp.path());
    let e = &review.entries[0];
    assert_eq!(e.editable_path.as_deref(), Some(r.as_path()));
    assert_eq!(e.note, None);
}

#[test]
fn ac9_commit_against_commit_difftool_makes_every_right_file_a_temporary_copy() {
    let tmp = TempDir::new("ac9dir");
    let left = tmp.path().join("left");
    let right = tmp.path().join("right");
    put(&left, "src/a.rs", b"old\n");
    put(&right, "src/a.rs", b"new\n");
    put(&right, "added.txt", b"added\n");
    let review = load_no_index(&left, &right, tmp.path()).expect("load");
    assert_eq!(rows(&review), ["A added.txt", "M src/a.rs"]);
    for e in &review.entries {
        assert_eq!(e.editable_path, None, "{}", e.path.display());
        assert_eq!(e.note, Some(NoIndexNote::TemporaryCopy));
    }
}

#[test]
fn ac9_the_temporary_folder_is_compared_by_canonical_path() {
    // On macOS `/var` is a link to `/private/var`: a folder named through a link still holds
    // the file.
    let tmp = TempDir::new("ac9canon");
    let alias_root = TempDir::new("ac9alias");
    let alias = link(alias_root.path(), "alias", tmp.path());
    let l = put(tmp.path(), "left.txt", b"old\n");
    let r = put(tmp.path(), "right.txt", b"new\n");
    let by_alias = load_files(&l, &r, &alias);
    assert_eq!(by_alias.entries[0].note, Some(NoIndexNote::TemporaryCopy));
    assert_eq!(by_alias.entries[0].editable_path, None);
    // And the right file named through the link, the folder named plainly.
    let r_alias = alias.join("right.txt");
    let by_file_alias = load_files(&l, &r_alias, tmp.path());
    assert_eq!(by_file_alias.entries[0].editable_path, None);
}

#[test]
fn ac9_a_sibling_folder_with_the_same_prefix_is_not_the_temporary_folder() {
    let root = TempDir::new("ac9prefix");
    let tmp = dir(root.path(), "tmp");
    let l = put(root.path(), "old.txt", b"old\n");
    let r = put(root.path(), "tmp2/new.txt", b"new\n");
    let review = load_files(&l, &r, &tmp);
    assert_eq!(
        review.entries[0].editable_path.as_deref(),
        Some(r.as_path())
    );
}

// AC10

#[test]
fn ac10_a_symlink_in_the_temporary_folder_to_outside_is_editable() {
    let tmp = TempDir::new("ac10tmp");
    let work = TempDir::new("ac10work");
    let target = put(work.path(), "src/a.rs", b"new\n");
    let left = tmp.path().join("left");
    let right = tmp.path().join("right");
    put(&left, "src/a.rs", b"old\n");
    link(&right, "src/a.rs", &target);
    let review = load_no_index(&left, &right, tmp.path()).expect("load");
    let e = entry(&review, "src/a.rs");
    assert_eq!(e.editable_path.as_deref(), Some(target.as_path()));
    assert_eq!(e.note, None);
}

#[test]
fn ac10_difftool_mix_of_links_and_copies() {
    let tmp = TempDir::new("ac10mix");
    let work = TempDir::new("ac10mixwork");
    let target = put(work.path(), "equal.txt", b"new\n");
    let left = tmp.path().join("left");
    let right = tmp.path().join("right");
    put(&left, "equal.txt", b"old\n");
    put(&left, "copy.txt", b"old\n");
    link(&right, "equal.txt", &target);
    put(&right, "copy.txt", b"new\n");
    let review = load_no_index(&left, &right, tmp.path()).expect("load");
    assert_eq!(
        entry(&review, "equal.txt").editable_path.as_deref(),
        Some(target.as_path())
    );
    let copy = entry(&review, "copy.txt");
    assert_eq!(copy.editable_path, None);
    assert_eq!(copy.note, Some(NoIndexNote::TemporaryCopy));
}

#[test]
fn ac10_a_regular_file_in_the_temporary_folder_is_read_only_in_file_mode() {
    let tmp = TempDir::new("ac10file");
    let l = put(tmp.path(), "old.txt", b"old\n");
    let r = put(tmp.path(), "new.txt", b"new\n");
    let review = load_files(&l, &r, tmp.path());
    assert_eq!(review.entries[0].editable_path, None);
    assert_eq!(review.entries[0].note, Some(NoIndexNote::TemporaryCopy));
}

// AC11

#[test]
fn ac11_no_git_command_runs_and_nothing_needs_git_on_the_path() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    let t = Trees::new("ac11");
    put(&t.left(), "a.txt", b"1\n");
    put(&t.right(), "a.txt", b"2\n");
    let l = put(t.root.path(), "f1", b"x\n");
    let r = put(t.root.path(), "f2", b"y\n");
    assert_eq!(rows(&t.load()), ["M a.txt"]);
    assert_eq!(load_files(&l, &r, t.temp.path()).entries.len(), 1);
    assert!(fake.calls().is_empty(), "git ran: {:?}", fake.calls());

    // With an empty PATH there is no git at all.
    env.set("PATH", "");
    assert_eq!(rows(&t.load()), ["M a.txt"]);
    assert_eq!(load_files(&l, &r, t.temp.path()).entries.len(), 1);
}

// AC12

#[test]
fn ac12_file_contents_are_the_raw_bytes() {
    let t = TempDir::new("ac12");
    let left: &[u8] = b"\xEF\xBB\xBFone\r\ntwo\r\n";
    let right: &[u8] = b"caf\xC3\xA9\r\nbad \xFF\xFE\nno newline";
    let l = put(t.path(), "l", left);
    let r = put(t.path(), "r", right);
    let review = load_files(&l, &r, Path::new("/nonexistent-tmp"));
    assert_eq!(review.entries[0].left, left);
    assert_eq!(review.entries[0].right, right);
}

#[test]
fn ac12_directory_contents_are_the_raw_bytes() {
    let t = Trees::new("ac12dir");
    let left: &[u8] = b"\xEF\xBB\xBFone\r\n";
    let right: &[u8] = b"two \xFF\r\nthree\n";
    put(&t.left(), "f", left);
    put(&t.right(), "f", right);
    let review = t.load();
    let e = entry(&review, "f");
    assert_eq!(e.left, left);
    assert_eq!(e.right, right);
}

// AC13

#[test]
fn ac13_two_files_binary_at_offset_7999() {
    let t = TempDir::new("ac13a");
    let l = put(t.path(), "l", b"text\n");
    let r = put(t.path(), "r", &bytes_with_nul(9000, &[7999]));
    assert!(load_files(&l, &r, Path::new("/nonexistent-tmp")).entries[0].binary);
}

#[test]
fn ac13_two_files_not_binary_at_offset_8000() {
    let t = TempDir::new("ac13b");
    let l = put(t.path(), "l", b"text\n");
    let r = put(t.path(), "r", &bytes_with_nul(9000, &[8000]));
    assert!(!load_files(&l, &r, Path::new("/nonexistent-tmp")).entries[0].binary);
}

#[test]
fn ac13_two_files_binary_when_the_left_has_the_nul() {
    let t = TempDir::new("ac13c");
    let l = put(t.path(), "l", &bytes_with_nul(9000, &[100]));
    let r = put(t.path(), "r", b"text\n");
    assert!(load_files(&l, &r, Path::new("/nonexistent-tmp")).entries[0].binary);
}

#[test]
fn ac13_two_text_files_are_not_binary() {
    let t = TempDir::new("ac13d");
    let l = put(t.path(), "l", b"a\n");
    let r = put(t.path(), "r", b"b\n");
    assert!(!load_files(&l, &r, Path::new("/nonexistent-tmp")).entries[0].binary);
}

// AC14

#[test]
fn ac14_a_right_symlink_to_a_missing_target_is_a_broken_link() {
    let t = Trees::new("ac14a");
    put(&t.left(), "l", b"old\n");
    link(&t.right(), "l", "missing.txt");
    let review = t.load();
    let e = entry(&review, "l");
    assert_eq!(e.status.code(), 'M');
    assert_eq!(e.right, b"missing.txt");
    assert_eq!(e.editable_path, None);
    assert_eq!(e.note, Some(NoIndexNote::BrokenLink));
    assert_eq!(NoIndexNote::BrokenLink.text(), "broken link");
}

#[test]
fn ac14_a_right_symlink_to_a_directory_is_a_link_to_a_directory() {
    let t = Trees::new("ac14b");
    put(&t.left(), "l", b"old\n");
    put(&t.right(), "real/f.txt", b"x\n");
    put(&t.left(), "real/f.txt", b"x\n");
    link(&t.right(), "l", "real");
    let review = t.load();
    assert_eq!(rows(&review), ["M l"]);
    let e = &review.entries[0];
    assert_eq!(e.right, b"real");
    assert_eq!(e.editable_path, None);
    assert_eq!(e.note, Some(NoIndexNote::LinkToDirectory));
    assert_eq!(NoIndexNote::LinkToDirectory.text(), "link to a directory");
}

/// A fifo at `root/rel`, the special file the tests link to; `mkfifo` keeps them independent of
/// the host's `/dev`. It holds the environment lock, since `ac11` empties `PATH` meanwhile.
fn fifo(root: &Path, rel: &str) -> PathBuf {
    let p = root.join(rel);
    let _env = TestEnv::new();
    let status = std::process::Command::new("mkfifo")
        .arg(&p)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo failed");
    p
}

#[test]
fn ac14_a_right_symlink_to_a_special_file_is_a_link_to_a_special_file() {
    let t = Trees::new("ac14c");
    let special = fifo(t.root.path(), "pipe");
    put(&t.left(), "l", b"old\n");
    link(&t.right(), "l", &special);
    let review = t.load();
    let e = entry(&review, "l");
    assert_eq!(e.right, special.as_os_str().as_encoded_bytes());
    assert_eq!(e.editable_path, None);
    assert_eq!(e.note, Some(NoIndexNote::LinkToSpecialFile));
    assert_eq!(
        NoIndexNote::LinkToSpecialFile.text(),
        "link to a special file"
    );
}

#[test]
fn ac14_a_right_symlink_to_a_missing_target_is_a_broken_link_in_file_mode() {
    let t = TempDir::new("ac14fa");
    let l = put(t.path(), "old.txt", b"old\n");
    let r = link(t.path(), "new.txt", "missing.txt");
    let review = load_files(&l, &r, Path::new("/nonexistent-tmp"));
    assert!(!review.sidebar);
    assert_eq!(review.entries.len(), 1);
    let e = &review.entries[0];
    assert_eq!(e.status.code(), 'M');
    assert_eq!(e.right_path, r);
    assert_eq!(e.right, b"missing.txt");
    assert_eq!(e.editable_path, None);
    assert_eq!(e.note, Some(NoIndexNote::BrokenLink));
}

#[test]
fn ac14_a_right_symlink_to_a_special_file_in_file_mode() {
    let t = TempDir::new("ac14fc");
    let special = fifo(t.path(), "pipe");
    let l = put(t.path(), "old.txt", b"old\n");
    let r = link(t.path(), "new.txt", &special);
    let review = load_files(&l, &r, Path::new("/nonexistent-tmp"));
    let e = &review.entries[0];
    assert_eq!(e.right, special.as_os_str().as_encoded_bytes());
    assert_eq!(e.editable_path, None);
    assert_eq!(e.note, Some(NoIndexNote::LinkToSpecialFile));
}

#[test]
fn ac14_a_broken_right_link_added_in_the_temporary_folder_keeps_its_link_note() {
    let tmp = TempDir::new("ac14tmp");
    let left = tmp.path().join("left");
    let right = tmp.path().join("right");
    dir(&left, "");
    link(&right, "l", "missing.txt");
    let review = load_no_index(&left, &right, tmp.path()).expect("load");
    let e = entry(&review, "l");
    assert_eq!(e.status.code(), 'A');
    assert_eq!(e.right, b"missing.txt");
    assert_eq!(e.editable_path, None);
    assert_eq!(e.note, Some(NoIndexNote::BrokenLink));
}

// AC15

#[test]
fn ac15_a_left_symlink_is_compared_as_its_target_text() {
    let t = Trees::new("ac15a");
    put(&t.left(), "t.txt", b"content\n");
    put(&t.right(), "t.txt", b"content\n");
    link(&t.left(), "l", "t.txt");
    put(&t.right(), "l", b"other\n");
    let review = t.load();
    assert_eq!(rows(&review), ["M l"]);
    assert_eq!(review.entries[0].left, b"t.txt");
    assert_eq!(review.entries[0].right, b"other\n");
}

#[test]
fn ac15_a_left_symlink_is_not_followed_even_when_the_right_has_the_target_content() {
    let t = Trees::new("ac15b");
    put(&t.left(), "t.txt", b"content\n");
    put(&t.right(), "t.txt", b"content\n");
    link(&t.left(), "l", "t.txt");
    put(&t.right(), "l", b"content\n");
    assert_eq!(rows(&t.load()), ["M l"]);
}

#[test]
fn ac15_a_symlinked_directory_is_listed_as_a_link_and_not_descended_into() {
    let t = Trees::new("ac15c");
    put(&t.left(), "real/f.txt", b"x\n");
    put(&t.right(), "real/f.txt", b"x\n");
    link(&t.left(), "d", "real");
    let review = t.load();
    assert_eq!(rows(&review), ["D d"]);
    assert_eq!(review.entries[0].left, b"real");
}

#[test]
fn ac15_symlinked_directories_in_both_trees_compare_as_target_text() {
    let t = Trees::new("ac15d");
    for root in [t.left(), t.right()] {
        put(&root, "real/f.txt", b"x\n");
        put(&root, "other/f.txt", b"x\n");
    }
    link(&t.left(), "d", "real");
    link(&t.right(), "d", "other");
    let review = t.load();
    assert_eq!(rows(&review), ["M d"]);
    let e = &review.entries[0];
    assert_eq!(e.left, b"real");
    assert_eq!(e.right, b"other");
    assert_eq!(e.editable_path, None);
    assert_eq!(e.note, Some(NoIndexNote::LinkToDirectory));
}

#[test]
fn ac15_a_symlinked_directory_only_on_the_right_is_an_added_link() {
    let t = Trees::new("ac15e");
    put(&t.left(), "real/f.txt", b"x\n");
    put(&t.right(), "real/f.txt", b"x\n");
    link(&t.right(), "d", "real");
    let review = t.load();
    assert_eq!(rows(&review), ["A d"]);
    assert_eq!(review.entries[0].right, b"real");
    assert_eq!(review.entries[0].note, Some(NoIndexNote::LinkToDirectory));
}

#[test]
fn ac15_a_git_file_is_skipped_like_a_git_directory() {
    let t = Trees::new("ac15f");
    put(&t.left(), ".git", b"gitdir: ../a\n");
    put(&t.right(), ".git", b"gitdir: ../b\n");
    put(&t.right(), "sub/.git", b"gitdir: ../../c\n");
    put(&t.left(), "keep.txt", b"1\n");
    put(&t.right(), "keep.txt", b"2\n");
    assert_eq!(rows(&t.load()), ["M keep.txt"]);
}

// AC16

/// A unix socket at `root/rel`; the listener must live while the trees are loaded.
fn socket(root: &Path, rel: &str) -> std::os::unix::net::UnixListener {
    std::os::unix::net::UnixListener::bind(root.join(rel)).expect("bind socket")
}

#[test]
fn ac16_a_fifo_only_on_the_right_is_an_added_special_file() {
    let t = Trees::new("ac16a");
    fifo(&t.right(), "p");
    let review = t.load();
    assert_eq!(rows(&review), ["A p"]);
    let e = &review.entries[0];
    assert!(e.right.is_empty());
    assert_eq!(e.right_path, t.right().join("p"));
    assert_eq!(e.editable_path, None);
    assert_eq!(e.note, Some(NoIndexNote::SpecialFile));
    assert_eq!(e.left_note, None);
    assert_eq!(NoIndexNote::SpecialFile.text(), "special file");
}

#[test]
fn ac16_a_fifo_only_on_the_left_is_a_deleted_special_file() {
    let t = Trees::new("ac16b");
    fifo(&t.left(), "p");
    let review = t.load();
    assert_eq!(rows(&review), ["D p"]);
    let e = &review.entries[0];
    assert!(e.left.is_empty());
    assert_eq!(e.left_path, t.left().join("p"));
    assert_eq!(e.left_note, Some(NoIndexNote::SpecialFile));
    assert_eq!(e.note, None);
    assert_eq!(e.editable_path, None);
}

#[test]
fn ac16_a_right_fifo_against_a_left_file_is_modified() {
    let t = Trees::new("ac16c");
    put(&t.left(), "p", b"was a file\n");
    fifo(&t.right(), "p");
    let review = t.load();
    assert_eq!(rows(&review), ["M p"]);
    let e = &review.entries[0];
    assert_eq!(e.left, b"was a file\n");
    assert!(e.right.is_empty());
    assert_eq!(e.editable_path, None);
    assert_eq!(e.note, Some(NoIndexNote::SpecialFile));
    assert_eq!(e.left_note, None);
}

#[test]
fn ac16_a_left_fifo_against_a_right_file_is_modified_and_the_right_stays_editable() {
    let t = Trees::new("ac16d");
    fifo(&t.left(), "p");
    put(&t.right(), "p", b"now a file\n");
    let review = t.load();
    assert_eq!(rows(&review), ["M p"]);
    let e = &review.entries[0];
    assert!(e.left.is_empty());
    assert_eq!(e.left_note, Some(NoIndexNote::SpecialFile));
    assert_eq!(e.right, b"now a file\n");
    assert_eq!(e.editable_path, Some(t.right().join("p")));
    assert_eq!(e.note, None);
}

#[test]
fn ac16_a_fifo_against_an_empty_file_is_still_modified() {
    let t = Trees::new("ac16e");
    put(&t.left(), "p", b"");
    fifo(&t.right(), "p");
    put(&t.left(), "q", b"");
    fifo(&t.right(), "q2");
    fifo(&t.left(), "r");
    put(&t.right(), "r", b"");
    let review = t.load();
    assert_eq!(rows(&review), ["M p", "D q", "A q2", "M r"]);
}

#[test]
fn ac16_a_fifo_against_a_link_is_modified() {
    let t = Trees::new("ac16f");
    link(&t.left(), "p", "target.txt");
    fifo(&t.right(), "p");
    let review = t.load();
    assert_eq!(rows(&review), ["M p"]);
    let e = &review.entries[0];
    assert_eq!(e.left, b"target.txt");
    assert!(e.right.is_empty());
    assert_eq!(e.note, Some(NoIndexNote::SpecialFile));
}

#[test]
fn ac16_special_files_in_both_trees_are_not_listed() {
    let t = Trees::new("ac16g");
    fifo(&t.left(), "p");
    fifo(&t.right(), "p");
    dir(&t.left(), "sub");
    fifo(&t.left(), "sub/q");
    let _s = socket(&t.right(), "q");
    let _sub = dir(&t.right(), "sub");
    let _s2 = socket(&t.right(), "sub/q");
    put(&t.left(), "keep.txt", b"1\n");
    put(&t.right(), "keep.txt", b"2\n");
    assert_eq!(rows(&t.load()), ["M keep.txt", "A q"]);
}

#[test]
fn ac16_a_socket_is_a_special_file() {
    let t = Trees::new("ac16h");
    put(&t.left(), "s", b"x\n");
    let _s = socket(&t.right(), "s");
    let review = t.load();
    assert_eq!(rows(&review), ["M s"]);
    let e = &review.entries[0];
    assert!(e.right.is_empty());
    assert_eq!(e.note, Some(NoIndexNote::SpecialFile));
}

#[test]
fn ac16_regular_entries_carry_no_left_note() {
    let t = Trees::new("ac16i");
    put(&t.left(), "a", b"1\n");
    put(&t.right(), "a", b"2\n");
    let review = t.load();
    assert_eq!(review.entries[0].left_note, None);
}

// AC17

#[test]
fn ac17_a_right_link_to_a_directory_against_a_left_file_is_the_usage_error() {
    let t = TempDir::new("ac17a");
    let f = put(t.path(), "file.txt", b"x\n");
    dir(t.path(), "d");
    let l = link(t.path(), "to-d", "d");
    let err = load_no_index(&f, &l, Path::new("/nonexistent-tmp")).expect_err("must fail");
    assert_eq!(err.exit_code(), 2);
    assert!(matches!(err, NoIndexError::FileAgainstDirectory { .. }));
}
