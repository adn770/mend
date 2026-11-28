//! S019: detecting changes on disk and reload rules (D018, D050, D058, D063). No real git is
//! needed. Modification times are set explicitly with `File::set_modified`, so tests never rely
//! on the clock or on timestamp granularity.

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[allow(dead_code)]
mod common;

use common::{FakeGit, TempDir, TestEnv};
use mend_core::review::{
    CheckMoment, DiskCheck, DiskDecision, DiskFile, DiskStamp, MessageLevel, ReloadPosition,
    SavedFile, StatusMessage, decode, reload_position,
};

/// A fixed modification time, `secs` seconds after the epoch plus a nanosecond part so the
/// precision is exercised.
fn at(secs: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::new(1_700_000_000 + secs, 123_456_789)
}

fn set_mtime(path: &Path, when: SystemTime) {
    let f = fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open for set_modified");
    f.set_modified(when).expect("set_modified");
}

/// Writes `bytes` at `root/rel` with the modification time `when`.
fn put(root: &Path, rel: &str, bytes: &[u8], when: SystemTime) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().expect("parent")).expect("create parent");
    fs::write(&p, bytes).expect("write fixture");
    set_mtime(&p, when);
}

/// The stamp the file system reports for `root/rel` right now.
fn disk_stamp(root: &Path, rel: &str) -> DiskStamp {
    let m = fs::metadata(root.join(rel)).expect("metadata");
    DiskStamp {
        modified: m.modified().expect("modified"),
        size: m.len(),
    }
}

/// A directory holding `rel` with `bytes` at time `at(0)`, and a `DiskFile` that has read it.
fn opened(rel: &str, bytes: &[u8]) -> (TempDir, DiskFile) {
    let dir = TempDir::new("s019");
    put(dir.path(), rel, bytes, at(0));
    let file = DiskFile::read(dir.path(), Path::new(rel)).expect("read");
    (dir, file)
}

fn error(text: &str) -> Option<StatusMessage> {
    Some(StatusMessage {
        level: MessageLevel::Error,
        text: text.to_string(),
    })
}

fn info(text: &str) -> StatusMessage {
    StatusMessage {
        level: MessageLevel::Info,
        text: text.to_string(),
    }
}

/// Makes `path` unreadable (mode 000) and restores it when dropped, so a temporary directory can
/// still be removed.
struct NoAccess(PathBuf, u32);

impl NoAccess {
    fn new(path: &Path) -> Self {
        let mode = fs::metadata(path).expect("metadata").permissions().mode();
        fs::set_permissions(path, fs::Permissions::from_mode(0o000)).expect("chmod");
        NoAccess(path.to_path_buf(), mode)
    }
}

impl Drop for NoAccess {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
    }
}

/// Whether permissions are not enforced for this process (root), so unreadable files cannot be
/// made.
fn permissions_ignored(path: &Path) -> bool {
    File::open(path).is_ok()
}

// AC1: reading or writing a file records its modification time and size as its stamp.

#[test]
fn ac1_reading_a_file_records_its_modification_time_and_size() {
    let (dir, file) = opened("a.txt", b"one\ntwo\n");
    let stamp = file.stamp();
    assert_eq!(stamp.modified, at(0));
    assert_eq!(stamp.size, 8);
    assert_eq!(stamp, disk_stamp(dir.path(), "a.txt"));
}

#[test]
fn ac1_writing_a_file_records_its_new_stamp_and_bytes() {
    let (dir, mut file) = opened("a.txt", b"one\n");
    put(dir.path(), "a.txt", b"one\ntwo\nthree\n", at(5));
    file.record_write(b"one\ntwo\nthree\n").expect("record");
    let stamp = file.stamp();
    assert_eq!(stamp.modified, at(5));
    assert_eq!(stamp.size, 14);
    assert_eq!(stamp, disk_stamp(dir.path(), "a.txt"));
    // The bytes written are now the last ones mend knows: a touch with them is not a change.
    set_mtime(&dir.path().join("a.txt"), at(9));
    assert_eq!(file.check(), DiskCheck::Unchanged);
}

// AC2: equal modification time and size mean unchanged, without reading the file again.

