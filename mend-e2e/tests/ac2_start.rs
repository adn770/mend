//! S071 AC2: `Mend::start` and its first screen (D072).

mod common;

use common::start;
use mend_e2e::{Mend, Options, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac2_start_returns_with_the_first_screen_drawn() {
    let mend = start!(Term::iterm2());
    // No wait: the screen is already there when `start` returns.
    let screen = mend.screen();
    assert!(
        screen.row_text(1).starts_with("│M notes.txt"),
        "{}",
        screen.text()
    );
    assert!(
        screen.row_text(2).starts_with("│M src/app.py"),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_default_size_is_120_by_40() {
    let mend = start!(Term::iterm2());
    assert_eq!(mend.screen().size(), (120, 40));
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_test_gives_another_size() {
    let mend = start!(Term::iterm2().size(100, 30));
    let screen = mend.screen();
    assert_eq!(screen.size(), (100, 30));
    assert!(
        screen.row_text(29).contains("file 1/2"),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_fixture_is_made_in_a_fresh_folder_where_mend_runs() {
    let mend = start!(Term::iterm2());
    let repo = mend.repo();
    assert!(repo.join(".git").exists());
    assert!(repo.join("notes.txt").is_file());
    assert!(repo.join("src/app.py").is_file());
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_each_start_makes_its_own_folder() {
    let first = start!(Term::iterm2());
    let second = start!(Term::iterm2());
    assert_ne!(first.repo(), second.repo());
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_arguments_given_by_the_test_reach_mend() {
    let Some(mend) = Mend::start_with("modified", Term::iterm2(), Options::new().arg("notes.txt"))
    else {
        return;
    };
    let screen = mend.screen();
    assert!(screen.text().contains("M notes.txt"), "{}", screen.text());
    assert!(!screen.text().contains("src/app.py"), "{}", screen.text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_configuration_file_given_by_the_test_is_read() {
    let options = Options::new().config("key_symbols = \"plain\"\n");
    let Some(mend) = Mend::start_with("modified", Term::iterm2(), options) else {
        return;
    };
    let screen = mend.screen();
    assert!(
        screen.row_text(39).contains("ctrl+q quit"),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_without_a_configuration_file_the_default_applies() {
    let mend = start!(Term::iterm2());
    assert!(mend.screen().row_text(39).contains("⌃Q quit"));
}
