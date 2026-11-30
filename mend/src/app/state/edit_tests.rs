//! S047 tests: editing the right pane, key forwarding, read-only panes, the meld keymap's
//! selection and word-wise undo, vim counts, the unsaved mark and re-diffing while typing (AC1 to
//! AC15; D006, D015, D017, D033, D043, D046, D052, D054, D055, D056, D063).
//!
//! The application is driven with key and paste events; the buffers, cursors and selections are
//! read back. There is no terminal, no real clock and no sleeping: time comes from [`TestClock`].
//!
//! The standard texts have one changed first line, so the right cursor starts at row 0, column 0
//! (D061), with no trailing newline so that the last row is `third`:
//!
//! | row | left               | right               |
//! |-----|--------------------|---------------------|
//! | 0   | `old first`        | `hello world`       |
//! | 1   | `second line here` | `second line here`  |
//! | 2   | `third`            | `third`             |
//!
//! Columns of `hello world`: `hello` is 0..5, the space is 5, `world` is 6..11, the end is 11.
//!
//! Where the design leaves a choice open the test accepts both readings and says so: whether a
//! word movement forward stops at the end of the word (column 5) or at the start of the next
//! (column 6).

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use crossterm::event::{Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers};
use edtui::EditorMode;
use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile};
use mend_core::keymap::{Focus, KeyCode, KeyEvent, KeySequence};
use mend_core::review::{ReadOnlyReason, ReviewModel};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{App, Clock, Look, Setup, SideNames};
use crate::app::CursorShape;
use crate::app::loader::{Loaded, Loader};
use crate::ui::screen::Placement;

mod clipboard;
mod indent;

const WIDTH: u16 = 120;
const HEIGHT: u16 = 14;

const LEFT: &str = "old first\nsecond line here\nthird";
const RIGHT: &str = "hello world\nsecond line here\nthird";

/// A loader that answers every start at once.
struct Instant {
    loaded: Rc<RefCell<Vec<Loaded>>>,
    left: String,
    right: String,
    right_read_only: Option<ReadOnlyReason>,
}

impl Loader for Instant {
    fn start(&mut self, path: &Path) {
        self.loaded.borrow_mut().push(Loaded {
            path: path.to_path_buf(),
            left: self.left.clone(),
            right: self.right.clone(),
            right_read_only: self.right_read_only,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.loaded.borrow_mut())
    }
}

/// A clock the test moves by hand.
struct TestClock(Rc<Cell<Duration>>);

impl Clock for TestClock {
    fn now(&self) -> Duration {
        self.0.get()
    }
}

fn modified(path: &str) -> ChangedFile {
    ChangedFile {
        status: ChangeStatus::Modified,
        path: PathBuf::from(path),
        old_path: None,
        old_mode: Some(0o100644),
        new_mode: Some(0o100644),
        old_id: None,
        binary: false,
    }
}

/// A crossterm key event for a key of the configuration notation, as a terminal sends it.
fn terminal_key(key: KeyEvent) -> Event {
    let mut modifiers = KeyModifiers::NONE;
    if key.modifiers.ctrl {
        modifiers |= KeyModifiers::CONTROL;
    }
    if key.modifiers.alt {
        modifiers |= KeyModifiers::ALT;
    }
    if key.modifiers.shift {
        modifiers |= KeyModifiers::SHIFT;
    }
    let code = match key.code {
        KeyCode::Char(c) if key.modifiers.shift => CtKey::Char(c.to_ascii_uppercase()),
        KeyCode::Char(c) => CtKey::Char(c),
        KeyCode::Up => CtKey::Up,
        KeyCode::Down => CtKey::Down,
        KeyCode::Left => CtKey::Left,
        KeyCode::Right => CtKey::Right,
        KeyCode::Home => CtKey::Home,
        KeyCode::End => CtKey::End,
        KeyCode::Enter => CtKey::Enter,
        KeyCode::Esc => CtKey::Esc,
        KeyCode::Tab => CtKey::Tab,
        KeyCode::Backspace => CtKey::Backspace,
        KeyCode::Delete => CtKey::Delete,
        other => panic!("test helper has no terminal key for {other:?}"),
    };
    Event::Key(CtKeyEvent::new(code, modifiers))
}

/// What a test sets up besides the two texts.
#[derive(Default)]
struct Options {
    right_read_only: Option<ReadOnlyReason>,
    staged: bool,
    /// The `indent` and `indent_width` settings, when the test sets them (S048).
    indent: Option<(mend_core::config::IndentSetting, u8)>,
}

struct Edit {
    app: App,
    clock: Rc<Cell<Duration>>,
}

impl Edit {
    fn new(keymap: KeymapName) -> Edit {
        Edit::with(keymap, LEFT, RIGHT, Options::default())
    }

    fn texts(keymap: KeymapName, left: &str, right: &str) -> Edit {
        Edit::with(keymap, left, right, Options::default())
    }

    fn with(keymap: KeymapName, left: &str, right: &str, options: Options) -> Edit {
        let mut model = ReviewModel::new();
        model.refresh(&[modified("a.rs"), modified("b.rs")], &[], &[], &[]);
        let loader = Instant {
            loaded: Rc::default(),
            left: left.to_string(),
            right: right.to_string(),
            right_read_only: options.right_read_only,
        };
        let look = Look {
            sides: SideNames::new("HEAD", options.staged),
            ..Look::default()
        };
        let staged = options.staged;
        let mut config = Config {
            keymap,
            ..Config::default()
        };
        if let Some((indent, width)) = options.indent {
            config.indent = indent;
            config.indent_width = width;
        }
        let mut app = App::new(Setup {
            config,
            model,
            loader: Box::new(loader),
            size: (WIDTH, HEIGHT),
            look,
        });
        if staged {
            app.set_staged(true);
        }
        app.poll();
        Edit {
            app,
            clock: Rc::default(),
        }
    }

