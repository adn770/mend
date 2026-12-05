//! S077 AC5: through tmux, a copy in mend reaches the harness as OSC 52 (D049, D074).

mod common;

use common::{copy, notes_working_tree, start, tmux_term};

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_copied_line_reaches_the_harness_through_tmux() {
    let mut mend = start!(tmux_term());
    assert!(mend.clipboard().is_empty());
    copy(&mut mend, "shift+down");
    assert_eq!(mend.clipboard(), vec!["line 5, changed\n".to_string()]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_copy_of_the_whole_file_is_returned_decoded() {
    let mut mend = start!(tmux_term());
    copy(&mut mend, "ctrl+a");
    assert_eq!(mend.clipboard(), vec![notes_working_tree()]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_wide_characters_and_emoji_survive_tmux() {
    let mut mend = start!("wide-chars", tmux_term());
    copy(&mut mend, "ctrl+a");
    let file = std::fs::read_to_string(mend.repo().join("wide.txt")).unwrap();
    assert!(file.contains("中文文本") && file.contains("😀"), "{file:?}");
    assert_eq!(mend.clipboard(), vec![file]);
}
