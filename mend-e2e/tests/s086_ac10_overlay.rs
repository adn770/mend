//! S086 AC10 on screen: the keys overlay has a History topic listing `toggle-history`,
//! `next-commit`, `previous-commit`, `toggle-navigator` and `toggle-details` with their keys,
//! and the status line's hints in the commit list are `enter diff` and the next-commit key
//! (D050, D070, D076).
//!
//! `mend --log` on the `history` fixture in `iterm2`, which writes keys as Mac menus do (D070):
//! `ctrl+n` is `⌃N`, `ctrl+shift+down` is `⌃⇧↓`, `ctrl+shift+up` is `⌃⇧↑`, `ctrl+shift+b` is
//! `⌃⇧B`, `enter` is `↩`. The screen is 200 x 60 so that the overlay holds every topic without
//! scrolling.

mod common;
mod log_support;

use common::start_with;
use log_support::status_line;
use mend_core::keymap::Action;
use mend_e2e::{Options, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac10_the_overlay_lists_the_history_topic_with_the_keys() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(200, 60),
        Options::new().arg("--log")
    );
    mend.press("ctrl+p");
    mend.wait_for_text("History");
    let screen = mend.screen();
    let rows: Vec<String> = (0..screen.size().1)
        .map(|row| screen.row_text(row))
        .collect();
    let heading = rows
        .iter()
        .position(|row| row.contains("History"))
        .expect("the topic");
    for (action, key) in [
        (Action::ToggleHistory, "⌃N"),
        (Action::NextCommit, "⌃⇧↓"),
        (Action::PreviousCommit, "⌃⇧↑"),
        (Action::ToggleNavigator, "⌃⇧B"),
        (Action::ToggleDetails, "i"),
    ] {
        let row = rows[heading + 1..]
            .iter()
            .take(8)
            .find(|row| row.contains(action.label()))
            .unwrap_or_else(|| panic!("{} under History:\n{}", action.label(), screen.text()));
        assert!(row.contains(key), "{key} in {row:?}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac10_the_hints_in_the_commit_list_are_enter_diff_and_the_next_commit_key() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    mend.press("ctrl+o ctrl+o");
    mend.wait_for(|screen| status_line(screen).contains("↩ diff"));
    let status = status_line(&mend.screen());
    assert!(status.contains("↩ diff"), "{status:?}");
    assert!(status.contains("⌃⇧↓"), "{status:?}");
    assert!(!status.contains("↩ open"), "{status:?}");
}