    /// Gives the application the test's clock, which starts at zero and only moves with
    /// [`Edit::advance`].
    fn clocked(mut self) -> Edit {
        self.app
            .set_clock(Box::new(TestClock(Rc::clone(&self.clock))));
        self
    }

    fn advance(&mut self, by: Duration) {
        self.clock.set(self.clock.get() + by);
    }

    fn event(&mut self, event: Event) {
        self.app.handle(event);
        self.app.poll();
    }

    /// Presses the keys of `notation`, such as `ctrl+shift+left` or `d d`, one after the other.
    fn keys(&mut self, notation: &str) {
        let sequence = KeySequence::parse(notation).expect("test notation is valid");
        for key in sequence.events() {
            self.event(terminal_key(*key));
        }
    }

    /// Presses `notation` `times` times.
    fn keys_times(&mut self, notation: &str, times: usize) {
        for _ in 0..times {
            self.keys(notation);
        }
    }

    /// Types `text` one printable character at a time.
    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            let modifiers = if c.is_uppercase() {
                KeyModifiers::SHIFT
            } else {
                KeyModifiers::NONE
            };
            self.event(Event::Key(CtKeyEvent::new(CtKey::Char(c), modifiers)));
        }
    }

    fn paste(&mut self, text: &str) {
        self.event(Event::Paste(text.to_string()));
    }

    /// Moves the focus to the left pane, with the keymap's focus-previous key from the right pane.
    fn focus_left(&mut self, keymap: KeymapName) {
        match keymap {
            KeymapName::Meld => self.keys("ctrl+shift+o"),
            KeymapName::Vim => self.keys("ctrl+w h"),
        }
        assert_eq!(self.app.focus(), Focus::LeftPane);
    }

    fn left_text(&self) -> String {
        self.app
            .open_file()
            .map(|view| view.left.lines.to_string())
            .unwrap_or_default()
    }

    fn right_text(&self) -> String {
        self.app.right_text()
    }

    /// The cursor of the right pane as `(row, column)`.
    fn right_cursor(&self) -> (usize, usize) {
        self.app
            .open_file()
            .map(|view| (view.right.cursor.row, view.right.cursor.col))
            .expect("a file is open")
    }

    /// The cursor of the left pane as `(row, column)`.
    fn left_cursor(&self) -> (usize, usize) {
        self.app
            .open_file()
            .map(|view| (view.left.cursor.row, view.left.cursor.col))
            .expect("a file is open")
    }

    fn right_has_selection(&self) -> bool {
        self.app
            .open_file()
            .is_some_and(|view| view.right.selection.is_some())
    }

    fn left_has_selection(&self) -> bool {
        self.app
            .open_file()
            .is_some_and(|view| view.left.selection.is_some())
    }

    fn right_mode(&self) -> EditorMode {
        self.app.open_file().expect("a file is open").right.mode
    }

    /// The number of changes of the comparison, and of the changed-word lists computed for them.
    fn changes(&self) -> (usize, usize) {
        let view = self.app.open_file().expect("a file is open");
        (view.diff.changes.len(), view.words.len())
    }

    /// Whether any file has unsaved edits.
    fn unsaved(&self) -> bool {
        !self.app.unsaved_paths().is_empty()
    }

    fn screen(&mut self) -> Vec<String> {
        let area = Rect::new(0, 0, WIDTH, HEIGHT);
        let mut buf = Buffer::empty(area);
        self.app.render(&mut buf);
        (0..HEIGHT)
            .map(|y| {
                let row: String = (0..WIDTH).map(|x| buf[(x, y)].symbol()).collect();
                row.trim_end().to_string()
            })
            .collect()
    }
}

const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

/// A text of `n` lines `line 0`..: for the tests that need many rows.
fn many_rows(first: &str) -> String {
    format!("{first}\nsecond\nthird\nfourth\nfifth\nsixth")
}

// ---- AC1: every key goes through mend first ----

#[test]
fn ac1_meld_a_mend_binding_is_handled_by_mend_and_not_forwarded() {
    let mut e = Edit::new(KeymapName::Meld);
    // Typing is forwarded, so the buffer shows that keys reach the editor at all.
    e.typed("x");
    assert_eq!(e.right_text(), "xhello world\nsecond line here\nthird");
    // `ctrl+b` is mend's toggle-sidebar: mend runs it and the editor never sees it.
    let before = e.app.sidebar_placement();
    e.keys("ctrl+b");
    assert_ne!(e.app.sidebar_placement(), before, "mend handled the key");
    assert_eq!(e.right_text(), "xhello world\nsecond line here\nthird");
    assert_eq!(e.right_cursor(), (0, 1));
}

#[test]
fn ac1_vim_a_sequence_bound_to_a_mend_action_is_not_forwarded() {
    let mut e = Edit::new(KeymapName::Vim);
    // `d d` is the editor's: it deletes the line (the editor receives the keys).
    e.keys("d d");
    assert_eq!(e.right_text(), "second line here\nthird");
    // `d o` is mend's take-change: handled by mend, so edtui sees neither the `d` nor the `o`
    // (an `o` would open a line and enter insert mode). The cursor first goes to `third`, a line
    // outside any change, so that taking (S050) has nothing to take and the text stays as it is.
    e.keys("j");
    assert_eq!(e.right_cursor().0, 1);
    e.keys("d o");
    assert_eq!(e.right_text(), "second line here\nthird");
    assert_eq!(e.right_mode(), EditorMode::Normal);
    // `] c` likewise.
    e.keys("] c");
    assert_eq!(e.right_text(), "second line here\nthird");
    assert_eq!(e.right_mode(), EditorMode::Normal);
}

#[test]
fn ac1_vim_every_other_key_reaches_the_editor_unchanged() {
    let mut e = Edit::new(KeymapName::Vim);
    e.keys("w");
    assert_eq!(e.right_cursor(), (0, 6));
    e.keys("x");
    assert_eq!(e.right_text(), "hello orld\nsecond line here\nthird");
    e.keys("d w");
    assert_eq!(e.right_text(), "hello \nsecond line here\nthird");
}

