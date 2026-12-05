//! S078 AC4: the wheel over a pane scrolls it and the other pane follows, and a click focuses a
//! pane and places the cursor where clicked (S061 AC9 items 9.10 and 9.11; D037, D074).
//!
//! The wheel tests use `large-file`, whose 60 000 lines scroll; its panes start on line 82 and
//! the wheel moves them by three lines. The click tests use `modified` at 120 x 40: the left
//! pane's text starts at column 34 and the right pane's at column 81, line `n` is on row `n`.

mod common;

use common::{click, start};
use mend_e2e::{MouseKind, Screen, Term, snapshot};

/// The number printed at the start of the first pane row on the left and on the right.
fn first_lines(screen: &Screen) -> (String, String) {
    let row = screen.row_text(1);
    let numbers: Vec<&str> = row
        .split('│')
        .filter_map(|part| part.split_whitespace().next())
        .filter(|word| word.chars().all(|c| c.is_ascii_digit()))
        .collect();
    assert_eq!(numbers.len(), 2, "two panes on {row:?}");
    (numbers[0].to_string(), numbers[1].to_string())
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_s061_9_10_the_wheel_over_the_left_pane_scrolls_both_panes() {
    let mut mend = start!("large-file", Term::iterm2());
    assert_eq!(first_lines(&mend.screen()), ("82".into(), "82".into()));
    mend.mouse(MouseKind::ScrollDown, 50, 10);
    mend.wait_for(|screen| first_lines(screen) == ("85".into(), "85".into()));
    snapshot!(mend, "scrolled_down");
    mend.mouse(MouseKind::ScrollUp, 50, 10);
    mend.wait_for(|screen| first_lines(screen) == ("82".into(), "82".into()));
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_s061_9_10_the_wheel_over_the_right_pane_scrolls_both_panes() {
    let mut mend = start!("large-file", Term::iterm2());
    mend.mouse(MouseKind::ScrollDown, 100, 10);
    mend.wait_for(|screen| first_lines(screen) == ("85".into(), "85".into()));
    mend.mouse(MouseKind::ScrollDown, 100, 10);
    mend.wait_for(|screen| first_lines(screen) == ("88".into(), "88".into()));
    snapshot!(mend, "scrolled_down");
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_s061_9_11_a_click_in_the_left_pane_focuses_it_and_places_the_cursor() {
    let mut mend = start!(Term::iterm2());
    assert!(mend.screen().row_text(39).contains("⌥⇧→ take"));
    click(&mut mend, 38, 8);
    let screen = mend.screen();
    assert_eq!(
        (screen.cursor().col, screen.cursor().row),
        (38, 8),
        "{}",
        screen.text()
    );
    // The focus is the left pane's: the status line offers `put`, not `take`.
    assert!(screen.row_text(39).contains("⌥→ put"), "{}", screen.text());
    snapshot!(mend, "left_clicked");
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_s061_9_11_a_click_in_the_right_pane_focuses_it_and_places_the_cursor() {
    let mut mend = start!(Term::iterm2());
    click(&mut mend, 40, 3);
    assert!(mend.screen().row_text(39).contains("⌥→ put"));
    click(&mut mend, 85, 7);
    let screen = mend.screen();
    assert_eq!(
        (screen.cursor().col, screen.cursor().row),
        (85, 7),
        "{}",
        screen.text()
    );
    assert!(
        screen.row_text(39).contains("⌥⇧→ take"),
        "{}",
        screen.text()
    );
    snapshot!(mend, "right_clicked");
}
