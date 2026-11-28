//! S020: the recovery store (D043, D044, D048, D063). No git is needed: the store's root is a
//! temporary directory passed in, and `recovery_root` takes the two variables as arguments.
//!
//! The umask (AC5) is process wide, so the umask test runs this test binary again as a child
//! process under `sh -c 'umask …'`, as S018 does. Expected hashes were computed with
//! `printf %s <path> | shasum -a 256`.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

#[allow(dead_code)]
mod common;

use common::TempDir;
use mend_core::review::{
    FileForm, LineEndingStyle, RecoveryListing, RecoveryStore, SaveIo, SystemIo, encode,
    recovered_message, recovery_dir_name, recovery_root,
};

fn lf() -> FileForm {
    FileForm {
        line_ending: Some(LineEndingStyle::Lf),
        final_newline: true,
        bom: false,
    }
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("metadata").permissions().mode() & 0o7777
}

/// Every path under `dir` (directories included) with its content (`None` for directories).
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).expect("read dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                out.insert(path.clone(), None);
                stack.push(path);
            } else {
                out.insert(path.clone(), Some(fs::read(&path).expect("read")));
            }
        }
    }
    out
}

/// A `SaveIo` that writes only the first half of the bytes and then fails.
struct HalfWrite;

impl SaveIo for HalfWrite {
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        file.write_all(&bytes[..bytes.len() / 2])?;
        file.flush()?;
        Err(io::Error::other("simulated full device"))
    }
    fn set_owner(&self, path: &Path, uid: u32, gid: u32) -> io::Result<()> {
        SystemIo.set_owner(path, uid, gid)
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        SystemIo.sync_dir(dir)
    }
}

// AC1, AC15

#[test]
fn ac1_root_comes_from_xdg_state_home_when_set() {
    let root = recovery_root(Some(OsStr::new("/tmp/state")), Some(OsStr::new("/home/u")));
    assert_eq!(root, Some(PathBuf::from("/tmp/state/mend/recovery")));
}

#[test]
fn ac1_root_falls_back_to_home_local_state() {
    let root = recovery_root(None, Some(OsStr::new("/home/u")));
    assert_eq!(
        root,
        Some(PathBuf::from("/home/u/.local/state/mend/recovery"))
    );
}

#[test]
fn ac15_empty_xdg_state_home_is_ignored() {
    let root = recovery_root(Some(OsStr::new("")), Some(OsStr::new("/home/u")));
    assert_eq!(
        root,
        Some(PathBuf::from("/home/u/.local/state/mend/recovery"))
    );
}

#[test]
fn ac15_relative_xdg_state_home_is_ignored() {
    for relative in ["state", "./state", "../state"] {
        let root = recovery_root(Some(OsStr::new(relative)), Some(OsStr::new("/home/u")));
        assert_eq!(
            root,
            Some(PathBuf::from("/home/u/.local/state/mend/recovery")),
            "XDG_STATE_HOME={relative}"
        );
    }
}

#[test]
fn ac1_no_root_without_a_usable_home_or_xdg_state_home() {
    for (xdg, home) in [
        (None, None),
        (None, Some("")),
        (Some(""), None),
        (Some("relative"), None),
        (Some("relative"), Some("")),
    ] {
        assert_eq!(
            recovery_root(xdg.map(OsStr::new), home.map(OsStr::new)),
            None,
            "XDG_STATE_HOME={xdg:?} HOME={home:?}"
        );
    }
}

// AC2, AC11

#[test]
fn ac2_dir_name_is_stable_distinct_and_one_component() {
    let a = recovery_dir_name(Path::new("/home/u/src/mend"));
    let b = recovery_dir_name(Path::new("/home/u/src/other"));
    let nested = recovery_dir_name(Path::new("/home/u/a/b/c"));

    assert_eq!(a, recovery_dir_name(Path::new("/home/u/src/mend")));
    assert_ne!(a, b);
    for name in [&a, &b, &nested] {
        assert!(!name.contains('/'), "{name}");
        assert_eq!(Path::new(name).components().count(), 1, "{name}");
    }
}

