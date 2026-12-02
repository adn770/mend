//! Helpers shared by the end-to-end suites of S071.
#![allow(dead_code)]

use mend_e2e::{Color, Mend, Screen, Term};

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
