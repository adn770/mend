//! S078 AC3: with the kitty protocol active, `ctrl+shift+z` redoes and is not undo, and
//! `ctrl+i` opens the go-to-line prompt (S061 AC9 items 9.8 and 9.9; D036, D055, D074).
//!
//! The `modified` fixture at 120 x 40, in the `iterm2` profile, which answers the kitty
//! protocol; the cursor starts on line 5 of the right pane.

mod common;

use common::start;
use mend_e2e::{Mend, Term, snapshot};

/// Starts mend and types `X` at the cursor, which makes line 5 read `Xline 5, changed`.
fn mend_with_an_x() -> Option<Mend> {
    let mut mend = Mend::start("modified", Term::iterm2())?;
    assert_ne!(
        mend.screen().modes().kitty_flags,
        0,
        "the kitty protocol is active"
    );
    mend.type_text("X");
    mend.wait_for_text("5~Xline 5, changed");
    Some(mend)
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_s061_9_8_ctrl_shift_z_redoes_what_ctrl_z_undid() {
    let Some(mut mend) = mend_with_an_x() else {
        return;
    };
    mend.press("ctrl+z");
    mend.wait_for_text("5~line 5, changed");
    snapshot!(mend, "undone");
    mend.press("ctrl+shift+z");
    mend.wait_for_text("5~Xline 5, changed");
    snapshot!(mend, "redone");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_s061_9_8_ctrl_shift_z_is_not_undo() {
    let Some(mut mend) = mend_with_an_x() else {
        return;
    };
    // With nothing to redo, `ctrl+shift+z` leaves the edit as it is; read as `ctrl+z` it would
    // remove the `X`.
    mend.press("ctrl+shift+z");
    mend.settle();
    assert!(
        mend.screen().row_text(5).contains("5~Xline 5, changed"),
        "{}",
        mend.screen().text()
    );
    snapshot!(mend, "kept");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_s061_9_9_ctrl_i_opens_the_go_to_line_prompt() {
    let mut mend = start!(Term::iterm2());
    assert_ne!(
        mend.screen().modes().kitty_flags,
        0,
        "the kitty protocol is active"
    );
    mend.press("ctrl+i");
    mend.wait_for_text("line:");
    snapshot!(mend, "prompt");
    // The prompt takes digits, and `enter` goes to the line; `ctrl+i` was not a Tab, so the
    // text is unchanged.
    mend.type_text("12");
    mend.press("enter");
    mend.wait_for_gone("line:");
    let screen = mend.screen();
    assert_eq!(screen.cursor().row, 12, "{}", screen.text());
    assert!(
        screen.row_text(5).contains("5~line 5, changed"),
        "{}",
        screen.text()
    );
}