#[test]
fn ac2_equal_stamp_is_unchanged_even_if_the_bytes_differ() {
    let (dir, mut file) = opened("a.txt", b"aaaa\n");
    // Same size, old modification time restored: not detected, by design.
    put(dir.path(), "a.txt", b"bbbb\n", at(0));
    assert_eq!(file.check(), DiskCheck::Unchanged);
    let report = file.decide(CheckMoment::Shown, false);
    assert_eq!(report.decision, DiskDecision::Proceed);
}

// AC3: a different modification time or size means read again and compare the bytes.

#[test]
fn ac3_touched_file_with_identical_bytes_is_unchanged() {
    let (dir, mut file) = opened("a.txt", b"aaaa\n");
    set_mtime(&dir.path().join("a.txt"), at(7));
    assert_eq!(file.check(), DiskCheck::Unchanged);
    assert_eq!(file.stamp().modified, at(7));
    assert_eq!(file.stamp(), disk_stamp(dir.path(), "a.txt"));
}

#[test]
fn ac3_new_stamp_is_recorded_so_the_next_check_does_not_read_again() {
    let (dir, mut file) = opened("a.txt", b"aaaa\n");
    set_mtime(&dir.path().join("a.txt"), at(7));
    assert_eq!(file.check(), DiskCheck::Unchanged);
    // Same size, the recorded (new) time restored: only a stamp match explains `Unchanged`.
    put(dir.path(), "a.txt", b"bbbb\n", at(7));
    assert_eq!(file.check(), DiskCheck::Unchanged);
}

#[test]
fn ac3_a_different_size_is_read_again_and_compared() {
    let (dir, mut file) = opened("a.txt", b"aaaa\n");
    // The modification time is the old one, but the size differs: the file is read again.
    put(dir.path(), "a.txt", b"aaaa\nmore\n", at(0));
    assert_eq!(
        file.check(),
        DiskCheck::Changed {
            bytes: b"aaaa\nmore\n".to_vec()
        }
    );
}

// AC4: different bytes give `Changed` with the new bytes.

#[test]
fn ac4_different_bytes_give_changed_with_the_new_bytes() {
    let (dir, mut file) = opened("a.txt", b"aaaa\n");
    put(dir.path(), "a.txt", b"bbbb\n", at(3));
    assert_eq!(
        file.check(),
        DiskCheck::Changed {
            bytes: b"bbbb\n".to_vec()
        }
    );
}

#[test]
fn ac4_bytes_are_returned_raw_not_decoded() {
    let (dir, mut file) = opened("a.txt", b"aaaa\n");
    let raw = b"\xef\xbb\xbfcaf\xe9\r\n";
    put(dir.path(), "a.txt", raw, at(3));
    assert_eq!(
        file.check(),
        DiskCheck::Changed {
            bytes: raw.to_vec()
        }
    );
}

// AC5: without unsaved edits a changed file is reloaded silently, shown or before saving.

#[test]
fn ac5_changed_file_without_edits_reloads_silently_when_shown() {
    let (dir, mut file) = opened("src/a.rs", b"fn  main( ){}\n");
    put(dir.path(), "src/a.rs", b"fn main() {}\n", at(4));
    let new_stamp = disk_stamp(dir.path(), "src/a.rs");
    let report = file.decide(CheckMoment::Shown, false);
    assert_eq!(
        report.decision,
        DiskDecision::ReloadSilently {
            bytes: b"fn main() {}\n".to_vec(),
            stamp: new_stamp,
            message: info("reloaded src/a.rs"),
        }
    );
}

#[test]
fn ac5_changed_file_without_edits_reloads_silently_before_saving() {
    let (dir, mut file) = opened("src/a.rs", b"old\n");
    put(dir.path(), "src/a.rs", b"new\n", at(4));
    let new_stamp = disk_stamp(dir.path(), "src/a.rs");
    let report = file.decide(CheckMoment::BeforeSave, false);
    assert_eq!(
        report.decision,
        DiskDecision::ReloadSilently {
            bytes: b"new\n".to_vec(),
            stamp: new_stamp,
            message: info("reloaded src/a.rs"),
        }
    );
}

