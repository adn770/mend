//! S087 AC3 on screen: unsaved edits of the review are kept, unsaved, across switches, the pane
//! title keeping its `●`, and quitting from the history asks about them (D017, D044, D076).
//!
//! `modified` in iterm2 at 120 x 40, meld keymap: the cursor starts on `line 5, changed` in the
//! right pane, typing `X` there makes `Xline 5, changed` and the title `working tree ●`.

mod common;
mod log_support;

use common::start_with;
use log_support::{above_status, is_history};
use mend_e2e::{Mend, Options, Signal, Term};

const PROMPT: &str = "1 unsaved file: s save all · d discard · c cancel";

/// The terminal of every test: iterm2 at 120 x 40.
fn term() -> Term {
    Term::iterm2().size(120, 40)
}

fn switch(mend: &mut Mend, to_history: bool) {
    mend.press("ctrl+n");
    mend.wait_for(move |screen| is_history(screen) == to_history);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_an_edit_survives_two_switches_unsaved() {
    let mut mend = start_with!("modified", term(), Options::new());
    let on_disk = std::fs::read(mend.repo().join("notes.txt")).expect("notes.txt");
    mend.type_text("X");
    mend.wait_for_text("working tree ●");
    for _ in 0..2 {
        switch(&mut mend, true);
        switch(&mut mend, false);
    }
    mend.settle();
    let text = mend.screen().text();
    assert!(text.contains("Xline 5, changed"), "{text}");
    assert!(text.contains("working tree ●"), "{text}");
    // Kept in the buffer, not written.
    let now = std::fs::read(mend.repo().join("notes.txt")).expect("notes.txt");
    assert_eq!(now, on_disk);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_quitting_from_the_history_asks_about_the_edit() {
    let mut mend = start_with!("modified", term(), Options::new());
    mend.type_text("X");
    mend.wait_for_text("working tree ●");
    switch(&mut mend, true);
    mend.press("ctrl+q");
    mend.wait_for_text(PROMPT);
    // Cancelling stays in the history, and the edit is still there in the review.
    mend.press("c");
    mend.wait_for_gone("1 unsaved file");
    assert!(is_history(&mend.screen()));
    switch(&mut mend, false);
    assert!(mend.screen().text().contains("working tree ●"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_discarding_at_the_prompt_from_the_history_ends_mend_writing_nothing() {
    let mut mend = start_with!("modified", term(), Options::new());
    let on_disk = std::fs::read(mend.repo().join("notes.txt")).expect("notes.txt");
    mend.type_text("X");
    mend.wait_for_text("working tree ●");
    switch(&mut mend, true);
    mend.press("ctrl+q");
    mend.wait_for_text(PROMPT);
    mend.press("d");
    let exit = mend.wait_exit();
    assert_eq!(exit.code, 0, "{}", exit.stderr);
    let now = std::fs::read(mend.repo().join("notes.txt")).expect("notes.txt");
    assert_eq!(now, on_disk);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_saving_all_at_the_prompt_from_the_history_writes_the_edit() {
    let mut mend = start_with!("modified", term(), Options::new());
    mend.type_text("X");
    mend.wait_for_text("working tree ●");
    switch(&mut mend, true);
    mend.press("ctrl+q");
    mend.wait_for_text(PROMPT);
    mend.press("s");
    let exit = mend.wait_exit();
    assert_eq!(exit.code, 0, "{}", exit.stderr);
    let now = std::fs::read_to_string(mend.repo().join("notes.txt")).expect("notes.txt");
    assert!(now.contains("Xline 5, changed"), "{now}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_quitting_from_the_history_without_edits_asks_nothing() {
    let mut mend = start_with!("modified", term(), Options::new());
    switch(&mut mend, true);
    let exit = mend.quit();
    assert_eq!(exit.code, 0, "{}", exit.stderr);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_reviews_recovery_copy_stays_published_while_the_history_is_shown() {
    let mut mend = start_with!("modified", term(), Options::new());
    mend.type_text("X");
    mend.wait_for_text("working tree ●");
    switch(&mut mend, true);
    mend.settle();
    // A hang-up writes the copies published for the session's unsaved buffers (D044).
    mend.signal(Signal::Hangup);
    let exit = mend.wait_exit();
    assert_eq!(exit.code, 129, "{}", exit.stderr);
    let mend = mend.restart(term());
    let screen = mend.screen();
    assert!(
        screen.row_text(1).contains("! notes.txt"),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_save_all_from_the_history_switches_to_the_review_and_asks_there() {
    let mut mend = start_with!("modified", term(), Options::new());
    mend.type_text("X");
    mend.wait_for_text("working tree ●");
    switch(&mut mend, true);
    // The edited file changes on disk meanwhile, so that saving needs the disk-changed prompt.
    std::fs::write(
        mend.repo().join("notes.txt"),
        "changed behind mend's back\n",
    )
    .expect("write");
    mend.press("ctrl+q");
    mend.wait_for_text(PROMPT);
    mend.press("s");
    // The save is made in the review: its prompt is asked there, beside its file.
    mend.wait_for_text("notes.txt changed on disk: o overwrite · r reload · c cancel");
    let screen = mend.screen();
    let text = screen.text();
    assert!(!is_history(&screen), "{text}");
    assert!(above_status(&screen).contains("working tree"), "{text}");
    assert!(text.contains('●'), "{text}");
    // Still running: no exit, and the prompt is answered by the review.
    let pid = mend.pid().expect("pid").to_string();
    let alive = std::process::Command::new("kill")
        .args(["-0", &pid])
        .status()
        .expect("kill");
    assert!(alive.success(), "{text}");
}
