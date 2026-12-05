//! S086 AC1 and AC4 on screen: focus moves sidebar, commit list, message panel, left pane, right
//! pane, wrapping and skipping what is hidden, a focused panel has a focused pane's border, and
//! `enter` in the commit list moves focus to the right pane (D046, D076).
//!
//! `mend --log` on the `history` fixture in `iterm2` at 120 x 40, meld keymap: `ctrl+o` is
//! focus-next, `ctrl+shift+o` focus-previous, `ctrl+b` toggle-sidebar, `ctrl+shift+b`
//! toggle-navigator. The right pane starts focused. A region is focused when its top left
//! corner is not drawn as the others are.

mod common;
mod log_support;

use common::start_with;
use log_support::{focused_are, focused_regions, region_corners};
use mend_e2e::{Mend, Options, Screen, Term};

fn start() -> Option<Mend> {
    Mend::start_with(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log"),
    )
}

/// How many regions `screen` shows; `None` on a screen that does not show both panes yet, so
/// that a `wait_for` predicate never panics.
fn corners(screen: &Screen) -> Option<usize> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        region_corners(screen).len()
    }))
    .ok()
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_focus_goes_sidebar_commit_list_message_panel_left_pane_right_pane_and_wraps() {
    let Some(mut mend) = start() else {
        return;
    };
    assert_eq!(focused_regions(&mend.screen()), ["right"]);
    for region in ["sidebar", "list", "message", "left", "right", "sidebar"] {
        mend.press("ctrl+o");
        mend.wait_for(|screen| focused_are(screen, &[region]));
        assert_eq!(focused_regions(&mend.screen()), [region], "forward");
    }
    for region in ["right", "left", "message", "list", "sidebar", "right"] {
        mend.press("ctrl+shift+o");
        mend.wait_for(|screen| focused_are(screen, &[region]));
        assert_eq!(focused_regions(&mend.screen()), [region], "backward");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_hidden_sidebar_and_a_hidden_navigator_are_skipped() {
    let Some(mut mend) = start() else {
        return;
    };
    mend.press("ctrl+b");
    mend.wait_for(|screen| corners(screen) == Some(4));
    assert_eq!(
        region_corners(&mend.screen()).len(),
        4,
        "{}",
        mend.screen().text()
    );
    mend.press("ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["list"]));
    assert_eq!(focused_regions(&mend.screen()), ["list"]);
    mend.press("ctrl+b");
    mend.press("ctrl+shift+b");
    mend.wait_for(|screen| corners(screen) == Some(3));
    assert_eq!(
        region_corners(&mend.screen()).len(),
        3,
        "{}",
        mend.screen().text()
    );
    // From the list (hidden now) focus went to the right pane; the next region is the sidebar.
    assert_eq!(focused_regions(&mend.screen()), ["right"]);
    mend.press("ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["sidebar"]));
    mend.press("ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["left"]));
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_enter_in_the_commit_list_moves_focus_to_the_right_pane() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    mend.press("ctrl+o");
    mend.press("ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["list"]));
    mend.press("down");
    mend.press("enter");
    mend.wait_for(|screen| focused_are(screen, &["right"]));
}
