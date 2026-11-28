//! S018: atomic saving, unchanged buffers, permissions, symlink targets (D017, D043, D048, D063).
//! No git is needed; the directories are plain temporary ones. The failing operations (a write
//! that stops part way, an owner that cannot be set) go through the `SaveIo` hooks; the real
//! `SystemIo` is used everywhere else. Tests that rely on a directory refusing writes return early
//! when the process is not subject to permissions (root).
//!
//! The umask (AC5) is process wide, so changing it among parallel tests would disturb them: the
//! umask test runs this test binary again as a child process under `sh -c 'umask …'`, one child
//! per umask. Changing an owner (AC10) needs root, so only "owner unchanged" is checked.

use std::cell::RefCell;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

#[allow(dead_code)]
mod common;

use common::TempDir;
use mend_core::review::{
    FileForm, LineEndingStyle, SaveError, SaveIo, SaveOutcome, SavedFile, SystemIo, decode,
};

/// Writes `bytes` at `path` and returns a `SavedFile` for it, with the baseline decoded from them.
fn open(path: &Path, bytes: &[u8]) -> (SavedFile, String) {
    fs::write(path, bytes).expect("write fixture");
    let d = decode(bytes);
    (
        SavedFile::new(path.to_path_buf(), d.text.clone(), d.form),
        d.text,
    )
}

fn lf_form() -> FileForm {
    FileForm {
        line_ending: Some(LineEndingStyle::Lf),
        final_newline: true,
        bom: false,
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .expect("read dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("chmod");
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("metadata").permissions().mode() & 0o7777
}

/// Gives `path` back mode 0755 when dropped, so a failing test does not leave a locked directory
/// that its `TempDir` cannot remove.
struct RestoreMode<'a>(&'a Path);

impl Drop for RestoreMode<'_> {
    fn drop(&mut self) {
        let _ = fs::set_permissions(self.0, fs::Permissions::from_mode(0o755));
    }
}

/// True when a directory with mode 0555 still lets this process create files (root).
fn permissions_not_enforced(dir: &Path) -> bool {
    set_mode(dir, 0o555);
    let probe = dir.join("probe-not-enforced");
    let created = fs::write(&probe, b"x").is_ok();
    let _ = fs::remove_file(&probe);
    set_mode(dir, 0o755);
    created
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

/// A `SaveIo` that fails after making the directory read-only, so the temporary file cannot be
/// removed afterwards.
struct FailAndLock(PathBuf);

impl SaveIo for FailAndLock {
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        file.write_all(&bytes[..1])?;
        set_mode(&self.0, 0o555);
        Err(io::Error::other("simulated failure"))
    }
    fn set_owner(&self, path: &Path, uid: u32, gid: u32) -> io::Result<()> {
        SystemIo.set_owner(path, uid, gid)
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        SystemIo.sync_dir(dir)
    }
}

/// A `SaveIo` whose owner change is refused after making the directory read-only, so the
/// temporary file cannot be removed before writing in place.
struct NoChownAndLock(PathBuf);

impl SaveIo for NoChownAndLock {
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }
    fn set_owner(&self, _path: &Path, _uid: u32, _gid: u32) -> io::Result<()> {
        set_mode(&self.0, 0o555);
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        SystemIo.sync_dir(dir)
    }
}

/// A `SaveIo` whose owner change is refused after making the target read-only, so the in-place
/// write cannot open it.
struct NoChownReadOnlyTarget(PathBuf);

impl SaveIo for NoChownReadOnlyTarget {
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }
    fn set_owner(&self, _path: &Path, _uid: u32, _gid: u32) -> io::Result<()> {
        set_mode(&self.0, 0o444);
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        SystemIo.sync_dir(dir)
    }
}

/// A `SaveIo` whose owner change fails for a reason other than permission (an I/O error).
struct ChownIoError;

