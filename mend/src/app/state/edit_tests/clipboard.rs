//! S054 tests: the clipboard shared by both panes, copy to the register, the system clipboard and
//! OSC 52, paste inside mend and terminal paste, read-only panes, undo steps of a paste and the
//! line breaks of a terminal paste (AC1 to AC13; D017, D033, D049, D054, D056, D063). Saving a
//! terminal paste with the file's own line ending (AC13) is tested with S051's real files, in
//! `save_tests`.
//!
//! Where the design is silent the owner's notes for S054 settle the behaviour, and tests pin it:
//! a meld copy keeps the selection, a meld paste replaces it, a terminal paste in vim visual mode
//! leaves visual mode and inserts at the cursor, a terminal paste is ignored while a prompt, the
//! command line or go-to-line is open, an empty paste does nothing and a paste ends the meld
//! typing run.
//!
//! The harness is S047's ([`Edit`]) with a clipboard installed through `set_clipboard`: the
//! system clipboard and the terminal are the fakes of `crate::app::clipboard::tests`, so a test
//! reads what was copied, what the terminal was sent and what the system clipboard was given.
//!
//! The standard texts are S047's: the left pane starts with `old first` and the right pane with
//! `hello world`, both cursors at row 0, column 0. Selecting three characters in the left pane
//! gives `old` (meld: `shift+right` three times); in the vim keymap `v l y` yanks `ol`, because
//! edtui's visual selection includes the character under the cursor. The expected base64 texts
//! come from the system's `base64` tool: `printf 'old' | base64` is `b2xk`, `ol` is `b2w=`.

use std::ops::{Deref, DerefMut};

use super::*;
use crate::app::clipboard::Clipboard;
use crate::app::clipboard::tests::{FakeSystem, FakeTerminal, sequence};
use mend_core::config::ClipboardMode;

/// `old` and `ol` encoded for OSC 52.
const OLD_B64: &str = "b2xk";
const OL_B64: &str = "b2w=";
/// [`LEFT`] encoded for OSC 52: `printf 'old first\nsecond line here\nthird' | base64`.
const LEFT_B64: &str = "b2xkIGZpcnN0CnNlY29uZCBsaW5lIGhlcmUKdGhpcmQ=";
/// The right text after `old` is pasted at its start.
const RIGHT_WITH_OLD: &str = "oldhello world\nsecond line here\nthird";
/// The right text after vim's `p` pastes `ol` after the first character.
const RIGHT_WITH_OL: &str = "holello world\nsecond line here\nthird";

/// An [`Edit`] with the fake clipboard installed.
struct Rig {
    e: Edit,
    keymap: KeymapName,
    system: FakeSystem,
    terminal: FakeTerminal,
    clipboard: Clipboard,
}

impl Deref for Rig {
    type Target = Edit;
    fn deref(&self) -> &Edit {
        &self.e
    }
}

impl DerefMut for Rig {
    fn deref_mut(&mut self) -> &mut Edit {
        &mut self.e
    }
}

impl Rig {
    fn new(keymap: KeymapName, available: bool) -> Rig {
        Rig::with(keymap, LEFT, RIGHT, Options::default(), available)
    }

    fn with(keymap: KeymapName, left: &str, right: &str, options: Options, available: bool) -> Rig {
        let mut e = Edit::with(keymap, left, right, options).clocked();
        let system = FakeSystem::new(available);
        let terminal = FakeTerminal::default();
        let clipboard = Clipboard::new(Box::new(system.clone()), Box::new(terminal.clone()));
        e.app.set_clipboard(clipboard.clone());
        Rig {
            e,
            keymap,
            system,
            terminal,
            clipboard,
        }
    }

    /// The bytes written to the terminal so far.
    fn sent(&self) -> Vec<u8> {
        self.terminal.0.borrow().clone()
    }

    /// How many texts the system clipboard was given.
    fn system_sets(&self) -> usize {
        self.system.0.borrow().sets.len()
    }

    fn system_text(&self) -> String {
        self.system.0.borrow().text.clone()
    }

    /// Focuses the left pane, with its cursor at the start.
    fn go_left(&mut self) {
        let keymap = self.keymap;
        self.focus_left(keymap);
        assert_eq!(self.left_cursor(), (0, 0));
    }