#[test]
fn ac2_two_repositories_with_the_same_folder_name_get_different_subfolders() {
    let a = recovery_dir_name(Path::new("/home/u/one/mend"));
    let b = recovery_dir_name(Path::new("/home/u/two/mend"));
    assert_ne!(a, b);
}

#[test]
fn ac11_dir_name_is_folder_name_hyphen_and_16_hex_digits_of_the_sha256() {
    assert_eq!(
        recovery_dir_name(Path::new("/home/u/src/mend")),
        "mend-f3be13c26498efde"
    );
    assert_eq!(
        recovery_dir_name(Path::new("/home/u/src/other")),
        "other-ea9e0c6074aaee11"
    );
}

/// A path of exactly `len` bytes: `/r/aaa…/mend`.
fn path_of_len(len: usize) -> PathBuf {
    PathBuf::from(format!("/r/{}/mend", "a".repeat(len - 8)))
}

#[test]
fn ac11_hash_is_right_when_padding_spills_into_a_second_block() {
    // From 56 bytes on, the SHA-256 padding needs a second 64-byte block; 119 and 120 need three.
    for (len, hex) in [
        (55, "e96e83b4070f364e"),
        (56, "5b78f5c6b63f906e"),
        (63, "76ae1ec1328b99d2"),
        (64, "23d1ee946f947a39"),
        (119, "7af620aca20b15fd"),
        (120, "dfdd06b12ed4261b"),
    ] {
        let path = path_of_len(len);
        assert_eq!(path.as_os_str().len(), len);
        assert_eq!(
            recovery_dir_name(&path),
            format!("mend-{hex}"),
            "{len} bytes"
        );
    }
}

#[test]
fn ac2_store_dir_is_one_subfolder_of_the_root() {
    let root = Path::new("/state/mend/recovery");
    let store = RecoveryStore::new(root, Path::new("/home/u/src/mend"));
    assert_eq!(store.dir(), root.join("mend-f3be13c26498efde"));
}

// AC3

#[test]
fn ac3_copy_mirrors_the_relative_path_and_creates_its_folders() {
    let tmp = TempDir::new("s020-ac3");
    let root = tmp.path().join("root");
    let store = RecoveryStore::new(&root, Path::new("/home/u/src/mend"));

    store
        .write(Path::new("src/deep/a.rs"), "fn a() {}\n", &lf())
        .expect("write");

    let copy = root
        .join("mend-f3be13c26498efde")
        .join("src")
        .join("deep")
        .join("a.rs");
    assert_eq!(fs::read(copy).expect("read"), b"fn a() {}\n");
}

#[test]
fn ac3_relative_path_cannot_leave_the_subfolder() {
    let tmp = TempDir::new("s020-ac3-escape");
    let root = tmp.path().join("root");
    let store = RecoveryStore::new(&root, Path::new("/home/u/src/mend"));
    fs::create_dir_all(&root).expect("root");
    let outside = tmp.path().join("outside.txt");
    let absolute = tmp.path().join("absolute.txt");
    let before = snapshot(tmp.path());

    for rel in [
        Path::new("../../outside.txt"),
        Path::new("../outside.txt"),
        Path::new("src/../../outside.txt"),
        Path::new(""),
        &absolute,
    ] {
        assert!(
            store.write(rel, "x\n", &lf()).is_err(),
            "write of {} accepted",
            rel.display()
        );
    }

    assert!(!outside.exists());
    assert!(!absolute.exists());
    assert_eq!(snapshot(tmp.path()), before);
}