impl SaveIo for ChownIoError {
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }
    fn set_owner(&self, _path: &Path, _uid: u32, _gid: u32) -> io::Result<()> {
        Err(io::Error::other("simulated I/O error"))
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        SystemIo.sync_dir(dir)
    }
}

/// A `SaveIo` whose owner change is refused, as for a file owned by somebody else.
struct NoChown;

impl SaveIo for NoChown {
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }
    fn set_owner(&self, _path: &Path, _uid: u32, _gid: u32) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        SystemIo.sync_dir(dir)
    }
}

/// A `SaveIo` that does the real operations and records each one in order. When the directory is
/// synced it also records what the target held and what the directory listed at that moment, so
/// a test can tell whether the rename had already happened.
struct Recording {
    target: PathBuf,
    sync_fails: bool,
    log: RefCell<Vec<String>>,
}

impl Recording {
    fn new(target: &Path, sync_fails: bool) -> Self {
        Recording {
            target: target.to_path_buf(),
            sync_fails,
            log: RefCell::new(Vec::new()),
        }
    }

    fn log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }
}

impl SaveIo for Recording {
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        self.log.borrow_mut().push("write_temp".to_string());
        SystemIo.write_temp(file, bytes)
    }
    fn set_owner(&self, path: &Path, uid: u32, gid: u32) -> io::Result<()> {
        self.log.borrow_mut().push("set_owner".to_string());
        SystemIo.set_owner(path, uid, gid)
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        let content = fs::read(&self.target).expect("read target");
        let target_dir = self.target.parent().expect("target directory");
        self.log.borrow_mut().push(format!(
            "sync_dir {} target={:?} entries={:?}",
            dir.display(),
            String::from_utf8_lossy(&content),
            names(target_dir),
        ));
        if self.sync_fails {
            return Err(io::Error::other("simulated directory sync failure"));
        }
        SystemIo.sync_dir(dir)
    }
}

/// Wraps a `Recording` but refuses the owner change, so the save writes in place.
struct RefusingOwner<'a>(&'a Recording);

impl SaveIo for RefusingOwner<'_> {
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        self.0.write_temp(file, bytes)
    }
    fn set_owner(&self, _path: &Path, _uid: u32, _gid: u32) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        self.0.sync_dir(dir)
    }
}

// AC1

#[test]
fn ac1_unchanged_buffer_writes_nothing() {
    let dir = TempDir::new("s018-ac1");
    let path = dir.path().join("a.txt");
    let bytes = b"\xef\xbb\xbfone\r\ntwo\r\nthree\r\n";
    let (mut file, text) = open(&path, bytes);
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("open")
        .set_modified(old)
        .expect("set mtime");

    assert_eq!(file.save(&text).expect("save"), SaveOutcome::NotWritten);

    assert_eq!(fs::read(&path).expect("read"), bytes);
    assert_eq!(
        fs::metadata(&path)
            .expect("meta")
            .modified()
            .expect("mtime"),
        old
    );
}

// AC2

#[test]
fn ac2_changed_buffer_keeps_crlf_bom_and_untouched_lines() {
    let dir = TempDir::new("s018-ac2");
    let path = dir.path().join("a.txt");
    let (mut file, text) = open(&path, b"\xef\xbb\xbfone\r\ntwo\r\nthree\r\n");
    let edited = text.replace("two", "TWO!");

    assert_eq!(file.save(&edited).expect("save"), SaveOutcome::Written);

    assert_eq!(
        fs::read(&path).expect("read"),
        b"\xef\xbb\xbfone\r\nTWO!\r\nthree\r\n"
    );
}

#[test]
fn ac2_changed_buffer_keeps_missing_final_newline() {
    let dir = TempDir::new("s018-ac2b");
    let path = dir.path().join("a.txt");
    let (mut file, text) = open(&path, b"one\ntwo");
    assert_eq!(
        file.save(&text.replace("one", "1")).expect("save"),
        SaveOutcome::Written
    );
    assert_eq!(fs::read(&path).expect("read"), b"1\ntwo");
}