    /// Focuses the right pane from the left one.
    fn go_right(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+o"),
            KeymapName::Vim => self.keys("ctrl+w w"),
        }
        assert_eq!(self.app.focus(), Focus::RightPane);
    }

    /// Copies the first characters of the left pane with the keymap's own keys: `old` in the
    /// meld keymap, `ol` in vim.
    fn copy_in_left(&mut self) {
        self.go_left();
        self.copy_here();
    }

    /// Copies the first characters of the focused pane: three characters selected and `ctrl+c`
    /// in the meld keymap, `v l y` in vim.
    fn copy_here(&mut self) {
        match self.keymap {
            KeymapName::Meld => {
                self.keys_times("shift+right", 3);
                self.keys("ctrl+c");
            }
            KeymapName::Vim => self.keys("v l y"),
        }
    }

    /// Pastes inside mend in the focused pane: `ctrl+v` in the meld keymap, `p` in vim.
    fn paste_key(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+v"),
            KeymapName::Vim => self.keys("p"),
        }
    }

    /// The register and what has been written to the terminal.
    fn copied(&self) -> (String, Vec<u8>) {
        (self.clipboard.register(), self.sent())
    }
}

/// What copying the first characters of the left pane stores, per keymap.
fn copied_text(keymap: KeymapName) -> &'static str {
    match keymap {
        KeymapName::Meld => "old",
        KeymapName::Vim => "ol",
    }
}

fn copied_b64(keymap: KeymapName) -> &'static str {
    match keymap {
        KeymapName::Meld => OLD_B64,
        KeymapName::Vim => OL_B64,
    }
}

fn pasted_right(keymap: KeymapName) -> &'static str {
    match keymap {
        KeymapName::Meld => RIGHT_WITH_OLD,
        KeymapName::Vim => RIGHT_WITH_OL,
    }
}

// ---- AC1: one clipboard for both panes ----

#[test]
fn ac1_text_copied_in_the_left_pane_can_be_pasted_into_the_right_pane() {
    for keymap in BOTH {
        for available in [false, true] {
            let mut r = Rig::new(keymap, available);
            r.copy_in_left();
            r.go_right();
            r.paste_key();
            assert_eq!(
                r.right_text(),
                pasted_right(keymap),
                "{keymap:?} system {available}"
            );
            assert_eq!(r.left_text(), LEFT, "{keymap:?} system {available}");
        }
    }
}

#[test]
fn ac1_a_file_opened_after_the_clipboard_was_installed_shares_it_too() {
    let mut r = Rig::new(KeymapName::Meld, false);
    r.keys("alt+shift+down");
    assert_eq!(r.app.open_path(), Some(PathBuf::from("b.rs")));
    r.copy_in_left();
    r.go_right();
    r.paste_key();
    assert_eq!(r.right_text(), RIGHT_WITH_OLD);
}

// ---- AC2: copy stores the text in the register ----

#[test]
fn ac2_copy_stores_the_text_in_the_register_in_every_case() {
    for keymap in BOTH {
        for available in [false, true] {
            let mut r = Rig::new(keymap, available);
            r.copy_in_left();
            assert_eq!(
                r.clipboard.register(),
                copied_text(keymap),
                "{keymap:?} system {available}"
            );
        }
    }
}

#[test]
fn ac2_a_selection_of_200_kb_is_in_the_register() {
    let left = vec!["a".repeat(99); 2000].join("\n");
    assert!(left.len() > 199_000);
    let mut r = Rig::with(KeymapName::Meld, &left, RIGHT, Options::default(), true);
    r.go_left();
    r.keys("ctrl+a");
    r.keys("ctrl+c");
    assert_eq!(r.clipboard.register(), left);
}

// ---- AC3: the system clipboard ----

#[test]
fn ac3_copy_also_sends_the_text_to_the_system_clipboard() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, true);
        r.copy_in_left();
        assert_eq!(r.system_text(), copied_text(keymap), "{keymap:?}");
        assert_eq!(r.system_sets(), 1, "{keymap:?}");
    }
}

#[test]
fn ac3_copy_without_a_system_clipboard_does_not_fail() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, false);
        r.copy_in_left();
        assert_eq!(r.system_sets(), 0, "{keymap:?}");
        assert_eq!(r.clipboard.register(), copied_text(keymap), "{keymap:?}");
        assert_eq!(r.sent(), sequence(copied_b64(keymap)), "{keymap:?}");
    }
}