#[test]
fn ac3_delete_cannot_leave_the_subfolder() {
    let tmp = TempDir::new("s020-ac3-delete-escape");
    let root = tmp.path().join("root");
    let store = RecoveryStore::new(&root, Path::new("/home/u/src/mend"));
    store.write(Path::new("a.rs"), "a\n", &lf()).expect("w");
    let outside = tmp.path().join("outside.txt");
    fs::write(&outside, b"keep\n").expect("outside");
    fs::write(root.join("outside.txt"), b"keep root\n").expect("in root");
    let before = snapshot(tmp.path());

    for rel in [
        Path::new("../../outside.txt"),
        Path::new("../outside.txt"),
        Path::new("src/../../outside.txt"),
        Path::new(""),
        &outside,
    ] {
        assert!(
            store.delete(rel).is_err(),
            "delete of {} accepted",
            rel.display()
        );
    }

    assert_eq!(snapshot(tmp.path()), before);
}

// AC4

#[test]
fn ac4_second_write_replaces_the_first_copy_entirely() {
    let tmp = TempDir::new("s020-ac4");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    let rel = Path::new("a.rs");

    store
        .write(rel, "a long first copy\nwith two lines\n", &lf())
        .expect("first");
    store.write(rel, "short\n", &lf()).expect("second");

    assert_eq!(fs::read(store.dir().join(rel)).expect("read"), b"short\n");
}

#[test]
fn ac4_failed_write_leaves_the_previous_copy_intact_and_no_temporary_file() {
    let tmp = TempDir::new("s020-ac4b");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    let rel = Path::new("src/a.rs");
    store.write(rel, "old content\n", &lf()).expect("first");

    let result = store.write_with(rel, "a much longer new content\n", &lf(), &HalfWrite);

    assert!(result.is_err());
    assert_eq!(
        fs::read(store.dir().join(rel)).expect("read"),
        b"old content\n"
    );
    let names: Vec<_> = fs::read_dir(store.dir().join("src"))
        .expect("read dir")
        .map(|e| e.expect("entry").file_name())
        .collect();
    assert_eq!(names, [OsStr::new("a.rs")]);
}

#[test]
fn ac4_failed_first_write_leaves_no_copy() {
    let tmp = TempDir::new("s020-ac4c");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));

    let result = store.write_with(Path::new("a.rs"), "new content\n", &lf(), &HalfWrite);

    assert!(result.is_err());
    assert!(store.list().expect("list").copies.is_empty());
}

// AC5

const UMASK_DIR: &str = "MEND_S020_UMASK_DIR";
const UMASK_VALUE: &str = "MEND_S020_UMASK";

#[test]
fn ac5_copies_are_0600_and_folders_0700_whatever_the_umask() {
    let exe = std::env::current_exe().expect("test binary");
    for umask in ["000", "022", "077", "277"] {
        let dir = TempDir::new("s020-ac5-umask");
        let output = Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("umask {umask} && exec \"$0\" \"$@\""))
            .arg(&exe)
            .args([
                "--exact",
                "umask_child_writes_private_copies",
                "--test-threads=1",
            ])
            .env(UMASK_DIR, dir.path())
            .env(UMASK_VALUE, umask)
            .output()
            .expect("run child");
        assert!(
            output.status.success(),
            "child under umask {umask} failed:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            dir.path().join("child-ran").exists(),
            "child under umask {umask} did not run"
        );
    }
}

/// The child of `ac5_copies_are_0600_and_folders_0700_whatever_the_umask`; does nothing alone.
#[test]
fn umask_child_writes_private_copies() {
    let (Some(dir), Some(umask)) = (std::env::var_os(UMASK_DIR), std::env::var(UMASK_VALUE).ok())
    else {
        return;
    };
    let dir = PathBuf::from(dir);
    let umask = u32::from_str_radix(&umask, 8).expect("octal umask");

    let probe = dir.join("probe");
    fs::write(&probe, b"x").expect("probe");
    assert_eq!(
        mode(&probe),
        0o666 & !umask,
        "umask {umask:o} not in effect"
    );
    fs::remove_file(&probe).expect("remove probe");

    // The root and its parents do not exist yet: the store creates every one of them.
    let top = dir.join("state");
    let root = top.join("mend").join("recovery");
    let store = RecoveryStore::new(&root, Path::new("/home/u/src/mend"));
    store
        .write(Path::new("src/deep/a.rs"), "one\n", &lf())
        .expect("write");
    store
        .write(Path::new("src/deep/a.rs"), "two\n", &lf())
        .expect("rewrite");
    store
        .write(Path::new("b.rs"), "b\n", &lf())
        .expect("write b");

    for (path, content) in snapshot(&top) {
        let want = if content.is_none() { 0o700 } else { 0o600 };
        assert_eq!(
            mode(&path),
            want,
            "{} under umask {umask:o}",
            path.display()
        );
    }
    assert_eq!(mode(&top), 0o700, "state folder under umask {umask:o}");
    fs::write(dir.join("child-ran"), b"").expect("mark");
}

