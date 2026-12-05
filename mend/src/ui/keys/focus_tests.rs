//! S103 tests: the keys overlay looks focused (D053, D070, owner Q362).
//!
//! `render_styled` draws the box's border and the topic headings in the focused border's style
//! (bold cyan with colour, bold only with colour off) and everything else in the normal text
//! style: no colour, no attribute. The overlay's layout, text and scrolling are those of
//! `render`, which the tests of S043 and S067 keep covering (AC5).

use crossterm::event::{KeyCode as CtKey, KeyEvent as CtEvent};
use mend_core::config::KeymapName;
use mend_core::keymap::{KeyNotation, Keymap};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};

use super::KeysOverlay;
use crate::ui::colors::{Background, Depth, Styles};

/// A wide screen whose box holds the whole list.
fn wide() -> Rect {
    Rect::new(0, 0, 200, 50)
}

/// A screen whose box is one column and far shorter than the list, so it scrolls.
fn short() -> Rect {
    Rect::new(0, 0, 60, 16)
}

fn overlay() -> KeysOverlay {
    let name = KeymapName::Meld;
    KeysOverlay::new(
        &Keymap::with_overrides(name, &[]).unwrap(),
        name,
        false,
        KeyNotation::Plain,
    )
}

fn coloured() -> Styles {
    Styles::new(Depth::Truecolor, Background::Dark, false)
}

fn mono() -> Styles {
    Styles::new(Depth::None, Background::Dark, false)
}

fn draw(overlay: &KeysOverlay, screen: Rect, styles: &Styles) -> Buffer {
    let mut buf = Buffer::empty(screen);
    overlay.render_styled(screen, &mut buf, styles);
    buf
}

/// The (foreground, modifier) of the cell at (`x`, `y`).
fn look(buf: &Buffer, x: u16, y: u16) -> (Color, Modifier) {
    let cell = &buf[(x, y)];
    (cell.fg, cell.modifier)
}

/// The look of the border and the headings with colour (`true`) or without.
fn focus_look(with_colour: bool) -> (Color, Modifier) {
    if with_colour {
        (Color::Cyan, Modifier::BOLD)
    } else {
        (Color::Reset, Modifier::BOLD)
    }
}

/// The look of the normal text: no colour, no attribute.
const TEXT: (Color, Modifier) = (Color::Reset, Modifier::empty());

fn chars(buf: &Buffer, y: u16) -> Vec<char> {
    (buf.area.x..buf.area.right())
        .map(|x| buf[(x, y)].symbol().chars().next().unwrap_or(' '))
        .collect()
}

fn is_edge(c: char) -> bool {
    c == ' ' || "│─┌┐└┘".contains(c)
}

/// The cells of the topic headings drawn on `buf`: a heading stands after a blank or the border
/// and before a blank or the border; of two titles matching at one place the longer is it.
/// A label equal to a title would be taken for a heading too; the heading test counts the cells
/// found against the titles, so such a match would fail it rather than pass unseen.
fn heading_cells(o: &KeysOverlay, buf: &Buffer) -> Vec<(u16, u16)> {
    let mut out = Vec::new();
    for y in buf.area.y..buf.area.bottom() {
        let row = chars(buf, y);
        for x in 1..row.len() {
            let found = o
                .sections()
                .iter()
                .map(|s| s.title)
                .filter(|t| {
                    let want: Vec<char> = t.chars().collect();
                    row.get(x..x + want.len()) == Some(&want[..])
                        && is_edge(row[x - 1])
                        && row.get(x + want.len()).is_none_or(|c| is_edge(*c))
                })
                .max_by_key(|t| t.chars().count());
            if let Some(title) = found {
                let n = u16::try_from(title.chars().count()).unwrap();
                out.extend((0..n).map(|i| (u16::try_from(x).unwrap() + i, y)));
            }
        }
    }
    out
}

/// Whether (`x`, `y`) is on the border of `frame`.
fn on_border(frame: Rect, x: u16, y: u16) -> bool {
    x == frame.x || x == frame.right() - 1 || y == frame.y || y == frame.bottom() - 1
}

