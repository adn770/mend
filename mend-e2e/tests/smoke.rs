//! S075: the end-to-end smoke suite (D031, D049, D069, D070, D072, D073): one pass through
//! mend's main paths in the real binary, as the owner would take them.
//!
//! The suite uses the `modified` fixture unless a test says otherwise. Its screens, at 120 x 40
//! in the `iterm2` profile: the sidebar on columns 0 to 29, the left pane on 30 to 71, the
//! gutter on 72 to 76 and the right pane from 77; line `n` of a file is on row `n`, and the
//! cursor starts at the first change, on row 5, column 81 (the start of `line 5, changed`).

mod common;

use std::ops::Range;

use common::{
    assert_restored, gutter, gutter_text, notes_working_tree, on_disk, porcelain, start,
    start_with, topic_first_line,
};
use mend_e2e::{Color, Mend, Options, Term, snapshot};

/// The gutter's columns at 120 x 40.
const GUTTER: Range<u16> = 72..77;

/// The rows of the panes' text at 120 x 40, inside their frames (row 0 is the top of the
/// frames, row 38 the bottom and row 39 the status line).
const PANE_ROWS: Range<u16> = 1..38;

/// How many glyphs the three bands of `modified` draw in the gutter, in the smooth style: four
/// on row 11, three on row 16 and three on row 17 (the first change has the same height on both
/// sides and draws its band as a background only).
const BAND_GLYPHS: usize = 10;

/// The row of the cursor on the screen; the cursor is in the right pane, where line `n` of the
/// file is on row `n`.
fn cursor_row(mend: &Mend) -> u16 {
    mend.screen().cursor().row
}

/// Types `X` at the cursor of the right pane and saves, waiting for the status line to say so.
fn edit_and_save(mend: &mut Mend) {
    mend.type_text("X");
    mend.wait_for_text("5~Xline 5, changed");
    mend.press("ctrl+s");
    mend.wait_for_text("saved notes.txt");
}