// ---- AC4: OSC 52 up to 100 KB ----

#[test]
fn ac4_scenario_ctrl_c_fills_the_register_the_system_clipboard_and_the_terminal() {
    let mut r = Rig::new(KeymapName::Meld, true);
    r.copy_in_left();
    assert_eq!(r.clipboard.register(), "old");
    assert_eq!(r.system_text(), "old");
    assert_eq!(r.sent(), sequence(OLD_B64));
}

#[test]
fn ac4_vim_yank_writes_the_osc_52_sequence_too() {
    let mut r = Rig::new(KeymapName::Vim, true);
    r.copy_in_left();
    assert_eq!(r.sent(), sequence(OL_B64));
}

#[test]
fn ac4_scenario_a_200_kb_selection_is_not_written_to_the_terminal() {
    let left = vec!["a".repeat(99); 2000].join("\n");
    let mut r = Rig::with(KeymapName::Meld, &left, RIGHT, Options::default(), true);
    r.go_left();
    r.keys("ctrl+a");
    r.keys("ctrl+c");
    assert!(r.sent().is_empty());
    assert_eq!(r.clipboard.register(), left);
    assert_eq!(r.system_text(), left);
}

// ---- AC5: the sequence carries the text in base64 ----

#[test]
fn ac5_a_multi_line_copy_is_sent_as_base64() {
    let mut r = Rig::new(KeymapName::Meld, true);
    r.go_left();
    r.keys("ctrl+a");
    r.keys("ctrl+c");
    assert_eq!(r.clipboard.register(), LEFT);
    assert_eq!(r.sent(), sequence(LEFT_B64));
}

#[test]
fn ac5_a_non_ascii_copy_is_sent_as_base64_of_its_utf8() {
    // printf 'h\xc3\xa9llo \xe2\x9c\x93' | base64
    let mut r = Rig::with(
        KeymapName::Meld,
        "h\u{e9}llo \u{2713}",
        RIGHT,
        Options::default(),
        true,
    );
    r.go_left();
    r.keys("ctrl+a");
    r.keys("ctrl+c");
    assert_eq!(r.clipboard.register(), "h\u{e9}llo \u{2713}");
    assert_eq!(r.sent(), sequence("aMOpbGxvIOKckw=="));
}

// ---- AC6: paste inside mend ----

#[test]
fn ac6_paste_inserts_the_text_of_the_system_clipboard_when_there_is_one() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, true);
        r.copy_in_left();
        r.system.0.borrow_mut().text = "external".to_string();
        r.go_right();
        r.paste_key();
        let expected = match keymap {
            KeymapName::Meld => "externalhello world\nsecond line here\nthird",
            KeymapName::Vim => "hexternalello world\nsecond line here\nthird",
        };
        assert_eq!(r.right_text(), expected, "{keymap:?}");
    }
}

#[test]
fn ac6_scenario_without_a_system_clipboard_paste_inserts_the_register() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, false);
        r.copy_in_left();
        r.go_right();
        r.paste_key();
        assert_eq!(r.right_text(), pasted_right(keymap), "{keymap:?}");
    }
}

#[test]
fn ac6_paste_writes_nothing_to_the_terminal() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, false);
        r.copy_in_left();
        let before = r.sent();
        r.go_right();
        r.paste_key();
        assert_eq!(r.sent(), before, "{keymap:?}");
    }
}

#[test]
fn ac6_a_meld_paste_replaces_the_selection() {
    let mut r = Rig::new(KeymapName::Meld, true);
    r.system.0.borrow_mut().text = "X".to_string();
    r.keys_times("shift+right", 3);
    r.keys("ctrl+v");
    assert_eq!(r.right_text(), "Xlo world\nsecond line here\nthird");
    assert!(!r.right_has_selection());
}

#[test]
fn ac6_a_meld_copy_keeps_the_selection() {
    let mut r = Rig::new(KeymapName::Meld, true);
    r.copy_in_left();
    assert!(r.left_has_selection());
    r.go_right();
    r.copy_here();
    assert_eq!(r.clipboard.register(), "hel");
    assert!(r.right_has_selection());
    assert_eq!(r.right_text(), RIGHT);
}

