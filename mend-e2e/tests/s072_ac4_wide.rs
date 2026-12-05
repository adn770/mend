//! S072 AC4: the second cell of a wide character (D072).

mod common;

use common::build::{self, continuation, painted, plain};
use common::start;
use mend_e2e::{Attrs, Color, Snapshot, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_wide_character_is_once_in_the_text_and_tilde_in_the_styles() {
    let screen = build::screen(4, vec![plain('x'), plain('中'), continuation(), plain('y')]);
    let styled = screen.styled();
    let lines: Vec<&str> = styled.lines().collect();
    assert_eq!(lines[1], "x中y");
    assert_eq!(lines[3], "aa~a");
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_the_continuation_has_no_letter_in_the_legend() {
    let red = Color::Indexed(1);
    let wide = painted('中', red, Color::Default, Attrs::default());
    let second = painted(' ', red, Color::Default, Attrs::default());
    let second = mend_e2e::Cell {
        wide_continuation: true,
        ..second
    };
    let screen = build::screen(2, vec![wide, second]);
    let styled = screen.styled();
    let lines: Vec<&str> = styled.lines().collect();
    assert_eq!(lines[3], "a~");
    assert_eq!(&lines[5..], ["a  fg p1  bg default"]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_real_wide_character_keeps_the_screens_columns() {
    // Row 1 of the left pane reads `1~中文文本`; the gutter takes columns 31 and 32, so the
    // first wide character is at column 33 (S071 AC8).
    let mend = start!("wide-chars", Term::iterm2());
    let screen = mend.screen();
    let styled = screen.styled();
    let lines: Vec<&str> = styled.lines().collect();
    let styles: Vec<char> = lines[42 + 1].chars().collect();
    assert_eq!(styles.len(), 120);
    assert_eq!(styles[34], '~', "{}", lines[42 + 1]);
    assert_ne!(styles[33], '~');
    let snapshot = Snapshot::parse(&styled).unwrap();
    assert!(snapshot.cell(34, 1).unwrap().wide_continuation);
    assert_eq!(snapshot.cell(33, 1).unwrap().ch, '中');
}
