//! Helpers shared by the end-to-end suites of S071.
#![allow(dead_code)]

use std::ops::Range;
use std::path::Path;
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
    mend.press("ctrl+p");
    mend.wait_for_text("⎋ or ⌃P to close");
    mend.settle();
}