// AC6

#[test]
fn ac6_delete_removes_only_that_copy() {
    let tmp = TempDir::new("s020-ac6");
    let mend = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    let other = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/other"));
    mend.write(Path::new("a.rs"), "a\n", &lf()).expect("a");
    mend.write(Path::new("src/b.rs"), "b\n", &lf()).expect("b");
    other
        .write(Path::new("a.rs"), "other\n", &lf())
        .expect("other");

    mend.delete(Path::new("a.rs")).expect("delete");

    let listed: Vec<_> = mend
        .list()
        .expect("list")
        .copies
        .into_iter()
        .map(|c| c.path)
        .collect();
    assert_eq!(listed, [PathBuf::from("src/b.rs")]);
    assert!(!mend.dir().join("a.rs").exists());
    let theirs = other.list().expect("list other").copies;
    assert_eq!(theirs.len(), 1);
    assert_eq!(theirs[0].content, b"other\n");
}

#[test]
fn ac6_deleting_a_missing_copy_is_not_an_error() {
    let tmp = TempDir::new("s020-ac6b");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));

    // No subfolder at all.
    store.delete(Path::new("a.rs")).expect("no subfolder");
    // A subfolder without that copy, and a copy already deleted.
    store.write(Path::new("b.rs"), "b\n", &lf()).expect("b");
    store.delete(Path::new("a.rs")).expect("missing copy");
    store.delete(Path::new("b.rs")).expect("first delete");
    store.delete(Path::new("b.rs")).expect("second delete");

    assert!(store.list().expect("list").copies.is_empty());
}

// AC7

#[test]
fn ac7_list_gives_path_and_content_sorted_by_path() {
    let tmp = TempDir::new("s020-ac7");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    store
        .write(Path::new("src/deep/a.rs"), "deep\n", &lf())
        .expect("w");
    store.write(Path::new("src/b.rs"), "b\n", &lf()).expect("w");
    store.write(Path::new("a.rs"), "a\n", &lf()).expect("w");

    let listed = store.list().expect("list").copies;

    let paths: Vec<_> = listed.iter().map(|c| c.path.clone()).collect();
    assert_eq!(
        paths,
        [
            PathBuf::from("a.rs"),
            PathBuf::from("src/b.rs"),
            PathBuf::from("src/deep/a.rs")
        ]
    );
    let contents: Vec<_> = listed.iter().map(|c| c.content.clone()).collect();
    assert_eq!(
        contents,
        [b"a\n".to_vec(), b"b\n".to_vec(), b"deep\n".to_vec()]
    );
}

#[test]
fn ac7_no_copies_or_no_subfolder_gives_an_empty_list() {
    let tmp = TempDir::new("s020-ac7b");
    let store = RecoveryStore::new(&tmp.path().join("missing-root"), Path::new("/r"));
    assert!(store.list().expect("missing root").copies.is_empty());

    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    assert!(store.list().expect("no subfolder").copies.is_empty());

    fs::create_dir_all(store.dir()).expect("empty subfolder");
    assert!(store.list().expect("empty subfolder").copies.is_empty());
}