#[test]
fn ac2_file_with_a_name_near_the_length_limit_saves() {
    let dir = TempDir::new("s018-ac2c");
    let name = "n".repeat(250);
    let path = dir.path().join(&name);
    let (mut file, _) = open(&path, b"old\n");

    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

    assert_eq!(fs::read(&path).expect("read"), b"new\n");
    assert_eq!(names(dir.path()), [name]);
}

// AC3

#[test]
fn ac3_saved_text_becomes_the_baseline() {
    let dir = TempDir::new("s018-ac3");
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"one\n");

    assert_eq!(file.save("two\n").expect("save"), SaveOutcome::Written);
    assert_eq!(fs::read(&path).expect("read"), b"two\n");

    // Same text again: nothing is written, even when the file was changed behind our back.
    fs::write(&path, b"elsewhere\n").expect("write");
    assert_eq!(file.save("two\n").expect("save"), SaveOutcome::NotWritten);
    assert_eq!(fs::read(&path).expect("read"), b"elsewhere\n");

    // A further change writes again.
    assert_eq!(file.save("three\n").expect("save"), SaveOutcome::Written);
    assert_eq!(fs::read(&path).expect("read"), b"three\n");

    // Going back to the original text is a change relative to the new baseline.
    assert_eq!(file.save("one\n").expect("save"), SaveOutcome::Written);
    assert_eq!(fs::read(&path).expect("read"), b"one\n");
}

// AC4

#[test]
fn ac4_save_goes_through_a_renamed_temporary_file() {
    let dir = TempDir::new("s018-ac4");
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    let (mut file, _) = open(&a, b"old\n");
    fs::hard_link(&a, &b).expect("hard link");
    let inode_before = fs::metadata(&a).expect("meta").ino();

    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

    assert_eq!(fs::read(&a).expect("read"), b"new\n");
    assert_eq!(fs::read(&b).expect("read"), b"old\n");
    assert_ne!(fs::metadata(&a).expect("meta").ino(), inode_before);
    assert_eq!(names(dir.path()), ["a", "b"]);
}

#[test]
fn ac4_directory_is_synced_after_the_rename() {
    let dir = TempDir::new("s018-ac4b");
    let real = fs::canonicalize(dir.path()).expect("canonical dir");
    let path = real.join("a.txt");
    let (mut file, _) = open(&path, b"old\n");
    let io = Recording::new(&path, false);

    assert_eq!(
        file.save_with("new\n", &io).expect("save"),
        SaveOutcome::Written
    );

    assert_eq!(
        io.log(),
        [
            "write_temp".to_string(),
            "set_owner".to_string(),
            format!(
                "sync_dir {} target=\"new\\n\" entries=[\"a.txt\"]",
                real.display()
            ),
        ]
    );
}

#[test]
fn ac4_symlink_syncs_the_directory_of_its_target() {
    let dir = TempDir::new("s018-ac4c");
    let root = fs::canonicalize(dir.path()).expect("canonical dir");
    fs::create_dir(root.join("work")).expect("mkdir");
    fs::create_dir(root.join("real")).expect("mkdir");
    let target = root.join("real").join("a.txt");
    let link = root.join("work").join("link");
    symlink("../real/a.txt", &link).expect("symlink");
    let (mut file, _) = open(&link, b"old\n");
    let io = Recording::new(&target, false);

    file.save_with("new\n", &io).expect("save");

    let syncs: Vec<String> = io
        .log()
        .into_iter()
        .filter(|op| op.starts_with("sync_dir"))
        .collect();
    assert_eq!(
        syncs,
        [format!(
            "sync_dir {} target=\"new\\n\" entries=[\"a.txt\"]",
            root.join("real").display()
        )]
    );
}

// AC5