#[test]
fn ac5_unchanged_file_without_edits_proceeds() {
    let (_dir, mut file) = opened("a.txt", b"x\n");
    assert_eq!(
        file.decide(CheckMoment::Shown, false).decision,
        DiskDecision::Proceed
    );
    assert_eq!(
        file.decide(CheckMoment::BeforeSave, false).decision,
        DiskDecision::Proceed
    );
}

#[test]
fn ac5_a_silent_reload_records_the_new_stamp_and_bytes_so_it_happens_once() {
    let (dir, mut file) = opened("src/a.rs", b"old\n");
    put(dir.path(), "src/a.rs", b"new, longer\n", at(4));
    let new_stamp = disk_stamp(dir.path(), "src/a.rs");
    let first = file.decide(CheckMoment::Shown, false);
    assert!(matches!(
        first.decision,
        DiskDecision::ReloadSilently { .. }
    ));
    assert_eq!(file.stamp(), new_stamp);
    let second = file.decide(CheckMoment::Shown, false);
    assert_eq!(second.decision, DiskDecision::Proceed);
    assert_eq!(second.message, None);
    // The reloaded bytes are now the last ones mend read: a touch with them is not a change.
    set_mtime(&dir.path().join("src/a.rs"), at(9));
    assert_eq!(file.check(), DiskCheck::Unchanged);
    assert_eq!(
        file.decide(CheckMoment::BeforeSave, true).decision,
        DiskDecision::Proceed
    );
}

// AC6: with unsaved edits, a changed file shown only warns; nothing is reloaded.

#[test]
fn ac6_changed_file_with_edits_warns_when_shown_and_reloads_nothing() {
    let (dir, mut file) = opened("a.txt", b"old\n");
    let before = file.stamp();
    put(dir.path(), "a.txt", b"new, longer\n", at(4));
    let report = file.decide(CheckMoment::Shown, true);
    assert_eq!(report.decision, DiskDecision::WarnChangedOnDisk);
    // The recorded state is untouched: the disk still differs from what mend last read.
    assert_eq!(file.stamp(), before);
    assert_eq!(
        file.check(),
        DiskCheck::Changed {
            bytes: b"new, longer\n".to_vec()
        }
    );
}

// AC7: with unsaved edits, just before saving, a changed file asks; an unchanged one proceeds.

#[test]
fn ac7_changed_file_with_edits_asks_before_saving() {
    let (dir, mut file) = opened("a.txt", b"old\n");
    put(dir.path(), "a.txt", b"changed elsewhere\n", at(4));
    let report = file.decide(CheckMoment::BeforeSave, true);
    assert_eq!(report.decision, DiskDecision::AskOverwriteReloadCancel);
}

#[test]
fn ac7_unchanged_file_with_edits_proceeds_before_saving() {
    let (dir, mut file) = opened("a.txt", b"old\n");
    // A touch with identical bytes is not a change.
    set_mtime(&dir.path().join("a.txt"), at(4));
    let report = file.decide(CheckMoment::BeforeSave, true);
    assert_eq!(report.decision, DiskDecision::Proceed);
}

// AC8: a silent reload keeps the cursor and first visible lines, clamped to the last line.

#[test]
fn ac8_cursor_line_is_clamped_to_a_shorter_file() {
    let p = reload_position(40, 30, 12);
    assert_eq!(
        p,
        ReloadPosition {
            cursor_line: 12,
            first_visible_line: 12
        }
    );
}

#[test]
fn ac8_cursor_line_stays_in_a_longer_file() {
    let p = reload_position(40, 30, 100);
    assert_eq!(
        p,
        ReloadPosition {
            cursor_line: 40,
            first_visible_line: 30
        }
    );
}

#[test]
fn ac8_first_visible_line_is_clamped_on_its_own() {
    let p = reload_position(5, 30, 12);
    assert_eq!(
        p,
        ReloadPosition {
            cursor_line: 5,
            first_visible_line: 12
        }
    );
}