#[test]
fn ac6_an_empty_paste_does_nothing() {
    for keymap in BOTH {
        // Nothing copied and no system clipboard: the clipboard's text is empty.
        let mut r = Rig::new(keymap, false);
        if keymap == KeymapName::Meld {
            r.keys_times("shift+right", 3);
        }
        r.paste_key();
        assert_eq!(r.right_text(), RIGHT, "{keymap:?}");
        assert!(!r.unsaved(), "{keymap:?}");
        if keymap == KeymapName::Meld {
            assert!(r.right_has_selection(), "the selection stays");
        }
    }
}

// ---- AC7: terminal paste ----

#[test]
fn ac7_an_empty_terminal_paste_does_nothing() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, true);
        match keymap {
            KeymapName::Meld => r.keys_times("shift+right", 3),
            KeymapName::Vim => r.keys("v l"),
        }
        r.paste("");
        assert_eq!(r.right_text(), RIGHT, "{keymap:?}");
        assert!(!r.unsaved(), "{keymap:?}");
        assert!(r.right_has_selection(), "{keymap:?}: the selection stays");
        if keymap == KeymapName::Vim {
            assert_eq!(r.right_mode(), EditorMode::Visual);
        }
    }
}

#[test]
fn ac7_a_meld_terminal_paste_replaces_the_selection() {
    let mut r = Rig::new(KeymapName::Meld, true);
    r.keys_times("shift+right", 3);
    r.paste("X");
    assert_eq!(r.right_text(), "Xlo world\nsecond line here\nthird");
    assert!(!r.right_has_selection());
}

#[test]
fn ac7_a_terminal_paste_in_vim_visual_mode_leaves_it_and_inserts_at_the_cursor() {
    let mut r = Rig::new(KeymapName::Vim, true);
    r.keys("v l");
    assert_eq!(r.right_mode(), EditorMode::Visual);
    r.paste("X");
    assert_eq!(r.right_text(), "hXello world\nsecond line here\nthird");
    assert_ne!(r.right_mode(), EditorMode::Visual);
    assert!(!r.right_has_selection());
}

#[test]
fn ac7_a_terminal_paste_is_ignored_while_the_quit_prompt_is_open() {
    let mut r = Rig::new(KeymapName::Meld, true);
    r.typed("x");
    r.keys("ctrl+q");
    assert_eq!(r.app.exit_code(), None);
    r.paste("P");
    assert_eq!(r.right_text(), "xhello world\nsecond line here\nthird");
}

#[test]
fn ac7_a_terminal_paste_is_ignored_while_go_to_line_is_open() {
    let mut r = Rig::new(KeymapName::Meld, true);
    r.keys("ctrl+l");
    r.paste("P");
    assert_eq!(r.right_text(), RIGHT);
    assert!(!r.unsaved());
}

#[test]
fn ac7_a_terminal_paste_is_ignored_while_the_command_line_is_open() {
    let mut r = Rig::new(KeymapName::Vim, true);
    r.typed(":");
    r.paste("P");
    assert_eq!(r.right_text(), RIGHT);
    assert!(!r.unsaved());
}

#[test]
fn ac7_a_terminal_paste_is_inserted_into_the_editable_focused_pane() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, true);
        if keymap == KeymapName::Vim {
            r.keys("i");
        }
        r.paste("pasted\ntext ");
        assert_eq!(
            r.right_text(),
            "pasted\ntext hello world\nsecond line here\nthird",
            "{keymap:?}"
        );
        assert_eq!(r.left_text(), LEFT, "{keymap:?}");
    }
}

#[test]
fn ac7_a_terminal_paste_does_not_change_the_clipboard() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, true);
        r.copy_in_left();
        r.go_right();
        if keymap == KeymapName::Vim {
            r.keys("i");
        }
        let before = (r.copied(), r.system_text(), r.system_sets());
        r.paste("pasted\ntext");
        assert_eq!(
            (r.copied(), r.system_text(), r.system_sets()),
            before,
            "{keymap:?}"
        );
        assert!(r.right_text().starts_with("pasted\ntext"), "{keymap:?}");
    }
}