#[test]
fn ac7_copies_of_another_repository_never_appear() {
    let tmp = TempDir::new("s020-ac7c");
    let mend = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    let other = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/other"));
    mend.write(Path::new("a.rs"), "mend a\n", &lf()).expect("w");
    other
        .write(Path::new("a.rs"), "other a\n", &lf())
        .expect("w");
    other
        .write(Path::new("z.rs"), "other z\n", &lf())
        .expect("w");

    let listed = mend.list().expect("list").copies;

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].path, PathBuf::from("a.rs"));
    assert_eq!(listed[0].content, b"mend a\n");
    assert_eq!(other.list().expect("list other").copies.len(), 2);
}

#[test]
fn ac7_temporary_files_of_an_interrupted_write_are_not_listed_or_counted() {
    let tmp = TempDir::new("s020-ac7d");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    store.write(Path::new("a.rs"), "a\n", &lf()).expect("w");
    store
        .write(Path::new(".gitignore"), "target\n", &lf())
        .expect("w");
    store.write(Path::new("src/b.rs"), "b\n", &lf()).expect("w");
    // What a write killed before its rename leaves behind.
    fs::write(store.dir().join(".a.rs.mend-save-4242-7.tmp"), b"a ha").expect("temp");
    fs::write(store.dir().join("src/.b.rs.mend-save-1-0.tmp"), b"").expect("temp");
    fs::write(store.dir().join("src/.new.rs.mend-save-9-12.tmp"), b"n").expect("temp");

    let paths: Vec<_> = store
        .list()
        .expect("list")
        .copies
        .into_iter()
        .map(|c| c.path)
        .collect();

    assert_eq!(
        paths,
        [
            PathBuf::from(".gitignore"),
            PathBuf::from("a.rs"),
            PathBuf::from("src/b.rs")
        ]
    );
    assert_eq!(store.count().expect("count"), 3);
}

#[test]
fn ac7_symlinks_and_empty_folders_are_not_listed() {
    let tmp = TempDir::new("s020-ac7e");
    let outside = tmp.path().join("outside");
    fs::create_dir_all(&outside).expect("outside");
    fs::write(outside.join("o.rs"), b"outside\n").expect("o");
    let store = RecoveryStore::new(&tmp.path().join("root"), Path::new("/home/u/src/mend"));
    store.write(Path::new("a.rs"), "a\n", &lf()).expect("w");
    fs::create_dir_all(store.dir().join("empty/nested")).expect("empty");
    std::os::unix::fs::symlink(outside.join("o.rs"), store.dir().join("link.rs")).expect("ln");
    std::os::unix::fs::symlink(&outside, store.dir().join("linkdir")).expect("ln dir");

    let paths: Vec<_> = store
        .list()
        .expect("list")
        .copies
        .into_iter()
        .map(|c| c.path)
        .collect();

    assert_eq!(paths, [PathBuf::from("a.rs")]);
    assert_eq!(store.count().expect("count"), 1);
}

#[test]
fn ac7_a_failed_listing_names_the_path_and_keeps_its_cause() {
    let tmp = TempDir::new("s020-ac7f");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    // The subfolder's name is taken by a file, so it cannot be read as a folder.
    fs::write(store.dir(), b"not a folder").expect("file");

    let err = store.list().expect_err("list of a file");

    let message = err.to_string();
    assert!(
        message.contains(&store.dir().display().to_string()),
        "{message}"
    );
    assert!(std::error::Error::source(&err).is_some());
}

// AC8, AC14

#[test]
fn ac8_count_is_the_number_of_listed_copies_and_two_read_2_recovered_files() {
    let tmp = TempDir::new("s020-ac8");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    assert_eq!(store.count().expect("count"), 0);
    store.write(Path::new("a.rs"), "a\n", &lf()).expect("w");
    store.write(Path::new("src/b.rs"), "b\n", &lf()).expect("w");

    let count = store.count().expect("count");

    assert_eq!(count, 2);
    assert_eq!(count, store.list().expect("list").copies.len());
    assert_eq!(recovered_message(count), "2 recovered files");
}

#[test]
fn ac14_message_is_singular_for_one_and_plural_for_more() {
    assert_eq!(recovered_message(1), "1 recovered file");
    assert_eq!(recovered_message(2), "2 recovered files");
    assert_eq!(recovered_message(3), "3 recovered files");
    assert_eq!(recovered_message(12), "12 recovered files");
}