#[test]
fn ac8_a_file_that_shrank_from_60_to_12_lines_puts_the_cursor_on_line_12() {
    // Scenario of the story: 60 lines before, 12 after, cursor on line 40.
    assert_eq!(reload_position(40, 1, 12).cursor_line, 12);
}

#[test]
fn ac8_an_empty_new_text_counts_as_one_line() {
    assert_eq!(
        reload_position(40, 30, 0),
        ReloadPosition {
            cursor_line: 1,
            first_visible_line: 1
        }
    );
}

#[test]
fn ac8_line_zero_is_raised_to_the_first_line() {
    assert_eq!(
        reload_position(0, 0, 12),
        ReloadPosition {
            cursor_line: 1,
            first_visible_line: 1
        }
    );
}

// AC9: a file written by mend, its stamp recorded after the write, is unchanged at the next check.

#[test]
fn ac9_file_written_by_mend_is_unchanged_at_the_next_check() {
    let dir = TempDir::new("s019-write");
    let path = dir.path().join("a.txt");
    put(dir.path(), "a.txt", b"one\n", at(0));
    let d = decode(b"one\n");
    let mut saved = SavedFile::new(path.clone(), d.text, d.form);
    let mut file = DiskFile::read(dir.path(), Path::new("a.txt")).expect("read");
    saved.save("one\ntwo\n").expect("save");
    file.record_write(b"one\ntwo\n").expect("record");
    assert_eq!(file.check(), DiskCheck::Unchanged);
    for moment in [CheckMoment::Shown, CheckMoment::BeforeSave] {
        for edits in [false, true] {
            assert_eq!(file.decide(moment, edits).decision, DiskDecision::Proceed);
        }
    }
}

// AC10: a check applies to one file and runs no git command.

#[test]
fn ac10_a_check_runs_no_git_command() {
    let mut env = TestEnv::new();
    let fake = FakeGit::install(&mut env);
    // The fake is the `git` this process would run: a probe call is recorded.
    std::process::Command::new("git")
        .arg("probe")
        .stdout(std::process::Stdio::null())
        .status()
        .expect("run the fake git");
    let probe = fake.calls();
    assert_eq!(probe.len(), 1);
    let (dir, mut file) = opened("a.txt", b"old\n");
    // Every kind of check: changed with and without edits, deleted, at both moments.
    put(dir.path(), "a.txt", b"new\n", at(4));
    file.check();
    file.decide(CheckMoment::Shown, true);
    file.decide(CheckMoment::BeforeSave, true);
    file.decide(CheckMoment::Shown, false);
    put(dir.path(), "a.txt", b"newer\n", at(6));
    file.decide(CheckMoment::BeforeSave, false);
    fs::remove_file(dir.path().join("a.txt")).expect("remove");
    file.check();
    file.decide(CheckMoment::Shown, true);
    file.decide(CheckMoment::BeforeSave, true);
    assert_eq!(fake.calls(), probe);
}

#[test]
fn ac10_a_check_does_not_look_at_other_files() {
    let (dir, mut file) = opened("a.txt", b"old\n");
    put(dir.path(), "other.txt", b"x\n", at(0));
    // Other files in the directory change or go away: a.txt is unaffected.
    fs::remove_file(dir.path().join("other.txt")).expect("remove");
    put(dir.path(), "b.txt", b"new\n", at(9));
    assert_eq!(file.check(), DiskCheck::Unchanged);
    // And the other way: a.txt changes while the directory's other files stay as they are.
    put(dir.path(), "a.txt", b"changed\n", at(5));
    assert_eq!(
        file.check(),
        DiskCheck::Changed {
            bytes: b"changed\n".to_vec()
        }
    );
    assert_eq!(
        fs::read(dir.path().join("b.txt")).expect("b untouched"),
        b"new\n"
    );
}

// AC11: a file with unsaved edits that changed on disk gives the error `<path> changed on disk`
// once per detection, and the title note while the condition lasts.

#[test]
fn ac11_changed_file_with_edits_gives_an_error_message_and_a_title_note() {
    let (dir, mut file) = opened("src/a.rs", b"old\n");
    assert_eq!(file.title_note(), None);
    put(dir.path(), "src/a.rs", b"new\n", at(4));
    let report = file.decide(CheckMoment::Shown, true);
    assert_eq!(report.message, error("src/a.rs changed on disk"));
    assert_eq!(file.title_note(), Some("changed on disk"));
}

