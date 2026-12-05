//! S081 AC7: in `iterm2`, home, end, page up, page down and delete, as a MacBook sends them with
//! `fn`, do their moves and the forward delete, and the overlay writes them `fn←` `fn→` `fn↑`
//! `fn↓` `fn⌫`, with none of `↖ ↘ ⇞ ⇟ ⌦` (S068 AC5 item 3; D071, D074).
//!
//! The `modified` fixture at 120 x 40, meld keymap, the right pane focused: the cursor starts on
//! line 5 of `notes.txt`, `line 5, changed`, at screen column 81 and row 5; the line ends at
//! column 96. The `large-file` fixture holds 60 000 lines; its first change is line 100. The
//! overlay is read at 200 x 40, where the whole list shows.

mod common;

use common::{
    cursor, headings, keys_of, lines, open_overlay, overlay_box, row_chars, start, topic_columns,
};
use mend_e2e::{Mend, Term};

/// The number of the file line under the cursor in the right pane of `large-file`.
fn line_under_cursor(mend: &Mend) -> u32 {
    let screen = mend.screen();
    let row = row_chars(&screen, cursor(mend).1);
    let number: String = row[77..84].iter().collect();
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    digits
        .parse()
        .unwrap_or_else(|e| panic!("no line number in {number:?}: {e}\n{}", screen.text()))
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_s068_5_3_fn_left_home_moves_to_line_start() {
    let mut mend = start!(Term::iterm2());
    mend.press("right");
    mend.press("right");
    mend.settle();
    assert_eq!(cursor(&mend), (83, 5));
    mend.press("home");
    mend.settle();
    assert_eq!(cursor(&mend), (81, 5));
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_s068_5_3_fn_right_end_moves_to_line_end() {
    let mut mend = start!(Term::iterm2());
    mend.press("end");
    mend.settle();
    assert_eq!(cursor(&mend), (96, 5));
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_s068_5_3_fn_down_page_down_moves_a_page_and_fn_up_back() {
    let mut mend = start!("large-file", Term::iterm2());
    let start = line_under_cursor(&mend);
    assert_eq!(start, 100, "the first change");
    mend.press("pagedown");
    mend.settle();
    let down = line_under_cursor(&mend);
    assert!(down > start + 1, "page down from {start} to {down}");
    mend.press("pageup");
    mend.settle();
    assert_eq!(line_under_cursor(&mend), start, "page up undoes it");
    mend.press("pageup");
    mend.settle();
    let up = line_under_cursor(&mend);
    assert!(up < start - 1, "page up from {start} to {up}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_s068_5_3_fn_delete_deletes_the_character_after_the_cursor() {
    let mut mend = start!(Term::iterm2());
    mend.press("delete");
    mend.settle();
    let screen = mend.screen();
    let row5: String = row_chars(&screen, 5)[81..96].iter().collect();
    assert_eq!(row5.trim_end(), "ine 5, changed", "{}", screen.text());
    assert_eq!(cursor(&mend), (81, 5), "the cursor stays");
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_s068_5_3_the_overlay_writes_the_fn_keys_and_none_of_the_other_symbols() {
    let mut mend = start!(Term::iterm2().size(200, 40));
    open_overlay(&mut mend);
    let screen = mend.screen();
    let frame = overlay_box(&screen);
    let starts = topic_columns(&headings(&screen, &frame));
    let all = lines(&screen, &frame, &starts);
    // The Cursor topic's keys, and the Editing topic's forward delete.
    assert_eq!(keys_of(&all, "line start"), ["fn←"], "{}", screen.text());
    assert_eq!(keys_of(&all, "line end"), ["fn→"]);
    assert_eq!(keys_of(&all, "page up"), ["fn↑"]);
    assert_eq!(keys_of(&all, "page down"), ["fn↓"]);
    assert_eq!(keys_of(&all, "delete after cursor"), ["fn⌫"]);
    let text = frame.text(&screen).join("\n");
    for symbol in ['↖', '↘', '⇞', '⇟', '⌦'] {
        assert!(
            !text.contains(symbol),
            "{symbol:?} in the overlay\n{}",
            screen.text()
        );
    }
}
