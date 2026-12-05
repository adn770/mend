//! S078 AC6: with the `mono` profile (`NO_COLOR=1`), changed lines are bold and changed words in
//! reverse video (S061 AC9 item 10.4; D053, D074).
//!
//! The `modified` fixture at 120 x 40: line 5 is changed on both sides, and on the right the
//! words `, changed` (columns 87 to 95) are the added ones. The left pane's text starts at
//! column 34 and the right pane's at column 81.

mod common;

use common::start;
use mend_e2e::{Color, Term, snapshot};

#[test]
#[ignore = "full e2e suite"]
fn ac6_s061_10_4_changed_lines_are_bold() {
    let mend = start!(Term::mono());
    let screen = mend.screen();
    for col in (34..=40).chain(81..=86) {
        assert!(
            screen.cell(col, 5).expect("a cell").attrs.bold,
            "{col},5 is not bold\n{}",
            screen.text()
        );
    }
    // The removed line on the left and the added line on the right are changed lines too.
    assert!(
        screen.cell(34, 11).expect("a cell").attrs.bold,
        "{}",
        screen.text()
    );
    assert!(
        screen.cell(81, 16).expect("a cell").attrs.bold,
        "{}",
        screen.text()
    );
    // An unchanged line is plain.
    for col in [34, 38, 81, 85] {
        assert!(!screen.cell(col, 2).expect("a cell").attrs.bold, "{col},2");
    }
    snapshot!(mend, "mono");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s061_10_4_changed_words_are_in_reverse_video() {
    let mend = start!(Term::mono());
    let screen = mend.screen();
    for col in 87..=95 {
        assert!(
            screen.cell(col, 5).expect("a cell").attrs.reverse,
            "{col},5 is not reversed\n{}",
            screen.text()
        );
    }
    // The rest of the line is not reversed.
    for col in [81, 84, 86, 96, 100] {
        assert!(
            !screen.cell(col, 5).expect("a cell").attrs.reverse,
            "{col},5"
        );
    }
    for col in 34..=45 {
        assert!(
            !screen.cell(col, 5).expect("a cell").attrs.reverse,
            "left {col},5"
        );
    }
    snapshot!(mend, "mono");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s061_10_4_no_colour_is_drawn() {
    let mend = start!(Term::mono());
    let screen = mend.screen();
    for row in 1..38 {
        for col in (31..=70).chain(78..=118) {
            let cell = screen.cell(col, row).expect("a cell");
            assert_eq!(
                (cell.fg, cell.bg),
                (Color::Default, Color::Default),
                "{col},{row} {:?}",
                cell.ch
            );
        }
    }
    snapshot!(mend, "mono");
}