#[test]
fn ac11_the_message_is_given_once_but_the_note_lasts() {
    let (dir, mut file) = opened("src/a.rs", b"old\n");
    put(dir.path(), "src/a.rs", b"new\n", at(4));
    let first = file.decide(CheckMoment::Shown, true);
    assert!(first.message.is_some());
    for _ in 0..2 {
        let again = file.decide(CheckMoment::Shown, true);
        assert_eq!(again.decision, DiskDecision::WarnChangedOnDisk);
        assert_eq!(again.message, None);
        assert_eq!(file.title_note(), Some("changed on disk"));
    }
}

#[test]
fn ac11_the_note_goes_when_the_disk_matches_what_mend_read_again() {
    let (dir, mut file) = opened("src/a.rs", b"old\n");
    put(dir.path(), "src/a.rs", b"new\n", at(4));
    file.decide(CheckMoment::Shown, true);
    assert_eq!(file.title_note(), Some("changed on disk"));
    // The other editor puts the original content back (with a new time).
    put(dir.path(), "src/a.rs", b"old\n", at(8));
    let report = file.decide(CheckMoment::Shown, true);
    assert_eq!(report.decision, DiskDecision::Proceed);
    assert_eq!(report.message, None);
    assert_eq!(file.title_note(), None);
}

#[test]
fn ac11_a_file_without_edits_gets_no_error_and_no_note() {
    let (dir, mut file) = opened("src/a.rs", b"old\n");
    put(dir.path(), "src/a.rs", b"new\n", at(4));
    let report = file.decide(CheckMoment::Shown, false);
    assert_eq!(report.message, None);
    assert_eq!(file.title_note(), None);
}

// AC12: a file deleted on disk is reported as deleted.

#[test]
fn ac12_a_deleted_file_is_reported_as_deleted() {
    let (dir, mut file) = opened("a.txt", b"old\n");
    fs::remove_file(dir.path().join("a.txt")).expect("remove");
    assert_eq!(file.check(), DiskCheck::Deleted);
}

#[test]
fn ac12_a_deleted_file_with_edits_warns_when_shown() {
    let (dir, mut file) = opened("src/a.rs", b"old\n");
    fs::remove_file(dir.path().join("src/a.rs")).expect("remove");
    let report = file.decide(CheckMoment::Shown, true);
    assert_eq!(report.decision, DiskDecision::WarnChangedOnDisk);
    assert_eq!(report.message, error("src/a.rs was deleted on disk"));
}

#[test]
fn ac12_saving_a_deleted_file_with_edits_asks_overwrite_reload_or_cancel() {
    let (dir, mut file) = opened("a.txt", b"old\n");
    fs::remove_file(dir.path().join("a.txt")).expect("remove");
    let report = file.decide(CheckMoment::BeforeSave, true);
    assert_eq!(report.decision, DiskDecision::AskOverwriteReloadCancel);
}

#[test]
fn ac12_a_deleted_file_without_edits_proceeds_with_no_message_or_note() {
    // D063: without unsaved edits a deletion is left to the refresh, like any change (S053).
    let (dir, mut file) = opened("src/a.rs", b"old\n");
    fs::remove_file(dir.path().join("src/a.rs")).expect("remove");
    for moment in [CheckMoment::Shown, CheckMoment::BeforeSave] {
        let report = file.decide(moment, false);
        assert_eq!(report.decision, DiskDecision::Proceed);
        assert_eq!(report.message, None);
        assert_eq!(file.title_note(), None);
    }
}

#[test]
fn ac12_the_deleted_message_is_given_once_and_has_no_changed_note() {
    let (dir, mut file) = opened("src/a.rs", b"old\n");
    fs::remove_file(dir.path().join("src/a.rs")).expect("remove");
    let first = file.decide(CheckMoment::Shown, true);
    assert_eq!(first.message, error("src/a.rs was deleted on disk"));
    assert_eq!(file.title_note(), None);
    for moment in [
        CheckMoment::Shown,
        CheckMoment::BeforeSave,
        CheckMoment::Shown,
    ] {
        let again = file.decide(moment, true);
        assert_eq!(again.message, None);
        assert_eq!(file.title_note(), None);
    }
}

