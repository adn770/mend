//! S077 AC4: focus-out and focus-in as the outer terminal sends them (D058, D074).

mod common;

use std::io::Write;

use common::{start, tmux_term, wait_client_flags};
use mend_e2e::{Mend, Term};

/// What the harness sent while running `act`.
fn bytes_of(mend: &mut Mend, act: impl FnOnce(&mut Mend)) -> Vec<u8> {
    let before = mend.sent().len();
    act(mend);
    mend.sent()[before..].to_vec()
}

/// Changes `notes.txt` on disk, as a `git` or an editor in another window would.
fn change_on_disk(mend: &Mend) {
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(mend.repo().join("notes.txt"))
        .unwrap();
    file.write_all(b"added elsewhere\n").unwrap();
}

fn focus_in_refreshes(mut mend: Mend) {
    mend.settle();
    change_on_disk(&mend);
    mend.settle();
    assert!(
        !mend.screen().text().contains("reloaded"),
        "no file watching"
    );
    mend.focus(false);
    mend.focus(true);
    mend.wait_for_text("reloaded notes.txt");
}

fn focus_out_does_not_refresh(mut mend: Mend) {
    mend.settle();
    change_on_disk(&mend);
    mend.focus(false);
    mend.settle();
    assert!(!mend.screen().text().contains("reloaded"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_plain_focus_in_makes_mend_refresh() {
    focus_in_refreshes(start!(Term::iterm2()));
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_plain_focus_out_does_not() {
    focus_out_does_not_refresh(start!(Term::iterm2()));
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_plain_focus_sends_the_reports_of_the_outer_terminal() {
    let mut mend = start!(Term::iterm2());
    assert_eq!(bytes_of(&mut mend, |m| m.focus(false)), b"\x1b[O");
    assert_eq!(bytes_of(&mut mend, |m| m.focus(true)), b"\x1b[I");
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_tmux_focus_in_makes_mend_refresh() {
    focus_in_refreshes(start!(tmux_term()));
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_tmux_focus_out_does_not() {
    let mut mend = start!(tmux_term());
    mend.focus(true);
    wait_client_flags(&mend, focused);
    mend.settle();
    change_on_disk(&mend);
    mend.focus(false);
    // tmux took the focus-out, so it has passed it on to the pane, mend.
    wait_client_flags(&mend, |flags| !focused(flags));
    mend.settle();
    assert!(!mend.screen().text().contains("reloaded"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_tmux_takes_the_focus_reports_of_the_outer_terminal() {
    let mut mend = start!(tmux_term());
    mend.focus(false);
    wait_client_flags(&mend, |flags| !focused(flags));
    mend.focus(true);
    wait_client_flags(&mend, focused);
}

/// Whether tmux's client flags say its terminal has the focus.
fn focused(flags: &str) -> bool {
    flags.split(',').any(|flag| flag == "focused")
}
