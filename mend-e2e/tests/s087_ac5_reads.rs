//! S087 AC5 on screen: each view reads its source when first opened, not at start, and a second
//! switch reads nothing again unless `refresh` is pressed in that view (D076).
//!
//! The reads are seen through changes made to the repository while mend runs: iterm2 at
//! 120 x 40, meld keymap, `ctrl+n` switches and `ctrl+r` refreshes.

mod common;
mod log_support;

use common::start_with;
use log_support::{Navigator, git_commit, is_history, sidebar_width};
use mend_e2e::{Mend, Options, Screen, Term};

fn switch(mend: &mut Mend, to_history: bool) {
    mend.press("ctrl+n");
    mend.wait_for(move |screen| is_history(screen) == to_history);
}

/// The first subject of the commit list on `screen`, or `None` while the list is not drawn or
/// still empty, so that a `wait_for` predicate never panics.
fn listed_first(screen: &Screen) -> Option<String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Navigator::find(screen, sidebar_width(screen)).list(screen)[0].clone()
    }))
    .ok()
    .filter(|subject| !subject.is_empty())
}

/// The first subject of the commit list, once the list shows one.
fn first_subject(mend: &mut Mend) -> String {
    mend.wait_for(|screen| listed_first(screen).is_some());
    listed_first(&mend.screen()).unwrap_or_default()
}

fn commit_elsewhere(mend: &Mend, subject: &str) {
    git_commit(
        mend.repo(),
        &["commit", "--allow-empty", "-q", "-m", subject],
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_history_reads_the_walk_when_first_opened_not_at_start() {
    let mut mend = start_with!("modified", Term::iterm2().size(120, 40), Options::new());
    commit_elsewhere(&mend, "made after the start");
    switch(&mut mend, true);
    assert_eq!(first_subject(&mut mend), "made after the start");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_second_switch_to_the_history_reads_nothing_until_refresh() {
    let mut mend = start_with!("modified", Term::iterm2().size(120, 40), Options::new());
    commit_elsewhere(&mend, "made before the first switch");
    switch(&mut mend, true);
    switch(&mut mend, false);
    commit_elsewhere(&mend, "made between the switches");
    switch(&mut mend, true);
    // A read again would start with the key itself; the rest lets what it shows arrive.
    mend.settle();
    assert_eq!(first_subject(&mut mend), "made before the first switch");
    mend.press("ctrl+r");
    mend.wait_for_text("made between the switches");
    assert_eq!(first_subject(&mut mend), "made between the switches");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_review_of_a_log_session_reads_the_tree_when_first_opened() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    std::fs::write(mend.repo().join("README.md"), "# history\n\nfirst marker\n")
        .expect("the file is written");
    switch(&mut mend, false);
    mend.wait_for_text("first marker");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_second_switch_to_the_review_reads_nothing_until_refresh() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    std::fs::write(mend.repo().join("README.md"), "# history\n\nfirst marker\n")
        .expect("the file is written");
    switch(&mut mend, false);
    mend.wait_for_text("first marker");
    switch(&mut mend, true);
    std::fs::write(
        mend.repo().join("README.md"),
        "# history\n\nsecond marker\n",
    )
    .expect("the file is written");
    switch(&mut mend, false);
    // As above: a read again would start with the key; the rest lets its files arrive.
    mend.settle();
    let text = mend.screen().text();
    assert!(text.contains("first marker"), "{text}");
    assert!(!text.contains("second marker"), "{text}");
    mend.press("ctrl+r");
    mend.wait_for_text("second marker");
}
