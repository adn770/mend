//! S088 AC5 on screen: filtering the commit list of `mend --log` on the `history` fixture
//! (AC1 to AC4; D059, D072, D076).
//!
//! iterm2 at 120 x 40, meld keymap: `ctrl+o` twice focuses the commit list, whose panel holds 11
//! rows. The fixture's walk, newest first, is 531 commits in two pages of 500 and 31: the tip
//! `Merge branch 'topic'`, then `document the topic`, `greet the topic`, `rework how the
//! application greets people ...`, `describe the fixture in the readme` (the only commit by `Ada
//! Author`; every other is by `mend fixture`), `greet the reader and say so in the guide`, and so
//! on down to `record change 1` and the root `add the readme and the application`, which is
//! past the first page.
//!
//! Seven commits hold `ada` in the author name or the full hash (checked with git): the commit
//! by Ada Author and the hashes of `record change 506`, `485`, `274`, `253`, `194` and `62`.
//! `greet` is in three subjects, the 3rd, 4th and 6th commits. `record change 5` is in 31
//! subjects of the first page (`record change 500` to `520` and `50` to `59`) and in `record
//! change 5` on the second page.
//!
//! The screen to expect and check before accepting the `ada` snapshot: the commit list titled
//! with `/ada` and holding the seven subjects above in order, the status line starting `commit
//! 1/7 .`, the message panel and the panes showing the commit by Ada Author.

mod common;
mod log_support;

use common::start_with;
use log_support::{
    Navigator, id_of, right_title, short, sidebar_rows, sidebar_width, status_line,
    try_sidebar_width,
};
use mend_e2e::{Mend, Options, Screen, Term, snapshot};

const SEVEN: [&str; 7] = [
    "describe the fixture in the readme",
    "record change 506",
    "record change 485",
    "record change 274",
    "record change 253",
    "record change 194",
    "record change 62",
];

fn term() -> Term {
    Term::iterm2().size(120, 40)
}

/// The commit list's rows of `screen`, without its empty rows.
fn list(screen: &Screen) -> Vec<String> {
    let nav = Navigator::find(screen, sidebar_width(screen));
    shown(&nav, screen)
}

/// The commit list's rows of `screen` as [`list`] gives them; `None` while no navigator is
/// drawn, for a wait that polls the screen.
fn try_list(screen: &Screen) -> Option<Vec<String>> {
    let nav = Navigator::try_find(screen, try_sidebar_width(screen)?)?;
    Some(shown(&nav, screen))
}

/// The rows of `nav`'s commit list on `screen`, without its empty rows.
fn shown(nav: &Navigator, screen: &Screen) -> Vec<String> {
    nav.list(screen)
        .into_iter()
        .filter(|row| !row.is_empty())
        .collect()
}

/// The commit list's title row of `screen`.
fn list_title(screen: &Screen) -> String {
    let nav = Navigator::find(screen, sidebar_width(screen));
    log_support::slice(screen, nav.top, nav.left, nav.middle)
}