#[test]
fn ac5_permission_bits_are_kept() {
    for want in [0o644, 0o755, 0o600, 0o640] {
        let dir = TempDir::new("s018-ac5");
        let path = dir.path().join("a");
        let (mut file, _) = open(&path, b"old\n");
        set_mode(&path, want);

        assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

        assert_eq!(mode(&path), want, "mode {want:o}");
        assert_eq!(fs::read(&path).expect("read"), b"new\n");
    }
}

/// Set by the umask test for its child processes: the directory to save in and the umask the
/// child runs under.
const UMASK_DIR: &str = "MEND_S018_UMASK_DIR";
const UMASK_VALUE: &str = "MEND_S018_UMASK";

#[test]
fn ac5_permission_bits_are_kept_whatever_the_umask() {
    let exe = std::env::current_exe().expect("test binary");
    for umask in ["000", "022", "077", "277"] {
        let dir = TempDir::new("s018-ac5-umask");
        let output = Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("umask {umask} && exec \"$0\" \"$@\""))
            .arg(&exe)
            .args([
                "--exact",
                "umask_child_saves_with_each_mode",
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

/// The child of `ac5_permission_bits_are_kept_whatever_the_umask`; does nothing on its own.
#[test]
fn umask_child_saves_with_each_mode() {
    let (Some(dir), Some(umask)) = (std::env::var_os(UMASK_DIR), std::env::var(UMASK_VALUE).ok())
    else {
        return;
    };
    let dir = PathBuf::from(dir);
    let umask = u32::from_str_radix(&umask, 8).expect("octal umask");

    // The umask is in effect: a fresh file gets 0666 without the umask's bits.
    let probe = dir.join("probe");
    fs::write(&probe, b"x").expect("probe");
    assert_eq!(
        mode(&probe),
        0o666 & !umask,
        "umask {umask:o} not in effect"
    );
    set_mode(&probe, 0o644);
    fs::remove_file(&probe).expect("remove probe");

    for want in [0o644, 0o755, 0o600, 0o640] {
        let path = dir.join(format!("a{want:o}"));
        let (mut file, _) = open(&path, b"old\n");
        set_mode(&path, want);

        assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

        assert_eq!(mode(&path), want, "mode {want:o} under umask {umask:o}");
        assert_eq!(fs::read(&path).expect("read"), b"new\n");
    }
    fs::write(dir.join("child-ran"), b"").expect("mark");
}

// AC6

#[test]
fn ac6_unwritable_directory_gives_an_error_and_keeps_the_file_and_the_baseline() {
    let dir = TempDir::new("s018-ac6");
    if permissions_not_enforced(dir.path()) {
        return;
    }
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"old\n");
    let restore = RestoreMode(dir.path());
    set_mode(dir.path(), 0o555);

    let result = file.save("new\n");
    drop(restore);

    let err = result.expect_err("save must fail");
    assert!(matches!(err, SaveError::Write { .. }), "{err:?}");
    assert!(!err.to_string().is_empty());
    assert_eq!(fs::read(&path).expect("read"), b"old\n");
    assert_eq!(names(dir.path()), ["a.txt"]);

    // The baseline was not updated: the buffer is still unsaved and now saves.
    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);
    assert_eq!(fs::read(&path).expect("read"), b"new\n");
}

#[test]
fn ac6_failed_write_keeps_the_baseline() {
    let dir = TempDir::new("s018-ac6b");
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"old\n");

    let err = file
        .save_with("new text\n", &HalfWrite)
        .expect_err("must fail");
    assert!(err.to_string().contains("simulated full device"), "{err}");

    assert_eq!(file.save("new text\n").expect("save"), SaveOutcome::Written);
    assert_eq!(fs::read(&path).expect("read"), b"new text\n");
}

#[test]
fn ac6_directory_sync_failure_is_a_save_error_and_keeps_the_buffer_unsaved() {
    let dir = TempDir::new("s018-ac6c");
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"old\n");
    let io = Recording::new(&path, true);

    let err = file.save_with("new\n", &io).expect_err("must fail");

    assert!(
        err.to_string().contains("simulated directory sync failure"),
        "{err}"
    );
    assert!(
        matches!(err, SaveError::Write { leftover: None, .. }),
        "{err:?}"
    );
    // The rename had happened: the file holds the new text and no temporary file is left.
    assert_eq!(fs::read(&path).expect("read"), b"new\n");
    assert_eq!(names(dir.path()), ["a.txt"]);
    // The save failed, so the baseline was not updated: the buffer is still unsaved and the same
    // text saves again.
    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);
}

