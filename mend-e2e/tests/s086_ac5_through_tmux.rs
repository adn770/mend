//! S086 AC5 through tmux in the `basic16` profile: `next-commit` and `previous-commit` reach
//! mend with their keys, and `last commit` and `first commit` are said at the ends (D036, D074,
//! D076).
//!
//! `mend --log` on the `history` fixture through a real tmux at 120 x 40: tmux keeps the last
//! row for its own status line, so mend's is the row above it, row 38. Meld keymap,
//! `ctrl+shift+down` and `ctrl+shift+up`. No screen of a tmux run is snapshotted.

mod common;

use common::start_with;
use mend_e2e::{Mend, Options, Term};

/// mend's status line in tmux.
fn status(mend: &Mend) -> String {
    mend.screen().row_text(38)
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_next_and_previous_commit_through_tmux() {
    let mut mend = start_with!(
        "history",
        Term::basic16().through_tmux().size(120, 40),
        Options::new().arg("--log")
    );
    assert!(
        status(&mend).contains("commit 1/500+"),
        "{}",
        mend.screen().text()
    );
    mend.press("ctrl+shift+down");
    mend.wait_for(|screen| screen.row_text(38).contains("commit 2/500+"));
    mend.press("ctrl+shift+up");
    mend.wait_for(|screen| screen.row_text(38).contains("commit 1/500+"));
    mend.press("ctrl+shift+up");
    mend.wait_for(|screen| screen.row_text(38).contains("first commit"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_commit_keys_work_with_the_commit_list_focused_through_tmux() {
    let mut mend = start_with!(
        "history",
        Term::basic16().through_tmux().size(120, 40),
        Options::new().arg("--log")
    );
    mend.press("ctrl+o");
    mend.press("ctrl+o");
    mend.press("ctrl+shift+down");
    mend.wait_for(|screen| screen.row_text(38).contains("commit 2/500+"));
}