#[test]
fn ac7_scenario_a_terminal_paste_while_the_left_pane_is_focused_changes_nothing() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, true);
        r.go_left();
        r.paste("pasted\ntext");
        assert_eq!(r.left_text(), LEFT, "{keymap:?}");
        assert_eq!(r.right_text(), RIGHT, "{keymap:?}");
        assert!(r.sent().is_empty(), "{keymap:?}");
        assert_eq!(r.system_sets(), 0, "{keymap:?}");
        assert_eq!(r.clipboard.register(), "", "{keymap:?}");
        assert!(!r.unsaved(), "{keymap:?}");
    }
}

#[test]
fn ac7_a_read_only_right_pane_ignores_a_terminal_paste() {
    for reason in [ReadOnlyReason::NotUtf8, ReadOnlyReason::MixedLineEndings] {
        for keymap in BOTH {
            let options = Options {
                right_read_only: Some(reason),
                ..Options::default()
            };
            let mut r = Rig::with(keymap, LEFT, RIGHT, options, true);
            if keymap == KeymapName::Vim {
                r.keys("i");
            }
            r.paste("pasted");
            assert_eq!(r.right_text(), RIGHT, "{reason:?} {keymap:?}");
            assert!(!r.unsaved(), "{reason:?} {keymap:?}");
        }
    }
}

#[test]
fn ac7_under_staged_a_terminal_paste_changes_nothing() {
    for keymap in BOTH {
        let options = Options {
            staged: true,
            ..Options::default()
        };
        let mut r = Rig::with(keymap, LEFT, RIGHT, options, true);
        r.paste("pasted");
        assert_eq!(r.right_text(), RIGHT, "{keymap:?}");
        assert_eq!(r.left_text(), LEFT, "{keymap:?}");
    }
}

// ---- AC8: copying in a read-only pane; cut and paste do nothing ----

#[test]
fn ac8_the_left_pane_copies() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, true);
        r.copy_in_left();
        assert_eq!(r.clipboard.register(), copied_text(keymap), "{keymap:?}");
        assert_eq!(r.sent(), sequence(copied_b64(keymap)), "{keymap:?}");
        assert_eq!(r.left_text(), LEFT, "{keymap:?}");
    }
}

#[test]
fn ac8_cut_and_paste_in_the_left_pane_do_nothing() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, true);
        r.go_left();
        // Something to paste, and a selection to cut.
        r.system.0.borrow_mut().text = "external".to_string();
        match keymap {
            KeymapName::Meld => {
                r.keys_times("shift+right", 3);
                r.keys("ctrl+x");
                r.keys("ctrl+v");
            }
            KeymapName::Vim => {
                r.keys("v l d");
                r.keys("esc");
                r.keys("p");
                r.keys("P");
                r.keys("x");
            }
        }
        assert_eq!(r.left_text(), LEFT, "{keymap:?}");
        assert_eq!(r.clipboard.register(), "", "{keymap:?}");
        assert!(r.sent().is_empty(), "{keymap:?}");
        assert_eq!(r.system_sets(), 0, "{keymap:?}");
        assert_eq!(r.right_text(), RIGHT, "{keymap:?}");
    }
}

#[test]
fn ac8_a_read_only_right_pane_copies_but_does_not_cut_or_paste() {
    for keymap in BOTH {
        let options = Options {
            right_read_only: Some(ReadOnlyReason::NotUtf8),
            ..Options::default()
        };
        let mut r = Rig::with(keymap, LEFT, RIGHT, options, true);
        r.copy_here();
        // The right text starts with `hello world`: three characters are `hel`, `he` in vim.
        let expected = match keymap {
            KeymapName::Meld => "hel",
            KeymapName::Vim => "he",
        };
        assert_eq!(r.clipboard.register(), expected, "{keymap:?}");
        assert_eq!(r.system_text(), expected, "{keymap:?}");
        match keymap {
            KeymapName::Meld => {
                r.keys("ctrl+x");
                r.keys("ctrl+v");
            }
            KeymapName::Vim => {
                r.keys("v l d");
                r.keys("esc");
                r.keys("p");
            }
        }
        assert_eq!(r.right_text(), RIGHT, "{keymap:?}");
        assert!(!r.unsaved(), "{keymap:?}");
        assert_eq!(r.clipboard.register(), expected, "{keymap:?}");
    }
}