// AC7

#[test]
fn ac7_write_failing_part_way_leaves_exactly_the_old_content() {
    let dir = TempDir::new("s018-ac7");
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"old content\n");

    let result = file.save_with("a much longer new content\n", &HalfWrite);

    assert!(matches!(result, Err(SaveError::Write { .. })), "{result:?}");
    assert_eq!(fs::read(&path).expect("read"), b"old content\n");
}

#[test]
fn ac7_successful_write_holds_exactly_the_new_content() {
    let dir = TempDir::new("s018-ac7b");
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"old content that is long\n");

    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

    assert_eq!(fs::read(&path).expect("read"), b"new\n");
}

// AC8

#[test]
fn ac8_symlink_saves_the_target_and_stays_a_link() {
    let dir = TempDir::new("s018-ac8");
    fs::create_dir(dir.path().join("work")).expect("mkdir");
    fs::create_dir(dir.path().join("real")).expect("mkdir");
    let target = dir.path().join("real").join("a.txt");
    let link = dir.path().join("work").join("link");
    symlink("../real/a.txt", &link).expect("symlink");
    let (mut file, _) = open(&link, b"old\n");
    set_mode(&target, 0o600);

    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

    assert_eq!(
        fs::read_link(&link).expect("still a link"),
        Path::new("../real/a.txt")
    );
    assert_eq!(fs::read(&target).expect("read"), b"new\n");
    assert_eq!(mode(&target), 0o600);
    assert_eq!(names(&dir.path().join("work")), ["link"]);
    assert_eq!(names(&dir.path().join("real")), ["a.txt"]);
}

#[test]
fn ac8_symlink_target_is_replaced_atomically() {
    let dir = TempDir::new("s018-ac8b");
    let real = dir.path().join("real");
    fs::create_dir(&real).expect("mkdir");
    let target = real.join("a.txt");
    let other = real.join("b.txt");
    let link = dir.path().join("link");
    symlink("real/a.txt", &link).expect("symlink");
    let (mut file, _) = open(&target, b"old\n");
    fs::hard_link(&target, &other).expect("hard link");

    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

    assert_eq!(fs::read(&other).expect("read"), b"old\n");
    assert_eq!(fs::read(&link).expect("read"), b"new\n");
}

// AC9

#[test]
fn ac9_symlink_chain_is_followed_to_the_regular_file() {
    let dir = TempDir::new("s018-ac9");
    fs::create_dir(dir.path().join("sub")).expect("mkdir");
    let target = dir.path().join("sub").join("real.txt");
    let (_file, _) = open(&target, b"old\n");
    symlink("sub/real.txt", dir.path().join("link2")).expect("symlink");
    symlink("link2", dir.path().join("link1")).expect("symlink");
    let mut via_link = SavedFile::new(dir.path().join("link1"), "old\n".to_string(), lf_form());

    assert_eq!(via_link.save("new\n").expect("save"), SaveOutcome::Written);

    assert_eq!(fs::read(&target).expect("read"), b"new\n");
    assert_eq!(
        fs::read_link(dir.path().join("link1")).expect("link"),
        Path::new("link2")
    );
    assert_eq!(
        fs::read_link(dir.path().join("link2")).expect("link"),
        Path::new("sub/real.txt")
    );
    assert_eq!(names(dir.path()), ["link1", "link2", "sub"]);
    assert_eq!(names(&dir.path().join("sub")), ["real.txt"]);
}

