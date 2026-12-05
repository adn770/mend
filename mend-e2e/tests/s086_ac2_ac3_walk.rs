//! S086 AC2 and AC3 on screen: the commit list moves with the sidebar's keys and keeps the
//! selection in view, the message follows at once, the panes after the selection rested, and in
//! the message panel the same keys scroll the message (D076).
//!
//! `mend --log` on the `history` fixture in `iterm2` at 120 x 40, meld keymap, `ctrl+o` twice to
//! the commit list. The newest commits are `Merge branch 'topic'`, `document the topic`,
//! `greet the topic` and the long `rework how the application greets people ...`. The sidebar
//! takes 30 columns, the navigator 13 rows from row 26; its list is 43 columns inside its
//! borders. The walk holds 531 commits, the first page 500.

mod common;
mod log_support;

use log_support::{
    Navigator, cell, focused_are, git, id_of, right_title, sidebar_width, status_line, walk_shorts,
};
use mend_e2e::{Mend, Options, Term};

fn start(args: &[&str]) -> Option<Mend> {
    let mut options = Options::new().arg("--log");
    for arg in args {
        options = options.arg(arg);
    }
    Mend::start_with("history", Term::iterm2().size(120, 40), options)
}

fn to_the_list(mend: &mut Mend) {
    mend.press("ctrl+o");
    mend.press("ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["list"]));
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_ac3_three_quick_downs_show_the_fourth_message_at_once_and_its_panes_later() {
    let Some(mut mend) = start(&[]) else {
        return;
    };
    to_the_list(&mut mend);
    // Three keys sent together: far inside 100 ms of each other.
    let nav = {
        let screen = mend.screen();
        Navigator::find(&screen, sidebar_width(&screen))
    };
    mend.press("down down down");
    mend.wait_for(|screen| {
        status_line(screen).contains("commit 4/500+")
            && nav.message(screen)[0].starts_with("rework how the application")
    });
    let screen = mend.screen();
    assert!(
        nav.message(&screen)[0].starts_with("rework how the application"),
        "{}",
        screen.text()
    );
    assert!(
        status_line(&screen).contains("commit 4/500+"),
        "{}",
        screen.text()
    );
    // The panes follow once the selection rests: the right pane is titled by the fourth commit.
    let shorts = walk_shorts(mend.repo(), 4);
    mend.wait_for(|screen| right_title(screen).contains(&format!("{}:", shorts[3])));
    // The commits on the way were never shown.
    for passed in &shorts[1..3] {
        assert!(!right_title(&mend.screen()).contains(&format!("{passed}:")));
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_selected_row_is_marked_and_follows_the_keys() {
    let Some(mut mend) = start(&[]) else {
        return;
    };
    to_the_list(&mut mend);
    mend.press("down down");
    mend.wait_for(|screen| status_line(screen).contains("commit 3/500+"));
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let at = |row: u16| cell(&screen, nav.left + 1, nav.top + 1 + row);
    // Focused as the sidebar's selected row is: in reverse video.
    assert!(at(2).attrs.reverse || at(2).attrs.bold, "{:?}", at(2));
    assert!(!at(0).attrs.reverse && !at(0).attrs.bold, "{:?}", at(0));
    assert!(!at(1).attrs.reverse && !at(1).attrs.bold, "{:?}", at(1));
    mend.press("up");
    mend.wait_for(|screen| status_line(screen).contains("commit 2/500+"));
    mend.press("home");
    mend.wait_for(|screen| status_line(screen).contains("commit 1/500+"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_selection_stays_in_view_as_it_moves_down_the_list() {
    let Some(mut mend) = start(&[]) else {
        return;
    };
    to_the_list(&mut mend);
    // 11 rows inside the list: the twelfth commit scrolls it by one.
    for _ in 0..11 {
        mend.press("down");
    }
    mend.wait_for(|screen| status_line(screen).contains("commit 12/500+"));
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let subjects = git(
        mend.repo(),
        &["log", "--format=%s", "-n", "13", "--skip", "1"],
    );
    let first = subjects.lines().next().unwrap_or_default();
    assert!(
        nav.list(&screen)[0].starts_with(&first.chars().take(20).collect::<String>()),
        "the list scrolled by one row:\n{}",
        screen.text()
    );
    assert!(
        status_line(&screen).contains("commit 12/500+"),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_in_the_message_panel_the_same_keys_scroll_the_message() {
    let id = id_of(
        log_support::history_repo(),
        "rework how the application greets",
    );
    let Some(mut mend) = start(&[&id]) else {
        return;
    };
    // sidebar, list, message panel.
    mend.press("ctrl+o ctrl+o ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["message"]));
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let before = nav.message(&screen);
    mend.press("down");
    mend.wait_for(|screen| nav.message(screen)[0] == before[1]);
    let screen = mend.screen();
    let after = nav.message(&screen);
    assert_eq!(
        after[0],
        before[1],
        "the message moved up one row:\n{}",
        screen.text()
    );
    mend.press("up");
    mend.wait_for(|screen| nav.message(screen) == before);
    // The selection did not move.
    assert!(status_line(&mend.screen()).contains("commit 1/"));
}
