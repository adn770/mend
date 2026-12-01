//! S059 AC18: the right side of a `--no-index` review at a path the review does not list, read
//! with the rules of S022 (D048, D063), and the disk record of a file that does not exist yet,
//! which saving creates.

use std::fs;
use std::path::{Path, PathBuf};

#[allow(dead_code)]
mod common;

use common::TempDir;
use mend_core::review::{
    CheckMoment, DiskCheck, DiskDecision, DiskFile, NoIndexNote, read_no_index_right,
};

/// Writes `bytes` at `root/rel`, creating its folders, and gives the full path.
fn put(root: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("a parent")).expect("create the parent");
    fs::write(&path, bytes).expect("write the fixture");
    path
}

/// A folder that is not the temporary folder given to the read.
fn elsewhere(root: &Path) -> PathBuf {
    let folder = root.join("not-the-temp-folder");
    fs::create_dir_all(&folder).expect("create the folder");
    folder
}

#[test]
fn ac18_a_regular_file_is_read_and_editable_at_its_path() {
    let tmp = TempDir::new("s059-right-regular");
    let path = put(tmp.path(), "right/a.txt", b"text\n");
    let right = read_no_index_right(&path, &elsewhere(tmp.path())).expect("read");
    assert_eq!(right.bytes, b"text\n");
    assert_eq!(right.editable_path, Some(path));
    assert_eq!(right.note, None);
}

#[test]
fn ac18_a_link_to_a_regular_file_is_followed_and_saving_writes_its_target() {
    let tmp = TempDir::new("s059-right-link");
    let target = put(tmp.path(), "work/real.txt", b"target\n");
    let link = tmp.path().join("right/a.txt");
    fs::create_dir_all(link.parent().expect("a parent")).expect("create the parent");
    std::os::unix::fs::symlink(&target, &link).expect("make the link");
    let right = read_no_index_right(&link, &elsewhere(tmp.path())).expect("read");
    assert_eq!(right.bytes, b"target\n");
    assert_eq!(right.editable_path, Some(target));
}

#[test]
fn ac18_a_broken_link_is_read_only_with_its_note() {
    let tmp = TempDir::new("s059-right-broken");
    let link = tmp.path().join("right/a.txt");
    fs::create_dir_all(link.parent().expect("a parent")).expect("create the parent");
    std::os::unix::fs::symlink(tmp.path().join("nowhere"), &link).expect("make the link");
    let right = read_no_index_right(&link, &elsewhere(tmp.path())).expect("read");
    assert_eq!(right.editable_path, None);
    assert_eq!(right.note, Some(NoIndexNote::BrokenLink));
}

#[test]
fn ac18_a_special_file_is_never_read_and_read_only() {
    let tmp = TempDir::new("s059-right-special");
    let path = tmp.path().join("fifo");
    let status = std::process::Command::new("mkfifo")
        .arg(&path)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo failed");
    let right = read_no_index_right(&path, &elsewhere(tmp.path())).expect("read");
    assert!(right.bytes.is_empty());
    assert_eq!(right.editable_path, None);
    assert_eq!(right.note, Some(NoIndexNote::SpecialFile));
}

#[test]
fn ac18_a_file_in_the_temporary_folder_is_a_read_only_temporary_copy() {
    let tmp = TempDir::new("s059-right-temp");
    let path = put(tmp.path(), "tmp/a.txt", b"copy\n");
    let right = read_no_index_right(&path, &tmp.path().join("tmp")).expect("read");
    assert_eq!(right.bytes, b"copy\n");
    assert_eq!(right.editable_path, None);
    assert_eq!(right.note, Some(NoIndexNote::TemporaryCopy));
}

#[test]
fn ac18_a_path_with_nothing_at_it_is_an_empty_side_saving_creates() {
    let tmp = TempDir::new("s059-right-missing");
    let path = tmp.path().join("right/gone.txt");
    let right = read_no_index_right(&path, &elsewhere(tmp.path())).expect("read");
    assert!(right.bytes.is_empty());
    assert_eq!(right.editable_path, Some(path));
    assert_eq!(right.note, None);
}

#[test]
fn ac18_an_absent_file_that_still_does_not_exist_is_unchanged() {
    let tmp = TempDir::new("s059-absent-unchanged");
    let mut file = DiskFile::absent(&tmp.path().join("gone.txt"));
    assert_eq!(file.check(), DiskCheck::Unchanged);
}

#[test]
fn ac18_saving_an_absent_file_goes_on_without_asking() {
    let tmp = TempDir::new("s059-absent-save");
    let mut file = DiskFile::absent(&tmp.path().join("gone.txt"));
    let report = file.decide(CheckMoment::BeforeSave, true);
    assert_eq!(report.decision, DiskDecision::Proceed);
    assert_eq!(report.message, None);
}

#[test]
fn ac18_an_absent_file_created_since_has_changed() {
    let tmp = TempDir::new("s059-absent-created");
    let mut file = DiskFile::absent(&tmp.path().join("gone.txt"));
    put(tmp.path(), "gone.txt", b"made elsewhere\n");
    assert_eq!(
        file.check(),
        DiskCheck::Changed {
            bytes: b"made elsewhere\n".to_vec()
        }
    );
}

#[test]
fn ac18_an_absent_file_records_the_write_that_creates_it() {
    let tmp = TempDir::new("s059-absent-written");
    let mut file = DiskFile::absent(&tmp.path().join("gone.txt"));
    put(tmp.path(), "gone.txt", b"saved\n");
    file.record_write(b"saved\n").expect("record the write");
    assert_eq!(file.check(), DiskCheck::Unchanged);
}
