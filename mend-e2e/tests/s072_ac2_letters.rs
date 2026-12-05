//! S072 AC2: style letters in order of first appearance (D072).

mod common;

use common::build::{self, painted, plain};
use common::panic_message;
use mend_e2e::{Attrs, Color};

const ALL_LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// A row of `count` cells, each with its own foreground palette entry.
fn distinct_styles(count: u16) -> mend_e2e::Screen {
    let cells = (0..count)
        .map(|n| {
            painted(
                'x',
                Color::Indexed(n as u8),
                Color::Default,
                Attrs::default(),
            )
        })
        .collect();
    build::screen(count, cells)
}

fn styles_row(styled: &str, text_rows: usize) -> String {
    styled.lines().nth(text_rows + 2).unwrap().to_string()
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_letters_follow_the_first_appearance_reading_rows_then_cells() {
    // Row 0 shows styles X Y X; row 1 shows Z Y X: first appearances are X, Y, Z.
    let x = Color::Indexed(1);
    let y = Color::Indexed(2);
    let z = Color::Indexed(3);
    let at = |fg| painted('.', fg, Color::Default, Attrs::default());
    let screen = build::screen(3, vec![at(x), at(y), at(x), at(z), at(y), at(x)]);
    let styled = screen.styled();
    let lines: Vec<&str> = styled.lines().collect();
    assert_eq!(lines[4], "aba");
    assert_eq!(lines[5], "cba");
    assert_eq!(
        &lines[7..],
        [
            "a  fg p1  bg default",
            "b  fg p2  bg default",
            "c  fg p3  bg default"
        ]
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_letters_run_from_a_to_z_then_capitals_then_digits() {
    let screen = distinct_styles(62);
    let styled = screen.styled();
    assert_eq!(styles_row(&styled, 1), ALL_LETTERS);
    let legend: Vec<&str> = styled.lines().skip(5).collect();
    assert_eq!(legend.len(), 62);
    assert_eq!(legend[26], "A  fg p26  bg default");
    assert_eq!(legend[52], "0  fg p52  bg default");
    assert_eq!(legend[61], "9  fg p61  bg default");
}

/// The message a snapshot needing a 63rd letter fails with.
const TOO_MANY: &str =
    "cannot take the snapshot: the cells need more than the 62 style letters a snapshot has";

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_screen_needing_more_than_62_letters_fails_with_a_message() {
    let screen = distinct_styles(63);
    let message = panic_message(|| {
        let _ = screen.styled();
    });
    assert_eq!(message, TOO_MANY);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_region_needing_more_than_62_letters_fails_with_the_same_message() {
    let screen = distinct_styles(64);
    let message = panic_message(|| {
        let _ = screen.region(1, 0, 63, 1);
    });
    assert_eq!(message, TOO_MANY);
    // One letter fewer is enough for 62 cells.
    let region = screen.region(1, 0, 62, 1);
    assert_eq!(styles_row(&region, 1), ALL_LETTERS);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_region_gets_its_own_letters_from_a() {
    // Row 0 uses a, b; the region on row 1 only shows the style that is `b` on the screen.
    let other = painted('.', Color::Indexed(4), Color::Default, Attrs::default());
    let screen = build::screen(3, vec![plain('x'), other, other, other, other, other]);
    let region = screen.region(1, 1, 2, 1);
    let lines: Vec<&str> = region.lines().collect();
    assert_eq!(lines[3], "aa", "{region}");
    assert_eq!(lines[4], "── legend ──", "{region}");
    assert_eq!(&lines[5..], ["a  fg p4  bg default"], "{region}");
}
