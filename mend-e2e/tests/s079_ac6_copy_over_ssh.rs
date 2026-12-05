//! S079 AC6: in `ssh_linux`, a copy reaches the terminal as OSC 52, and a copy of 100 KB reaches
//! it too (S061 AC12 items 12.1 and 12.2; D049, D074).
//!
//! The `modified` fixture at 120 x 40; the cursor starts on line 5 of the right pane, which reads
//! `line 5, changed`. The limit of D049 is 100 KB, which mend takes as 100 000 bytes.
//!
//! No screen is snapshotted: a copy changes nothing on mend's screen, and what this item checks
//! is the bytes that reach the terminal, which the clipboard of the harness holds.

mod common;

use std::io::Write;

use common::{copy, start};
use mend_e2e::{Mend, Term};

/// A text of exactly `bytes` bytes in lines of 99 characters and a newline.
fn lines_of(bytes: usize) -> String {
    assert_eq!(bytes % 100, 0, "whole lines of 100 bytes");
    (0..bytes / 100)
        .map(|n| format!("{:0<99}\n", format!("line {n:04} ")))
        .collect()
}

/// Replaces `notes.txt` on disk by `text` while mend is unfocused and shows it by the focus
/// coming back, as the window of another program would.
fn replace_notes(mend: &mut Mend, text: &str) {
    mend.focus(false);
    let mut file = std::fs::File::create(mend.repo().join("notes.txt")).unwrap();
    file.write_all(text.as_bytes()).unwrap();
    drop(file);
    mend.focus(true);
    mend.wait_for_text("reloaded notes.txt");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s061_12_1_a_copy_reaches_the_terminal_as_osc_52() {
    let mut mend = start!(Term::ssh_linux());
    assert!(mend.clipboard().is_empty());
    copy(&mut mend, "shift+down");
    assert_eq!(mend.clipboard(), vec!["line 5, changed\n".to_string()]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s061_12_2_a_copy_of_100_kb_reaches_the_terminal() {
    let mut mend = start!(Term::ssh_linux());
    let text = lines_of(100_000);
    assert_eq!(text.len(), 100_000);
    replace_notes(&mut mend, &text);
    copy(&mut mend, "ctrl+a");
    let copies = mend.clipboard();
    assert_eq!(copies.len(), 1, "{} copies", copies.len());
    assert_eq!(copies[0].len(), 100_000);
    assert!(copies[0] == text, "the copy is the whole text");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s061_12_2_a_smaller_copy_of_the_same_file_reaches_it_too() {
    let mut mend = start!(Term::ssh_linux());
    replace_notes(&mut mend, &lines_of(100_000));
    copy(&mut mend, "shift+down");
    assert_eq!(mend.clipboard().len(), 1);
    // Line 5 of the replaced file, in whole.
    assert_eq!(
        mend.clipboard()[0],
        lines_of(100_000).lines().nth(4).unwrap().to_string() + "\n"
    );
}