#[test]
fn ac1_vim_mend_bindings_apply_in_normal_mode_only() {
    let mut e = Edit::new(KeymapName::Vim);
    e.keys("i");
    // In insert mode `d o`, `] c` and `-` are text, not mend's bindings (D055).
    e.typed("do]c-");
    e.keys("esc");
    assert_eq!(e.right_text(), "do]c-hello world\nsecond line here\nthird");
    assert_eq!(e.app.sidebar_placement(), Placement::Docked);
}

// ---- AC2: the left pane is read-only ----

#[test]
fn ac2_meld_left_pane_movement_and_selection_work() {
    let mut e = Edit::new(KeymapName::Meld);
    e.focus_left(KeymapName::Meld);
    e.keys("right");
    assert_eq!(e.left_cursor(), (0, 1));
    e.keys("down");
    assert_eq!(e.left_cursor(), (1, 1));
    e.keys("end");
    assert_eq!(e.left_cursor(), (1, 16));
    e.keys("home");
    assert_eq!(e.left_cursor(), (1, 0));
    e.keys("shift+right");
    assert!(e.left_has_selection());
    e.keys("esc");
    assert!(!e.left_has_selection());
    assert_eq!(e.left_text(), LEFT);
}

#[test]
fn ac2_vim_left_pane_movement_and_selection_work() {
    let mut e = Edit::new(KeymapName::Vim);
    e.focus_left(KeymapName::Vim);
    e.keys("j");
    assert_eq!(e.left_cursor(), (1, 0));
    e.keys("w");
    assert_eq!(e.left_cursor(), (1, 7));
    e.keys("v");
    e.keys("l");
    assert!(e.left_has_selection());
    e.keys("esc");
    assert_eq!(e.left_text(), LEFT);
}

#[test]
fn ac2_meld_left_pane_editing_keys_do_nothing() {
    let mut e = Edit::new(KeymapName::Meld);
    // Control: the right pane is editable.
    e.typed("Z");
    let right = e.right_text();
    assert_eq!(right, "Zhello world\nsecond line here\nthird");
    e.focus_left(KeymapName::Meld);
    e.keys("end");
    for key in [
        "backspace",
        "delete",
        "enter",
        "ctrl+w",
        "ctrl+z",
        "ctrl+shift+z",
        "ctrl+y",
    ] {
        e.keys(key);
    }
    e.typed("a b");
    assert_eq!(e.left_text(), LEFT, "the left text never changes");
    assert_eq!(
        e.right_text(),
        right,
        "the right pane is not touched either"
    );
    assert!(e.unsaved(), "only the control edit is unsaved");
    assert_eq!(e.left_cursor(), (0, 9));
}

#[test]
fn ac2_vim_left_pane_editing_keys_do_nothing() {
    let mut e = Edit::new(KeymapName::Vim);
    e.keys("x");
    let right = e.right_text();
    assert_eq!(right, "ello world\nsecond line here\nthird");
    e.focus_left(KeymapName::Vim);
    for keys in [
        "x", "d d", "d w", "D", "J", "p", "P", "o", "O", "u", "ctrl+r",
    ] {
        e.keys(keys);
        e.keys("esc");
    }
    e.keys("i");
    e.typed("abc");
    e.keys("esc");
    e.keys("A");
    e.typed("def");
    e.keys("esc");
    assert_eq!(e.left_text(), LEFT);
    assert_eq!(e.right_text(), right);
}

#[test]
fn ac2_typed_characters_and_paste_events_are_not_passed_to_the_left_pane() {
    for keymap in BOTH {
        let mut e = Edit::new(keymap);
        // Control: the right pane takes typing.
        if keymap == KeymapName::Vim {
            e.keys("i");
        }
        e.typed("Z");
        assert_eq!(
            e.right_text(),
            "Zhello world\nsecond line here\nthird",
            "{keymap:?}"
        );
        if keymap == KeymapName::Vim {
            e.keys("esc");
        }
        e.focus_left(keymap);
        if keymap == KeymapName::Vim {
            e.keys("i");
        }
        e.typed("typed");
        e.paste("pasted\ntext");
        assert_eq!(e.left_text(), LEFT, "{keymap:?}");
        assert_eq!(
            e.right_text(),
            "Zhello world\nsecond line here\nthird",
            "{keymap:?}"
        );
    }
}

// ---- AC3: --staged makes both panes read-only ----

#[test]
fn ac3_under_staged_both_panes_are_read_only_and_navigation_works() {
    for keymap in BOTH {
        let options = Options {
            staged: true,
            ..Options::default()
        };
        let mut e = Edit::with(keymap, LEFT, RIGHT, options);
        // Navigation works in the right pane.
        match keymap {
            KeymapName::Meld => e.keys("down"),
            KeymapName::Vim => e.keys("j"),
        }
        assert_eq!(e.right_cursor().0, 1, "{keymap:?}");
        // Editing does nothing there.
        if keymap == KeymapName::Vim {
            e.keys("i");
        }
        e.typed("abc");
        for key in ["backspace", "delete", "enter", "ctrl+w"] {
            if keymap == KeymapName::Meld {
                e.keys(key);
            }
        }
        if keymap == KeymapName::Vim {
            e.keys("esc");
            e.keys("x");
            e.keys("d d");
            e.keys("o");
            e.keys("esc");
        }
        assert_eq!(e.right_text(), RIGHT, "{keymap:?}");
        assert!(!e.unsaved(), "{keymap:?}");
        // The left pane is read-only as always, and navigation works there too.
        e.focus_left(keymap);
        match keymap {
            KeymapName::Meld => e.keys("down"),
            KeymapName::Vim => e.keys("j"),
        }
        assert_eq!(e.left_cursor().0, 1, "{keymap:?}");
        e.typed("abc");
        assert_eq!(e.left_text(), LEFT, "{keymap:?}");
    }
}

