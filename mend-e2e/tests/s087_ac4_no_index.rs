//! S087 AC4 on screen: in a `--no-index` session `toggle-history` shows `no history outside git`
//! and changes nothing (D048, D076).
//!
//! The `no-index` fixture's two folders `left` and `right` in iterm2 at 120 x 40.

mod common;
mod log_support;

use common::start_with;
use log_support::{above_status, focus_of, nav_top, sidebar_width};
use mend_e2e::{Options, Term};

fn options() -> Options {
    Options::new().arg("--no-index").arg("left").arg("right")
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_toggle_history_says_there_is_no_history_and_changes_nothing() {
    let mut mend = start_with!("no-index", Term::iterm2().size(120, 40), options());
    let before = mend.screen();
    mend.press("ctrl+n");
    mend.wait_for_text("no history outside git");
    let after = mend.screen();
    assert_eq!(above_status(&after), above_status(&before));
    assert_eq!(after.cursor(), before.cursor());
    assert_eq!(focus_of(&after), focus_of(&before));
    assert!(nav_top(&after, sidebar_width(&after)).is_none());
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_the_vim_keys_say_it_too() {
    let options = options().arg("--keymap").arg("vim");
    let mut mend = start_with!("no-index", Term::iterm2().size(120, 40), options);
    mend.press("g l");
    mend.wait_for_text("no history outside git");
}
