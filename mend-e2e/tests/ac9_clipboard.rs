//! S071 AC9: the texts mend sends through OSC 52 (D073).

mod common;

use common::{notes_working_tree, start};
use mend_e2e::{Mend, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac9_no_copy_no_texts() {
    let mut mend = start!(Term::iterm2());
    mend.settle();
    assert!(mend.clipboard().is_empty());
}

#[test]
#[ignore = "full e2e suite"]
fn ac9_a_copy_is_returned_decoded() {
    let mut mend = start!(Term::iterm2());
    mend.press("ctrl+a");
    mend.press("ctrl+c");
    mend.settle();
    assert_eq!(mend.clipboard(), vec![notes_working_tree()]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac9_copies_come_in_the_order_mend_sent_them() {
    let mut mend = start!(Term::iterm2());
    mend.press("ctrl+a");
    mend.press("ctrl+c");
    mend.settle();
    // The other pane holds other text.
    mend.press("tab");
    mend.press("ctrl+a");
    mend.press("ctrl+c");
    mend.settle();
    let copies = mend.clipboard();
    assert_eq!(copies.len(), 2, "{copies:?}");
    assert_eq!(copies[0], notes_working_tree());
    assert_ne!(copies[1], copies[0]);
    assert!(copies[1].contains("line 1"), "{:?}", copies[1]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac9_reading_the_clipboard_twice_gives_the_same_texts() {
    let mut mend = start!(Term::iterm2());
    mend.press("ctrl+a");
    mend.press("ctrl+c");
    mend.settle();
    let first = mend.clipboard();
    assert_eq!(mend.clipboard(), first);
}

#[test]
#[ignore = "full e2e suite"]
fn ac9_a_copy_of_wide_characters_and_emoji_is_decoded() {
    let Some(mut mend) = Mend::start("wide-chars", Term::iterm2()) else {
        return;
    };
    mend.press("ctrl+a");
    mend.press("ctrl+c");
    mend.settle();
    let file = std::fs::read_to_string(mend.repo().join("wide.txt")).unwrap();
    assert!(file.contains("中文文本") && file.contains("😀"), "{file:?}");
    assert_eq!(mend.clipboard(), vec![file]);
}
