//! S086 AC9 on screen: a click on a commit row selects it, a click in a panel focuses it, and
//! the wheel scrolls the commit list or the message under the pointer (D037, D076).
//!
//! `mend --log` on the `history` fixture in `iterm2` at 120 x 40: the sidebar takes 30 columns,
//! the navigator 13 rows from row 26, its list columns 30 to 74 and its message panel 75 to 119,
//! the rows inside their borders from row 27. The first commits are `Merge branch 'topic'`,
//! `document the topic`, `greet the topic`. The wheel moves 3 rows a step.

mod common;
mod log_support;

use common::click;
use log_support::{
    Navigator, focused_are, focused_regions, git, id_of, sidebar_width, status_line,
};
use mend_e2e::{Mend, MouseKind, Options, Term};

fn start(args: &[&str]) -> Option<Mend> {
    let mut options = Options::new().arg("--log");
    for arg in args {
        options = options.arg(arg);
    }
    Mend::start_with("history", Term::iterm2().size(120, 40), options)
}

#[test]
#[ignore = "full e2e suite"]
fn ac9_a_click_on_a_commit_row_selects_it_and_focuses_the_list() {
    let Some(mut mend) = start(&[]) else {
        return;
    };
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    // The third row inside the list.
    click(&mut mend, nav.left + 3, nav.top + 3);
    mend.wait_for(|screen| {
        status_line(screen).contains("commit 3/500+") && focused_are(screen, &["list"])
    });
    let screen = mend.screen();
    assert_eq!(nav.message(&screen)[0], "greet the topic");
    assert_eq!(focused_regions(&screen), ["list"]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac9_a_click_in_the_message_panel_focuses_it() {
    let Some(mut mend) = start(&[]) else {
        return;
    };
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    click(&mut mend, nav.middle + 3, nav.top + 2);
    mend.wait_for(|screen| focused_are(screen, &["message"]));
    assert_eq!(focused_regions(&mend.screen()), ["message"]);
    // The selection did not change.
    assert!(status_line(&mend.screen()).contains("commit 1/500+"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac9_the_wheel_scrolls_the_commit_list_under_the_pointer() {
    let Some(mut mend) = start(&[]) else {
        return;
    };
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let subjects = git(mend.repo(), &["log", "--format=%s", "-n", "4"]);
    let fourth: String = subjects
        .lines()
        .nth(3)
        .unwrap_or_default()
        .chars()
        .take(20)
        .collect();
    mend.mouse(MouseKind::ScrollDown, nav.left + 3, nav.top + 3);
    mend.wait_for(|screen| nav.list(screen)[0].starts_with(&fourth));
    let screen = mend.screen();
    assert!(
        nav.list(&screen)[0].starts_with(&fourth),
        "the list scrolled by three rows:\n{}",
        screen.text()
    );
    // The selection stayed on the first commit.
    assert!(status_line(&screen).contains("commit 1/500+"));
    mend.mouse(MouseKind::ScrollUp, nav.left + 3, nav.top + 3);
    mend.wait_for(|screen| nav.list(screen)[0] == "Merge branch 'topic'");
}

#[test]
#[ignore = "full e2e suite"]
fn ac9_the_wheel_scrolls_the_message_under_the_pointer() {
    let id = id_of(
        log_support::history_repo(),
        "rework how the application greets",
    );
    let Some(mut mend) = start(&[&id]) else {
        return;
    };
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let before = nav.message(&screen);
    mend.mouse(MouseKind::ScrollDown, nav.middle + 3, nav.top + 3);
    mend.wait_for(|screen| nav.message(screen)[0] == before[3]);
    let after = nav.message(&mend.screen());
    assert_eq!(after[0], before[3], "the message scrolled by three rows");
    mend.mouse(MouseKind::ScrollUp, nav.middle + 3, nav.top + 3);
    mend.wait_for(|screen| nav.message(screen) == before);
}
