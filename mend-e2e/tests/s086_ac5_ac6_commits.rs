//! S086 AC5 and AC6 on screen: `next-commit` and `previous-commit` from any region, the status
//! line at either end, and the next page of the walk (D036, D076).
//!
//! `mend --log` on the `history` fixture at 120 x 40, meld keymap: `ctrl+shift+down` and
//! `ctrl+shift+up`. The walk holds 531 commits, the first page 500: the counter reads
//! `commit 1/500+` and, once the next page is read, `commit 500/531` without a `+`. The oldest
//! commit is `add the readme and the application`.

mod common;
mod log_support;

use common::start_with;
use log_support::{Navigator, right_title, sidebar_width, status_line, walk_shorts};
use mend_e2e::{Mend, Options, Term};

fn start() -> Option<Mend> {
    Mend::start_with(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log"),
    )
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_next_commit_from_the_right_pane_shows_the_next_commit_with_its_first_file() {
    let Some(mut mend) = start() else {
        return;
    };
    let nav = {
        let screen = mend.screen();
        Navigator::find(&screen, sidebar_width(&screen))
    };
    mend.press("ctrl+shift+down");
    mend.wait_for(|screen| status_line(screen).contains("commit 2/500+"));
    let screen = mend.screen();
    assert_eq!(
        nav.message(&screen)[0],
        "document the topic",
        "{}",
        screen.text()
    );
    assert!(
        status_line(&screen).contains("commit 2/500+"),
        "{}",
        screen.text()
    );
    // `document the topic` adds `docs/topic.md` and nothing else.
    let shorts = walk_shorts(mend.repo(), 2);
    mend.wait_for(|screen| right_title(screen).contains(&format!("{}:docs/topic.md", shorts[1])));
    mend.press("ctrl+shift+up");
    mend.wait_for(|screen| right_title(screen).contains(&format!("{}:docs/topic.md", shorts[0])));
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_commit_keys_work_from_every_region() {
    for presses in [1, 2, 3, 4] {
        let Some(mut mend) = start() else {
            return;
        };
        // sidebar, list, message panel, left pane.
        for _ in 0..presses {
            mend.press("ctrl+o");
        }
        mend.press("ctrl+shift+down");
        mend.wait_for(|screen| status_line(screen).contains("commit 2/500+"));
        mend.press("ctrl+shift+up");
        mend.wait_for(|screen| status_line(screen).contains("commit 1/500+"));
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_status_line_says_first_commit_and_last_commit_at_the_ends() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log").arg("HEAD~2..")
    );
    // Four commits: the merge, document the topic, greet the topic and rework...
    mend.press("ctrl+shift+up");
    mend.wait_for(|screen| status_line(screen).contains("first commit"));
    for _ in 0..10 {
        mend.press("ctrl+shift+down");
    }
    mend.wait_for(|screen| status_line(screen).contains("last commit"));
    let status = status_line(&mend.screen());
    assert!(status.contains("last commit"), "{status}");
    assert!(status.contains("commit 4/4"), "{status}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_selecting_near_the_end_reads_the_next_page_and_the_plus_goes() {
    let Some(mut mend) = start() else {
        return;
    };
    assert!(status_line(&mend.screen()).contains("commit 1/500+"));
    mend.press("ctrl+o ctrl+o");
    mend.press("end");
    mend.wait_for(|screen| status_line(screen).contains("commit 500/531"));
    let status = status_line(&mend.screen());
    assert!(!status.contains("531+"), "{status}");
    mend.press("end");
    mend.wait_for(|screen| status_line(screen).contains("commit 531/531"));
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    let list = nav.list(&screen);
    assert_eq!(
        list.last().map(String::as_str),
        Some("add the readme and the application"),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_n_stays_with_its_plus_far_from_the_end() {
    let Some(mut mend) = start() else {
        return;
    };
    mend.press("ctrl+o ctrl+o");
    for _ in 0..100 {
        mend.press("down");
    }
    mend.wait_for(|screen| status_line(screen).contains("commit 101/"));
    let status = status_line(&mend.screen());
    assert!(status.contains("commit 101/500+"), "{status}");
}