// AC9

#[test]
fn ac9_no_operation_touches_a_file_outside_the_root() {
    let tmp = TempDir::new("s020-ac9");
    let work = tmp.path().join("work");
    fs::create_dir_all(work.join("src")).expect("work");
    fs::write(work.join("src/a.rs"), b"real content\n").expect("real");
    fs::write(work.join("b.rs"), b"real b\n").expect("real b");
    let outside_before = snapshot(&work);
    let root = tmp.path().join("state").join("recovery");
    let store = RecoveryStore::new(&root, &work);

    // Copies of the very files that exist in the working tree.
    store
        .write(Path::new("src/a.rs"), "edited\n", &lf())
        .expect("write");
    store
        .write(Path::new("b.rs"), "edited b\n", &lf())
        .expect("write b");
    store
        .write(Path::new("src/a.rs"), "edited again\n", &lf())
        .expect("rewrite");
    let _ = store.list().expect("list");
    let _ = store.count().expect("count");
    store.delete(Path::new("b.rs")).expect("delete");
    store
        .delete(Path::new("missing.rs"))
        .expect("delete missing");

    assert_eq!(snapshot(&work), outside_before);
    let created: Vec<_> = snapshot(tmp.path())
        .into_keys()
        .filter(|p| !p.starts_with(&work))
        .collect();
    assert!(!created.is_empty());
    for path in created {
        assert!(
            path.starts_with(tmp.path().join("state")),
            "{} outside the root's tree",
            path.display()
        );
    }
}

#[test]
fn ac9_a_symlinked_folder_inside_the_subfolder_is_not_followed() {
    let tmp = TempDir::new("s020-ac9b");
    let outside = tmp.path().join("outside");
    fs::create_dir_all(&outside).expect("outside");
    fs::write(outside.join("b.rs"), b"real b\n").expect("b");
    let store = RecoveryStore::new(&tmp.path().join("root"), Path::new("/home/u/src/mend"));
    store.write(Path::new("a.rs"), "a\n", &lf()).expect("w");
    std::os::unix::fs::symlink(&outside, store.dir().join("src")).expect("ln");
    let before = snapshot(&outside);

    assert!(store.write(Path::new("src/a.rs"), "a\n", &lf()).is_err());
    assert!(
        store
            .write(Path::new("src/deep/a.rs"), "a\n", &lf())
            .is_err()
    );
    assert!(store.delete(Path::new("src/b.rs")).is_err());

    assert_eq!(snapshot(&outside), before);
}

// AC10, AC16

#[test]
fn ac10_no_index_subfolder_is_named_from_the_right_files_path() {
    let tmp = TempDir::new("s020-ac10");
    let right = Path::new("/home/u/b.txt");

    let store = RecoveryStore::for_no_index(tmp.path(), right);

    assert_eq!(store.dir(), tmp.path().join(recovery_dir_name(right)));
    assert_eq!(recovery_dir_name(right), "b.txt-9907c0dabf3f8a8e");
    // Another right file gives another subfolder.
    let other = RecoveryStore::for_no_index(tmp.path(), Path::new("/home/u/c.txt"));
    assert_ne!(store.dir(), other.dir());
}

#[test]
fn ac16_two_files_copy_is_named_like_the_right_file() {
    let tmp = TempDir::new("s020-ac16a");
    let store = RecoveryStore::for_no_index(tmp.path(), Path::new("/home/u/b.txt"));

    store
        .write(Path::new("b.txt"), "edited\n", &lf())
        .expect("write");

    let listed = store.list().expect("list").copies;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].path, PathBuf::from("b.txt"));
    assert_eq!(
        fs::read(tmp.path().join("b.txt-9907c0dabf3f8a8e/b.txt")).expect("read"),
        b"edited\n"
    );
}

