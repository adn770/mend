//! S073 AC4: a character the fonts lack is an outlined box filling the cell; a wide character
//! spans its two cells (D072). IosevkaTerm Nerd Font Mono has no glyph for U+10FFFF or for CJK
//! characters such as 世 (checked with ab_glyph: glyph id 0).

mod gallery_support;

use gallery_support::*;
use mend_e2e::Attrs;
use mend_e2e::gallery::{CELL_HEIGHT as H, CELL_WIDTH as W, draw};

const FG: [u8; 4] = [255, 255, 255, 255];

fn continuation() -> mend_e2e::Cell {
    mend_e2e::Cell {
        wide_continuation: true,
        ..plain(' ')
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_missing_character_is_an_outlined_box_filling_the_cell() {
    let dir = crate::need_fonts!();
    let picture = draw(
        &snap(&screen(1, vec![plain('\u{10FFFF}')])),
        &load(&dir),
        "iterm2",
        &[],
    );
    // The outline touches all four edges of the cell, in the foreground colour.
    for y in 0..H {
        assert_eq!(picture.pixel(0, y), FG, "left edge, row {y}");
        assert_eq!(picture.pixel(W - 1, y), FG, "right edge, row {y}");
    }
    for x in 0..W {
        assert_eq!(picture.pixel(x, 0), FG, "top edge, column {x}");
        assert_eq!(picture.pixel(x, H - 1), FG, "bottom edge, column {x}");
    }
    // An outline, not a filled block.
    assert_eq!(picture.pixel(W / 2, H / 2), BLACK);
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_missing_character_takes_its_own_foreground_colour() {
    let dir = crate::need_fonts!();
    let one = cell('\u{10FFFF}', (200, 30, 30), (0, 0, 0), Attrs::default());
    let picture = draw(&snap(&screen(1, vec![one])), &load(&dir), "iterm2", &[]);
    assert_eq!(picture.pixel(0, H / 2), [200, 30, 30, 255]);
    assert_eq!(picture.pixel(W / 2, H / 2), BLACK);
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_missing_wide_character_is_one_box_over_its_two_cells() {
    let dir = crate::need_fonts!();
    let picture = draw(
        &snap(&screen(2, vec![plain('世'), continuation()])),
        &load(&dir),
        "iterm2",
        &[],
    );
    assert_eq!(picture.width(), 2 * W);
    for y in 0..H {
        assert_eq!(picture.pixel(0, y), FG, "left edge, row {y}");
        assert_eq!(picture.pixel(2 * W - 1, y), FG, "right edge, row {y}");
    }
    for x in 0..2 * W {
        assert_eq!(picture.pixel(x, 0), FG, "top edge, column {x}");
        assert_eq!(picture.pixel(x, H - 1), FG, "bottom edge, column {x}");
    }
    // The seam between the two cells is inside the box: no edge there.
    assert_eq!(picture.pixel(W, H / 2), BLACK);
    assert_eq!(picture.pixel(W - 1, H / 2), BLACK);
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_wide_character_leaves_the_cells_after_it_alone() {
    let dir = crate::need_fonts!();
    let cells = vec![plain('世'), continuation(), plain(' ')];
    let picture = draw(&snap(&screen(3, cells)), &load(&dir), "iterm2", &[]);
    assert_eq!(ink(&picture, 2, 0, BLACK), 0);
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_character_the_font_has_is_not_boxed() {
    let dir = crate::need_fonts!();
    let picture = draw(
        &snap(&screen(1, vec![plain('H')])),
        &load(&dir),
        "iterm2",
        &[],
    );
    let top: Vec<_> = (0..W).map(|x| picture.pixel(x, 0)).collect();
    assert!(top.contains(&BLACK), "no outline along the top edge");
    assert!(ink(&picture, 0, 0, BLACK) > 0);
}
