//! Helpers shared by the end-to-end suites of S071.
#![allow(dead_code)]

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use mend_e2e::{Color, Mend, MouseButton, MouseKind, Screen, Term};

/// Starts mend on the `modified` fixture, or on the fixture given first, as `term`, or ends the
/// calling test (a skip, noted on standard error by `Mend::start`) when the machine lacks the
/// profile's terminfo entry.
#[allow(unused_macros)]
macro_rules! start {
    ($term:expr) => {
        start!("modified", $term)
    };
    ($fixture:expr, $term:expr) => {
        match mend_e2e::Mend::start($fixture, $term) {
            Some(mend) => mend,
            None => return,
        }
    };
}
#[allow(unused_imports)]
pub(crate) use start;

/// As [`start!`], with the test's [`mend_e2e::Options`]: starts mend on `fixture` as `term`, or
/// ends the calling test (a skip, noted on standard error by `Mend::start_with`) when the machine
/// lacks the profile's terminfo entry.
#[allow(unused_macros)]
macro_rules! start_with {
    ($fixture:expr, $term:expr, $options:expr) => {
        match mend_e2e::Mend::start_with($fixture, $term, $options) {
            Some(mend) => mend,
            None => return,
        }
    };
}
#[allow(unused_imports)]
pub(crate) use start_with;

/// The bytes of a kitty keyboard reply, `CSI ? <flags> u`, found in `bytes`.
pub fn has_kitty_reply(bytes: &[u8]) -> bool {
    csi_private_reply(bytes, b'u')
}

/// The bytes of a primary device attributes reply, `CSI ? <numbers> c`, found in `bytes`.
pub fn has_device_attributes(bytes: &[u8]) -> bool {
    csi_private_reply(bytes, b'c')
}

fn csi_private_reply(bytes: &[u8], last: u8) -> bool {
    let mut at = 0;
    while let Some(found) = bytes[at..].windows(3).position(|w| w == b"\x1b[?") {
        let rest = &bytes[at + found + 3..];
        let digits = rest
            .iter()
            .take_while(|b| b.is_ascii_digit() || **b == b';')
            .count();
        if digits > 0 && rest.get(digits) == Some(&last) {
            return true;
        }
        at += found + 3;
    }
    false
}