#[test]
fn ac9_broken_link_is_an_error_and_writes_nothing() {
    let dir = TempDir::new("s018-ac9b");
    let link = dir.path().join("link");
    symlink("missing.txt", &link).expect("symlink");
    let mut file = SavedFile::new(link.clone(), "old\n".to_string(), lf_form());

    let err = file.save("new\n").expect_err("must fail");

    assert!(matches!(err, SaveError::Resolve { .. }), "{err:?}");
    assert!(fs::symlink_metadata(dir.path().join("missing.txt")).is_err());
    assert_eq!(
        fs::read_link(&link).expect("still a link"),
        Path::new("missing.txt")
    );
    assert_eq!(names(dir.path()), ["link"]);
}

#[test]
fn ac9_link_to_a_directory_is_an_error_and_writes_nothing() {
    let dir = TempDir::new("s018-ac9c");
    fs::create_dir(dir.path().join("d")).expect("mkdir");
    let link = dir.path().join("link");
    symlink("d", &link).expect("symlink");
    let mut file = SavedFile::new(link.clone(), "old\n".to_string(), lf_form());

    let err = file.save("new\n").expect_err("must fail");

    assert!(matches!(err, SaveError::NotRegularFile { .. }), "{err:?}");
    assert_eq!(fs::read_link(&link).expect("still a link"), Path::new("d"));
    assert_eq!(names(dir.path()), ["d", "link"]);
    assert!(names(&dir.path().join("d")).is_empty());
}

// AC10

#[test]
fn ac10_owner_and_group_are_unchanged() {
    let dir = TempDir::new("s018-ac10");
    let path = dir.path().join("a");
    let (mut file, _) = open(&path, b"old\n");
    let before = fs::metadata(&path).expect("meta");

    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

    let after = fs::metadata(&path).expect("meta");
    assert_eq!((after.uid(), after.gid()), (before.uid(), before.gid()));
}

// AC11

#[test]
fn ac11_failed_save_removes_its_temporary_file() {
    let dir = TempDir::new("s018-ac11");
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"old\n");

    assert!(file.save_with("new text\n", &HalfWrite).is_err());

    assert_eq!(names(dir.path()), ["a.txt"]);
}

#[test]
fn ac11_error_names_the_temporary_file_that_could_not_be_removed() {
    let dir = TempDir::new("s018-ac11b");
    if permissions_not_enforced(dir.path()) {
        return;
    }
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"old\n");

    let restore = RestoreMode(dir.path());
    let result = file.save_with("new text\n", &FailAndLock(dir.path().to_path_buf()));
    drop(restore);

    let err = result.expect_err("must fail");
    let left: Vec<String> = names(dir.path())
        .into_iter()
        .filter(|n| n != "a.txt")
        .collect();
    assert_eq!(left.len(), 1, "one leftover temporary file: {left:?}");
    let leftover = dir.path().join(&left[0]);
    assert!(
        err.to_string().contains(&leftover.display().to_string()),
        "{err} should name {}",
        leftover.display()
    );
    assert!(matches!(&err, SaveError::Write { leftover: Some(p), .. } if *p == leftover));
    assert_eq!(fs::read(&path).expect("read"), b"old\n");
}

// AC12

#[test]
fn ac12_owner_that_cannot_be_set_writes_in_place() {
    let dir = TempDir::new("s018-ac12");
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    let (mut file, _) = open(&a, b"old content\n");
    set_mode(&a, 0o640);
    fs::hard_link(&a, &b).expect("hard link");
    let before = fs::metadata(&a).expect("meta");

    assert_eq!(
        file.save_with("new\n", &NoChown).expect("save"),
        SaveOutcome::Written
    );

    let after = fs::metadata(&a).expect("meta");
    assert_eq!(fs::read(&a).expect("read"), b"new\n");
    assert_eq!(fs::read(&b).expect("read"), b"new\n", "hard link is kept");
    assert_eq!(after.ino(), before.ino());
    assert_eq!((after.uid(), after.gid()), (before.uid(), before.gid()));
    assert_eq!(mode(&a), 0o640);
    assert_eq!(names(dir.path()), ["a", "b"], "no temporary file is left");
}