#[test]
fn ac16_two_directories_copies_are_named_relative_to_the_right_directory() {
    let tmp = TempDir::new("s020-ac16b");
    let store = RecoveryStore::for_no_index(tmp.path(), Path::new("/home/u/right"));
    assert_eq!(store.dir(), tmp.path().join("right-f8b9137ccc9287e7"));

    store
        .write(Path::new("x.txt"), "x\n", &lf())
        .expect("write");
    store
        .write(Path::new("sub/y.txt"), "y\n", &lf())
        .expect("write");

    let paths: Vec<_> = store
        .list()
        .expect("list")
        .copies
        .into_iter()
        .map(|c| c.path)
        .collect();
    assert_eq!(paths, [PathBuf::from("sub/y.txt"), PathBuf::from("x.txt")]);
}

// AC12

#[test]
fn ac12_copy_holds_the_bytes_a_save_would_write() {
    let tmp = TempDir::new("s020-ac12");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    let crlf_bom = FileForm {
        line_ending: Some(LineEndingStyle::Crlf),
        final_newline: true,
        bom: true,
    };
    let no_final = FileForm {
        line_ending: Some(LineEndingStyle::Crlf),
        final_newline: false,
        bom: false,
    };

    store
        .write(Path::new("crlf.txt"), "a\nb\n", &crlf_bom)
        .expect("crlf");
    store
        .write(Path::new("nofinal.txt"), "a\nb", &no_final)
        .expect("nofinal");
    store
        .write(Path::new("lf.txt"), "a\nb\n", &lf())
        .expect("lf");

    let read = |name: &str| fs::read(store.dir().join(name)).expect("read");
    assert_eq!(read("crlf.txt"), b"\xEF\xBB\xBFa\r\nb\r\n");
    assert_eq!(read("nofinal.txt"), b"a\r\nb");
    assert_eq!(read("lf.txt"), b"a\nb\n");
    assert_eq!(read("crlf.txt"), encode("a\nb\n", &crlf_bom));
    // Listing gives those same bytes.
    let listed = store.list().expect("list").copies;
    let content = |name: &str| {
        listed
            .iter()
            .find(|c| c.path == Path::new(name))
            .map(|c| c.content.clone())
    };
    assert_eq!(
        content("crlf.txt"),
        Some(b"\xEF\xBB\xBFa\r\nb\r\n".to_vec())
    );
    assert_eq!(content("nofinal.txt"), Some(b"a\r\nb".to_vec()));
}

// AC13

#[test]
fn ac13_a_copy_found_at_start_up_is_kept_by_listing_and_by_a_next_run() {
    let tmp = TempDir::new("s020-ac13");
    let repo = Path::new("/home/u/src/mend");
    RecoveryStore::new(tmp.path(), repo)
        .write(Path::new("a.rs"), "unsaved\n", &lf())
        .expect("previous run");

    // The next run finds it, offers it, and quits without saving or discarding it. Finding and
    // counting delete nothing, and a later run finds it again.
    let run = RecoveryStore::new(tmp.path(), repo);
    assert_eq!(run.count().expect("count"), 1);
    assert_eq!(run.list().expect("list").copies.len(), 1);
    drop(run);

    let next = RecoveryStore::new(tmp.path(), repo);
    let listed = next.list().expect("list again").copies;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].content, b"unsaved\n");
}

// AC17

/// Sets `path`'s permission bits to `mode`; gives `false`, after printing a SKIPPED note and
/// restoring `restore`, when `path` can still be read (the tests run as root), so the caller skips.
fn make_unreadable(path: &Path, mode: u32, restore: u32) -> bool {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("chmod");
    let readable = if path.is_dir() {
        fs::read_dir(path).is_ok()
    } else {
        fs::read(path).is_ok()
    };
    if readable {
        fs::set_permissions(path, fs::Permissions::from_mode(restore)).expect("restore");
        println!(
            "SKIPPED: {} is readable without permission (running as root)",
            path.display()
        );
    }
    !readable
}

fn paths_of(listing: &RecoveryListing) -> Vec<PathBuf> {
    listing.copies.iter().map(|c| c.path.clone()).collect()
}

