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
    try_sidebar_width(screen).unwrap_or_else(|| panic!("no sidebar corner on\n{}", screen.text()))
}

/// The width of the sidebar on `screen`, as [`sidebar_width`] finds it; `None` when the top row
/// has no `┐`, for a wait that polls a screen still being drawn.
pub fn try_sidebar_width(screen: &Screen) -> Option<u16> {
    let corner = screen.row_text(0).chars().position(|c| c == '┐')?;
    Some(corner as u16 + 1)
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
        Self::try_find(screen, left)
            .unwrap_or_else(|| panic!("no navigator at column {left} on\n{}", screen.text()))
    }

    /// The navigator on `screen`, as [`Navigator::find`] finds it; `None` when there is none, for
    /// a wait that polls a screen still being drawn.
    pub fn try_find(screen: &Screen, left: u16) -> Option<Navigator> {
        let (columns, rows) = screen.size();
        let top = nav_top(screen, left)?;
        // The message panel begins at the next `┌` of the top border row after the list's.
        let middle =
            (left + 1..columns).find(|col| screen.cell(*col, top).is_some_and(|c| c.ch == '┌'))?;
        Some(Navigator {
            top,
            height: rows - 1 - top,
            left,
            middle,
            right: columns,
        })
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

/// The top left corners of the regions on `screen`, in focus order, those that are shown:
/// `(name, column, row)` for the sidebar, the commit list, the message panel, the left pane and
/// the right pane (D076). The panes' corners are the `┌` of the top row after the sidebar's.
pub fn region_corners(screen: &Screen) -> Vec<(&'static str, u16, u16)> {
    let columns = screen.size().0;
    let top: Vec<u16> = (0..columns)
        .filter(|col| screen.cell(*col, 0).is_some_and(|c| c.ch == '┌'))
        .collect();
    let docked = top.len() == 3;
    let mut corners = Vec::new();
    let (sidebar, panes) = if docked {
        (Some(top[0]), &top[1..])
    } else {
        (None, &top[..])
    };
    let left_of_nav = sidebar.map_or(0, |_| top[1]);
    if let Some(col) = sidebar {
        corners.push(("sidebar", col, 0));
    }
    if let Some(row) = nav_top(screen, left_of_nav) {
        let nav = Navigator::find(screen, left_of_nav);
        corners.push(("list", nav.left, row));
        corners.push(("message", nav.middle, row));
    }
    corners.push(("left", panes[0], 0));
    corners.push(("right", panes[1], 0));
    corners
}

/// The names of the regions whose border is drawn in the focus style on `screen`: those whose
/// top left corner differs from the style most corners share (D063, D076).
pub fn focused_regions(screen: &Screen) -> Vec<&'static str> {
    let corners = region_corners(screen);
    let styles: Vec<_> = corners
        .iter()
        .map(|(_, col, row)| {
            let c = cell(screen, *col, *row);
            (c.fg, c.bg, c.attrs)
        })
        .collect();
    let common = styles
        .iter()
        .max_by_key(|style| styles.iter().filter(|other| other == style).count())
        .copied();
    corners
        .iter()
        .zip(&styles)
        .filter(|(_, style)| Some(**style) != common)
        .map(|((name, _, _), _)| *name)
        .collect()
}

/// Whether the regions drawn focused on `screen` are `want`: false, never a panic, on a screen
/// that does not show every region yet, so that a `wait_for` predicate can use it while a
/// commit loads.
pub fn focused_are(screen: &Screen, want: &[&str]) -> bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        focused_regions(screen) == want
    }))
    .unwrap_or(false)
}

/// The border style of the corner of the region `name`.
pub fn corner_style(
    screen: &Screen,
    name: &str,
) -> (mend_e2e::Color, mend_e2e::Color, mend_e2e::Attrs) {
    let (_, col, row) = *region_corners(screen)
        .iter()
        .find(|(region, _, _)| *region == name)
        .unwrap_or_else(|| panic!("no region {name} on\n{}", screen.text()));
    let c = cell(screen, col, row);
    (c.fg, c.bg, c.attrs)
}

/// The text of the sidebar's rows inside its borders.
pub fn sidebar_rows(screen: &Screen) -> Vec<String> {
    let width = sidebar_width(screen);
    let (_, rows) = screen.size();
    (1..rows - 2)
        .map(|row| slice(screen, row, 1, width - 1))
        .collect()
}

/// The title row of the right pane: from its top left corner, the last `┌` of the top row, to
/// the end of the row; empty while no pane is drawn.
pub fn right_title(screen: &Screen) -> String {
    let columns = screen.size().0;
    match (0..columns)
        .rev()
        .find(|col| screen.cell(*col, 0).is_some_and(|c| c.ch == '┌'))
    {
        Some(col) => slice(screen, 0, col, columns),
        None => String::new(),
    }
}

/// `git <args>` in `repo` with a fixed identity, for the commands that make commits.
pub fn git_commit(repo: &Path, args: &[&str]) -> String {
    let mut all = vec![
        "-c",
        "user.name=Mend Fixture",
        "-c",
        "user.email=fixture@example.invalid",
    ];
    all.extend(args);
    git(repo, &all)
}

/// The short ids of the first `count` commits of the walk, newest first, as `git log` lists them
/// (and the commit list does): the merge, `document the topic`, `greet the topic`, `rework how
/// ...` and so on.
pub fn walk_shorts(repo: &Path, count: usize) -> Vec<String> {
    git(repo, &["log", "--format=%h", "-n", &count.to_string()])
        .lines()
        .map(str::to_string)
        .collect()
}

/// The rows of `screen` above the status line, joined: the comparison area, the sidebar and the
/// navigator, as `toggle-history` must restore them (D076).
pub fn above_status(screen: &Screen) -> String {
    (0..screen.size().1 - 1)
        .map(|row| screen.row_text(row))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The names of the regions drawn focused, or `None` on a screen whose regions are not all
/// drawn yet, so that a `wait_for` predicate never panics.
pub fn focus_of(screen: &Screen) -> Option<Vec<&'static str>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| focused_regions(screen))).ok()
}

/// Whether `screen` is the history view: its status line counts commits (D076).
pub fn is_history(screen: &Screen) -> bool {
    status_line(screen).contains("commit ")
}
