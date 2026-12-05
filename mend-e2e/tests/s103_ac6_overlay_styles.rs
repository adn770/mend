//! S103 AC6: the keys overlay looks focused on the real screen (D053, D070, D072, D079; owner
//! Q362).
//!
//! The `modified` fixture at 200 x 40, meld keymap, opened with `ctrl+p`. Under `iterm2` the
//! border cells of the box (corners, top, sides and bottom, the `─` on both sides of the footer
//! `⎋ or ⌃P to close` included) and the topic headings are bold in the palette's ANSI cyan, the
//! focused border's colour (the cell of a focused pane's border before the overlay opens);
//! the keys, the labels and the footer's own text have the default colours and no attribute.
//! Under `mono` (`NO_COLOR=1`) the border and the headings are bold in the default colours and
//! the rest is plain; its footer reads `esc or ctrl+p to close`, as `mono` is no Mac terminal.
//! The overlay is 200 columns wide so that every topic shows.

mod common;

use common::{OverlayBox, TOPICS, headings, row_chars, start};
use mend_e2e::{Attrs, Cell, Color, Mend, Screen, Term};

/// The footer under `iterm2`, which writes keys as Mac menus do (D070).
const MAC_FOOTER: &str = "⎋ or ⌃P to close";
/// The footer under `mono`, which is no Mac terminal: the configuration notation.
const PLAIN_FOOTER: &str = "esc or ctrl+p to close";

/// Opens the overlay with `ctrl+p` and waits until its `footer` is drawn and the screen is
/// still.
fn open(mend: &mut Mend, footer: &str) {
    mend.press("ctrl+p");
    mend.wait_for_text(footer);
    mend.settle();
}

/// The frame of the overlay, found by its `footer` in the bottom border and the corners around
/// it.
fn frame_of(screen: &Screen, footer: &str) -> OverlayBox {
    let footer: Vec<char> = footer.chars().collect();
    let (bottom, at) = (0..screen.size().1)
        .find_map(|row| {
            let chars = row_chars(screen, row);
            let at = chars.windows(footer.len()).position(|w| w == footer)?;
            Some((row, at))
        })
        .unwrap_or_else(|| panic!("no overlay footer on\n{}", screen.text()));
    let chars = row_chars(screen, bottom);
    let left = chars[..at].iter().rposition(|c| *c == '└').expect("corner");
    let right = at
        + footer.len()
        + chars[at + footer.len()..]
            .iter()
            .position(|c| *c == '┘')
            .expect("corner");
    let top = (0..bottom)
        .rev()
        .find(|row| row_chars(screen, *row)[left] == '┌')
        .expect("corner");
    OverlayBox {
        left: left as u16,
        right: right as u16,
        top,
        bottom,
    }
}

fn look(cell: Cell) -> (Color, Color, Attrs) {
    (cell.fg, cell.bg, cell.attrs)
}

fn at(screen: &Screen, col: u16, row: u16) -> Cell {
    screen.cell(col, row).expect("a cell on the screen")
}

/// Whether (`col`, `row`) is on the border of `frame`.
fn on_border(frame: &OverlayBox, col: u16, row: u16) -> bool {
    col == frame.left || col == frame.right || row == frame.top || row == frame.bottom
}

/// Checks every cell of the box: the border and the heading cells have `focus`, every other
/// cell, the footer's own text included, has the default colours and no attribute. `focus` is
/// the (foreground, attributes) of the focused border; backgrounds stay the default.
fn check(screen: &Screen, footer: &str, focus: (Color, Attrs)) {
    let frame = frame_of(screen, footer);
    let found = headings(screen, &frame);
    let heading_cells: Vec<(u16, u16)> = found
        .iter()
        .flat_map(|h| (0..h.topic.chars().count() as u16).map(move |i| (h.col + i, h.row)))
        .collect();
    assert_eq!(
        found.len(),
        TOPICS.iter().filter(|t| **t != "Command line").count(),
        "every topic of the meld keymap shows\n{}",
        screen.text()
    );
    let footer: Vec<char> = footer.chars().collect();
    let bottom = row_chars(screen, frame.bottom);
    let footer_at = bottom
        .windows(footer.len())
        .position(|w| w == footer)
        .expect("the footer") as u16;
    let plain = (Color::Default, Color::Default, Attrs::default());
    let focused = (focus.0, Color::Default, focus.1);
    for row in frame.top..=frame.bottom {
        for col in frame.left..=frame.right {
            let in_footer =
                row == frame.bottom && (footer_at..footer_at + footer.len() as u16).contains(&col);
            let want = if in_footer {
                plain
            } else if on_border(&frame, col, row) || heading_cells.contains(&(col, row)) {
                focused
            } else {
                plain
            };
            let cell = at(screen, col, row);
            assert_eq!(
                look(cell),
                want,
                "cell ({col}, {row}) {:?}\n{}",
                cell.ch,
                screen.text()
            );
        }
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_iterm2_the_border_and_headings_are_bold_cyan_and_the_rest_plain() {
    let mut mend = start!(Term::iterm2().size(200, 40));
    // The focused pane's border before the overlay covers it: the colour it has is the one the
    // overlay takes.
    let before = mend.screen();
    let pane = (0..200)
        .find(|col| at(&before, *col, 0).ch == '┌' && at(&before, *col, 0).attrs.bold)
        .expect("the focused pane's border is bold");
    let cyan = at(&before, pane, 0).fg;
    assert_ne!(cyan, Color::Default, "{}", before.text());
    open(&mut mend, MAC_FOOTER);
    let screen = mend.screen();
    check(
        &screen,
        MAC_FOOTER,
        (
            cyan,
            Attrs {
                bold: true,
                ..Attrs::default()
            },
        ),
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_mono_the_border_and_headings_are_bold_without_colour_and_the_rest_plain() {
    let mut mend = start!(Term::mono().size(200, 40));
    open(&mut mend, PLAIN_FOOTER);
    let screen = mend.screen();
    check(
        &screen,
        PLAIN_FOOTER,
        (
            Color::Default,
            Attrs {
                bold: true,
                ..Attrs::default()
            },
        ),
    );
}