// ---- AC4: only valid UTF-8 with one line-ending style is editable ----

#[test]
fn ac4_a_right_side_that_is_editable_takes_typing() {
    let mut e = Edit::new(KeymapName::Meld);
    e.typed("x");
    assert_eq!(e.right_text(), "xhello world\nsecond line here\nthird");
}

#[test]
fn ac4_a_file_that_cannot_be_edited_has_a_read_only_right_pane() {
    for reason in [ReadOnlyReason::NotUtf8, ReadOnlyReason::MixedLineEndings] {
        for keymap in BOTH {
            let options = Options {
                right_read_only: Some(reason),
                ..Options::default()
            };
            let mut e = Edit::with(keymap, LEFT, RIGHT, options);
            // Navigation still works, so the pane is read-only and not dead.
            match keymap {
                KeymapName::Meld => e.keys("down"),
                KeymapName::Vim => e.keys("j"),
            }
            assert_eq!(e.right_cursor().0, 1, "{reason:?} {keymap:?}");
            if keymap == KeymapName::Vim {
                e.keys("i");
            }
            e.typed("abc");
            if keymap == KeymapName::Meld {
                e.keys("backspace");
                e.keys("enter");
            } else {
                e.keys("esc");
                e.keys("x");
                e.keys("d d");
            }
            e.paste("pasted");
            assert_eq!(e.right_text(), RIGHT, "{reason:?} {keymap:?}");
            assert!(!e.unsaved(), "{reason:?} {keymap:?}");
        }
    }
}

// ---- AC5: the meld keymap's cursor and delete keys ----

#[test]
fn ac5_right_pane_arrows_home_end_and_file_ends_move_the_cursor() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("right");
    assert_eq!(e.right_cursor(), (0, 1));
    e.keys("down");
    assert_eq!(e.right_cursor(), (1, 1));
    e.keys("left");
    assert_eq!(e.right_cursor(), (1, 0));
    e.keys("up");
    assert_eq!(e.right_cursor(), (0, 0));
    e.keys("end");
    assert_eq!(e.right_cursor(), (0, 11));
    e.keys("home");
    assert_eq!(e.right_cursor(), (0, 0));
    e.keys("ctrl+end");
    assert_eq!(e.right_cursor(), (2, 5));
    e.keys("ctrl+home");
    assert_eq!(e.right_cursor(), (0, 0));
    assert_eq!(e.right_text(), RIGHT, "movement never edits");
    assert!(!e.unsaved());
}

#[test]
fn ac5_right_pane_word_keys_move_by_word_in_both_forms() {
    let mut e = Edit::new(KeymapName::Meld);
    for forward in ["ctrl+right", "alt+right"] {
        e.keys("home");
        e.keys(forward);
        // Either end of `hello` (5) or start of `world` (6): D054 does not say which.
        let (row, col) = e.right_cursor();
        assert_eq!(row, 0, "{forward}");
        assert!(col == 5 || col == 6, "{forward}: column {col}");
    }
    for backward in ["ctrl+left", "alt+left"] {
        e.keys("end");
        e.keys(backward);
        assert_eq!(e.right_cursor(), (0, 6), "{backward}");
    }
}

#[test]
fn ac5_left_pane_takes_the_cursor_keys_and_ctrl_word_keys() {
    let mut e = Edit::new(KeymapName::Meld);
    e.focus_left(KeymapName::Meld);
    e.keys("end");
    assert_eq!(e.left_cursor(), (0, 9));
    e.keys("ctrl+left");
    assert_eq!(e.left_cursor(), (0, 4));
    e.keys("home");
    e.keys("ctrl+right");
    let (row, col) = e.left_cursor();
    assert_eq!(row, 0);
    assert!(col == 3 || col == 4, "column {col}");
    e.keys("ctrl+end");
    assert_eq!(e.left_cursor(), (2, 5));
    e.keys("ctrl+home");
    assert_eq!(e.left_cursor(), (0, 0));
}

#[test]
fn ac5_alt_word_keys_do_not_move_the_left_pane() {
    let mut e = Edit::new(KeymapName::Meld);
    e.focus_left(KeymapName::Meld);
    e.keys("right");
    assert_eq!(e.left_cursor(), (0, 1), "control: the cursor moves");
    e.keys("alt+left");
    assert_eq!(e.left_cursor(), (0, 1));
    e.keys("alt+right");
    assert_eq!(e.left_cursor(), (0, 1));
    assert_eq!(e.left_text(), LEFT);
}

#[test]
fn ac5_backspace_and_delete_remove_around_the_cursor() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("end");
    e.keys("backspace");
    assert_eq!(e.right_text(), "hello worl\nsecond line here\nthird");
    assert_eq!(e.right_cursor(), (0, 10));
    e.keys("home");
    e.keys("delete");
    assert_eq!(e.right_text(), "ello worl\nsecond line here\nthird");
    assert_eq!(e.right_cursor(), (0, 0));
}

#[test]
fn ac5_ctrl_w_deletes_the_word_before_the_cursor() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("end");
    e.keys("ctrl+w");
    assert_eq!(e.right_text(), "hello \nsecond line here\nthird");
    assert_eq!(e.right_cursor(), (0, 6));
}

#[test]
fn ac5_enter_inserts_a_new_line_at_the_cursor() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys_times("right", 5);
    e.keys("enter");
    assert_eq!(e.right_text(), "hello\n world\nsecond line here\nthird");
    assert_eq!(e.right_cursor(), (1, 0));
}

#[test]
fn ac5_backspace_at_the_start_of_a_line_joins_it_to_the_one_above() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("down");
    e.keys("home");
    e.keys("backspace");
    assert_eq!(e.right_text(), "hello worldsecond line here\nthird");
    assert_eq!(e.right_cursor(), (0, 11));
}

// ---- AC6: selecting in the meld keymap ----