#[test]
fn ac12_a_changed_file_then_deleted_gives_both_messages_in_turn() {
    let (dir, mut file) = opened("src/a.rs", b"old\n");
    put(dir.path(), "src/a.rs", b"new\n", at(4));
    let changed = file.decide(CheckMoment::Shown, true);
    assert_eq!(changed.message, error("src/a.rs changed on disk"));
    assert_eq!(file.title_note(), Some("changed on disk"));
    fs::remove_file(dir.path().join("src/a.rs")).expect("remove");
    let deleted = file.decide(CheckMoment::Shown, true);
    assert_eq!(deleted.decision, DiskDecision::WarnChangedOnDisk);
    assert_eq!(deleted.message, error("src/a.rs was deleted on disk"));
    // The file no longer exists, so it is not `changed on disk` any more.
    assert_eq!(file.title_note(), None);
    // Recreated with other bytes: a new detection of a change, with its message again.
    put(dir.path(), "src/a.rs", b"again\n", at(8));
    let recreated = file.decide(CheckMoment::BeforeSave, true);
    assert_eq!(recreated.decision, DiskDecision::AskOverwriteReloadCancel);
    assert_eq!(recreated.message, error("src/a.rs changed on disk"));
    assert_eq!(file.title_note(), Some("changed on disk"));
}

// AC13: a file that can no longer be read gives `cannot read <path>: <reason>`; the buffer stays.

#[test]
fn ac13_an_unreadable_file_gives_a_message_and_keeps_the_buffer() {
    let (dir, mut file) = opened("a.txt", b"old\n");
    let path: PathBuf = dir.path().join("a.txt");
    // A different size, so the file would have to be read again.
    put(dir.path(), "a.txt", b"new and longer\n", at(4));
    let _guard = NoAccess::new(&path);
    if permissions_ignored(&path) {
        eprintln!("SKIPPED: permissions are not enforced for this process (root)");
        return;
    }
    let reason = File::open(&path).expect_err("unreadable").to_string();
    assert_eq!(reason, "Permission denied (os error 13)");
    assert_eq!(
        file.check(),
        DiskCheck::Unreadable {
            reason: reason.clone()
        }
    );
    let before = file.stamp();
    for (moment, edits) in [
        (CheckMoment::Shown, false),
        (CheckMoment::Shown, true),
        (CheckMoment::BeforeSave, false),
    ] {
        let report = file.decide(moment, edits);
        assert_eq!(report.decision, DiskDecision::Proceed);
        assert_eq!(
            report.message.map(|m| m.text),
            Some(format!("cannot read a.txt: {reason}"))
        );
    }
    assert_eq!(file.stamp(), before);
}

#[test]
fn ac13_a_file_whose_folder_cannot_be_searched_gives_a_message_and_keeps_the_buffer() {
    // The file's metadata itself cannot be read, not only its content.
    let (dir, mut file) = opened("sub/a.txt", b"old\n");
    let sub = dir.path().join("sub");
    let path = sub.join("a.txt");
    let _guard = NoAccess::new(&sub);
    if permissions_ignored(&path) {
        eprintln!("SKIPPED: permissions are not enforced for this process (root)");
        return;
    }
    let reason = fs::metadata(&path).expect_err("unsearchable").to_string();
    assert_eq!(reason, "Permission denied (os error 13)");
    assert_eq!(
        file.check(),
        DiskCheck::Unreadable {
            reason: reason.clone()
        }
    );
    let before = file.stamp();
    for (moment, edits) in [(CheckMoment::Shown, true), (CheckMoment::BeforeSave, true)] {
        let report = file.decide(moment, edits);
        assert_eq!(report.decision, DiskDecision::Proceed);
        assert_eq!(
            report.message,
            error(&format!("cannot read sub/a.txt: {reason}"))
        );
        assert_eq!(file.title_note(), None);
    }
    assert_eq!(file.stamp(), before);
}
