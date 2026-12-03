//! Helpers of the S085 suites: mend run without a terminal, git on the fixture's repository, and
//! where the navigator sits on a screen (D076).
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use mend_e2e::{Cell, Screen};

/// What a run of mend without a terminal printed and how it ended.
pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// The `history` fixture, made once per test run in the target directory.
pub fn history_repo() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("s085-history");
        let _ = std::fs::remove_dir_all(&dir);
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/fixtures/make.py");
        let out = Command::new("python3")
            .arg(script)
            .arg("history")
            .arg(&dir)
            .output()
            .expect("run make.py");
        assert!(
            out.status.success(),
            "make.py history failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        dir
    })
}

/// The built `mend` binary: the one in the first folder above this test that holds one, up to
/// Cargo's build folder.
fn binary() -> PathBuf {
    let exe = std::env::current_exe().expect("the test executable");
    let name = format!("mend{}", std::env::consts::EXE_SUFFIX);
    let folders: Vec<&Path> = exe.ancestors().skip(1).collect();
    let last = folders
        .iter()
        .position(|dir| dir.join("CACHEDIR.TAG").is_file())
        .expect("Cargo's build folder above the test");
    folders[..=last]
        .iter()
        .map(|dir| dir.join(&name))
        .find(|binary| binary.is_file())
        .unwrap_or_else(|| panic!("{name} is missing: build it with `cargo build -p mend`"))
}

/// Runs mend with `args` in `repo`, with no terminal and its own home, as the harness does.
pub fn run_mend(repo: &Path, args: &[&str]) -> Run {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("s085-home");
    std::fs::create_dir_all(&home).expect("a home folder");
    let out = Command::new(binary())
        .args(args)
        .current_dir(repo)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .output()
        .expect("run mend");
    Run {
        code: out.status.code().expect("mend ended by itself"),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// The output of `git <args>` in `repo`, without its last line end, isolated from the user's
/// configuration (D032) and in UTC.
pub fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("TZ", "UTC")
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .trim_end_matches('\n')
        .to_string()
}

/// The full id of the one commit whose subject contains `subject`.
pub fn id_of(repo: &Path, subject: &str) -> String {
    let ids = git(
        repo,
        &[
            "log",
            "--all",
            "--format=%H",
            "--fixed-strings",
            "--grep",
            subject,
        ],
    );
    assert_eq!(ids.lines().count(), 1, "one commit for {subject:?}: {ids}");
    ids
}

/// The short id git gives `rev`.
pub fn short(repo: &Path, rev: &str) -> String {
    git(repo, &["rev-parse", "--short", rev])
}

/// The text of `row` between the columns `from` and `to`, without its trailing spaces.
pub fn slice(screen: &Screen, row: u16, from: u16, to: u16) -> String {
    let text: String = (from..to)
        .map(|col| screen.cell(col, row).map_or(' ', |cell| cell.ch))
        .collect();
    text.trim_end().to_string()
}

/// The cell at `col`, `row`.
pub fn cell(screen: &Screen, col: u16, row: u16) -> Cell {
    screen
        .cell(col, row)
        .unwrap_or_else(|| panic!("no cell at {col},{row}"))
}

/// The width of the sidebar on `screen`: its top right corner `┐` is the first on the top row.
pub fn sidebar_width(screen: &Screen) -> u16 {
    let top = screen.row_text(0);
    let corner = top
        .chars()
        .position(|c| c == '┐')
        .unwrap_or_else(|| panic!("no sidebar corner on\n{}", screen.text()));
    corner as u16 + 1
}

/// Where the navigator sits: the row of its top border, found as the lowest top left corner `┌`
/// below the first row in column `left` (D076); `None` when there is none.
pub fn nav_top(screen: &Screen, left: u16) -> Option<u16> {
    (1..screen.size().1)
        .rev()
        .find(|row| screen.cell(left, *row).is_some_and(|c| c.ch == '┌'))
}

/// The navigator of a screen: where its panels are.
pub struct Navigator {
    /// The row of the top border.
    pub top: u16,
    /// The rows it takes, down to the one above the status line.
    pub height: u16,
    /// The first column of the commit list.
    pub left: u16,
    /// The first column of the message panel.
    pub middle: u16,
    /// The column after the message panel.
    pub right: u16,
}

impl Navigator {
    /// The navigator on `screen`, right of a sidebar `left` columns wide (0 when it is hidden);
    /// panics when there is none.
    pub fn find(screen: &Screen, left: u16) -> Navigator {
        let (columns, rows) = screen.size();
        let top = nav_top(screen, left)
            .unwrap_or_else(|| panic!("no navigator at column {left} on\n{}", screen.text()));
        // The message panel begins at the next `┌` of the top border row after the list's.
        let middle = (left + 1..columns)
            .find(|col| screen.cell(*col, top).is_some_and(|c| c.ch == '┌'))
            .unwrap_or_else(|| panic!("no message panel on\n{}", screen.text()));
        Navigator {
            top,
            height: rows - 1 - top,
            left,
            middle,
            right: columns,
        }
    }

    /// The rows inside the borders, top to bottom.
    pub fn inner_rows(&self) -> std::ops::Range<u16> {
        self.top + 1..self.top + self.height - 1
    }

    /// The text of the commit list's inner rows, trailing spaces removed.
    pub fn list(&self, screen: &Screen) -> Vec<String> {
        self.inner_rows()
            .map(|row| slice(screen, row, self.left + 1, self.middle - 1))
            .collect()
    }

    /// The text of the message panel's inner rows, trailing spaces removed.
    pub fn message(&self, screen: &Screen) -> Vec<String> {
        self.inner_rows()
            .map(|row| slice(screen, row, self.middle + 1, self.right - 1))
            .collect()
    }

    /// The columns inside the commit list's borders.
    pub fn list_width(&self) -> usize {
        usize::from(self.middle - self.left - 2)
    }
}

/// `subject` as the commit list shows it in `width` columns: whole, or cut with `…` (D076).
pub fn cut(subject: &str, width: usize) -> String {
    if subject.chars().count() <= width {
        subject.to_string()
    } else {
        let head: String = subject.chars().take(width - 1).collect();
        format!("{head}…")
    }
}

/// The text of `screen`'s last row, the status line.
pub fn status_line(screen: &Screen) -> String {
    screen.row_text(screen.size().1 - 1)
}
