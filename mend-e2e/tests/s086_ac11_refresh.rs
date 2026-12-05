//! S086 AC11 on screen: `refresh` reads the walk again, keeping the selected commit when it is
//! still in it, else selecting the first (D076).
//!
//! `mend --log` on the `history` fixture in `iterm2` at 120 x 40, meld keymap, `ctrl+r`. The
//! walk holds 531 commits, the first page 500, so the counter keeps its `+`.

mod common;
mod log_support;

use common::start_with;
use log_support::{
    Navigator, git, git_commit, right_title, short, sidebar_width, status_line, walk_shorts,
};
use mend_e2e::{Options, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac11_refresh_keeps_the_selected_commit_when_it_is_still_in_the_walk() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    mend.press("ctrl+o ctrl+o");
    mend.press("down down");
    mend.wait_for(|screen| status_line(screen).contains("commit 3/500+"));
    // A commit made elsewhere: the selected one, `greet the topic`, is now the fourth.
    git_commit(
        mend.repo(),
        &["commit", "--allow-empty", "-q", "-m", "made elsewhere"],
    );
    mend.press("ctrl+r");
    mend.wait_for(|screen| status_line(screen).contains("commit 4/500+"));
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    assert_eq!(nav.list(&screen)[0], "made elsewhere", "{}", screen.text());
    assert_eq!(nav.message(&screen)[0], "greet the topic");
}

#[test]
#[ignore = "full e2e suite"]
fn ac11_refresh_selects_the_first_commit_when_the_selected_one_is_gone() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    // The merge is selected; it leaves the walk, its first parent becoming `HEAD`.
    let parent = short(mend.repo(), "HEAD^1");
    git_commit(mend.repo(), &["reset", "-q", "--hard", "HEAD~1"]);
    mend.press("ctrl+r");
    // The right pane is titled by the new first commit.
    mend.wait_for(|screen| right_title(screen).contains(&format!("{parent}:")));
    let screen = mend.screen();
    assert!(
        status_line(&screen).contains("commit 1/500+"),
        "{}",
        screen.text()
    );
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    assert!(nav.message(&screen)[0].starts_with("rework how the application"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac11_refresh_with_nothing_new_keeps_the_selection() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    mend.press("ctrl+o ctrl+o");
    mend.press("down down down");
    mend.wait_for(|screen| status_line(screen).contains("commit 4/500+"));
    // No commit is new; a tag on the selected one shows in its details once the walk is read
    // again, the sign that the refresh is done.
    let selected = walk_shorts(mend.repo(), 4)[3].clone();
    git(mend.repo(), &["tag", "refreshed-here", &selected]);
    assert!(!mend.screen().text().contains("refreshed-here"));
    mend.press("ctrl+r");
    mend.wait_for_text("refreshed-here");
    assert!(
        status_line(&mend.screen()).contains("commit 4/500+"),
        "{}",
        mend.screen().text()
    );
}
