//! S079 AC4: through tmux, `ctrl+shift+l` acts as `ctrl+l` and `ctrl+shift+o` as `ctrl+o`
//! (S061 AC11 items 11.4 and 11.5; D036, D060, D074).
//!
//! tmux does not hand the kitty keyboard protocol to mend (D060), so the harness, the outer
//! terminal, sends the legacy bytes: `ctrl+shift+l` is `0x0c`, the byte of `ctrl+l`, and
//! `ctrl+shift+o` is `0x0f`. The `modified` fixture through tmux at 120 x 40, mend's status line
//! on row 38; the right pane starts focused (hints `⌥⇧→ take`); `ctrl+o` cycles forward: right
//! pane, sidebar (hints `↩ open`), left pane (hints `⌥→ put`), right pane. As `ctrl+shift+o` with
//! the kitty protocol would go back, to the left pane.

mod common;

use common::{start, tmux_term};
use mend_e2e::Mend;

/// mend's status line in tmux, whose own status line takes the last row.
fn status(mend: &Mend) -> String {
    mend.screen().row_text(38)
}

/// The rows of mend's screen, without tmux's status line (which names the window).
fn mend_rows(mend: &Mend) -> Vec<String> {
    let screen = mend.screen();
    (0..39).map(|row| screen.row_text(row)).collect()
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_s061_11_4_ctrl_shift_l_opens_the_go_to_line_prompt() {
    let mut mend = start!(tmux_term());
    mend.press("ctrl+shift+l");
    mend.wait_for_text("line:");
    // It changed nothing and closes with `esc`.
    mend.press("esc");
    mend.wait_for_gone("line:");
    assert!(
        mend.screen().row_text(5).contains("5~line 5, changed"),
        "{}",
        mend.screen().text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_s061_11_4_ctrl_shift_l_acts_as_ctrl_l() {
    let mut with_shift = start!(tmux_term());
    let mut without = start!(tmux_term());
    with_shift.press("ctrl+shift+l");
    without.press("ctrl+l");
    with_shift.wait_for_text("line:");
    without.wait_for_text("line:");
    assert_eq!(mend_rows(&with_shift), mend_rows(&without));
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_s061_11_5_ctrl_shift_o_goes_forward_to_the_sidebar() {
    let mut mend = start!(tmux_term());
    assert!(status(&mend).contains("⌥⇧→ take"), "{}", status(&mend));
    mend.press("ctrl+shift+o");
    mend.wait_for_text("↩ open");
    assert!(!status(&mend).contains("⌥→ put"), "not the left pane");
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_s061_11_5_ctrl_shift_o_acts_as_ctrl_o() {
    let mut with_shift = start!(tmux_term());
    let mut without = start!(tmux_term());
    with_shift.press("ctrl+shift+o");
    without.press("ctrl+o");
    with_shift.wait_for_text("↩ open");
    without.wait_for_text("↩ open");
    assert_eq!(mend_rows(&with_shift), mend_rows(&without));
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_s061_11_5_a_second_ctrl_shift_o_goes_on_to_the_left_pane_not_back() {
    // Read as focus-previous after the first, the key would return to the right pane.
    let mut mend = start!(tmux_term());
    mend.press("ctrl+shift+o");
    mend.wait_for_text("↩ open");
    mend.press("ctrl+shift+o");
    mend.wait_for_text("⌥→ put");
    assert!(!status(&mend).contains("⌥⇧→ take"), "{}", status(&mend));
}