#[test]
fn ac6_shift_with_a_movement_key_selects_and_typing_replaces_the_selection() {
    // `shift+right` five times selects `hello`.
    let mut e = Edit::new(KeymapName::Meld);
    e.keys_times("shift+right", 5);
    assert!(e.right_has_selection());
    e.typed("x");
    assert_eq!(e.right_text(), "x world\nsecond line here\nthird");
    assert!(!e.right_has_selection());
    // `shift+end` selects to the end of the line.
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("shift+end");
    e.typed("x");
    assert_eq!(e.right_text(), "x\nsecond line here\nthird");
    // `shift+home` selects back to the start of the line.
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("end");
    e.keys("shift+home");
    e.typed("x");
    assert_eq!(e.right_text(), "x\nsecond line here\nthird");
    // `shift+down` from column 0 selects the whole first line and its line break.
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("shift+down");
    e.typed("x");
    assert_eq!(e.right_text(), "xsecond line here\nthird");
    // `ctrl+shift+end` selects to the end of the file.
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("ctrl+shift+end");
    e.typed("x");
    assert_eq!(e.right_text(), "x");
}

#[test]
fn ac6_scenario_selected_world_replaced_by_x() {
    // Given a selection of `world`, when `x` is typed, then the text is `hello x`.
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("end");
    e.keys("ctrl+shift+left");
    e.typed("x");
    assert_eq!(e.right_text(), "hello x\nsecond line here\nthird");
}

#[test]
fn ac6_ctrl_shift_right_selects_by_word() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("ctrl+shift+right");
    assert!(e.right_has_selection());
    e.typed("x");
    // The selection ends at the end of `hello` or at the start of `world` (D054 leaves it open).
    let text = e.right_text();
    assert!(
        text == "x world\nsecond line here\nthird" || text == "xworld\nsecond line here\nthird",
        "{text:?}"
    );
}

#[test]
fn ac6_ctrl_a_selects_all() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("ctrl+a");
    assert!(e.right_has_selection());
    e.typed("x");
    assert_eq!(e.right_text(), "x");
}

#[test]
fn ac6_esc_clears_the_selection_without_changing_the_text() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys_times("shift+right", 3);
    assert!(e.right_has_selection());
    e.keys("esc");
    assert!(!e.right_has_selection());
    assert_eq!(e.right_text(), RIGHT);
    // The caret stays where the selection ended and typing inserts there.
    e.typed("X");
    assert_eq!(e.right_text(), "helXlo world\nsecond line here\nthird");
}

#[test]
fn ac6_moving_without_shift_drops_the_selection() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys_times("shift+right", 3);
    e.keys("right");
    assert!(!e.right_has_selection());
    assert_eq!(e.right_text(), RIGHT);
    // The caret is at the end of the selection or one to its right (GUI editors differ), and
    // typing inserts there.
    e.typed("X");
    let text = e.right_text();
    assert!(
        text == "helXlo world\nsecond line here\nthird"
            || text == "hellXo world\nsecond line here\nthird",
        "{text:?}"
    );
}

// ---- AC7: the left pane keeps alt+right for put-change ----

#[test]
fn ac7_in_the_left_pane_alt_right_is_put_change_and_ctrl_keys_move_by_word() {
    let mut e = Edit::new(KeymapName::Meld);
    e.focus_left(KeymapName::Meld);
    // Control: `ctrl+right` moves by word from `old first`.
    e.keys("ctrl+right");
    let (_, col) = e.left_cursor();
    assert!(col == 3 || col == 4, "column {col}");
    let at = e.left_cursor();
    // `alt+right` is put-change (S050 acts on it): in the left pane it does not move the cursor.
    e.keys("alt+right");
    assert_eq!(e.left_cursor(), at);
    assert_eq!(e.left_text(), LEFT);
    e.keys("ctrl+left");
    assert_eq!(e.left_cursor(), (0, 0));
}

#[test]
fn ac7_in_the_right_pane_alt_right_moves_by_word() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("alt+right");
    let (row, col) = e.right_cursor();
    assert_eq!(row, 0);
    assert!(col == 5 || col == 6, "column {col}");
    assert_eq!(e.right_text(), RIGHT);
}

// ---- AC8: undo and redo ----

#[test]
fn ac8_ctrl_z_undoes_and_ctrl_shift_z_redoes() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("hello");
    assert_eq!(e.right_text(), "hellohello world\nsecond line here\nthird");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), RIGHT);
    e.keys("ctrl+shift+z");
    assert_eq!(e.right_text(), "hellohello world\nsecond line here\nthird");
}

#[test]
fn ac8_ctrl_y_redoes_where_the_terminal_cannot_tell_ctrl_shift_z() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("hello");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), RIGHT);
    e.keys("ctrl+y");
    assert_eq!(e.right_text(), "hellohello world\nsecond line here\nthird");
}

#[test]
fn ac8_undo_with_nothing_to_undo_changes_nothing() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("x");
    e.keys("ctrl+z");
    e.keys("ctrl+z");
    e.keys("ctrl+shift+z");
    e.keys("ctrl+shift+z");
    assert_eq!(e.right_text(), "xhello world\nsecond line here\nthird");
}

// ---- AC9: when undo steps start ----

const TYPED_AT_START: &str = "\nsecond line here\nthird";

/// The right text after `typed` was typed at the start of the first line.
fn after(typed: &str) -> String {
    format!("{typed}hello world{TYPED_AT_START}")
}

#[test]
fn ac9_scenario_hello_world_typed_then_one_undo_removes_world() {
    // Given the meld keymap and the text `hello world`, typed, when `ctrl+z` is pressed once,
    // then `world` is gone and `hello ` stays. The right pane starts with `hello world` as
    // its first line, so the typed text goes in front of it.
    let mut e = Edit::texts(KeymapName::Meld, "x\ny", "\ny").clocked();
    e.typed("hello world");
    assert_eq!(e.right_text(), "hello world\ny");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), "hello \ny");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), "\ny");
}