#[test]
fn ac17_an_unreadable_copy_is_named_and_the_readable_ones_are_listed() {
    let tmp = TempDir::new("s020-ac17a");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    store.write(Path::new("a.rs"), "a\n", &lf()).expect("w");
    store.write(Path::new("src/b.rs"), "b\n", &lf()).expect("w");
    store.write(Path::new("z.rs"), "z\n", &lf()).expect("w");
    let locked = store.dir().join("src/b.rs");
    if !make_unreadable(&locked, 0o000, 0o600) {
        return;
    }

    let listing = store.list();
    let count = store.count();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o600)).expect("restore");

    let listing = listing.expect("listing does not fail as a whole");
    assert_eq!(
        paths_of(&listing),
        [PathBuf::from("a.rs"), PathBuf::from("z.rs")]
    );
    assert_eq!(listing.copies[0].content, b"a\n");
    assert_eq!(listing.unreadable.len(), 1);
    assert_eq!(listing.unreadable[0].path, PathBuf::from("src/b.rs"));
    assert_eq!(
        listing.unreadable[0].error.kind(),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(count.expect("count does not fail as a whole"), 2);
}

#[test]
fn ac17_an_unreadable_folder_of_copies_is_named_and_the_readable_ones_are_listed() {
    let tmp = TempDir::new("s020-ac17b");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    store.write(Path::new("a.rs"), "a\n", &lf()).expect("w");
    store.write(Path::new("src/b.rs"), "b\n", &lf()).expect("w");
    store.write(Path::new("z.rs"), "z\n", &lf()).expect("w");
    let locked = store.dir().join("src");
    if !make_unreadable(&locked, 0o000, 0o700) {
        return;
    }

    let listing = store.list();
    let count = store.count();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).expect("restore");

    let listing = listing.expect("listing does not fail as a whole");
    assert_eq!(
        paths_of(&listing),
        [PathBuf::from("a.rs"), PathBuf::from("z.rs")]
    );
    assert_eq!(listing.unreadable.len(), 1);
    assert_eq!(listing.unreadable[0].path, PathBuf::from("src"));
    assert_eq!(
        listing.unreadable[0].error.kind(),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(count.expect("count does not fail as a whole"), 2);
}

#[test]
fn ac17_a_copy_that_vanishes_while_listing_is_skipped_without_a_message() {
    let tmp = TempDir::new("s020-ac17c");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    store.write(Path::new("a.rs"), "a\n", &lf()).expect("w");
    store.write(Path::new("src/b.rs"), "b\n", &lf()).expect("w");
    store.write(Path::new("z.rs"), "z\n", &lf()).expect("w");
    let vanishing = store.dir().join("src/b.rs");

    // Another mend deletes the copy after it was found and before it is read.
    let read = |path: &Path| {
        if path == vanishing {
            fs::remove_file(path)?;
        }
        fs::read(path)
    };
    let listing = store.list_with(&read).expect("list");

    assert_eq!(
        paths_of(&listing),
        [PathBuf::from("a.rs"), PathBuf::from("z.rs")]
    );
    assert!(listing.unreadable.is_empty(), "{:?}", listing.unreadable);
    assert!(!vanishing.exists());
}

#[test]
fn ac17_an_unreadable_store_folder_still_fails_the_listing() {
    let tmp = TempDir::new("s020-ac17d");
    let store = RecoveryStore::new(tmp.path(), Path::new("/home/u/src/mend"));
    store.write(Path::new("a.rs"), "a\n", &lf()).expect("w");
    if !make_unreadable(store.dir(), 0o000, 0o700) {
        return;
    }

    let listing = store.list();
    let count = store.count();
    fs::set_permissions(store.dir(), fs::Permissions::from_mode(0o700)).expect("restore");

    let err = listing.expect_err("listing of an unreadable store folder");
    assert!(
        err.to_string().contains(&store.dir().display().to_string()),
        "{err}"
    );
    assert!(count.is_err());
}
