//! S095 AC3: a frame is the gallery's picture of the screen with a caption strip of two text rows
//! below it, in the same font and cell size, on the profile's background: the scene line on the
//! first row, the key caption on the second; the terminal part is pixel for pixel the gallery's
//! picture of the same screen (D078, Q335).

mod film_support;
mod gallery_support;

use film_support::*;
use gallery_support::{plain, screen};
use mend_e2e::film::frame_picture;
use mend_e2e::{Attrs, Cell, Color, Screen};

const DARK: [u8; 4] = [0x1e, 0x1e, 0x1e, 255];
const LIGHT: [u8; 4] = [0xff, 0xff, 0xff, 255];

/// A screen of two rows of 20 columns with text, colours and a bold word.
fn terminal() -> Screen {
    let mut cells = Vec::new();
    for (row, text) in ["  diff --git a/x", "+ a new line here"].iter().enumerate() {
        for (col, ch) in format!("{text:<20}").chars().enumerate() {
            let mut cell = plain(ch);
            if row == 1 && col < 3 {
                cell.fg = Color::Rgb(0, 200, 0);
                cell.attrs = Attrs {
                    bold: true,
                    ..Attrs::default()
                };
            }
            cells.push(cell);
        }
    }
    screen(20, cells)
}

/// A strip as the gallery draws it: the same two lines on two rows of default colours.
fn strip_cells(lines: [&str; 2], columns: usize) -> Vec<Cell> {
    lines
        .iter()
        .flat_map(|line| {
            let mut chars: Vec<char> = line.chars().collect();
            chars.resize(columns, ' ');
            chars.into_iter().map(|ch| Cell {
                ch,
                wide_continuation: false,
                fg: Color::Default,
                bg: Color::Default,
                attrs: Attrs::default(),
            })
        })
        .collect()
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_frame_is_two_cell_rows_taller_than_the_terminal() {
    let dir = film_fonts!();
    let fonts = load(&dir);
    let picture = frame_picture(&terminal(), &fonts, "iterm2", "the scene", "⌃↓  next");
    assert_eq!(picture.width(), 20 * W);
    assert_eq!(picture.height(), (2 + 2) * H);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_terminal_part_is_pixel_for_pixel_the_galleries_picture() {
    let dir = film_fonts!();
    let fonts = load(&dir);
    let screen = terminal();
    let picture = frame_picture(&screen, &fonts, "iterm2", "the scene", "⌃↓  next");
    let gallery = gallery_picture(&screen, &fonts, "iterm2");
    assert_eq!(gallery.height(), 2 * H);
    assert_eq!(first_difference(&picture, &gallery), None);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_terminal_part_does_not_depend_on_the_caption() {
    let dir = film_fonts!();
    let fonts = load(&dir);
    let screen = terminal();
    let a = frame_picture(&screen, &fonts, "iterm2", "one scene", "key  one");
    let b = frame_picture(&screen, &fonts, "iterm2", "", "");
    assert!(same_rows(&a, &b, 0, 2 * H));
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_strip_stands_on_the_profiles_dark_background() {
    let dir = film_fonts!();
    let fonts = load(&dir);
    let picture = frame_picture(&terminal(), &fonts, "iterm2", "the scene", "key  caption");
    // The far right of both strip rows is bare background, not the terminal cells' black.
    for y in 2 * H..4 * H {
        assert_eq!(picture.pixel(20 * W - 1, y), DARK, "row {y}");
        assert_eq!(picture.pixel(20 * W - 5, y), DARK, "row {y}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_strip_stands_on_the_profiles_light_background() {
    let dir = film_fonts!();
    let fonts = load(&dir);
    let picture = frame_picture(&terminal(), &fonts, "iterm2_light", "the scene", "a  b");
    for y in 2 * H..4 * H {
        assert_eq!(picture.pixel(20 * W - 1, y), LIGHT, "row {y}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_scene_line_is_on_the_first_row_of_the_strip() {
    let dir = film_fonts!();
    let fonts = load(&dir);
    let picture = frame_picture(&terminal(), &fonts, "iterm2", "the scene", "");
    let ink = |row| {
        rows_of(&picture, row * H, H)
            .iter()
            .filter(|p| **p != DARK)
            .count()
    };
    assert!(ink(2) > 0, "the first strip row holds the scene line");
    assert_eq!(ink(3), 0, "the second strip row is bare");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_key_caption_is_on_the_second_row_of_the_strip() {
    let dir = film_fonts!();
    let fonts = load(&dir);
    let picture = frame_picture(&terminal(), &fonts, "iterm2", "", "n  next change");
    let ink = |row| {
        rows_of(&picture, row * H, H)
            .iter()
            .filter(|p| **p != DARK)
            .count()
    };
    assert_eq!(ink(2), 0, "the first strip row is bare");
    assert!(ink(3) > 0, "the second strip row holds the key caption");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_strip_text_is_drawn_in_the_galleries_font_and_cell_grid() {
    let dir = film_fonts!();
    let fonts = load(&dir);
    let (scene, caption) = ("review the changes", "alt  next change");
    let picture = frame_picture(&terminal(), &fonts, "iterm2", scene, caption);
    // The same two lines as the gallery draws them in two rows of default colours.
    let reference = gallery_picture(
        &screen_of(strip_cells([scene, caption], 20)),
        &fonts,
        "iterm2",
    );
    // Which pixels carry ink (differ from the background) is the same, glyph for glyph.
    let ink = |p: &mend_e2e::gallery::Picture, y| {
        (0..p.width())
            .map(|x| p.pixel(x, y) != DARK)
            .collect::<Vec<_>>()
    };
    for y in 0..2 * H {
        assert_eq!(
            ink(&picture, 2 * H + y),
            ink(&reference, y),
            "pixel row {y}"
        );
    }
}

fn screen_of(cells: Vec<Cell>) -> Screen {
    screen(20, cells)
}