#[test]
fn ac9_each_word_is_one_step() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("one two three");
    assert_eq!(e.right_text(), after("one two three"));
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after("one two "));
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after("one "));
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after(""));
}

#[test]
fn ac9_punctuation_after_a_letter_is_a_word_boundary() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("foo.bar");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after("foo."));
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after(""));
}

#[test]
fn ac9_a_new_line_after_a_letter_is_a_word_boundary() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("foo");
    e.keys("enter");
    e.typed("bar");
    assert_eq!(e.right_text(), after("foo\nbar"));
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after("foo\n"));
}

#[test]
fn ac9_typing_after_another_action_starts_a_step() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("ab");
    e.keys("right");
    e.typed("X");
    assert_eq!(e.right_text(), "abhXello world\nsecond line here\nthird");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after("ab"));
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after(""));
}

#[test]
fn ac9_a_pause_of_one_second_starts_a_step() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("ab");
    e.advance(Duration::from_millis(1500));
    e.typed("cd");
    assert_eq!(e.right_text(), after("abcd"));
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after("ab"));
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after(""));
}

#[test]
fn ac9_a_shorter_pause_does_not_start_a_step() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("ab");
    e.advance(Duration::from_millis(900));
    e.typed("cd");
    e.advance(Duration::from_millis(900));
    e.typed("ef");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after(""));
}

#[test]
fn ac9_the_pause_is_measured_from_the_last_typed_character() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("a");
    // Each gap is under a second although the whole is over two.
    for letter in ["b", "c", "d", "e"] {
        e.advance(Duration::from_millis(600));
        e.typed(letter);
    }
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), after(""));
}

#[test]
fn ac9_vim_one_step_per_insert_session() {
    let mut e = Edit::new(KeymapName::Vim);
    e.keys("i");
    e.typed("ab cd. ef");
    e.keys("esc");
    assert_eq!(e.right_text(), after("ab cd. ef"));
    e.keys("u");
    assert_eq!(e.right_text(), RIGHT);
}

#[test]
fn ac9_vim_one_step_per_command() {
    let mut e = Edit::new(KeymapName::Vim);
    e.keys("x");
    e.keys("x");
    assert_eq!(e.right_text(), "llo world\nsecond line here\nthird");
    e.keys("u");
    assert_eq!(e.right_text(), "ello world\nsecond line here\nthird");
    e.keys("u");
    assert_eq!(e.right_text(), RIGHT);
}

// ---- AC10: at most 100 undo steps ----

#[test]
fn ac10_vim_each_buffer_keeps_at_most_100_undo_steps() {
    let right = format!("{}\nsecond", "a".repeat(150));
    let mut e = Edit::texts(KeymapName::Vim, "old\nsecond", &right);
    for _ in 0..150 {
        e.keys("x");
    }
    assert_eq!(e.right_text(), "\nsecond");
    for _ in 0..150 {
        e.keys("u");
    }
    // The oldest 50 steps were dropped: only the last 100 deletions can be undone.
    assert_eq!(e.right_text(), format!("{}\nsecond", "a".repeat(100)));
}

#[test]
fn ac10_meld_each_buffer_keeps_at_most_100_undo_steps() {
    let mut e = Edit::texts(KeymapName::Meld, "old\nsecond", "\nsecond").clocked();
    // 150 words make 150 steps: one at the start and one at each of the 149 spaces.
    for word in 0..150 {
        if word > 0 {
            e.typed(" ");
        }
        e.typed("a");
    }
    for _ in 0..150 {
        e.keys("ctrl+z");
    }
    assert_eq!(e.right_text(), format!("{}\nsecond", "a ".repeat(50)));
}

// ---- AC11: vim counts ----

fn counted(keys: &str, right: &str) -> Edit {
    let mut e = Edit::texts(KeymapName::Vim, "old\nsecond", right);
    e.typed(keys);
    e
}

#[test]
fn ac11_count_repeats_edtui_movement() {
    let e = counted("3j", &many_rows("hello world"));
    assert_eq!(e.right_cursor(), (3, 0));
}

#[test]
fn ac11_count_repeats_delete_line() {
    let e = counted("2dd", &many_rows("hello world"));
    assert_eq!(e.right_text(), "third\nfourth\nfifth\nsixth");
}

#[test]
fn ac11_count_repeats_delete_char() {
    let e = counted("5x", &many_rows("hello world"));
    assert_eq!(
        e.right_text(),
        " world\nsecond\nthird\nfourth\nfifth\nsixth"
    );
}

#[test]
fn ac11_count_before_the_operator_repeats_it_over_words() {
    let e = counted("2dw", &many_rows("one two three four"));
    assert_eq!(
        e.right_text(),
        "three four\nsecond\nthird\nfourth\nfifth\nsixth"
    );
}

#[test]
fn ac11_count_inside_an_operator_acts_as_without_the_count() {
    let e = counted("d3w", &many_rows("one two three four"));
    assert_eq!(
        e.right_text(),
        "two three four\nsecond\nthird\nfourth\nfifth\nsixth"
    );
}

#[test]
fn ac11_count_repeats_mend_actions() {
    let mut e = Edit::new(KeymapName::Vim);
    e.typed("xxxxx");
    assert_eq!(e.right_text(), " world\nsecond line here\nthird");
    // `u` is mend's undo action: three undos restore three characters.
    e.typed("3u");
    assert_eq!(e.right_text(), "llo world\nsecond line here\nthird");
}

#[test]
fn ac11_a_count_of_one_thousand_or_more_becomes_999() {
    let right = format!("{}\nsecond", "a".repeat(1200));
    let e = counted("1000x", &right);
    assert_eq!(e.right_text(), format!("{}\nsecond", "a".repeat(201)));
    let e = counted("5000x", &right);
    assert_eq!(e.right_text(), format!("{}\nsecond", "a".repeat(201)));
}

#[test]
fn ac11_scenario_2dd_deletes_two_lines() {
    let e = counted("2dd", "hello\nsecond\nthird");
    assert_eq!(e.right_text(), "third");
}