/// The colour of the background answer, `OSC 11 ; rgb:R/G/B`, found in `bytes`: each component
/// of one to four hex digits, scaled to eight bits.
pub fn background_reply(bytes: &[u8]) -> Option<(u8, u8, u8)> {
    let marker = b"\x1b]11;rgb:";
    let at = bytes.windows(marker.len()).position(|w| w == marker)? + marker.len();
    let text: String = bytes[at..]
        .iter()
        .take_while(|b| b.is_ascii_hexdigit() || **b == b'/')
        .map(|b| *b as char)
        .collect();
    let mut parts = text.split('/').map(|part| {
        let top: String = part.chars().take(2).collect();
        let top = if part.len() == 1 {
            format!("{top}{top}")
        } else {
            top
        };
        u8::from_str_radix(&top, 16).ok()
    });
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// Whether `haystack` holds `needle`.
pub fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// The distinct background colours on the screen, as RGB values, in order of first appearance.
pub fn rgb_backgrounds(screen: &Screen) -> Vec<(u8, u8, u8)> {
    let mut found = Vec::new();
    for cell in screen.cells() {
        if let Color::Rgb(r, g, b) = cell.bg
            && !found.contains(&(r, g, b))
        {
            found.push((r, g, b));
        }
    }
    found
}

/// The text of `notes.txt` in the working tree of the `modified` fixture, as mend copies it.
pub fn notes_working_tree() -> String {
    let mut lines: Vec<String> = Vec::new();
    for n in 1..=20 {
        match n {
            5 => lines.push("line 5, changed".to_string()),
            11 => {}
            16 => {
                lines.push("line 16".to_string());
                lines.push("an inserted line".to_string());
            }
            _ => lines.push(format!("line {n}")),
        }
    }
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// Clicks the cell at `col`, `row` with the left button and waits for the click to have been
/// handled.
pub fn click(mend: &mut Mend, col: u16, row: u16) {
    mend.mouse(MouseKind::Down(MouseButton::Left), col, row);
    mend.mouse(MouseKind::Up(MouseButton::Left), col, row);
    mend.settle();
}

/// The text of `name` in the repository of `mend`, read from disk.
pub fn on_disk(mend: &Mend, name: &str) -> String {
    let path = mend.repo().join(name);
    let bytes =
        std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Asserts that `screen`, after mend has quit, shows the terminal restored as S071 AC10 says: the
/// main screen, the kitty flags popped, the cursor visible, mouse reporting and bracketed paste
/// off.
pub fn assert_restored(screen: &Screen) {
    let modes = screen.modes();
    assert!(!modes.alt_screen, "main screen");
    assert_eq!(modes.kitty_flags, 0, "kitty flags popped");
    assert!(screen.cursor().visible, "cursor visible");
    assert!(!modes.mouse_reporting, "mouse off");
    assert!(!modes.bracketed_paste, "bracketed paste off");
}

/// `git status --porcelain=v2` in `repo`, run isolated from the user's configuration (D032)
/// with `home` as `HOME`.
pub fn porcelain(repo: &Path, home: &Path) -> String {
    let output = Command::new("git")
        .args(["status", "--porcelain=v2"])
        .current_dir(repo)
        .env("HOME", home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap_or_else(|e| panic!("git does not run: {e}"));
    assert!(output.status.success(), "git status failed");
    String::from_utf8(output.stdout).unwrap_or_else(|e| panic!("git prints no UTF-8: {e}"))
}

/// The columns of mend's gutter on `screen`: between the closing corner `┐` of the left pane
/// and the opening corner `┌` of the right pane on the top row (D069).
pub fn gutter(screen: &Screen) -> Range<u16> {
    let top: Vec<char> = (0..screen.size().0)
        .map(|col| screen.cell(col, 0).map_or(' ', |cell| cell.ch))
        .collect();
    let right = top
        .iter()
        .rposition(|c| *c == '┌')
        .unwrap_or_else(|| panic!("no right pane corner on\n{}", screen.text()));
    let left = top[..right]
        .iter()
        .rposition(|c| *c == '┐')
        .unwrap_or_else(|| panic!("no left pane corner on\n{}", screen.text()));
    (left as u16 + 1)..(right as u16)
}

/// The characters of the gutter on `row` of `screen`, one per column.
pub fn gutter_text(screen: &Screen, row: u16) -> String {
    gutter(screen)
        .map(|col| screen.cell(col, row).map_or(' ', |cell| cell.ch))
        .collect()
}

/// The first line of `topic` in mend's keys overlay (D070): its keys and its description, as
/// the overlay aligns them in cells separated by two spaces or more, joined with two spaces.
pub fn topic_first_line(screen: &Screen, topic: &str) -> String {
    let rows: Vec<Vec<char>> = (0..screen.size().1)
        .map(|row| screen.row_text(row).chars().collect())
        .collect();
    let word: Vec<char> = topic.chars().collect();
    let (heading, column) = rows
        .iter()
        .enumerate()
        .find_map(|(at, row)| {
            let found = row.windows(word.len()).position(|w| w == word.as_slice())?;
            // The heading stands alone in its cell: a space or the frame before it.
            (found > 0 && matches!(row[found - 1], ' ' | '│')).then_some((at, found))
        })
        .unwrap_or_else(|| panic!("no topic {topic:?} on\n{}", screen.text()));
    let below = rows.get(heading + 1).unwrap_or_else(|| {
        panic!(
            "the topic {topic:?} has no line below it on\n{}",
            screen.text()
        )
    });
    let line: String = below.iter().skip(column).collect();
    let mut cells = line
        .split("  ")
        .map(str::trim)
        .filter(|cell| !cell.is_empty());
    let keys = cells.next().unwrap_or_default();
    let description = cells.next().unwrap_or_default();
    format!("{keys}  {description}")
}

/// Runs `body`, which must panic, and gives the panic's message.
pub fn panic_message(body: impl FnOnce()) -> String {
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
    let payload = caught.expect_err("the call should have failed");
    if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else {
        String::new()
    }
}

/// A started mend that the test did not skip; keeps `Mend` in scope for the macro.
pub type Started = Mend;
/// The profile type, re-exported for the macro's callers.
pub type Profile = Term;

/// Builders for synthetic screens (S072): the snapshot format is checked on grids whose every
/// cell the test chose.
pub mod build {
    use mend_e2e::{Attrs, Cell, Color, Cursor, CursorShape, Modes, Screen};

    /// A cell with the default colours and no attribute.
    pub fn plain(ch: char) -> Cell {
        painted(ch, Color::Default, Color::Default, Attrs::default())
    }

    /// A cell of the given look.
    pub fn painted(ch: char, fg: Color, bg: Color, attrs: Attrs) -> Cell {
        Cell {
            ch,
            wide_continuation: false,
            fg,
            bg,
            attrs,
        }
    }

    /// The second cell of a wide character.
    pub fn continuation() -> Cell {
        Cell {
            wide_continuation: true,
            ..plain(' ')
        }
    }

    /// The cursor most tests use: a visible block at the origin.
    pub fn origin() -> Cursor {
        Cursor {
            col: 0,
            row: 0,
            shape: CursorShape::Block,
            visible: true,
        }
    }

    /// No mode set.
    pub fn no_modes() -> Modes {
        Modes {
            alt_screen: false,
            kitty_flags: 0,
            mouse_reporting: false,
            bracketed_paste: false,
        }
    }

    /// A screen `columns` wide made of `cells` row by row; `cells` fills whole rows.
    pub fn screen(columns: u16, cells: Vec<Cell>) -> Screen {
        with(columns, cells, origin(), no_modes())
    }

    /// As [`screen`], with the cursor and the modes given.
    pub fn with(columns: u16, cells: Vec<Cell>, cursor: Cursor, modes: Modes) -> Screen {
        assert!(columns > 0, "a screen has at least one column");
        assert_eq!(
            cells.len() % usize::from(columns),
            0,
            "the cells do not fill whole rows of {columns}"
        );
        let rows = (cells.len() / usize::from(columns)) as u16;
        Screen::new(columns, rows, cells, cursor, modes)
    }

    /// A screen of plain cells from `rows` of text, each as wide as the first (narrow characters
    /// only).
    pub fn text_screen(rows: &[&str]) -> Screen {
        let columns = rows[0].chars().count() as u16;
        let cells = rows.iter().flat_map(|row| row.chars().map(plain)).collect();
        screen(columns, cells)
    }
}

/// The background of a changed line in the dark set of the design (D030, D053), as RGB.
pub const DARK_CHANGED: u32 = 0x1f2f4a;
/// The background of a changed line in the light set of the design (D030, D053), as RGB.
pub const LIGHT_CHANGED: u32 = 0xdde8fb;

/// The colour of `value`, written `0xRRGGBB`.
pub fn rgb(value: u32) -> Color {
    Color::Rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

/// iTerm2 with mend run through a real tmux (S077).
pub fn tmux_term() -> Term {
    Term::iterm2().through_tmux()
}

/// Runs `tmux -S <socket of mend> <args>` and gives its standard output, trimmed, when tmux
/// succeeds. The command is `tmux`, as in [`tmux_term`]; the harness runs the same command from
/// the profile, which these suites never change.
pub fn try_tmux(mend: &Mend, args: &[&str]) -> Option<String> {
    let socket = mend.tmux_socket().expect("mend runs through tmux");
    let output = Command::new("tmux")
        .arg("-S")
        .arg(socket)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("tmux does not run: {e}"));
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// As [`try_tmux`]; panics when tmux fails.
pub fn tmux(mend: &Mend, args: &[&str]) -> String {
    try_tmux(mend, args).unwrap_or_else(|| panic!("tmux {args:?} failed"))
}

/// The process id of mend's tmux server.
pub fn tmux_server(mend: &Mend) -> u32 {
    let pid = tmux(mend, &["display-message", "-p", "#{pid}"]);
    pid.parse()
        .unwrap_or_else(|e| panic!("tmux gave the pid {pid:?}: {e}"))
}

/// The size of tmux's client, the harness's terminal, as `<columns>x<rows>`.
pub fn client_size(mend: &Mend) -> String {
    tmux(
        mend,
        &["list-clients", "-F", "#{client_width}x#{client_height}"],
    )
}

/// Waits until tmux's client flags (`#{client_flags}`) satisfy `holds`, up to
/// [`Mend::TIMEOUT`]: tmux handles what the harness sends on its own time.
pub fn wait_client_flags(mend: &Mend, holds: impl Fn(&str) -> bool) {
    let deadline = Instant::now() + Mend::TIMEOUT;
    loop {
        let flags = tmux(mend, &["list-clients", "-F", "#{client_flags}"]);
        if holds(&flags) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "tmux's client flags stay {flags:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Whether the process `pid` exists, by `kill -0`.
pub fn alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Presses `select` then copies, and returns once the copy is made: input is handled in order,
/// so once the overlay that `ctrl+p` opens shows, the copy before it has been made.
pub fn copy(mend: &mut Mend, select: &str) {
    mend.press(select);
    mend.press("ctrl+c");
    open_overlay(mend);
}

/// Opens the keys overlay with `ctrl+p` and waits until it is drawn and the screen is still.
pub fn open_overlay(mend: &mut Mend) {
    mend.press("ctrl+p");
    mend.wait_for_text("⎋ or ⌃P to close");
    mend.settle();
}

/// The terminal cursor's column and row.
pub fn cursor(mend: &Mend) -> (u16, u16) {
    let cursor = mend.screen().cursor();
    (cursor.col, cursor.row)
}

/// The topics of the keys overlay, in the order of D070.
pub const TOPICS: [&str; 15] = [
    "Changes",
    "Conflicts",
    "Files",
    "Find",
    "Undo",
    "View",
    "History",
    "Cursor",
    "Selection",
    "Editing",
    "Sidebar list",
    "Prompts",
    "Find bar",
    "Command line",
    "Quit",
];

/// The characters of a screen row, one per column; the second cell of a wide character is a
/// space.
pub fn row_chars(screen: &Screen, row: u16) -> Vec<char> {
    (0..screen.size().0)
        .map(|col| screen.cell(col, row).map_or(' ', |cell| cell.ch))
        .collect()
}

/// The frame of the keys overlay on a screen (D070): the columns and rows of its border.
#[derive(Clone, Copy, Debug)]
pub struct OverlayBox {
    /// The column of the left border.
    pub left: u16,
    /// The column of the right border.
    pub right: u16,
    /// The row of the top border.
    pub top: u16,
    /// The row of the bottom border, the one holding the footer.
    pub bottom: u16,
}

/// Finds the frame of the keys overlay by its footer, `⎋ or ⌃P to close`, which stands in the
/// bottom border, and the corners around it.
pub fn overlay_box(screen: &Screen) -> OverlayBox {
    let footer: Vec<char> = "⎋ or ⌃P to close".chars().collect();
    let (bottom, at) = (0..screen.size().1)
        .find_map(|row| {
            let chars = row_chars(screen, row);
            let at = chars.windows(footer.len()).position(|w| w == footer)?;
            Some((row, at))
        })
        .unwrap_or_else(|| panic!("no overlay footer on\n{}", screen.text()));
    let chars = row_chars(screen, bottom);
    let left = chars[..at]
        .iter()
        .rposition(|c| *c == '└')
        .unwrap_or_else(|| panic!("no bottom left corner on\n{}", screen.text()));
    let right = at
        + footer.len()
        + chars[at + footer.len()..]
            .iter()
            .position(|c| *c == '┘')
            .unwrap_or_else(|| panic!("no bottom right corner on\n{}", screen.text()));
    let top = (0..bottom)
        .rev()
        .find(|row| row_chars(screen, *row)[left] == '┌')
        .unwrap_or_else(|| panic!("no top left corner on\n{}", screen.text()));
    OverlayBox {
        left: left as u16,
        right: right as u16,
        top,
        bottom,
    }
}

impl OverlayBox {
    /// The rows inside the frame.
    pub fn rows(&self) -> std::ops::Range<u16> {
        (self.top + 1)..self.bottom
    }

    /// The columns inside the frame.
    pub fn columns(&self) -> std::ops::Range<u16> {
        (self.left + 1)..self.right
    }

    /// The text inside the frame, one string per row, from the first column inside.
    pub fn text(&self, screen: &Screen) -> Vec<String> {
        self.rows()
            .map(|row| {
                row_chars(screen, row)[usize::from(self.left) + 1..usize::from(self.right)]
                    .iter()
                    .collect()
            })
            .collect()
    }
}

/// A topic heading of the keys overlay: its name and its position on the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    /// The topic's name.
    pub topic: &'static str,
    /// The column of its first letter.
    pub col: u16,
    /// The row.
    pub row: u16,
}

/// The topic headings inside the overlay, row by row and left to right. A heading stands after a
/// blank cell and before two blank cells (an action line has its keys there, so `Find` does not
/// match inside `Find bar`).
pub fn headings(screen: &Screen, frame: &OverlayBox) -> Vec<Heading> {
    let mut found = Vec::new();
    for row in frame.rows() {
        let chars = row_chars(screen, row);
        for col in frame.columns() {
            for topic in TOPICS {
                let word: Vec<char> = topic.chars().collect();
                let at = usize::from(col);
                let end = at + word.len();
                // `at - 1` cannot underflow: the frame's columns start one after its left
                // border, so `at` is at least 1.
                if end + 2 <= chars.len()
                    && chars[at..end] == word[..]
                    && chars[at - 1] == ' '
                    && chars[end] == ' '
                    && chars[end + 1] == ' '
                {
                    found.push(Heading { topic, col, row });
                }
            }
        }
    }
    found
}

/// The start columns of the overlay's columns of topics, from its headings.
pub fn topic_columns(headings: &[Heading]) -> Vec<u16> {
    let mut columns: Vec<u16> = headings.iter().map(|h| h.col).collect();
    columns.sort_unstable();
    columns.dedup();
    columns
}

/// One line of one column of the overlay.
#[derive(Clone, Debug)]
pub struct Line {
    /// The column's start column on the screen.
    pub col: u16,
    /// The row.
    pub row: u16,
    /// The text of the column on this row, without trailing spaces.
    pub text: String,
    /// The keys of an action line: the text before the first two blank cells.
    pub keys: String,
    /// The label of an action line, `None` on a heading.
    pub label: Option<String>,
    /// The offset in the column's text, in chars (cells), at which the label starts.
    pub label_at: Option<usize>,
}

/// The non-blank lines of every column of the overlay: a column runs from its start column to
/// the one before the next column's blank gap, and the last one to the frame.
pub fn lines(screen: &Screen, frame: &OverlayBox, columns: &[u16]) -> Vec<Line> {
    let mut found = Vec::new();
    for (index, start) in columns.iter().enumerate() {
        let end = columns
            .get(index + 1)
            .map_or(frame.right, |next| next.saturating_sub(1));
        for row in frame.rows() {
            let chars = row_chars(screen, row);
            let text: String = chars[usize::from(*start)..usize::from(end)]
                .iter()
                .collect::<String>()
                .trim_end()
                .to_string();
            if text.is_empty() {
                continue;
            }
            // Counted in chars throughout: the keys hold multi-byte Mac symbols, and one char
            // is one cell (`row_chars`).
            let cells: Vec<char> = text.chars().collect();
            let gap = cells.windows(2).position(|w| w == [' ', ' ']);
            let (keys, label, label_at) = match gap {
                None => (text.clone(), None, None),
                Some(gap) => {
                    let label_at = gap
                        + cells[gap..]
                            .iter()
                            .position(|c| *c != ' ')
                            .unwrap_or(cells.len() - gap);
                    (
                        cells[..gap].iter().collect(),
                        Some(cells[label_at..].iter().collect()),
                        Some(label_at),
                    )
                }
            };
            found.push(Line {
                col: *start,
                row,
                text,
                keys,
                label,
                label_at,
            });
        }
    }
    found
}

/// The keys of the action lines whose label is exactly `label`.
pub fn keys_of(lines: &[Line], label: &str) -> Vec<String> {
    lines
        .iter()
        .filter(|line| line.label.as_deref() == Some(label))
        .map(|line| line.keys.clone())
        .collect()
}

/// The text of the last row of a screen without its trailing spaces: mend's status line.
pub fn status_line(screen: &Screen) -> String {
    screen.row_text(screen.size().1 - 1).trim_end().to_string()
}

/// The real `git`: the first one on this process's `PATH`.
pub(crate) fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|git| git.is_file())
        .expect("git on PATH")
}