#[test]
fn ac8_under_staged_both_panes_copy_and_neither_pastes() {
    for keymap in BOTH {
        let options = Options {
            staged: true,
            ..Options::default()
        };
        let mut r = Rig::with(keymap, LEFT, RIGHT, options, true);
        r.copy_in_left();
        assert_eq!(r.clipboard.register(), copied_text(keymap), "{keymap:?}");
        r.go_right();
        r.paste_key();
        assert_eq!(r.right_text(), RIGHT, "{keymap:?}");
        assert_eq!(r.left_text(), LEFT, "{keymap:?}");
    }
}

// ---- AC9: mend handles paste events itself ----

#[test]
fn ac9_a_paste_event_does_not_reach_edtui_which_would_overwrite_its_clipboard() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, true);
        r.copy_in_left();
        r.go_right();
        if keymap == KeymapName::Vim {
            r.keys("i");
        }
        let sets = r.system_sets();
        let sent = r.sent();
        r.paste("a pasted text");
        assert_eq!(r.clipboard.register(), copied_text(keymap), "{keymap:?}");
        assert_eq!(r.system_text(), copied_text(keymap), "{keymap:?}");
        assert_eq!(r.system_sets(), sets, "{keymap:?}");
        assert_eq!(r.sent(), sent, "{keymap:?}");
        // The text went in exactly once.
        assert_eq!(
            r.right_text(),
            "a pasted texthello world\nsecond line here\nthird",
            "{keymap:?}"
        );
    }
}

// ---- AC12: a paste is one undo step ----

