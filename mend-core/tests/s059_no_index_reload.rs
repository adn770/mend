//! S059 AC15: a refresh reads both paths of a `--no-index` review again as at start-up, except a
//! left side that gives its contents only once, such as the pipe of a shell's `<(cmd)`, which
//! keeps the bytes it was read with (D048).

use std::fs;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

#[allow(dead_code)]
mod common;

use common::TempDir;
use mend_core::review::{load_no_index, reload_no_index};

/// Writes `bytes` at `root/rel` and gives the full path.
fn put(root: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
    let path = root.join(rel);
    fs::write(&path, bytes).expect("write the fixture");
    path
}

/// A folder that is not the temporary folder given to the read.
fn elsewhere(root: &Path) -> PathBuf {
    let folder = root.join("not-the-temp-folder");
    fs::create_dir_all(&folder).expect("create the folder");
    folder
}

/// A pipe holding `bytes`, its write end closed, named by its `/dev/fd` path as process
/// substitution names it; it can be read while the returned end is held.
fn pipe_holding(bytes: &[u8]) -> (std::io::PipeReader, PathBuf) {
    let (reader, mut writer) = std::io::pipe().expect("make a pipe");
    writer.write_all(bytes).expect("fill the pipe");
    drop(writer);
    let path = PathBuf::from(format!("/dev/fd/{}", reader.as_raw_fd()));
    (reader, path)
}

#[test]
fn ac15_a_left_pipe_keeps_the_bytes_it_was_read_with() {
    let tmp = TempDir::new("s059-reload-pipe");
    let right = put(tmp.path(), "new.txt", b"new\n");
    let temp = elsewhere(tmp.path());
    let (_pipe, left) = pipe_holding(b"old\n");
    let first = load_no_index(&left, &right, &temp).expect("load");
    assert_eq!(first.entries[0].left, b"old\n");
    let again = reload_no_index(&left, &right, &temp, first.entries.first()).expect("reload");
    assert_eq!(again.entries[0].left, b"old\n");
}

#[test]
fn ac15_a_regular_left_file_is_read_again() {
    let tmp = TempDir::new("s059-reload-regular");
    let left = put(tmp.path(), "old.txt", b"old\n");
    let right = put(tmp.path(), "new.txt", b"new\n");
    let temp = elsewhere(tmp.path());
    let first = load_no_index(&left, &right, &temp).expect("load");
    put(tmp.path(), "old.txt", b"changed\n");
    let again = reload_no_index(&left, &right, &temp, first.entries.first()).expect("reload");
    assert_eq!(again.entries[0].left, b"changed\n");
}

#[test]
fn ac15_the_right_side_is_read_again_beside_a_left_pipe() {
    let tmp = TempDir::new("s059-reload-right");
    let right = put(tmp.path(), "new.txt", b"new\n");
    let temp = elsewhere(tmp.path());
    let (_pipe, left) = pipe_holding(b"old\n");
    let first = load_no_index(&left, &right, &temp).expect("load");
    put(tmp.path(), "new.txt", b"changed\n");
    let again = reload_no_index(&left, &right, &temp, first.entries.first()).expect("reload");
    assert_eq!(again.entries[0].left, b"old\n");
    assert_eq!(again.entries[0].right, b"changed\n");
}

#[test]
fn ac15_two_directories_are_read_again_whatever_was_read_before() {
    let tmp = TempDir::new("s059-reload-dirs");
    fs::create_dir_all(tmp.path().join("left")).expect("left");
    fs::create_dir_all(tmp.path().join("right")).expect("right");
    put(tmp.path(), "left/a.txt", b"old\n");
    put(tmp.path(), "right/a.txt", b"new\n");
    let (left, right) = (tmp.path().join("left"), tmp.path().join("right"));
    let temp = elsewhere(tmp.path());
    let first = load_no_index(&left, &right, &temp).expect("load");
    put(tmp.path(), "left/a.txt", b"changed\n");
    let again = reload_no_index(&left, &right, &temp, first.entries.first()).expect("reload");
    assert_eq!(again.entries[0].left, b"changed\n");
}
