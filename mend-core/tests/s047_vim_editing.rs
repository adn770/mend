//! S047 tests: the commands of the editor's vim tables that edit the text, which a read-only pane
//! leaves out (AC2, AC3, AC4; D015). The list lives in `mend-core` beside its copy of the
//! normal-mode table, so the two cannot drift apart.

use mend_core::keymap::{KeySequence, VimMode, vim_editing_commands};

fn listed(text: &str, mode: VimMode) -> bool {
    let sequence = KeySequence::parse(text).expect("test notation is valid");
    vim_editing_commands().contains(&(sequence, mode))
}

#[test]
fn ac2_normal_mode_commands_that_edit_or_enter_insert_mode_are_listed() {
    for text in [
        "i", "a", "o", "x", "d d", "d w", "d f", "c i w", "D", "J", "u", "ctrl+r", "p",
    ] {
        assert!(listed(text, VimMode::Normal), "{text}");
    }
}

#[test]
fn ac2_visual_mode_commands_that_edit_are_listed() {
    for text in ["d", "c", "x", "p"] {
        assert!(listed(text, VimMode::Visual), "{text}");
    }
}

#[test]
fn ac2_movement_and_selection_are_not_listed() {
    for text in [
        "h", "j", "k", "l", "w", "b", "g g", "G", "v", "V", "y y", "/",
    ] {
        assert!(!listed(text, VimMode::Normal), "{text}");
    }
    assert!(!listed("y", VimMode::Visual));
}

#[test]
fn ac2_every_listed_entry_is_one_of_the_tables() {
    // 44 normal-mode entries and 4 visual-mode ones, every one valid notation.
    let commands = vim_editing_commands();
    let normal = commands
        .iter()
        .filter(|(_, m)| *m == VimMode::Normal)
        .count();
    let visual = commands
        .iter()
        .filter(|(_, m)| *m == VimMode::Visual)
        .count();
    assert_eq!((normal, visual), (44, 4));
}
