//! S078 AC1: in the `iterm2` profile, the review keys do what S061 AC9 items 9.1 to 9.6 say
//! (D036, D074), checked on the screen and, for take and put, on the text saved to disk.
//!
//! The `modified` fixture at 120 x 40: `notes.txt` has three changes (line 5 changed, line 11
//! removed, line 16 added; the cursor starts on the first, right pane focused) and `src/app.py`
//! one. The left pane's text starts at column 34 and the right pane's at column 81; line `n` of
//! a file is on row `n`.

mod common;

use common::{click, notes_working_tree, on_disk, start};
use mend_e2e::{Term, snapshot};

/// What `notes.txt` holds once the first change has been taken or put: line 5 as in HEAD.
fn notes_with_line_5_restored() -> String {
    notes_working_tree().replacen("line 5, changed", "line 5", 1)
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s061_9_1_alt_down_goes_to_the_next_change() {
    let mut mend = start!(Term::iterm2());
    assert_eq!(mend.screen().cursor().row, 5);
    mend.press("alt+down");
    mend.wait_for_text("change 2/3");
    // Change 2 removes left line 11: the right side has no line there, so the cursor goes to
    // the row above the gap, line 10 (D046).
    assert_eq!(mend.screen().cursor().row, 10);
    snapshot!(mend, "next_change");
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s061_9_2_alt_up_goes_to_the_previous_change() {
    let mut mend = start!(Term::iterm2());
    mend.press("alt+down");
    mend.wait_for_text("change 2/3");
    mend.press("alt+down");
    mend.wait_for_text("change 3/3");
    assert_eq!(mend.screen().cursor().row, 16);
    mend.press("alt+up");
    mend.wait_for_text("change 2/3");
    assert_eq!(mend.screen().cursor().row, 10);
    mend.press("alt+up");
    mend.wait_for_text("change 1/3");
    assert_eq!(mend.screen().cursor().row, 5);
    snapshot!(mend, "previous_change");
}

#[test]
fn ac1_s061_9_3_alt_shift_down_opens_the_next_file() {
    let mut mend = start!(Term::iterm2());
    assert!(mend.screen().text().contains("┌HEAD:notes.txt"));
    mend.press("alt+shift+down");
    mend.wait_for_text("┌HEAD:src/app.py");
    mend.wait_for_text("file 2/2 · change 1/1");
    let text = mend.screen().text();
    assert!(text.contains("print('hello, world')"), "{text}");
    snapshot!(mend, "next_file");
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s061_9_4_alt_shift_up_opens_the_previous_file() {
    let mut mend = start!(Term::iterm2());
    mend.press("alt+shift+down");
    mend.wait_for_text("file 2/2 · change 1/1");
    mend.press("alt+shift+up");
    mend.wait_for_text("┌HEAD:notes.txt");
    mend.wait_for_text("file 1/2 · change 1/3");
    snapshot!(mend, "previous_file");
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s061_9_5_alt_right_in_the_left_pane_puts_the_change() {
    let mut mend = start!(Term::iterm2());
    // Click the left pane on line 5, the first change: the focus moves there, and the status
    // line offers `put`.
    click(&mut mend, 36, 5);
    assert_eq!(mend.screen().cursor().col, 36);
    assert!(
        mend.screen().row_text(39).contains("⌥→ put"),
        "{}",
        mend.screen().text()
    );
    mend.press("alt+right");
    // The right side takes the left side's line, so the change is gone: two are left.
    mend.wait_for_text("change –/2");
    let screen = mend.screen();
    assert!(
        screen.row_text(5).contains("5 line 5") && !screen.row_text(5).contains("changed"),
        "{}",
        screen.text()
    );
    snapshot!(mend, "put");
    // The text: the right buffer, saved, holds line 5 as in HEAD.
    mend.press("ctrl+s");
    mend.wait_for_text("saved notes.txt");
    assert_eq!(on_disk(&mend, "notes.txt"), notes_with_line_5_restored());
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s061_9_6_alt_shift_right_in_the_right_pane_takes_the_change() {
    let mut mend = start!(Term::iterm2());
    assert!(
        mend.screen().row_text(39).contains("⌥⇧→ take"),
        "the right pane is focused: {}",
        mend.screen().text()
    );
    mend.press("alt+shift+right");
    mend.wait_for_text("change –/2");
    let screen = mend.screen();
    assert!(
        screen.row_text(5).contains("5 line 5") && !screen.row_text(5).contains("changed"),
        "{}",
        screen.text()
    );
    snapshot!(mend, "take");
    mend.press("ctrl+s");
    mend.wait_for_text("saved notes.txt");
    assert_eq!(on_disk(&mend, "notes.txt"), notes_with_line_5_restored());
}
