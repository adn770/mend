//! S048 tests: indentation editing. Tab, Shift+Tab and Backspace in leading spaces in the meld
//! keymap and in vim's insert mode, `>>`, `<<`, `>` and `<` in vim's normal and visual modes, the
//! style detected when a file opens with the settings as fallback, selections, undo steps and
//! read-only panes (AC1 to AC10; D056, D057, D063).
//!
//! The harness is S047's ([`Edit`]). Texts used, with their detected style:
//!
//! | name    | detected   | rows (`.` stands for a leading space, `>` for a tab)           |
//! |---------|------------|----------------------------------------------------------------|
//! | `S4`    | spaces:4   | `....one`, `........two`, `....three`, `four`                  |
//! | `S2`    | spaces:2   | `..a`, `....b`, `...c`, `d`                                    |
//! | `TABS`  | tabs       | `>one`, `>>two`, `>three`, `four`                              |
//! | `PLAIN` | none       | `one`, `two`, `three`, `four`                                  |
//!
//! Cursor positions are `(row, column)`; the helpers put the cursor there with the keymap's own
//! movement keys and check it, so a wrong movement fails loudly and not as a wrong edit.

use super::*;
use mend_core::config::IndentSetting as Setting;

const S4: &str = "    one\n        two\n    three\nfour";
const S2: &str = "  a\n    b\n   c\nd";
const S2B: &str = "  a\n    bcd\n  e";
const TABS: &str = "\tone\n\t\ttwo\n\tthree\nfour";
const PLAIN: &str = "one\ntwo\nthree\nfour";
/// The left text of most tests: it is never indented, so detection reads the right side.
const OLD: &str = "old";

fn options(indent: Setting, width: u8) -> Options {
    Options {
        indent: Some((indent, width)),
        ..Options::default()
    }
}

/// An editor over `right` with the default settings.
fn on(keymap: KeymapName, right: &str) -> Edit {
    Edit::texts(keymap, OLD, right).clocked()
}

/// Puts the right cursor at `(row, col)` in normal mode (vim) or as it is (meld).
fn goto(e: &mut Edit, keymap: KeymapName, row: usize, col: usize) {
    match keymap {
        KeymapName::Meld => {
            e.keys("ctrl+home");
            e.keys_times("down", row);
            e.keys("home");
            e.keys_times("right", col);
        }
        KeymapName::Vim => {
            e.keys("g g");
            e.keys_times("j", row);
            e.keys("0");
            e.keys_times("l", col);
        }
    }
    assert_eq!(e.right_cursor(), (row, col), "the helper put the cursor");
}

/// Presses a key of the editing group: `shift+tab` is sent as terminals send it, a back-tab.
fn press(e: &mut Edit, key: &str) {
    if key == "shift+tab" {
        e.event(Event::Key(CtKeyEvent::new(
            CtKey::BackTab,
            KeyModifiers::SHIFT,
        )));
    } else {
        e.keys(key);
    }
}

/// Puts the cursor at `(row, col)`, enters insert mode in the vim keymap, and presses `key`.
fn key_at(e: &mut Edit, keymap: KeymapName, row: usize, col: usize, key: &str) {
    goto(e, keymap, row, col);
    if keymap == KeymapName::Vim {
        e.keys("i");
    }
    press(e, key);
}

/// The right text's row `row`.
fn row(e: &Edit, row: usize) -> String {
    e.right_text()
        .lines()
        .nth(row)
        .unwrap_or_default()
        .to_string()
}

