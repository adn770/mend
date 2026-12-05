//! S079 AC7: in `ssh_linux`, `SIGHUP` with unsaved edits ends mend with the terminal restored;
//! starting again in the same home folder lists the file's recovery copy with `!` (S061 AC12
//! items 12.3 and 12.4; D044, D074).
//!
//! The recovered file's pane title holds the time of the copy, so that screen is not
//! snapshotted. The `modified` fixture at 120 x 40; typing `X` at the start of line 5 of the
//! right pane makes it read `Xline 5, changed`, unsaved. A hang-up is what closing the connection
//! sends.

mod common;

use common::{assert_restored, gutter, on_disk};
use mend_e2e::{Mend, Signal, Term, snapshot};

/// Starts mend, types `X` and hangs up; gives the ended mend.
fn hung_up_with_an_edit() -> Option<Mend> {
    let mut mend = Mend::start("modified", Term::ssh_linux())?;
    mend.type_text("X");
    mend.wait_for_text("5~Xline 5, changed");
    mend.signal(Signal::Hangup);
    let exit = mend.wait_exit();
    assert_eq!(exit.code, 129, "{}", exit.stderr);
    Some(mend)
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_s061_12_3_sighup_with_unsaved_edits_leaves_the_terminal_restored() {
    let Some(mend) = hung_up_with_an_edit() else {
        return;
    };
    assert_restored(&mend.screen());
    snapshot!(mend, "restored");
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_s061_12_3_the_file_itself_is_not_written() {
    let Some(mend) = hung_up_with_an_edit() else {
        return;
    };
    assert!(
        !on_disk(&mend, "notes.txt").contains("Xline 5"),
        "mend writes the real file only on a save"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_s061_12_4_starting_again_lists_the_recovery_copy_with_a_bang() {
    let Some(mend) = hung_up_with_an_edit() else {
        return;
    };
    let mend = mend.restart(Term::ssh_linux());
    let screen = mend.screen();
    // The recovered file is listed above the review, with status `!`.
    assert!(
        screen.row_text(1).contains("! notes.txt"),
        "{}",
        screen.text()
    );
    assert!(
        screen.row_text(2).contains("M notes.txt"),
        "{}",
        screen.text()
    );
    assert!(
        screen.row_text(39).contains("1 recovered file"),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_s061_12_4_the_recovery_copy_holds_the_unsaved_text() {
    let Some(mend) = hung_up_with_an_edit() else {
        return;
    };
    let mut mend = mend.restart(Term::ssh_linux());
    // Opening the recovered file compares the recovered text, on the left, with the file.
    mend.press("enter");
    mend.wait_for_text("5~Xline 5, changed");
    let screen = mend.screen();
    let left_pane_end = gutter(&screen).start;
    let row = |cols: std::ops::Range<u16>| -> String {
        cols.map(|col| screen.cell(col, 5).map_or(' ', |cell| cell.ch))
            .collect()
    };
    let left = row(0..left_pane_end);
    let right = row(left_pane_end..screen.size().0);
    assert!(left.contains("5~Xline 5, changed"), "{}", screen.text());
    assert!(!right.contains("Xline"), "{}", screen.text());
}