/// Checks every cell of the box: the border and the heading cells in the focus look, all others
/// in the normal text look. The footer hint's own cells are the normal look; the border cells
/// around them are the focus look.
fn check_box(o: &KeysOverlay, screen: Rect, buf: &Buffer, with_colour: bool, what: &str) {
    let frame = o.frame(screen);
    let focus = focus_look(with_colour);
    let headings = heading_cells(o, buf);
    let hint: Vec<char> = o.close_hint().chars().collect();
    let bottom = chars(buf, frame.bottom() - 1);
    let hint_at = bottom
        .windows(hint.len())
        .position(|w| w == &hint[..])
        .expect("the footer hint is drawn in the bottom border");
    for y in frame.y..frame.bottom() {
        for x in frame.x..frame.right() {
            let in_hint = y == frame.bottom() - 1
                && (hint_at..hint_at + hint.len()).contains(&usize::from(x));
            let want = if in_hint {
                TEXT
            } else if on_border(frame, x, y) || headings.contains(&(x, y)) {
                focus
            } else {
                TEXT
            };
            assert_eq!(
                look(buf, x, y),
                want,
                "{what}: cell ({x}, {y}) {:?}",
                buf[(x, y)].symbol()
            );
        }
    }
}

// AC1
#[test]
fn ac1_every_border_cell_is_bold_cyan() {
    let o = overlay();
    let buf = draw(&o, wide(), &coloured());
    let frame = o.frame(wide());
    for x in frame.x..frame.right() {
        for y in [frame.y, frame.bottom() - 1] {
            // The footer hint's letters sit in the bottom border and are the text look (AC2).
            if y == frame.bottom() - 1 && buf[(x, y)].symbol().chars().all(|c| !"─└┘".contains(c))
            {
                continue;
            }
            assert_eq!(
                look(&buf, x, y),
                (Color::Cyan, Modifier::BOLD),
                "({x}, {y})"
            );
        }
    }
    for y in frame.y..frame.bottom() {
        for x in [frame.x, frame.right() - 1] {
            assert_eq!(
                look(&buf, x, y),
                (Color::Cyan, Modifier::BOLD),
                "({x}, {y})"
            );
        }
    }
}

// AC1
#[test]
fn ac1_the_border_matches_the_focused_border_of_the_panes() {
    let styles = coloured();
    let o = overlay();
    let buf = draw(&o, wide(), &styles);
    let frame = o.frame(wide());
    let style = styles.focused_border();
    let cell = &buf[(frame.x, frame.y)];
    assert_eq!(cell.fg, style.fg.unwrap());
    assert_eq!(cell.modifier, style.add_modifier);
}

// AC1
#[test]
fn ac1_the_bottom_row_dashes_on_both_sides_of_the_footer_are_bold_cyan() {
    let o = overlay();
    let buf = draw(&o, wide(), &coloured());
    let frame = o.frame(wide());
    let bottom = chars(&buf, frame.bottom() - 1);
    let hint: Vec<char> = o.close_hint().chars().collect();
    let at = bottom
        .windows(hint.len())
        .position(|w| w == &hint[..])
        .unwrap();
    let before: Vec<usize> = (1..at).filter(|&i| bottom[i] == '─').collect();
    let after: Vec<usize> = (at + hint.len()..bottom.len() - 1)
        .filter(|&i| bottom[i] == '─')
        .collect();
    assert!(!before.is_empty() && !after.is_empty(), "{bottom:?}");
    for i in before.into_iter().chain(after) {
        let x = u16::try_from(i).unwrap();
        assert_eq!(
            look(&buf, x, frame.bottom() - 1),
            (Color::Cyan, Modifier::BOLD),
            "{x}"
        );
    }
}

// AC2
#[test]
fn ac2_every_topic_heading_is_bold_cyan() {
    let o = overlay();
    let buf = draw(&o, wide(), &coloured());
    let cells = heading_cells(&o, &buf);
    // One heading per topic, whole: the cells of all the titles.
    let letters: usize = o.sections().iter().map(|s| s.title.chars().count()).sum();
    assert_eq!(cells.len(), letters, "every topic's heading is found once");
    for (x, y) in cells {
        assert_eq!(
            look(&buf, x, y),
            (Color::Cyan, Modifier::BOLD),
            "({x}, {y})"
        );
    }
}

// AC2
#[test]
fn ac2_keys_labels_and_footer_hint_keep_the_normal_text_style() {
    let o = overlay();
    let screen = wide();
    let buf = draw(&o, screen, &coloured());
    check_box(&o, screen, &buf, true, "colour on");
}