/// What `notes.txt` holds after `edit_and_save`.
fn notes_edited() -> String {
    notes_working_tree().replacen("line 5, changed", "Xline 5, changed", 1)
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_first_screen_in_iterm2() {
    let mend = start!(Term::iterm2());
    assert_eq!(mend.screen().size(), (120, 40));
    // Screen: the file list with `notes.txt` and `src/app.py`, the left pane titled
    // `HEAD:notes.txt`, the gutter with the bands of three changes in the smooth style, and the
    // right pane titled `working tree`, with the status line `file 1/2 · change 1/3`.
    snapshot!(mend, "first");
    let text = mend.screen().text();
    for part in [
        "┌files",
        "M notes.txt",
        "M src/app.py",
        "┌HEAD:notes.txt",
        "┌working tree",
        "file 1/2 · change 1/3",
    ] {
        assert!(text.contains(part), "{part:?} is not on\n{text}");
    }
    // The smooth style draws the bands' edges with the sloped and sextant mosaic glyphs (D069):
    // the removal of line 11 narrows into the right pane's gap, the insertion of line 16 widens
    // out of the left pane's gap.
    let screen = mend.screen();
    assert_eq!(gutter(&screen), GUTTER);
    assert_eq!(gutter_text(&screen, 11), " 🭝🬎🭜🬂");
    assert_eq!(gutter_text(&screen, 16), " 🭈🭆🭂 ");
    assert_eq!(gutter_text(&screen, 17), "🬂🬂🭘  ");
    let drawn: usize = PANE_ROWS
        .map(|row| {
            gutter_text(&screen, row)
                .chars()
                .filter(|c| *c != ' ')
                .count()
        })
        .sum();
    assert_eq!(drawn, BAND_GLYPHS, "the gutter draws only the three bands");
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_no_gutter_cell_has_the_gutters_background_as_its_foreground() {
    let mend = start!(Term::iterm2());
    let screen = mend.screen();
    let columns = gutter(&screen);
    assert_eq!(columns, GUTTER, "the gutter is 5 columns wide at 120 x 40");
    // Row 2 is an unchanged line: its gutter cells show the gutter's own background.
    let background = screen.cell(columns.start, 2).expect("a gutter cell").bg;
    let mut drawn = 0;
    for row in 0..screen.size().1 {
        for col in columns.clone() {
            let cell = screen.cell(col, row).expect("a gutter cell");
            if cell.ch == ' ' {
                continue;
            }
            drawn += 1;
            assert_ne!(
                cell.fg, background,
                "the cell {col},{row} {:?} has the gutter's background {background:?} as its \
                 foreground",
                cell.ch
            );
        }
    }
    assert_eq!(drawn, BAND_GLYPHS, "the gutter shows {drawn} glyphs");
}

#[test]
fn ac3_alt_down_moves_to_the_next_change() {
    let mut mend = start!(Term::iterm2());
    assert_eq!(
        cursor_row(&mend),
        5,
        "the cursor starts on the first change"
    );
    // Change 2 removes left line 11: the right side has no line there, so the cursor goes to
    // the row above the gap, line 10 (S028 AC2).
    mend.press("alt+down");
    mend.wait_for_text("change 2/3");
    assert_eq!(cursor_row(&mend), 10);
    // Change 3 adds the right line 16.
    mend.press("alt+down");
    mend.wait_for_text("change 3/3");
    assert_eq!(cursor_row(&mend), 16);
    // At the last change the cursor stays and the status line says so (S028 AC3).
    mend.press("alt+down");
    mend.wait_for_text("last change");
    assert_eq!(cursor_row(&mend), 16);
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_ctrl_p_opens_the_keys_overlay_with_mac_symbols() {
    let mut mend = start!(Term::iterm2());
    mend.press("ctrl+p");
    mend.wait_for_text("⎋ or ⌃P to close");
    assert_eq!(
        topic_first_line(&mend.screen(), "Changes"),
        "⌥↓, ⌃D  next change"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_key_symbols_plain_shows_the_keys_in_words() {
    let options = Options::new().config("key_symbols = \"plain\"\n");
    let mut mend = start_with!("modified", Term::iterm2(), options);
    mend.press("ctrl+p");
    mend.wait_for_text("Changes");
    assert_eq!(
        topic_first_line(&mend.screen(), "Changes"),
        "alt+down, ctrl+d  next change"
    );
}

#[test]
fn ac5_an_edit_typed_and_saved_changes_the_file_and_it_stays_modified() {
    let mut mend = start!(Term::iterm2());
    edit_and_save(&mut mend);
    assert_eq!(on_disk(&mend, "notes.txt"), notes_edited());
    // `1 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <path>`: ` M` is modified in the working tree
    // only, and the index still holds the HEAD blob.
    let status = porcelain(mend.repo(), mend.home());
    let entry: Vec<&str> = status
        .lines()
        .map(|line| line.split(' ').collect::<Vec<_>>())
        .find(|fields| fields.last() == Some(&"notes.txt"))
        .unwrap_or_else(|| panic!("notes.txt is not in\n{status}"));
    assert_eq!(entry[0], "1");
    assert_eq!(
        entry[1], ".M",
        "modified in the working tree only: {status}"
    );
    assert_eq!(entry[6], entry[7], "nothing staged: {status}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_copying_a_line_goes_through_osc_52_and_never_to_the_system_clipboard() {
    let mut mend = start!(Term::iterm2());
    // The system clipboard is reached in process (`arboard`, D049), where the harness cannot
    // see it. The evidence that it is never reached is therefore D073's: the run is started
    // with `--clipboard terminal`, the copy arrives through OSC 52, and a paste inside mend
    // gives back mend's own register, which only the terminal setting reads.
    assert!(
        mend.args()
            .windows(2)
            .any(|a| a == ["--clipboard", "terminal"]),
        "the run is started with the terminal clipboard: {:?}",
        mend.args()
    );
    assert!(mend.clipboard().is_empty());
    // Select the cursor's line and copy it.
    mend.press("shift+down");
    mend.press("ctrl+c");
    // Input is handled in order: once the overlay shows, the copy has been made.
    mend.press("ctrl+p");
    mend.wait_for_text("⎋ or ⌃P to close");
    assert_eq!(mend.clipboard(), vec!["line 5, changed\n".to_string()]);
    // Pasting inside mend reads mend's register, not the system clipboard (D073 Consequences).
    mend.press("esc");
    mend.wait_for_gone("⎋ or ⌃P to close");
    // The selection is cleared first, or the paste would replace it by the same text.
    mend.press("left");
    mend.press("ctrl+v");
    mend.wait_for(|screen| screen.row_text(6).contains("line 5, changed"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_conflict_opens_with_its_conflict_shown() {
    let mend = start!("conflict", Term::iterm2());
    let text = mend.screen().text();
    for part in [
        "U shared.txt",
        "<<<<<<< HEAD",
        "middle from topic",
        ">>>>>>> topic",
        "file 1/1 · conflict 1/1",
    ] {
        assert!(text.contains(part), "{part:?} is not on\n{text}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_no_index_opens_the_two_folders() {
    let options = Options::new().arg("--no-index").arg("left").arg("right");
    let mend = start_with!("no-index", Term::iterm2(), options);
    let text = mend.screen().text();
    for part in [
        "M changed.txt",
        "D only_left.txt",
        "A only_right.txt",
        "left/changed.txt",
        "right/changed.txt",
        "file 1/3 · change 1/1",
    ] {
        assert!(text.contains(part), "{part:?} is not on\n{text}");
    }
    assert!(!text.contains("same.txt"), "an equal file is not listed");
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_the_mono_profile_holds_no_colour_but_default() {
    let mend = start!(Term::mono());
    let screen = mend.screen();
    assert!(screen.text().contains("file 1/2 · change 1/3"));
    for row in 0..screen.size().1 {
        for col in 0..screen.size().0 {
            let cell = screen.cell(col, row).expect("a cell");
            assert_eq!(
                (cell.fg, cell.bg),
                (Color::Default, Color::Default),
                "the cell {col},{row} {:?} has a colour",
                cell.ch
            );
        }
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac9_resizing_redraws_at_the_new_size_and_below_the_smallest_shows_the_message() {
    let mut mend = start!(Term::iterm2());
    mend.resize(60, 20);
    mend.wait_for(|screen| {
        screen.size() == (60, 20)
            && screen.row_text(19).contains("file 1/2 · change 1/3")
            && screen.text().contains("┌working tree")
    });
    assert!(!mend.screen().text().contains("terminal too small"));
    // The smallest size is 40 x 8 (S042).
    mend.resize(30, 6);
    mend.wait_for_text("terminal too small");
    assert_eq!(mend.screen().size(), (30, 6));
    // Growing again brings the screen back.
    mend.resize(120, 40);
    mend.wait_for_gone("terminal too small");
    mend.wait_for_text("file 1/2 · change 1/3");
}

#[test]
fn ac10_quitting_exits_zero_and_restores_the_terminal() {
    let mut mend = start!(Term::iterm2());
    let exit = mend.quit();
    assert_eq!(exit.code, 0);
    assert_eq!(exit.stderr, "");
    assert_restored(&mend.screen());
}

#[test]
#[ignore = "full e2e suite"]
fn ac10_modified_edits_saves_and_quits_in_iterm2() {
    // The story's scenario (AC5, AC10): start, edit, save, quit.
    let mut mend = start!(Term::iterm2());
    edit_and_save(&mut mend);
    let exit = mend.quit();
    assert_eq!(exit.code, 0);
    assert_eq!(exit.stderr, "");
    assert_eq!(on_disk(&mend, "notes.txt"), notes_edited());
    assert_restored(&mend.screen());
}
