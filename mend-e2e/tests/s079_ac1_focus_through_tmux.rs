//! S079 AC1: through tmux, a file changed on disk while mend is unfocused is shown after
//! focus-out then focus-in (S061 AC11 item 11.1; D058, D074).
//!
//! No screen of a tmux run is snapshotted: tmux's status line shows the host name and the clock.
//!
//! The `modified` fixture through a real tmux (the `iterm2` profile around it) at 120 x 40.

mod common;

use std::io::Write;

use common::{start, tmux_term, wait_client_flags};

/// Whether tmux's client flags say its terminal has the focus.
fn focused(flags: &str) -> bool {
    flags.split(',').any(|flag| flag == "focused")
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s061_11_1_a_file_changed_while_unfocused_is_shown_after_focus_in() {
    let mut mend = start!(tmux_term());
    mend.settle();
    // The window loses the focus, and tmux has taken it.
    mend.focus(false);
    wait_client_flags(&mend, |flags| !focused(flags));
    // Elsewhere a command or an editor changes the file.
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(mend.repo().join("notes.txt"))
        .unwrap();
    file.write_all(b"added elsewhere\n").unwrap();
    drop(file);
    mend.settle();
    let before = mend.screen().text();
    assert!(!before.contains("added elsewhere"), "{before}");
    assert!(!before.contains("reloaded"), "no file watching: {before}");
    // The window gets the focus back.
    mend.focus(true);
    wait_client_flags(&mend, focused);
    mend.wait_for_text("reloaded notes.txt");
    let after = mend.screen().text();
    assert!(after.contains("added elsewhere"), "{after}");
}