/// `text` with row `n` replaced by `new`.
fn with_row(text: &str, n: usize, new: &str) -> String {
    text.lines()
        .enumerate()
        .map(|(i, line)| if i == n { new } else { line })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` with every row in `rows` replaced by the matching one of `new`.
fn with_rows(text: &str, rows: &[(usize, &str)]) -> String {
    let mut out = text.to_string();
    for (n, new) in rows {
        out = with_row(&out, *n, new);
    }
    out
}

// ---- AC1: tab inserts the file's indentation ----

#[test]
fn ac1_tab_in_a_tab_indented_file_inserts_a_tab_character() {
    for keymap in BOTH {
        let mut e = on(keymap, TABS);
        key_at(&mut e, keymap, 3, 0, "tab");
        assert_eq!(e.right_text(), with_row(TABS, 3, "\tfour"), "{keymap:?}");
    }
}

#[test]
fn ac1_tab_in_a_space_indented_file_inserts_spaces_up_to_the_next_multiple() {
    for keymap in BOTH {
        // At the start of a line: a whole level of the file's width.
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 3, 0, "tab");
        assert_eq!(e.right_text(), with_row(S4, 3, "    four"), "{keymap:?}");
        // Inside leading spaces: up to the next multiple of 4 (column 2 gets 2 spaces).
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 1, 2, "tab");
        assert_eq!(
            e.right_text(),
            with_row(S4, 1, "          two"),
            "{keymap:?}"
        );
        // A 2-space file adds 2.
        let mut e = on(keymap, S2);
        key_at(&mut e, keymap, 3, 0, "tab");
        assert_eq!(e.right_text(), with_row(S2, 3, "  d"), "{keymap:?}");
    }
}

#[test]
fn ac1_scenario_a_four_space_file_gets_four_spaces_at_the_start_of_a_line() {
    for keymap in BOTH {
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 0, 0, "tab");
        assert_eq!(row(&e, 0), "        one", "{keymap:?}");
        assert_eq!(e.right_cursor(), (0, 4), "{keymap:?}");
    }
}

#[test]
fn ac1_scenario_after_three_leading_spaces_in_a_two_space_file_one_space_is_inserted() {
    for keymap in BOTH {
        let mut e = on(keymap, S2);
        key_at(&mut e, keymap, 2, 3, "tab");
        assert_eq!(row(&e, 2), "    c", "{keymap:?}");
        assert_eq!(e.right_cursor(), (2, 4), "{keymap:?}");
    }
}

// ---- AC2: shift+tab removes one level ----

#[test]
fn ac2_shift_tab_removes_one_indent_level_from_the_current_line() {
    for keymap in BOTH {
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 1, 9, "shift+tab");
        assert_eq!(e.right_text(), with_row(S4, 1, "    two"), "{keymap:?}");
        let mut e = on(keymap, S2);
        key_at(&mut e, keymap, 1, 4, "shift+tab");
        assert_eq!(e.right_text(), with_row(S2, 1, "  b"), "{keymap:?}");
        let mut e = on(keymap, TABS);
        key_at(&mut e, keymap, 1, 3, "shift+tab");
        assert_eq!(e.right_text(), with_row(TABS, 1, "\ttwo"), "{keymap:?}");
    }
}

#[test]
fn ac2_shift_tab_on_a_line_without_indentation_changes_nothing() {
    for keymap in BOTH {
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 3, 2, "shift+tab");
        assert_eq!(e.right_text(), S4, "{keymap:?}");
    }
}

#[test]
fn ac2_shift_tab_removes_one_level_from_every_selected_line() {
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 0, 1);
    e.keys_times("shift+down", 2);
    assert!(e.right_has_selection());
    press(&mut e, "shift+tab");
    let expected = with_rows(S4, &[(0, "one"), (1, "    two"), (2, "three")]);
    assert_eq!(e.right_text(), expected);
    // Tabs: one leading tab goes from each line.
    let mut e = on(KeymapName::Meld, TABS);
    goto(&mut e, KeymapName::Meld, 0, 1);
    e.keys_times("shift+down", 2);
    press(&mut e, "shift+tab");
    let expected = with_rows(TABS, &[(0, "one"), (1, "\ttwo"), (2, "three")]);
    assert_eq!(e.right_text(), expected);
}

// ---- AC3: backspace in leading spaces ----

#[test]
fn ac3_backspace_inside_leading_spaces_deletes_back_to_the_previous_indent_stop() {
    for keymap in BOTH {
        // 6 columns into 8 spaces of a 4-space file: back to column 4.
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 1, 6, "backspace");
        assert_eq!(e.right_text(), with_row(S4, 1, "      two"), "{keymap:?}");
        assert_eq!(e.right_cursor(), (1, 4), "{keymap:?}");
        // After 3 spaces of a 2-space file: back to column 2.
        let mut e = on(keymap, S2);
        key_at(&mut e, keymap, 2, 3, "backspace");
        assert_eq!(e.right_text(), with_row(S2, 2, "  c"), "{keymap:?}");
        // After the last leading space: back to column 0.
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 2, 4, "backspace");
        assert_eq!(e.right_text(), with_row(S4, 2, "three"), "{keymap:?}");
        // One column into the leading spaces: just that space.
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 0, 1, "backspace");
        assert_eq!(e.right_text(), with_row(S4, 0, "   one"), "{keymap:?}");
    }
}

#[test]
fn ac3_scenario_four_leading_spaces_in_a_two_space_file_lose_two() {
    for keymap in BOTH {
        let mut e = on(keymap, S2);
        key_at(&mut e, keymap, 1, 4, "backspace");
        assert_eq!(row(&e, 1), "  b", "{keymap:?}");
        assert_eq!(e.right_cursor(), (1, 2), "{keymap:?}");
    }
}

#[test]
fn ac3_backspace_after_text_deletes_one_character() {
    for keymap in BOTH {
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 2, 6, "backspace");
        assert_eq!(e.right_text(), with_row(S4, 2, "    tree"), "{keymap:?}");
    }
}

#[test]
fn ac3_backspace_after_a_leading_tab_deletes_the_tab() {
    for keymap in BOTH {
        let mut e = on(keymap, TABS);
        key_at(&mut e, keymap, 0, 1, "backspace");
        assert_eq!(e.right_text(), with_row(TABS, 0, "one"), "{keymap:?}");
    }
}

// ---- AC4: vim's >> and << ----

#[test]
fn ac4_double_greater_than_indents_the_current_line() {
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 3, 0);
    e.typed(">>");
    assert_eq!(e.right_text(), with_row(S4, 3, "    four"));
    let mut e = on(KeymapName::Vim, TABS);
    goto(&mut e, KeymapName::Vim, 3, 1);
    e.typed(">>");
    assert_eq!(e.right_text(), with_row(TABS, 3, "\tfour"));
}

#[test]
fn ac4_double_less_than_un_indents_the_current_line() {
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 1, 9);
    e.typed("<<");
    assert_eq!(e.right_text(), with_row(S4, 1, "    two"));
    let mut e = on(KeymapName::Vim, TABS);
    goto(&mut e, KeymapName::Vim, 1, 2);
    e.typed("<<");
    assert_eq!(e.right_text(), with_row(TABS, 1, "\ttwo"));
}

#[test]
fn ac4_a_count_sends_the_command_that_many_times() {
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 3, 0);
    e.typed("3>>");
    assert_eq!(e.right_text(), with_row(S4, 3, "            four"));
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 1, 9);
    e.typed("2<<");
    assert_eq!(e.right_text(), with_row(S4, 1, "two"));
}

#[test]
fn ac4_greater_than_indents_the_lines_of_a_visual_selection() {
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 0, 2);
    e.keys("v");
    e.keys("j");
    e.typed(">");
    let expected = with_rows(S4, &[(0, "        one"), (1, "            two")]);
    assert_eq!(e.right_text(), expected);
}

#[test]
fn ac4_less_than_un_indents_the_lines_of_a_visual_selection() {
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 1, 2);
    e.keys("v");
    e.keys("j");
    e.typed("<");
    let expected = with_rows(S4, &[(1, "    two"), (2, "three")]);
    assert_eq!(e.right_text(), expected);
}

// ---- AC5: the settings decide when no style can be told ----

#[test]
fn ac5_auto_without_a_detectable_style_falls_back_to_spaces_of_the_default_width() {
    for keymap in BOTH {
        let mut e = on(keymap, PLAIN);
        key_at(&mut e, keymap, 0, 0, "tab");
        assert_eq!(e.right_text(), with_row(PLAIN, 0, "  one"), "{keymap:?}");
    }
}

#[test]
fn ac5_auto_falls_back_to_spaces_of_indent_width() {
    for keymap in BOTH {
        let mut e = Edit::with(keymap, OLD, PLAIN, options(Setting::Auto, 4)).clocked();
        key_at(&mut e, keymap, 0, 0, "tab");
        assert_eq!(e.right_text(), with_row(PLAIN, 0, "    one"), "{keymap:?}");
    }
}

#[test]
fn ac5_a_new_file_takes_the_settings() {
    for keymap in BOTH {
        let mut e = Edit::with(keymap, "", "", options(Setting::Auto, 3)).clocked();
        key_at(&mut e, keymap, 0, 0, "tab");
        assert_eq!(e.right_text(), "   ", "{keymap:?}");
        let mut e = Edit::with(keymap, "", "", options(Setting::Tabs, 3)).clocked();
        key_at(&mut e, keymap, 0, 0, "tab");
        assert_eq!(e.right_text(), "\t", "{keymap:?}");
    }
}

#[test]
fn ac5_scenario_tabs_forced_on_unindented_lines_inserts_a_tab() {
    for keymap in BOTH {
        let mut e = Edit::with(keymap, OLD, PLAIN, options(Setting::Tabs, 2)).clocked();
        key_at(&mut e, keymap, 0, 0, "tab");
        assert_eq!(e.right_text(), with_row(PLAIN, 0, "\tone"), "{keymap:?}");
    }
}

#[test]
fn ac5_tabs_forced_wins_over_a_space_indented_file() {
    for keymap in BOTH {
        let mut e = Edit::with(keymap, OLD, S4, options(Setting::Tabs, 2)).clocked();
        key_at(&mut e, keymap, 3, 0, "tab");
        assert_eq!(e.right_text(), with_row(S4, 3, "\tfour"), "{keymap:?}");
    }
}

#[test]
fn ac5_spaces_forced_wins_over_a_tab_indented_file_and_uses_indent_width() {
    for keymap in BOTH {
        let mut e = Edit::with(keymap, OLD, TABS, options(Setting::Spaces, 3)).clocked();
        key_at(&mut e, keymap, 3, 0, "tab");
        assert_eq!(e.right_text(), with_row(TABS, 3, "   four"), "{keymap:?}");
    }
}

#[test]
fn ac5_spaces_forced_on_a_space_file_keeps_the_detected_width() {
    for keymap in BOTH {
        let mut e = Edit::with(keymap, OLD, S4, options(Setting::Spaces, 2)).clocked();
        key_at(&mut e, keymap, 3, 0, "tab");
        assert_eq!(e.right_text(), with_row(S4, 3, "    four"), "{keymap:?}");
    }
}

#[test]
fn ac5_the_forced_style_also_drives_shift_tab_and_vim_shifts() {
    // Forced tabs on a file with no indentation: `>>` adds a tab, `<<` takes it away.
    let mut e = Edit::with(KeymapName::Vim, OLD, PLAIN, options(Setting::Tabs, 2)).clocked();
    goto(&mut e, KeymapName::Vim, 0, 0);
    e.typed(">>");
    assert_eq!(e.right_text(), with_row(PLAIN, 0, "\tone"));
    e.typed("<<");
    assert_eq!(e.right_text(), PLAIN);
}

// ---- AC6: detected per file when it opens ----

#[test]
fn ac6_auto_detects_the_style_of_the_file_over_the_settings() {
    // The settings say 2 spaces (the default); the files say 4 spaces and tabs.
    for keymap in BOTH {
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 3, 0, "tab");
        assert_eq!(row(&e, 3), "    four", "{keymap:?}");
        let mut e = on(keymap, TABS);
        key_at(&mut e, keymap, 3, 0, "tab");
        assert_eq!(row(&e, 3), "\tfour", "{keymap:?}");
    }
}

#[test]
fn ac6_the_style_is_detected_when_the_file_opens_not_after_each_edit() {
    // Everything is replaced by `x`, which leaves no indented line; the style stays 4 spaces.
    let mut e = on(KeymapName::Meld, S4);
    e.keys("ctrl+a");
    e.typed("x");
    assert_eq!(e.right_text(), "x");
    e.keys("home");
    e.keys("tab");
    assert_eq!(e.right_text(), "    x");
    // The same for tabs.
    let mut e = on(KeymapName::Meld, TABS);
    e.keys("ctrl+a");
    e.typed("x");
    e.keys("home");
    e.keys("tab");
    assert_eq!(e.right_text(), "\tx");
}

#[test]
fn ac6_detection_reads_the_left_text_when_the_right_has_no_indented_lines() {
    for keymap in BOTH {
        let mut e = Edit::texts(keymap, TABS, PLAIN).clocked();
        key_at(&mut e, keymap, 0, 0, "tab");
        assert_eq!(e.right_text(), with_row(PLAIN, 0, "\tone"), "{keymap:?}");
        let mut e = Edit::texts(keymap, S4, PLAIN).clocked();
        key_at(&mut e, keymap, 0, 0, "tab");
        assert_eq!(e.right_text(), with_row(PLAIN, 0, "    one"), "{keymap:?}");
    }
}

// ---- AC7: the keys do nothing in a read-only pane ----

/// Presses every key and command of AC1 to AC4 in the focused pane of `e`.
fn press_indentation_keys(e: &mut Edit, keymap: KeymapName) {
    match keymap {
        KeymapName::Meld => {
            for key in ["tab", "shift+tab", "backspace"] {
                press(e, key);
            }
            e.keys_times("down", 1);
            e.keys_times("right", 6);
            for key in ["backspace", "tab", "shift+tab"] {
                press(e, key);
            }
            e.keys("shift+down");
            for key in ["tab", "shift+tab"] {
                press(e, key);
            }
        }
        KeymapName::Vim => {
            e.typed(">>");
            e.typed("<<");
            e.typed("3>>");
            e.typed("2<<");
            e.keys("v");
            e.keys("j");
            e.typed(">");
            e.keys("esc");
            e.keys("v");
            e.keys("j");
            e.typed("<");
            e.keys("esc");
            e.keys("j");
            e.typed(">>");
        }
    }
}

#[test]
fn ac7_in_the_left_pane_the_indentation_keys_do_nothing() {
    for keymap in BOTH {
        let mut e = Edit::texts(keymap, S4, S4).clocked();
        // Control: the right pane takes the key.
        goto(&mut e, keymap, 3, 0);
        if keymap == KeymapName::Vim {
            e.typed(">>");
        } else {
            e.keys("tab");
        }
        assert_eq!(e.right_text(), with_row(S4, 3, "    four"), "{keymap:?}");
        let right = e.right_text();
        e.focus_left(keymap);
        press_indentation_keys(&mut e, keymap);
        assert_eq!(e.left_text(), S4, "{keymap:?}");
        assert_eq!(e.right_text(), right, "{keymap:?}");
    }
}

#[test]
fn ac7_under_staged_neither_pane_takes_the_indentation_keys() {
    for keymap in BOTH {
        let staged = Options {
            staged: true,
            ..Options::default()
        };
        let mut e = Edit::with(keymap, S4, S4, staged).clocked();
        press_indentation_keys(&mut e, keymap);
        e.focus_left(keymap);
        press_indentation_keys(&mut e, keymap);
        assert_eq!(e.left_text(), S4, "{keymap:?}");
        assert_eq!(e.right_text(), S4, "{keymap:?}");
        assert!(!e.unsaved(), "{keymap:?}");
    }
}

#[test]
fn ac7_a_read_only_right_pane_does_not_take_the_indentation_keys() {
    for reason in [ReadOnlyReason::NotUtf8, ReadOnlyReason::MixedLineEndings] {
        for keymap in BOTH {
            let read_only = Options {
                right_read_only: Some(reason),
                ..Options::default()
            };
            let mut e = Edit::with(keymap, S4, S4, read_only).clocked();
            press_indentation_keys(&mut e, keymap);
            assert_eq!(e.right_text(), S4, "{reason:?} {keymap:?}");
            assert!(!e.unsaved(), "{reason:?} {keymap:?}");
        }
    }
}

// ---- AC8: tab with a selection ----

#[test]
fn ac8_tab_with_a_multi_line_selection_indents_every_selected_line() {
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 0, 1);
    e.keys_times("shift+down", 2);
    e.keys("tab");
    let expected = with_rows(
        S4,
        &[
            (0, "        one"),
            (1, "            two"),
            (2, "        three"),
        ],
    );
    assert_eq!(e.right_text(), expected);
    // Tabs: one tab goes in front of each selected line, whatever the columns of the selection.
    let mut e = on(KeymapName::Meld, TABS);
    goto(&mut e, KeymapName::Meld, 1, 2);
    e.keys_times("shift+down", 2);
    e.keys("tab");
    let expected = with_rows(TABS, &[(1, "\t\t\ttwo"), (2, "\t\tthree"), (3, "\tfour")]);
    assert_eq!(e.right_text(), expected);
}

#[test]
fn ac8_tab_with_a_multi_line_selection_does_not_replace_the_selected_text() {
    let mut e = on(KeymapName::Meld, S2);
    goto(&mut e, KeymapName::Meld, 0, 1);
    e.keys("shift+down");
    e.keys("tab");
    let expected = with_rows(S2, &[(0, "    a"), (1, "      b")]);
    assert_eq!(e.right_text(), expected);
}

#[test]
fn ac8_tab_with_a_selection_inside_one_line_replaces_it_with_the_indentation() {
    // `fo` selected at the start of `four`: replaced by one level.
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 3, 0);
    e.keys_times("shift+right", 2);
    e.keys("tab");
    assert_eq!(e.right_text(), with_row(S4, 3, "    ur"));
    // `ou` selected from column 1: the indentation goes in at column 1, up to column 4.
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 3, 1);
    e.keys_times("shift+right", 2);
    e.keys("tab");
    assert_eq!(e.right_text(), with_row(S4, 3, "f   r"));
    // In a tab-indented file it is a tab character.
    let mut e = on(KeymapName::Meld, TABS);
    goto(&mut e, KeymapName::Meld, 3, 0);
    e.keys_times("shift+right", 2);
    e.keys("tab");
    assert_eq!(e.right_text(), with_row(TABS, 3, "\tur"));
    assert!(!e.right_has_selection());
}

// ---- AC9: one action is one undo step ----

#[test]
fn ac9_meld_tab_over_many_lines_is_one_undo_step() {
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 0, 1);
    e.keys_times("shift+down", 2);
    e.keys("tab");
    assert_ne!(e.right_text(), S4);
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), S4);
    e.keys("ctrl+shift+z");
    assert_ne!(e.right_text(), S4, "redo applies the whole action again");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), S4);
}

#[test]
fn ac9_meld_shift_tab_over_many_lines_is_one_undo_step() {
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 0, 1);
    e.keys_times("shift+down", 2);
    press(&mut e, "shift+tab");
    assert_ne!(e.right_text(), S4);
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), S4);
}

#[test]
fn ac9_meld_each_tab_is_its_own_undo_step() {
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 3, 0);
    e.keys("tab");
    e.keys("tab");
    assert_eq!(row(&e, 3), "        four");
    e.keys("ctrl+z");
    assert_eq!(row(&e, 3), "    four");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), S4);
}

#[test]
fn ac9_meld_a_tab_after_typing_does_not_join_the_typing_step() {
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 3, 0);
    e.typed("ab");
    e.keys("tab");
    assert_eq!(row(&e, 3), "ab  four");
    e.keys("ctrl+z");
    assert_eq!(row(&e, 3), "abfour", "only the indentation is undone");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), S4);
}

#[test]
fn ac9_vim_double_greater_than_and_less_than_are_one_undo_step_each() {
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 3, 0);
    e.typed(">>");
    assert_eq!(row(&e, 3), "    four");
    e.typed("<<");
    assert_eq!(row(&e, 3), "four");
    e.keys("u");
    assert_eq!(row(&e, 3), "    four");
    e.keys("u");
    assert_eq!(e.right_text(), S4);
}

#[test]
fn ac9_vim_a_visual_indent_over_many_lines_is_one_undo_step() {
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 0, 2);
    e.keys("v");
    e.keys_times("j", 2);
    e.typed(">");
    assert_ne!(e.right_text(), S4);
    e.keys("u");
    assert_eq!(e.right_text(), S4);
    // Un-indenting likewise.
    e.keys("esc");
    goto(&mut e, KeymapName::Vim, 0, 2);
    e.keys("v");
    e.keys_times("j", 2);
    e.typed("<");
    assert_ne!(e.right_text(), S4);
    e.keys("u");
    assert_eq!(e.right_text(), S4);
}

// ---- AC10: tab inside a line ----

#[test]
fn ac10_tab_after_leading_whitespace_inserts_spaces_up_to_the_next_multiple() {
    for keymap in BOTH {
        // `four`, column 1: 3 spaces reach column 4.
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 3, 1, "tab");
        assert_eq!(e.right_text(), with_row(S4, 3, "f   our"), "{keymap:?}");
        // After the `t` of `        two` (column 9): 3 spaces reach column 12.
        let mut e = on(keymap, S4);
        key_at(&mut e, keymap, 1, 9, "tab");
        assert_eq!(
            e.right_text(),
            with_row(S4, 1, "        t   wo"),
            "{keymap:?}"
        );
        // A 2-space file: column 5 needs 1 space to reach column 6.
        let mut e = on(keymap, S2B);
        key_at(&mut e, keymap, 1, 5, "tab");
        assert_eq!(e.right_text(), with_row(S2B, 1, "    b cd"), "{keymap:?}");
    }
}

#[test]
fn ac10_tab_after_leading_whitespace_inserts_a_tab_character_in_a_tab_file() {
    for keymap in BOTH {
        let mut e = on(keymap, TABS);
        key_at(&mut e, keymap, 3, 2, "tab");
        assert_eq!(e.right_text(), with_row(TABS, 3, "fo\tur"), "{keymap:?}");
        let mut e = on(keymap, TABS);
        key_at(&mut e, keymap, 1, 3, "tab");
        assert_eq!(e.right_text(), with_row(TABS, 1, "\t\tt\two"), "{keymap:?}");
    }
}

// ---- Review follow-ups: edges of AC1, AC2, AC4, AC8 and AC9 ----

/// A 4-space file whose last row has a tab inside it (`x`, tab, `y`).
const S4_TAB: &str = "    one\n        two\n    three\nx\ty";
/// A 4-space file with an empty row between two indented ones.
const S4_BLANK: &str = "one\n    two\n\n    three\n        four";
/// [`S4_BLANK`] with rows 1 to 3 indented once.
const S4_BLANK_INDENTED: &str = "one\n        two\n\n        three\n        four";

#[test]
fn ac10_tab_after_a_tab_inside_a_line_counts_screen_columns() {
    // `y` stands at character column 2 but at screen column 4 (tab_width 4): a whole level of
    // 4 spaces reaches column 8.
    for keymap in BOTH {
        let mut e = on(keymap, S4_TAB);
        key_at(&mut e, keymap, 3, 2, "tab");
        assert_eq!(row(&e, 3), "x\t    y", "{keymap:?}");
    }
}

#[test]
fn ac2_shift_tab_on_a_line_indented_less_than_one_level_removes_what_there_is() {
    // `   c` has 3 spaces in a 2-space file: the first press removes 2, the second the last one.
    for keymap in BOTH {
        let mut e = on(keymap, S2);
        key_at(&mut e, keymap, 2, 3, "shift+tab");
        assert_eq!(row(&e, 2), " c", "{keymap:?}");
        press(&mut e, "shift+tab");
        assert_eq!(row(&e, 2), "c", "{keymap:?}");
    }
}

#[test]
fn ac4_double_less_than_on_a_line_indented_less_than_one_level_removes_what_there_is() {
    let mut e = on(KeymapName::Vim, S2);
    goto(&mut e, KeymapName::Vim, 2, 3);
    e.typed("<<");
    assert_eq!(row(&e, 2), " c");
    e.typed("<<");
    assert_eq!(row(&e, 2), "c");
}

#[test]
fn ac2_shift_tab_over_a_selection_with_an_unindented_line_un_indents_the_others() {
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 2, 1);
    e.keys("shift+down");
    press(&mut e, "shift+tab");
    assert_eq!(e.right_text(), with_rows(S4, &[(2, "three")]));
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), S4);
}

#[test]
fn ac8_a_selection_ending_at_the_start_of_a_line_leaves_that_line_alone() {
    // From (0, 1) to (2, 0): row 2 holds no selected character.
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 0, 1);
    e.keys_times("shift+down", 2);
    e.keys("shift+home");
    e.keys("tab");
    let expected = with_rows(S4, &[(0, "        one"), (1, "            two")]);
    assert_eq!(e.right_text(), expected);
}

#[test]
fn ac2_a_selection_ending_at_the_start_of_a_line_leaves_that_line_alone() {
    let mut e = on(KeymapName::Meld, S4);
    goto(&mut e, KeymapName::Meld, 0, 1);
    e.keys_times("shift+down", 2);
    e.keys("shift+home");
    press(&mut e, "shift+tab");
    let expected = with_rows(S4, &[(0, "one"), (1, "    two")]);
    assert_eq!(e.right_text(), expected);
}

#[test]
fn ac8_indenting_selected_lines_leaves_empty_lines_empty() {
    let mut e = on(KeymapName::Meld, S4_BLANK);
    goto(&mut e, KeymapName::Meld, 1, 1);
    e.keys_times("shift+down", 2);
    e.keys("shift+end");
    e.keys("tab");
    assert_eq!(e.right_text(), S4_BLANK_INDENTED);
}

#[test]
fn ac4_indenting_visual_lines_leaves_empty_lines_empty() {
    let mut e = on(KeymapName::Vim, S4_BLANK);
    goto(&mut e, KeymapName::Vim, 1, 1);
    e.keys("V");
    e.keys_times("j", 2);
    e.typed(">");
    assert_eq!(e.right_text(), S4_BLANK_INDENTED);
    // `>>` on the empty line itself adds nothing either.
    goto(&mut e, KeymapName::Vim, 2, 0);
    e.typed(">>");
    assert_eq!(e.right_text(), S4_BLANK_INDENTED);
}

#[test]
fn ac4_a_selection_made_upwards_shifts_the_same_lines() {
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 2, 2);
    e.keys("v");
    e.keys("k");
    e.typed(">");
    let expected = with_rows(S4, &[(1, "            two"), (2, "        three")]);
    assert_eq!(e.right_text(), expected);
    goto(&mut e, KeymapName::Vim, 2, 2);
    e.keys("v");
    e.keys("k");
    e.typed("<");
    assert_eq!(e.right_text(), S4);
}

#[test]
fn ac4_greater_than_and_less_than_shift_a_linewise_visual_selection() {
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 0, 2);
    e.keys("V");
    e.keys("j");
    e.typed(">");
    let expected = with_rows(S4, &[(0, "        one"), (1, "            two")]);
    assert_eq!(e.right_text(), expected);
    assert_eq!(e.right_mode(), EditorMode::Normal);
    e.keys("V");
    e.keys("j");
    e.typed("<");
    assert_eq!(e.right_text(), S4);
}

#[test]
fn ac4_after_a_visual_shift_the_cursor_is_on_the_first_selected_line() {
    // As in vim: the first non-blank character of the first selected line.
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 0, 2);
    e.keys("v");
    e.keys_times("j", 2);
    e.typed(">");
    assert_eq!(e.right_cursor(), (0, 8));
    goto(&mut e, KeymapName::Vim, 0, 2);
    e.keys("v");
    e.keys_times("j", 2);
    e.typed("<");
    assert_eq!(e.right_cursor(), (0, 4));
}

#[test]
fn ac9_vim_insert_mode_tab_and_shift_tab_are_undone_with_the_insert() {
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 3, 0);
    e.keys("i");
    press(&mut e, "tab");
    e.keys("esc");
    assert_eq!(row(&e, 3), "    four");
    e.keys("u");
    assert_eq!(e.right_text(), S4);
    let mut e = on(KeymapName::Vim, S4);
    goto(&mut e, KeymapName::Vim, 1, 2);
    e.keys("i");
    press(&mut e, "shift+tab");
    e.keys("esc");
    assert_eq!(row(&e, 1), "    two");
    e.keys("u");
    assert_eq!(e.right_text(), S4);
}