/// Several lines, and a long one: every line is `line N`.
fn many_lines(count: usize) -> String {
    (0..count)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn ac12_a_pasted_text_of_any_length_is_undone_in_one_step_in_the_meld_keymap() {
    for text in ["x", "one\ntwo\nthree", many_lines(300).as_str()] {
        let mut r = Rig::new(KeymapName::Meld, true);
        r.typed("ab");
        r.system.0.borrow_mut().text = text.to_string();
        r.keys("ctrl+v");
        assert!(r.right_text().starts_with(&format!("ab{text}")));
        r.keys("ctrl+z");
        assert_eq!(r.right_text(), "abhello world\nsecond line here\nthird");
    }
}

#[test]
fn ac12_a_terminal_paste_is_one_undo_step_in_the_meld_keymap() {
    for text in ["x", "one\ntwo\nthree", many_lines(300).as_str()] {
        let mut r = Rig::new(KeymapName::Meld, true);
        r.typed("ab");
        r.paste(text);
        assert!(r.right_text().starts_with(&format!("ab{text}")));
        r.keys("ctrl+z");
        assert_eq!(r.right_text(), "abhello world\nsecond line here\nthird");
    }
}

#[test]
fn ac12_a_paste_ends_the_meld_typing_run() {
    for terminal in [false, true] {
        let mut r = Rig::new(KeymapName::Meld, true);
        r.typed("ab");
        if terminal {
            r.paste("X");
        } else {
            r.system.0.borrow_mut().text = "X".to_string();
            r.keys("ctrl+v");
        }
        r.typed("cd");
        r.keys("ctrl+z");
        assert_eq!(
            r.right_text(),
            "abXhello world\nsecond line here\nthird",
            "terminal {terminal}"
        );
        r.keys("ctrl+z");
        assert_eq!(
            r.right_text(),
            "abhello world\nsecond line here\nthird",
            "terminal {terminal}"
        );
    }
}

#[test]
fn ac12_vim_p_is_one_undo_step_for_a_text_of_any_length() {
    for text in ["x", "one\ntwo\nthree", many_lines(300).as_str()] {
        let mut r = Rig::new(KeymapName::Vim, true);
        r.system.0.borrow_mut().text = text.to_string();
        r.keys("p");
        assert_ne!(r.right_text(), RIGHT, "{text:?}");
        r.keys("u");
        assert_eq!(r.right_text(), RIGHT, "{text:?}");
    }
}

#[test]
fn ac12_a_terminal_paste_in_vim_insert_mode_is_undone_in_one_step() {
    for text in ["x", "one\ntwo\nthree", many_lines(300).as_str()] {
        let mut r = Rig::new(KeymapName::Vim, true);
        r.keys("i");
        r.paste(text);
        assert!(r.right_text().starts_with(text), "{text:?}");
        r.keys("esc");
        r.keys("u");
        assert_eq!(r.right_text(), RIGHT, "{text:?}");
    }
}

// ---- AC13: the line breaks of a terminal paste ----

#[test]
fn ac13_a_terminal_paste_turns_crlf_and_lone_cr_into_line_breaks() {
    let cases = [
        ("a\r\nb\r\nc", "a\nb\nc"),
        ("a\rb\rc", "a\nb\nc"),
        ("a\r\nb\rc", "a\nb\nc"),
        // A lone `\r` before a `\r\n` is a line break of its own.
        ("a\r\r\nb", "a\n\nb"),
        ("a\n\rb\r", "a\n\nb\n"),
    ];
    for keymap in BOTH {
        for (pasted, inserted) in cases {
            let mut r = Rig::new(keymap, true);
            if keymap == KeymapName::Vim {
                r.keys("i");
            }
            r.paste(pasted);
            let text = r.right_text();
            assert_eq!(text, format!("{inserted}{RIGHT}"), "{keymap:?} {pasted:?}");
            assert!(!text.contains('\r'), "{keymap:?} {pasted:?}");
        }
    }
}

#[test]
fn ac13_a_terminal_paste_with_cr_line_breaks_is_one_undo_step() {
    for keymap in BOTH {
        let mut r = Rig::new(keymap, true);
        if keymap == KeymapName::Vim {
            r.keys("i");
        }
        r.paste("a\r\nb\rc");
        assert_eq!(r.right_text(), format!("a\nb\nc{RIGHT}"), "{keymap:?}");
        match keymap {
            KeymapName::Meld => r.keys("ctrl+z"),
            KeymapName::Vim => r.keys("esc u"),
        }
        assert_eq!(r.right_text(), RIGHT, "{keymap:?}");
    }
}

// ---- S070: `clipboard = "terminal"` (D073) ----

/// A rig whose clipboard is in `Terminal` mode, with a system clipboard holding `x` that must
/// stay untouched (the factory is never to be called).
fn terminal_rig(keymap: KeymapName) -> (Rig, std::rc::Rc<std::cell::RefCell<u32>>) {
    let mut e = Edit::with(keymap, LEFT, RIGHT, Options::default()).clocked();
    let system = FakeSystem::new(true);
    system.0.borrow_mut().text = "x".to_string();
    let terminal = FakeTerminal::default();
    let opened = std::rc::Rc::new(std::cell::RefCell::new(0));
    let (made, counter) = (system.clone(), opened.clone());
    let clipboard = Clipboard::for_mode(
        ClipboardMode::Terminal,
        move || {
            *counter.borrow_mut() += 1;
            Box::new(made)
        },
        Box::new(terminal.clone()),
    );
    e.app.set_clipboard(clipboard.clone());
    let rig = Rig {
        e,
        keymap,
        system,
        terminal,
        clipboard,
    };
    (rig, opened)
}

#[test]
fn ac4_scenario_copy_then_paste_leaves_the_system_clipboard_alone() {
    for keymap in BOTH {
        let (mut r, opened) = terminal_rig(keymap);
        r.copy_in_left();
        assert_eq!(r.copied().0, copied_text(keymap), "{keymap:?}");
        assert_eq!(r.sent(), sequence(copied_b64(keymap)), "{keymap:?}");
        r.go_right();
        r.paste_key();
        assert_eq!(r.right_text(), pasted_right(keymap), "{keymap:?}");
        assert_eq!(r.system_text(), "x", "{keymap:?}");
        assert_eq!(r.system_sets(), 0, "{keymap:?}");
        assert_eq!(*opened.borrow(), 0, "{keymap:?}");
    }
}

#[test]
fn ac5_a_terminal_paste_is_inserted_as_with_auto() {
    for keymap in BOTH {
        let (mut r, _opened) = terminal_rig(keymap);
        if keymap == KeymapName::Vim {
            r.keys("i");
        }
        r.paste("pasted\ntext ");
        assert_eq!(
            r.right_text(),
            "pasted\ntext hello world\nsecond line here\nthird",
            "{keymap:?}"
        );
        assert_eq!(r.system_sets(), 0, "{keymap:?}");
    }
}
