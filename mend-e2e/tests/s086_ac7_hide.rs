//! S086 AC7 on screen: `toggle-navigator` hides and shows the navigator, `toggle-details` hides
//! and shows the details subpanel, both keeping the selection and the scroll positions
//! (D076), with snapshots of the navigator hidden and of the details hidden.
//!
//! `mend --log` on the `history` fixture in `iterm2` at 120 x 40, meld keymap: `ctrl+shift+b`
//! and, with the commit list or the message panel focused, `i`.
//!
//! The screens to expect and check before accepting a snapshot. Navigator hidden: the sidebar
//! on the left, the two panes of `docs/topic.md` taking every row down to the status line (39
//! rows, their bottom border on row 38), no commit list and no message panel, the status line
//! `commit 1/500+ . file 1/2 . change 1/1`. Details hidden: the first screen of S085 with the
//! message panel holding only `Merge branch 'topic'` and blank rows, no `commit`, `author`,
//! `parents` or branch line, the list unchanged with its first row selected.

mod common;
mod log_support;

use common::start_with;
use log_support::{
    Navigator, focused_are, focused_regions, nav_top, right_title, sidebar_width, status_line,
    walk_shorts,
};
use mend_e2e::{Options, Term, snapshot};

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_navigator_hidden() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    let screen = mend.screen();
    let width = sidebar_width(&screen);
    assert!(nav_top(&screen, width).is_some());
    mend.press("ctrl+shift+b");
    mend.wait_for(|screen| nav_top(screen, width).is_none());
    let screen = mend.screen();
    assert!(nav_top(&screen, width).is_none(), "{}", screen.text());
    // The panes take the rows: their bottom border is on the row above the status line.
    assert!(screen.row_text(38).contains('┘'), "{}", screen.text());
    assert!(
        !screen.text().contains("Merge branch 'topic'"),
        "{}",
        screen.text()
    );
    snapshot!(mend, "hidden");
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_navigator_comes_back_with_its_selection() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    mend.press("ctrl+o ctrl+o");
    mend.press("down down down");
    // The selection rests on the fourth commit, which loads into the panes.
    let fourth = walk_shorts(mend.repo(), 4)[3].clone();
    mend.wait_for(|screen| {
        status_line(screen).contains("commit 4/500+")
            && right_title(screen).contains(&format!("{fourth}:"))
    });
    let before = {
        let screen = mend.screen();
        let nav = Navigator::find(&screen, sidebar_width(&screen));
        (nav.list(&screen), nav.message(&screen))
    };
    let width = sidebar_width(&mend.screen());
    mend.press("ctrl+shift+b");
    mend.wait_for(|screen| nav_top(screen, width).is_none());
    // Focus was in the list, which is hidden: it moved to the right pane.
    assert_eq!(focused_regions(&mend.screen()), ["right"]);
    mend.press("ctrl+shift+b");
    mend.wait_for(|screen| nav_top(screen, width).is_some());
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    assert_eq!((nav.list(&screen), nav.message(&screen)), before);
    assert!(
        status_line(&screen).contains("commit 4/500+"),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_details_hidden() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    mend.press("ctrl+o ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["list"]));
    assert!(mend.screen().text().contains("author "));
    mend.press("i");
    mend.wait_for_gone("author ");
    let screen = mend.screen();
    let text = screen.text();
    for gone in ["author ", "parents ", "commit bbbe", "main, v1.0"] {
        assert!(!text.contains(gone), "{gone:?} in\n{text}");
    }
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    assert_eq!(nav.message(&screen)[0], "Merge branch 'topic'");
    snapshot!(mend, "details_hidden");
    mend.press("i");
    mend.wait_for_text("author ");
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_details_key_acts_only_with_the_navigator_focused() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    // The right pane has the focus: `i` is no key of mend's.
    mend.press("i");
    // A key that visibly acts, pressed after it: once it has, `i` has been handled.
    mend.press("ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["sidebar"]));
    assert!(mend.screen().text().contains("author "));
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_hiding_the_details_keeps_the_message_scrolling() {
    let id = log_support::id_of(
        log_support::history_repo(),
        "rework how the application greets",
    );
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log").arg(&id)
    );
    mend.press("ctrl+o ctrl+o ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["message"]));
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let top = nav.message(&screen);
    mend.press("down down");
    mend.wait_for(|screen| nav.message(screen)[0] == top[2]);
    let scrolled = nav.message(&mend.screen());
    assert_eq!(scrolled[0], top[2], "the message scrolled by two rows");
    mend.press("i");
    mend.press("i");
    mend.wait_for(|screen| nav.message(screen) == scrolled);
}
