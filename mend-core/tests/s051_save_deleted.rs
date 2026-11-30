//! S051 AC13 in mend-core: a file deleted on disk is recreated by S018's writer, atomically like
//! an existing one (owner ruling Q221; D018, D043, D063). The overwrite of the prompt saves a
//! `SavedFile` whose target no longer exists; the new file goes through a temporary file renamed
//! into place, so its path never holds an empty or partial file, and a failed write leaves
//! nothing behind.
//!
//! The umask is process wide, so the permission test runs this test binary again as a child
//! process under `sh -c 'umask …'`, as S018's umask test does.

use std::cell::RefCell;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

#[allow(dead_code)]
mod common;

use common::TempDir;
use mend_core::review::{
    FileForm, LineEndingStyle, SaveError, SaveIo, SaveOutcome, SavedFile, SystemIo,
};

fn lf_form() -> FileForm {
    FileForm {
        line_ending: Some(LineEndingStyle::Lf),
        final_newline: true,
        bom: false,
    }
}

/// A `SavedFile` for `path`, read with `old\n`, whose file has since been deleted.
fn deleted(path: &Path) -> SavedFile {
    fs::write(path, b"old\n").expect("write fixture");
    let file = SavedFile::new(path.to_path_buf(), "old\n".to_string(), lf_form());
    fs::remove_file(path).expect("delete fixture");
    file
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .expect("read dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// A `SaveIo` that does the real operations and records, at each one, what the target path held:
/// `missing`, or its bytes.
struct Watching {
    target: PathBuf,
    log: RefCell<Vec<String>>,
}

impl Watching {
    fn new(target: &Path) -> Self {
        Watching {
            target: target.to_path_buf(),
            log: RefCell::new(Vec::new()),
        }
    }

    fn note(&self, op: &str) {
        let held = match fs::read(&self.target) {
            Ok(bytes) => format!("{:?}", String::from_utf8_lossy(&bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => "missing".to_string(),
            Err(e) => format!("error {e}"),
        };
        self.log.borrow_mut().push(format!("{op} target={held}"));
    }

    fn log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }
}

impl SaveIo for Watching {
    fn write_temp(&self, file: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
        self.note("write_temp");
        SystemIo.write_temp(file, bytes)
    }
    fn set_owner(&self, path: &Path, uid: u32, gid: u32) -> io::Result<()> {
        self.note("set_owner");
        SystemIo.set_owner(path, uid, gid)
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        self.note("sync_dir");
        SystemIo.sync_dir(dir)
    }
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

#[test]
fn ac13_saving_a_deleted_file_creates_it_with_the_text() {
    let dir = TempDir::new("s051-ac13-create");
    let path = dir.path().join("a.txt");
    let mut file = deleted(&path);

    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

    assert_eq!(fs::read(&path).expect("read"), b"new\n");
    assert_eq!(names(dir.path()), ["a.txt"]);
    // The text is the baseline now: saving it again writes nothing.
    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::NotWritten);
}

#[test]
fn ac13_a_deleted_file_appears_only_once_it_holds_the_whole_text() {
    let dir = TempDir::new("s051-ac13-atomic");
    let path = dir.path().join("a.txt");
    let mut file = deleted(&path);
    let io = Watching::new(&path);

    assert_eq!(
        file.save_with("new\n", &io).expect("save"),
        SaveOutcome::Written
    );

    let log = io.log();
    assert_eq!(
        log.first().map(String::as_str),
        Some("write_temp target=missing"),
        "{log:?}"
    );
    assert_eq!(
        log.last().map(String::as_str),
        Some("sync_dir target=\"new\\n\""),
        "{log:?}"
    );
    assert!(
        log.iter()
            .all(|entry| entry.ends_with("target=missing") || entry.ends_with("\"new\\n\"")),
        "the path held something else: {log:?}"
    );
    assert_eq!(names(dir.path()), ["a.txt"]);
}

#[test]
fn ac13_a_failed_write_of_a_deleted_file_leaves_no_file() {
    let dir = TempDir::new("s051-ac13-fail");
    let path = dir.path().join("a.txt");
    let mut file = deleted(&path);

    let err = file.save_with("new\n", &HalfWrite).expect_err("must fail");

    assert!(
        matches!(err, SaveError::Write { leftover: None, .. }),
        "{err:?}"
    );
    assert!(names(dir.path()).is_empty(), "{:?}", names(dir.path()));
    // The baseline is unchanged: the same text is written by the next save.
    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);
    assert_eq!(fs::read(&path).expect("read"), b"new\n");
}

/// Set by the umask test for its child processes: the directory to save in and the umask the
/// child runs under.
const UMASK_DIR: &str = "MEND_S051_UMASK_DIR";
const UMASK_VALUE: &str = "MEND_S051_UMASK";

#[test]
fn ac13_a_recreated_file_gets_the_mode_of_a_new_file_under_the_umask() {
    let exe = std::env::current_exe().expect("test binary");
    for umask in ["000", "022", "077"] {
        let dir = TempDir::new("s051-ac13-umask");
        let output = Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("umask {umask} && exec \"$0\" \"$@\""))
            .arg(&exe)
            .args([
                "--exact",
                "umask_child_recreates_a_deleted_file",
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

/// The child of `ac13_a_recreated_file_gets_the_mode_of_a_new_file_under_the_umask`; does
/// nothing on its own.
#[test]
fn umask_child_recreates_a_deleted_file() {
    let (Some(dir), Some(umask)) = (std::env::var_os(UMASK_DIR), std::env::var(UMASK_VALUE).ok())
    else {
        return;
    };
    let dir = PathBuf::from(dir);
    let umask = u32::from_str_radix(&umask, 8).expect("octal umask");
    let path = dir.join("a.txt");
    let mut file = deleted(&path);

    assert_eq!(file.save("new\n").expect("save"), SaveOutcome::Written);

    let mode = fs::metadata(&path).expect("meta").permissions().mode() & 0o7777;
    assert_eq!(mode, 0o666 & !umask, "umask {umask:o}");
    assert_eq!(fs::read(&path).expect("read"), b"new\n");
    fs::write(dir.join("child-ran"), b"").expect("mark");
}