/// Waits for the status line to start with `counter` (a `commit i/n` with what follows `n`).
fn wait_counter(mend: &mut Mend, counter: &str) {
    let counter = counter.to_string();
    mend.wait_for(move |screen| status_line(screen).trim_start().starts_with(&counter));
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_typing_ada_holds_the_commit_by_ada_author_and_the_hashes_with_ada() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    mend.press("ctrl+o ctrl+o");
    mend.type_text("/ada");
    // The first page holds all seven; the walk is read on to its end for more, so no `+`.
    wait_counter(&mut mend, "commit 1/7 \u{b7}");
    let screen = mend.screen();
    assert_eq!(list(&screen), SEVEN, "{}", screen.text());
    assert!(list_title(&screen).contains("/ada"), "{}", screen.text());
    // The commit by Ada Author is selected and the panes follow it.
    let id = short(
        mend.repo(),
        &id_of(mend.repo(), "describe the fixture in the readme"),
    );
    let title = format!("{id}:");
    mend.wait_for(|screen| right_title(screen).contains(&title));
    snapshot!(mend, "ada");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_author_name_alone_finds_the_commit() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    mend.press("ctrl+o ctrl+o");
    mend.type_text("/ADA AU");
    wait_counter(&mut mend, "commit 1/1 \u{b7}");
    let screen = mend.screen();
    assert_eq!(
        list(&screen),
        ["describe the fixture in the readme"],
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_esc_clears_the_filter_keeping_the_selected_commit() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    mend.press("ctrl+o ctrl+o");
    mend.type_text("/greet");
    wait_counter(&mut mend, "commit 1/3 \u{b7}");
    mend.press("esc");
    // `greet the topic` is the third commit of the whole walk, which is loaded by now.
    wait_counter(&mut mend, "commit 3/531 \u{b7}");
    let screen = mend.screen();
    assert_eq!(
        list(&screen)[0],
        "Merge branch 'topic'",
        "{}",
        screen.text()
    );
    assert!(!list_title(&screen).contains("/greet"), "{}", screen.text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_enter_keeps_the_filter_and_the_commit_keys_move_among_the_commits_shown() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    mend.press("ctrl+o ctrl+o");
    mend.type_text("/greet");
    wait_counter(&mut mend, "commit 1/3 \u{b7}");
    mend.press("enter");
    let screen = mend.screen();
    assert_eq!(list(&screen).len(), 3, "{}", screen.text());
    assert!(list_title(&screen).contains("/greet"), "{}", screen.text());
    mend.press("ctrl+shift+down");
    wait_counter(&mut mend, "commit 2/3 \u{b7}");
    mend.press("ctrl+shift+down");
    wait_counter(&mut mend, "commit 3/3 \u{b7}");
    mend.press("ctrl+shift+down");
    mend.wait_for(|screen| status_line(screen).contains("last commit"));
    // The third match is `greet the reader and say so in the guide`, the sixth commit of the
    // walk: clearing the filter keeps it.
    mend.press("/ esc");
    wait_counter(&mut mend, "commit 6/531 \u{b7}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_match_only_past_the_first_page_is_found() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    mend.press("ctrl+o ctrl+o");
    mend.type_text("/readme and the");
    // Only the root commit matches, and it is on the second page.
    wait_counter(&mut mend, "commit 1/1 \u{b7}");
    let screen = mend.screen();
    assert_eq!(
        list(&screen),
        ["add the readme and the application"],
        "{}",
        screen.text()
    );
    // The panes show the root commit's files once the selection has rested.
    mend.wait_for(|screen| {
        let rows = sidebar_rows(screen);
        rows.iter().any(|row| row.contains("A README.md"))
            && rows.iter().any(|row| row.contains("A src/app.py"))
    });
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_counter_has_a_plus_while_more_commits_remain() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    mend.press("ctrl+o ctrl+o");
    mend.type_text("/record change 5");
    // 31 matches on the first page fill the panel: no further page is read.
    wait_counter(&mut mend, "commit 1/31+");
    // `enter` closes the filter; `end` then nears the last loaded commit, which reads the next
    // page (D076), where `record change 5` matches once more and the walk ends.
    mend.press("enter");
    mend.press("end");
    wait_counter(&mut mend, "commit 31/32 \u{b7}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_no_match_shows_no_matching_commits_and_the_panes_keep_the_commit() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    mend.press("ctrl+o ctrl+o");
    let id = short(mend.repo(), "HEAD");
    let title = format!("{id}:");
    mend.wait_for(|screen| right_title(screen).contains(&title));
    mend.type_text("/zzzz");
    mend.wait_for(|screen| try_list(screen).is_some_and(|rows| rows == ["no matching commits"]));
    let screen = mend.screen();
    assert!(right_title(&screen).contains(&title), "{}", screen.text());
    // `esc` shows the whole walk again, read to its end, on the commit the panes show.
    mend.press("esc");
    wait_counter(&mut mend, "commit 1/531 \u{b7}");
}
