//! S073 AC3: a snapshot drawn as a picture, each cell a fixed size, in its colours and
//! attributes, bold with the Bold font, the cursor as its shape (D072, owner Q276).
//!
//! These tests draw with the real IosevkaTerm fonts, found as the gallery finds them
//! (`MEND_E2E_FONTS`, or the cache folder), and end with a note when the machine has none.

mod gallery_support;

use gallery_support::*;
use mend_e2e::gallery::{CELL_HEIGHT as H, CELL_WIDTH as W, draw};
use mend_e2e::{Attrs, Cursor, CursorShape};

fn picture_of(screen: &mend_e2e::Screen, dir: &std::path::Path) -> mend_e2e::gallery::Picture {
    draw(&snap(screen), &load(dir), "iterm2", &[])
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_picture_is_its_cells_times_the_fixed_cell_size() {
    let dir = crate::need_fonts!();
    let screen = screen(3, (0..6).map(|_| plain(' ')).collect());
    let picture = picture_of(&screen, &dir);
    assert_eq!((picture.width(), picture.height()), (3 * W, 2 * H));
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_cell_is_painted_in_its_background_colour() {
    let dir = crate::need_fonts!();
    let red = cell(' ', (255, 255, 255), (200, 30, 30), Attrs::default());
    let green = cell(' ', (255, 255, 255), (10, 200, 10), Attrs::default());
    let picture = picture_of(&screen(2, vec![red, green]), &dir);
    assert!(
        cell_pixels(&picture, 0, 0)
            .iter()
            .all(|p| *p == [200, 30, 30, 255])
    );
    assert!(
        cell_pixels(&picture, 1, 0)
            .iter()
            .all(|p| *p == [10, 200, 10, 255])
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_glyph_is_painted_in_its_foreground_colour() {
    let dir = crate::need_fonts!();
    let block = cell('█', (250, 10, 10), (0, 0, 0), Attrs::default());
    let letter = cell('H', (250, 10, 10), (0, 0, 0), Attrs::default());
    let picture = picture_of(&screen(2, vec![block, letter]), &dir);
    // The full block has pixels of the pure foreground colour.
    assert!(cell_pixels(&picture, 0, 0).contains(&[250, 10, 10, 255]));
    // Anti-aliasing blends the foreground with the background, so no pixel of the letter is
    // bluer or greener than red.
    let pixels = cell_pixels(&picture, 1, 0);
    assert!(pixels.iter().any(|p| p[0] > 100), "the letter has ink");
    assert!(pixels.iter().all(|p| p[0] >= p[1] && p[0] >= p[2]));
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_reverse_swaps_foreground_and_background() {
    let dir = crate::need_fonts!();
    let reversed = Attrs {
        reverse: true,
        ..Attrs::default()
    };
    let one = cell(' ', (200, 30, 30), (10, 10, 200), reversed);
    let picture = picture_of(&screen(1, vec![one]), &dir);
    assert!(
        cell_pixels(&picture, 0, 0)
            .iter()
            .all(|p| *p == [200, 30, 30, 255])
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_underline_and_strikethrough_draw_a_line_in_an_empty_cell() {
    let dir = crate::need_fonts!();
    let under = Attrs {
        underline: true,
        ..Attrs::default()
    };
    let struck = Attrs {
        strikethrough: true,
        ..Attrs::default()
    };
    let cells = vec![
        plain(' '),
        cell(' ', (255, 255, 255), (0, 0, 0), under),
        cell(' ', (255, 255, 255), (0, 0, 0), struck),
    ];
    let picture = picture_of(&screen(3, cells), &dir);
    assert_eq!(ink(&picture, 0, 0, BLACK), 0);
    assert!(
        ink(&picture, 1, 0, BLACK) >= W as usize,
        "a line across the cell"
    );
    assert!(
        ink(&picture, 2, 0, BLACK) >= W as usize,
        "a line across the cell"
    );
    // Not at the same height.
    assert_ne!(cell_pixels(&picture, 1, 0), cell_pixels(&picture, 2, 0));
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_bold_is_drawn_with_the_bold_font() {
    let dir = crate::need_fonts!();
    let bold = Attrs {
        bold: true,
        ..Attrs::default()
    };
    let regular = cell('H', (255, 255, 255), (0, 0, 0), Attrs::default());
    let heavy = cell('H', (255, 255, 255), (0, 0, 0), bold);
    let picture = picture_of(&screen(2, vec![regular, heavy]), &dir);
    let (r, b) = (brightness(&picture, 0, 0), brightness(&picture, 1, 0));
    assert!(r > 0, "the regular H has ink");
    assert!(
        b > r,
        "the bold H has more ink than the regular one ({b} vs {r})"
    );
}

/// Three black cells in a row, the cursor on the middle one.
fn with_cursor(shape: CursorShape, visible: bool) -> mend_e2e::gallery::Picture {
    let dir = need_dir();
    let cursor = Cursor {
        col: 1,
        row: 0,
        shape,
        visible,
    };
    let screen = screen_with(3, (0..3).map(|_| plain(' ')).collect(), cursor);
    picture_of(&screen, &dir)
}

fn need_dir() -> std::path::PathBuf {
    fonts_dir().expect("the caller checked for the fonts")
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_block_cursor_fills_its_cell() {
    let _ = crate::need_fonts!();
    let picture = with_cursor(CursorShape::Block, true);
    assert_eq!(ink(&picture, 0, 0, BLACK), 0);
    assert_eq!(ink(&picture, 2, 0, BLACK), 0);
    assert_ne!(picture.pixel(W + W / 2, H / 2), BLACK);
    assert_ne!(picture.pixel(W, 0), BLACK);
    assert_ne!(picture.pixel(2 * W - 1, H - 1), BLACK);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_bar_cursor_is_a_vertical_line_at_the_left_of_its_cell() {
    let _ = crate::need_fonts!();
    let picture = with_cursor(CursorShape::Bar, true);
    assert_eq!(ink(&picture, 0, 0, BLACK), 0);
    assert_eq!(ink(&picture, 2, 0, BLACK), 0);
    for y in 0..H {
        assert_ne!(picture.pixel(W, y), BLACK, "the bar covers row {y}");
    }
    assert_eq!(picture.pixel(W + W / 2, H / 2), BLACK);
    assert_eq!(picture.pixel(2 * W - 1, H / 2), BLACK);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_an_underline_cursor_is_a_horizontal_line_at_the_bottom_of_its_cell() {
    let _ = crate::need_fonts!();
    let picture = with_cursor(CursorShape::Underline, true);
    assert_eq!(ink(&picture, 0, 0, BLACK), 0);
    assert_eq!(ink(&picture, 2, 0, BLACK), 0);
    for x in W..2 * W {
        assert_ne!(picture.pixel(x, H - 1), BLACK, "the line covers column {x}");
    }
    assert_eq!(picture.pixel(W + W / 2, H / 2), BLACK);
    assert_eq!(picture.pixel(W + W / 2, 0), BLACK);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_hidden_cursor_is_not_drawn() {
    let _ = crate::need_fonts!();
    for shape in [CursorShape::Block, CursorShape::Bar, CursorShape::Underline] {
        let picture = with_cursor(shape, false);
        for col in 0..3 {
            assert_eq!(ink(&picture, col, 0, BLACK), 0, "{shape:?}");
        }
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_cursor_is_drawn_on_the_row_it_is_on() {
    let dir = crate::need_fonts!();
    let cursor = Cursor {
        col: 0,
        row: 1,
        shape: CursorShape::Block,
        visible: true,
    };
    let screen = screen_with(1, vec![plain(' '), plain(' ')], cursor);
    let picture = picture_of(&screen, &dir);
    assert_eq!(ink(&picture, 0, 0, BLACK), 0);
    assert_ne!(picture.pixel(W / 2, H + H / 2), BLACK);
}
