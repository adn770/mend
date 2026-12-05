//! S081 AC6: in `iterm2`, the escape sequences of the README's `⌘` mappings, each after `ESC`
//! (`[H`, `[F`, `[1;5H`, `[1;5F`, `[1;2H`, `[1;2F`, `[1;6H`, `[1;6F`), move to and select to line
//! start, line end, file start and file end (S068 AC5 items 1 and 2; D071, D074).
//!
//! The `modified` fixture at 120 x 40, meld keymap, the right pane focused: the cursor starts on
//! line 5 of `notes.txt`, `line 5, changed`, at screen column 81 and row 5. The line ends at
//! column 96. The file has 20 lines and a final newline: its end is the empty line after
//! `line 20`, row 21. A selection is read as the text `ctrl+c` copies, which the terminal
//! receives as OSC 52.

mod common;

use common::{cursor, notes_working_tree, open_overlay, start};
use mend_e2e::{Mend, Term};

/// Sends `ESC` followed by `sequence`, as iTerm2's "Send Escape Sequence" does.
fn send(mend: &mut Mend, sequence: &str) {
    mend.type_text(&format!("\x1b{sequence}"));
    mend.settle();
}

/// Copies the selection and gives the text copied.
fn copied(mend: &mut Mend) -> String {
    let before = mend.clipboard().len();
    mend.press("ctrl+c");
    // Input is handled in order: once the overlay shows, the copy has been made.
    open_overlay(mend);
    let copies = mend.clipboard();
    assert_eq!(copies.len(), before + 1, "one copy was made: {copies:?}");
    mend.press("esc");
    mend.wait_for_gone("⎋ or ⌃P to close");
    copies[before].clone()
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s068_5_1_command_left_moves_to_line_start() {
    let mut mend = start!(Term::iterm2());
    mend.press("right");
    mend.press("right");
    mend.settle();
    assert_eq!(cursor(&mend), (83, 5));
    send(&mut mend, "[H");
    assert_eq!(cursor(&mend), (81, 5));
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s068_5_1_command_right_moves_to_line_end() {
    let mut mend = start!(Term::iterm2());
    send(&mut mend, "[F");
    assert_eq!(cursor(&mend), (96, 5));
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s068_5_1_command_up_moves_to_file_start() {
    let mut mend = start!(Term::iterm2());
    send(&mut mend, "[1;5H");
    assert_eq!(cursor(&mend), (81, 1));
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s068_5_1_command_down_moves_to_file_end() {
    let mut mend = start!(Term::iterm2());
    send(&mut mend, "[1;5F");
    assert_eq!(cursor(&mend), (81, 21));
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s068_5_2_shift_command_left_selects_to_line_start() {
    let mut mend = start!(Term::iterm2());
    for _ in 0..4 {
        mend.press("right");
    }
    mend.settle();
    send(&mut mend, "[1;2H");
    assert_eq!(cursor(&mend), (81, 5));
    assert_eq!(copied(&mut mend), "line");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s068_5_2_shift_command_right_selects_to_line_end() {
    let mut mend = start!(Term::iterm2());
    send(&mut mend, "[1;2F");
    assert_eq!(cursor(&mend), (96, 5));
    assert_eq!(copied(&mut mend), "line 5, changed");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s068_5_2_shift_command_up_selects_to_file_start() {
    let mut mend = start!(Term::iterm2());
    send(&mut mend, "[1;6H");
    assert_eq!(cursor(&mend), (81, 1));
    assert_eq!(copied(&mut mend), "line 1\nline 2\nline 3\nline 4\n");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_s068_5_2_shift_command_down_selects_to_file_end() {
    let mut mend = start!(Term::iterm2());
    send(&mut mend, "[1;6F");
    assert_eq!(cursor(&mend), (81, 21));
    let rest: String = notes_working_tree()
        .lines()
        .skip(4)
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(copied(&mut mend), rest);
}