// AC3
#[test]
fn ac3_with_colour_off_border_and_headings_are_bold_without_colour() {
    let o = overlay();
    let buf = draw(&o, wide(), &mono());
    let frame = o.frame(wide());
    assert_eq!(look(&buf, frame.x, frame.y), (Color::Reset, Modifier::BOLD));
    assert_eq!(
        look(&buf, frame.right() - 1, frame.bottom() - 1),
        (Color::Reset, Modifier::BOLD)
    );
    let cells = heading_cells(&o, &buf);
    assert!(!cells.is_empty());
    for (x, y) in cells {
        assert_eq!(
            look(&buf, x, y),
            (Color::Reset, Modifier::BOLD),
            "({x}, {y})"
        );
    }
}

// AC3
#[test]
fn ac3_with_colour_off_keys_labels_and_footer_hint_are_plain() {
    let o = overlay();
    let screen = wide();
    let buf = draw(&o, screen, &mono());
    check_box(&o, screen, &buf, false, "colour off");
}

// AC4
#[test]
fn ac4_a_heading_keeps_its_style_on_whatever_row_it_lands_on() {
    for with_colour in [true, false] {
        let styles = if with_colour { coloured() } else { mono() };
        let screen = short();
        let mut o = overlay();
        let mut seen_off_first_row = false;
        let mut last = usize::MAX;
        while o.scroll() != last {
            last = o.scroll();
            let buf = draw(&o, screen, &styles);
            check_box(&o, screen, &buf, with_colour, &format!("scroll {last}"));
            let frame = o.frame(screen);
            seen_off_first_row |= heading_cells(&o, &buf)
                .iter()
                .any(|&(_, y)| y > frame.y + 1);
            o.key(CtEvent::from(CtKey::Down), screen);
        }
        assert!(last > 0, "the list scrolls on this screen");
        assert!(seen_off_first_row, "a heading landed below the first row");
    }
}

// AC4
#[test]
fn ac4_a_page_down_and_back_up_keeps_the_styles() {
    let screen = short();
    let mut o = overlay();
    o.key(CtEvent::from(CtKey::PageDown), screen);
    assert!(o.scroll() > 0);
    let buf = draw(&o, screen, &coloured());
    check_box(&o, screen, &buf, true, "after page down");
    o.key(CtEvent::from(CtKey::PageUp), screen);
    let buf = draw(&o, screen, &coloured());
    check_box(&o, screen, &buf, true, "after page up");
}

// AC2
#[test]
fn ac2_a_clipped_heading_keeps_the_focus_look_on_its_visible_letters() {
    // A box so narrow that the longer titles are cut at its right edge. The list is scrolled
    // from top to bottom; on each screen a row whose text is a title, whole or cut to the
    // room left, is a heading: its visible letters have the focus look and the rest of the
    // row the normal text look. Every topic is met once, and at least one of them cut.
    for with_colour in [true, false] {
        let styles = if with_colour { coloured() } else { mono() };
        let screen = Rect::new(0, 0, 12, 20);
        let mut o = overlay();
        let titles: Vec<&str> = o.sections().iter().map(|s| s.title).collect();
        let mut met = std::collections::BTreeSet::new();
        let mut clipped = false;
        let mut last = usize::MAX;
        while o.scroll() != last {
            last = o.scroll();
            let buf = draw(&o, screen, &styles);
            let frame = o.frame(screen);
            // The text starts after the border and one blank, and ends at the border.
            let (start, end) = (frame.x + 2, frame.right() - 1);
            let room = usize::from(end - start);
            for y in frame.y + 1..frame.bottom() - 1 {
                let text: String = (start..end).map(|x| buf[(x, y)].symbol()).collect();
                let text = text.trim_end();
                let Some(title) = titles.iter().find(|t| {
                    let cut: String = t.chars().take(room).collect();
                    !text.is_empty() && text == cut
                }) else {
                    continue;
                };
                met.insert(usize::from(y - frame.y - 1) + last);
                clipped |= title.chars().count() > room;
                let shown = u16::try_from(text.chars().count()).unwrap();
                for x in frame.x + 1..end {
                    let want = if (start..start + shown).contains(&x) {
                        focus_look(with_colour)
                    } else {
                        TEXT
                    };
                    assert_eq!(look(&buf, x, y), want, "{title:?} at ({x}, {y})");
                }
            }
            o.key(CtEvent::from(CtKey::Down), screen);
        }
        assert_eq!(met.len(), titles.len(), "every topic's heading is met once");
        assert!(clipped, "a heading is cut by the box's edge");
    }
}