// ---- AC12: redo cleared by a new edit; the unsaved mark ----

#[test]
fn ac12_a_new_edit_after_an_undo_clears_the_redo_history() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("x");
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), RIGHT);
    e.typed("y");
    assert_eq!(e.right_text(), "yhello world\nsecond line here\nthird");
    e.keys("ctrl+shift+z");
    e.keys("ctrl+y");
    assert_eq!(
        e.right_text(),
        "yhello world\nsecond line here\nthird",
        "nothing to redo"
    );
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), RIGHT);
}

#[test]
fn ac12_vim_a_new_edit_after_an_undo_clears_the_redo_history() {
    let mut e = Edit::new(KeymapName::Vim);
    e.keys("x");
    e.keys("u");
    assert_eq!(e.right_text(), RIGHT);
    e.keys("x");
    e.keys("x");
    e.keys("ctrl+r");
    assert_eq!(
        e.right_text(),
        "llo world\nsecond line here\nthird",
        "nothing to redo"
    );
}

/// Whether the sidebar row of `a.rs` and the right pane's title carry the `●` mark.
fn marks(e: &mut Edit) -> (bool, bool) {
    let screen = e.screen();
    let title = screen
        .iter()
        .find(|row| row.contains("working tree"))
        .expect("the right pane's title is drawn");
    let sidebar = screen
        .iter()
        .find(|row| row.contains("a.rs") && !row.contains("working tree"))
        .expect("the sidebar row of a.rs is drawn");
    (sidebar.contains('●'), title.contains('●'))
}

#[test]
fn ac12_after_an_edit_the_sidebar_row_and_the_pane_title_show_the_unsaved_mark() {
    for keymap in BOTH {
        let mut e = Edit::new(keymap).clocked();
        assert_eq!(
            marks(&mut e),
            (false, false),
            "{keymap:?}: nothing edited yet"
        );
        match keymap {
            KeymapName::Meld => e.typed("x"),
            KeymapName::Vim => e.keys("x"),
        }
        assert_ne!(e.right_text(), RIGHT, "{keymap:?}");
        assert_eq!(marks(&mut e), (true, true), "{keymap:?}");
    }
}

#[test]
fn ac12_moving_the_cursor_does_not_mark_the_file() {
    for keymap in BOTH {
        let mut e = Edit::new(keymap);
        match keymap {
            KeymapName::Meld => {
                e.keys("down");
                e.keys("shift+right");
            }
            KeymapName::Vim => {
                e.keys("j");
                e.keys("l");
            }
        }
        assert_eq!(e.right_cursor().0, 1, "{keymap:?}: the keys moved");
        assert_eq!(marks(&mut e), (false, false), "{keymap:?}");
    }
}

// ---- AC13: a buffer back at its read text is clean ----

#[test]
fn ac13_undoing_back_to_the_read_text_makes_the_buffer_clean() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("x");
    assert!(e.unsaved());
    assert_eq!(marks(&mut e), (true, true));
    e.keys("ctrl+z");
    assert_eq!(e.right_text(), RIGHT);
    assert!(!e.unsaved());
    assert_eq!(marks(&mut e), (false, false));
}

#[test]
fn ac13_the_same_text_reached_by_another_route_is_clean() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("x");
    assert!(e.unsaved());
    e.keys("backspace");
    assert_eq!(e.right_text(), RIGHT);
    assert!(
        !e.unsaved(),
        "equal text means clean, whatever the edit history"
    );
    assert_eq!(marks(&mut e), (false, false));
}

#[test]
fn ac13_vim_undoing_back_makes_the_buffer_clean_and_redoing_makes_it_dirty_again() {
    let mut e = Edit::new(KeymapName::Vim);
    e.keys("x");
    assert!(e.unsaved());
    e.keys("u");
    assert_eq!(e.right_text(), RIGHT);
    assert!(!e.unsaved());
    e.keys("ctrl+r");
    assert!(e.unsaved());
    assert_eq!(marks(&mut e), (true, true));
}

#[test]
fn ac13_a_clean_buffer_quits_without_asking() {
    // Saving writes nothing for a clean buffer (S051 tests the write); quitting asks only about
    // buffers with unsaved edits (D017).
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("x");
    e.keys("ctrl+z");
    e.keys("ctrl+q");
    assert_eq!(e.app.exit_code(), Some(0));
}

#[test]
fn ac13_a_dirty_buffer_asks_before_quitting() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    e.typed("x");
    e.keys("ctrl+q");
    assert_eq!(e.app.exit_code(), None);
}

// ---- AC14: esc with nothing to close does nothing ----

#[test]
fn ac14_meld_esc_with_no_selection_prompt_or_overlay_does_nothing() {
    let mut e = Edit::new(KeymapName::Meld).clocked();
    // Control: typing works.
    e.typed("x");
    e.keys("right");
    let (text, cursor, focus) = (e.right_text(), e.right_cursor(), e.app.focus());
    let status = e.screen().pop();
    e.keys("esc");
    assert_eq!(e.right_text(), text);
    assert_eq!(e.right_cursor(), cursor);
    assert_eq!(e.app.focus(), focus);
    assert_eq!(e.app.exit_code(), None);
    assert!(!e.right_has_selection());
    assert_eq!(e.screen().pop(), status, "the status line is unchanged");
    // The pane still takes typed characters: esc did not leave an editing state.
    e.typed("y");
    assert_eq!(e.right_text(), "xhyello world\nsecond line here\nthird");
}

#[test]
fn ac14_meld_esc_in_the_left_pane_does_nothing() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("right");
    assert_eq!(e.right_cursor(), (0, 1), "control: the cursor moves");
    e.focus_left(KeymapName::Meld);
    e.keys("right");
    let cursor = e.left_cursor();
    e.keys("esc");
    assert_eq!(e.left_cursor(), cursor);
    assert_eq!(e.app.focus(), Focus::LeftPane);
    assert_eq!(e.left_text(), LEFT);
}