#[test]
fn ac12_in_place_write_does_not_sync_the_directory() {
    let dir = TempDir::new("s018-ac12f");
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"old\n");
    let io = Recording::new(&path, false);
    let refused = RefusingOwner(&io);

    file.save_with("new\n", &refused).expect("save");

    assert_eq!(fs::read(&path).expect("read"), b"new\n");
    assert_eq!(io.log(), ["write_temp"]);
}

#[test]
fn ac12_owner_that_can_be_set_keeps_the_atomic_write() {
    // The default hook sets the original's own owner and group, which always succeeds.
    let dir = TempDir::new("s018-ac12b");
    let a = dir.path().join("a");
    let (mut file, _) = open(&a, b"old\n");
    let before = fs::metadata(&a).expect("meta");

    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

    let after = fs::metadata(&a).expect("meta");
    assert_ne!(after.ino(), before.ino());
    assert_eq!((after.uid(), after.gid()), (before.uid(), before.gid()));
}

#[test]
fn ac12_temporary_file_not_removable_before_writing_in_place_is_named() {
    let dir = TempDir::new("s018-ac12c");
    if permissions_not_enforced(dir.path()) {
        return;
    }
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"old\n");

    let restore = RestoreMode(dir.path());
    let result = file.save_with("new text\n", &NoChownAndLock(dir.path().to_path_buf()));
    drop(restore);

    let err = result.expect_err("must fail");
    let left: Vec<String> = names(dir.path())
        .into_iter()
        .filter(|n| n != "a.txt")
        .collect();
    assert_eq!(left.len(), 1, "one leftover temporary file: {left:?}");
    let leftover = dir.path().join(&left[0]);
    assert!(
        err.to_string().contains(&leftover.display().to_string()),
        "{err} should name {}",
        leftover.display()
    );
    assert!(matches!(&err, SaveError::Write { leftover: Some(p), .. } if *p == leftover));
    assert_eq!(fs::read(&path).expect("read"), b"old\n");
}

#[test]
fn ac12_failed_in_place_write_keeps_the_file_and_the_baseline() {
    let dir = TempDir::new("s018-ac12d");
    let path = dir.path().join("a.txt");
    let (mut file, _) = open(&path, b"old\n");
    if permissions_not_enforced(dir.path()) {
        return;
    }

    let result = file.save_with("new text\n", &NoChownReadOnlyTarget(path.clone()));
    set_mode(&path, 0o644);

    let err = result.expect_err("must fail");
    assert!(
        matches!(err, SaveError::Write { leftover: None, .. }),
        "{err:?}"
    );
    assert_eq!(fs::read(&path).expect("read"), b"old\n");
    assert_eq!(names(dir.path()), ["a.txt"], "no temporary file is left");

    // The baseline was not updated: the buffer is still unsaved and now saves.
    assert_eq!(file.save("new text\n").expect("save"), SaveOutcome::Written);
    assert_eq!(fs::read(&path).expect("read"), b"new text\n");
}

#[test]
fn ac12_owner_error_other_than_permission_fails_without_writing_in_place() {
    let dir = TempDir::new("s018-ac12e");
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    let (mut file, _) = open(&a, b"old\n");
    fs::hard_link(&a, &b).expect("hard link");

    let err = file
        .save_with("new\n", &ChownIoError)
        .expect_err("must fail");

    assert!(err.to_string().contains("simulated I/O error"), "{err}");
    assert!(
        matches!(err, SaveError::Write { leftover: None, .. }),
        "{err:?}"
    );
    assert_eq!(fs::read(&a).expect("read"), b"old\n");
    assert_eq!(fs::read(&b).expect("read"), b"old\n");
    assert_eq!(names(dir.path()), ["a", "b"], "no temporary file is left");

    // The baseline was not updated: the buffer is still unsaved and now saves.
    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);
}
