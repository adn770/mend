//! S072 AC6: `screen().cell(col, row)` (D072).

mod common;

use common::build::{self, continuation, painted, plain};
use common::{rgb_backgrounds, start};
use mend_e2e::{Attrs, Color, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac6_a_cell_gives_its_character_colours_and_attributes() {
    let attrs = Attrs {
        bold: true,
        underline: true,
        ..Attrs::default()
    };
    let cell = painted('q', Color::Indexed(2), Color::Rgb(1, 2, 3), attrs);
    let screen = build::screen(2, vec![plain('a'), cell]);
    let got = screen.cell(1, 0).unwrap();
    assert_eq!(got.ch, 'q');
    assert_eq!(got.fg, Color::Indexed(2));
    assert_eq!(got.bg, Color::Rgb(1, 2, 3));
    assert_eq!(got.attrs, attrs);
    assert!(!got.wide_continuation);
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_a_cell_outside_the_screen_is_none_and_a_continuation_is_marked() {
    let screen = build::screen(2, vec![plain('中'), continuation()]);
    assert!(screen.cell(1, 0).unwrap().wide_continuation);
    assert!(screen.cell(2, 0).is_none());
    assert!(screen.cell(0, 1).is_none());
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_a_real_cell_with_a_truecolor_background_can_be_checked_without_a_snapshot() {
    let mend = start!(Term::iterm2());
    let screen = mend.screen();
    let wanted = rgb_backgrounds(&screen);
    assert!(!wanted.is_empty());
    let (r, g, b) = wanted[0];
    let found = screen
        .cells()
        .iter()
        .position(|cell| cell.bg == Color::Rgb(r, g, b))
        .unwrap();
    let (col, row) = ((found % 120) as u16, (found / 120) as u16);
    assert_eq!(screen.cell(col, row).unwrap().bg, Color::Rgb(r, g, b));
}