// ---- AC15: re-diffing while typing ----

/// Texts of `lines` lines of 100 bytes, the first line `first`, so the left and right sides differ
/// only there.
fn big(lines: usize, first: &str) -> String {
    let mut text = String::new();
    for i in 0..lines {
        if i == 0 {
            text.push_str(first);
        } else {
            text.push_str(&format!("line {i:07} {}", "x".repeat(100 - 13 - 1)));
        }
        text.push('\n');
    }
    text
}

#[test]
fn ac15_the_comparison_is_recomputed_after_every_edit_of_a_buffer_up_to_1_mb() {
    for keymap in BOTH {
        let mut e = Edit::new(keymap).clocked();
        assert_eq!(e.changes(), (1, 1), "{keymap:?}");
        // Typing into the unchanged row 2 makes a second change at once (row 1 stays equal, so
        // the two changes are separate).
        match keymap {
            KeymapName::Meld => {
                e.keys_times("down", 2);
                e.typed("X");
            }
            KeymapName::Vim => {
                e.keys_times("j", 2);
                e.keys("x");
            }
        }
        assert_eq!(e.changes(), (2, 2), "{keymap:?}");
        // Undoing it removes the change at once too.
        match keymap {
            KeymapName::Meld => e.keys("ctrl+z"),
            KeymapName::Vim => e.keys("u"),
        }
        assert_eq!(e.changes(), (1, 1), "{keymap:?}");
    }
}

#[test]
fn ac15_a_buffer_just_under_one_megabyte_is_recomputed_at_once() {
    // 9,900 lines of 100 bytes is 990,000 bytes, under the 1 MB of D052.
    let left = big(9_900, &format!("old {}", "x".repeat(95)));
    let right = big(9_900, &format!("new {}", "x".repeat(95)));
    assert_eq!(right.len(), 990_000);
    let mut e = Edit::texts(KeymapName::Meld, &left, &right).clocked();
    assert_eq!(e.changes(), (1, 1));
    e.keys_times("down", 2);
    e.typed("X");
    assert_eq!(e.changes(), (2, 2));
}

#[test]
fn ac15_a_larger_buffer_is_recomputed_100_ms_after_the_last_edit() {
    // 10,100 lines of 100 bytes is 1,010,000 bytes, over 1 MB.
    let left = big(10_100, "old");
    let right = big(10_100, "new");
    let mut e = Edit::texts(KeymapName::Meld, &left, &right).clocked();
    assert_eq!(e.changes(), (1, 1));
    e.keys_times("down", 2);
    e.typed("X");
    assert!(e.right_text().contains("Xline 0000002"));
    // Immediately and well within 100 ms of the edit: the old comparison stands.
    assert_eq!(e.changes(), (1, 1));
    e.advance(Duration::from_millis(50));
    e.app.poll();
    assert_eq!(e.changes(), (1, 1));
    // Once 100 ms passed without an edit, the next poll recomputes it.
    e.advance(Duration::from_millis(100));
    e.app.poll();
    assert_eq!(e.changes(), (2, 2));
}

#[test]
fn ac15_another_edit_restarts_the_delay_for_a_larger_buffer() {
    let left = big(10_100, "old");
    let right = big(10_100, "new");
    let mut e = Edit::texts(KeymapName::Meld, &left, &right).clocked();
    e.keys_times("down", 2);
    e.typed("X");
    e.advance(Duration::from_millis(60));
    e.typed("Y");
    // 120 ms since the first edit but only 60 since the last: nothing yet.
    e.advance(Duration::from_millis(60));
    e.app.poll();
    assert_eq!(e.changes(), (1, 1));
    e.advance(Duration::from_millis(60));
    e.app.poll();
    assert_eq!(e.changes(), (2, 2));
}

// ---- AC16: the meld keymap's panes stay in insert mode ----

#[test]
fn ac16_meld_cursor_may_stand_after_the_last_character() {
    let mut e = Edit::new(KeymapName::Meld);
    e.keys("end");
    assert_eq!(e.right_cursor(), (0, "hello world".len()));
    e.focus_left(KeymapName::Meld);
    e.keys("end");
    assert_eq!(e.left_cursor(), (0, "old first".len()));
    e.keys("down");
    e.keys("end");
    assert_eq!(e.left_cursor(), (1, "second line here".len()));
}

// ---- AC17: the vim keymap's insert mode shows a bar cursor ----

#[test]
fn ac17_vim_insert_mode_of_the_focused_pane_asks_for_a_bar() {
    let mut e = Edit::new(KeymapName::Vim);
    assert_eq!(e.app.cursor_shape(), CursorShape::User);
    e.keys("i");
    assert_eq!(e.right_mode(), EditorMode::Insert);
    assert_eq!(e.app.cursor_shape(), CursorShape::Bar);
    e.keys("esc");
    assert_eq!(e.app.cursor_shape(), CursorShape::User);
}

#[test]
fn ac17_vim_visual_mode_keeps_the_user_shape() {
    let mut e = Edit::new(KeymapName::Vim);
    e.keys("v");
    assert_eq!(e.right_mode(), EditorMode::Visual);
    assert_eq!(e.app.cursor_shape(), CursorShape::User);
}

#[test]
fn ac17_meld_panes_in_insert_mode_keep_the_user_shape() {
    let mut e = Edit::new(KeymapName::Meld);
    assert_eq!(e.right_mode(), EditorMode::Insert);
    assert_eq!(e.app.cursor_shape(), CursorShape::User);
    e.typed("ab");
    assert_eq!(e.app.cursor_shape(), CursorShape::User);
}

#[test]
fn ac17_vim_sidebar_focus_keeps_the_user_shape() {
    let mut e = Edit::new(KeymapName::Vim);
    e.keys("ctrl+w h");
    e.keys("ctrl+w h");
    assert_eq!(e.app.focus(), Focus::Sidebar);
    assert_eq!(e.app.cursor_shape(), CursorShape::User);
}
