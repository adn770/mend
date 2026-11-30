//! S046 tests: the event loop's state at start, focus, sidebar navigation, opening files and
//! quitting (D009, D012, D017, D034, D036, D046, D051, D055, D061, D063).
//!
//! The application is driven with key, mouse and resize events and its state and rendered
//! screen are read; there is no terminal and no clock. File contents come from a fake loader the
//! test controls.
//!
//! Geometry used by the tests, worked out by hand. A screen `h` rows high has a status line and
//! `h - 1` rows of panes; a pane's top and bottom borders leave `h - 3` text rows, and the sync row
//! is the middle one, `(h - 3) / 2` (D045). At 14 rows that is 11 text rows and sync row 5; at 20
//! rows, 17 text rows and sync row 8. The offset that puts line `l` of an `n`-line file on the
//! sync row is `l - sync` clamped to `0..=max(0, n - text rows)`.
//!
//! The standard review has three files, all with equal line counts on both sides so that the
//! right line of a change is its left line:
//!
//! | file  | lines | changed lines (0-based) | cursor at start | offset at 14 rows |
//! |-------|-------|-------------------------|-----------------|-------------------|
//! | a.rs  | 40    | 12, 30                  | 12              | 12 - 5 = 7        |
//! | b.rs  | 30    | 3                       | 3               | 3 - 5 < 0, so 0   |
//! | c.rs  | 30    | 28                      | 28              | min(23, 30-11=19) |

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crossterm::event::{
    Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use edtui::Lines;
use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile};
use mend_core::keymap::{Focus, KeyCode, KeySequence};
use mend_core::review::ReviewModel;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{App, Look, Setup};
use crate::app::loader::{Loaded, Loader};
use crate::ui::screen::Placement;

const QUIT_PROMPT: &str = "1 unsaved file: s save all \u{b7} d discard \u{b7} c cancel";

/// What the fake loader has done, shared with the test.
#[derive(Default)]
struct Shared {
    contents: HashMap<PathBuf, (String, String)>,
    started: Vec<PathBuf>,
    queue: Vec<Loaded>,
    /// While set, a started file stays pending until [`release`] is called.
    hold: bool,
}

struct FakeLoader(Rc<RefCell<Shared>>);

impl Loader for FakeLoader {
    fn start(&mut self, path: &Path) {
        let mut shared = self.0.borrow_mut();
        shared.started.push(path.to_path_buf());
        if !shared.hold {
            queue(&mut shared, path);
        }
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.0.borrow_mut().queue)
    }
}

fn queue(shared: &mut Shared, path: &Path) {
    let (left, right) = shared.contents[path].clone();
    shared.queue.push(Loaded {
        path: path.to_path_buf(),
        left,
        right,
        right_read_only: None,
    });
}

/// `total` lines `line 0`, `line 1`, ... on the left; the right side has `LINE i` at each of the
/// `changed` lines. Changed lines must not touch each other, so each is a change of its own.
fn numbered(total: usize, changed: &[usize]) -> (String, String) {
    let left: String = (0..total).map(|i| format!("line {i}\n")).collect();
    let right: String = (0..total)
        .map(|i| {
            if changed.contains(&i) {
                format!("LINE {i}\n")
            } else {
                format!("line {i}\n")
            }
        })
        .collect();
    (left, right)
}

type Files = Vec<(&'static str, String, String)>;

fn file(path: &'static str, total: usize, changed: &[usize]) -> (&'static str, String, String) {
    let (left, right) = numbered(total, changed);
    (path, left, right)
}

fn standard_files() -> Files {
    vec![
        file("a.rs", 40, &[12, 30]),
        file("b.rs", 30, &[3]),
        file("c.rs", 30, &[28]),
    ]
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

/// A crossterm key event for a key of the configuration notation, as a terminal sends it: a
/// shifted letter arrives upper case with the shift flag.
fn terminal_key(key: mend_core::keymap::KeyEvent) -> Event {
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
        other => panic!("test helper has no terminal key for {other:?}"),
    };
    Event::Key(CtKeyEvent::new(code, modifiers))
}

/// An application with its fake loader and the screen size it was given.
struct Harness {
    app: App,
    shared: Rc<RefCell<Shared>>,
    width: u16,
    height: u16,
}

impl Harness {
    fn new(keymap: KeymapName, width: u16, height: u16) -> Harness {
        Harness::with_files(keymap, width, height, standard_files(), false)
    }

    /// A loader that keeps every file pending until [`Harness::release`].
    fn held(keymap: KeymapName, width: u16, height: u16) -> Harness {
        Harness::with_files(keymap, width, height, standard_files(), true)
    }

    fn with_files(
        keymap: KeymapName,
        width: u16,
        height: u16,
        files: Files,
        hold: bool,
    ) -> Harness {
        let mut model = ReviewModel::new();
        let changed: Vec<ChangedFile> = files.iter().map(|(path, _, _)| modified(path)).collect();
        model.refresh(&changed, &[], &[], &[]);
        let shared = Rc::new(RefCell::new(Shared {
            hold,
            ..Shared::default()
        }));
        for (path, left, right) in files {
            shared
                .borrow_mut()
                .contents
                .insert(PathBuf::from(path), (left, right));
        }
        let config = Config {
            keymap,
            ..Config::default()
        };
        let mut app = App::new(Setup {
            config,
            model,
            loader: Box::new(FakeLoader(Rc::clone(&shared))),
            size: (width, height),
            look: Look::default(),
        });
        app.poll();
        Harness {
            app,
            shared,
            width,
            height,
        }
    }

    /// Sends one event, then lets the loop take what finished loading.
    fn event(&mut self, event: Event) {
        self.app.handle(event);
        self.app.poll();
    }

    /// Presses the keys of `notation`, such as `ctrl+w h` or `alt+shift+down`, one after the
    /// other.
    fn keys(&mut self, notation: &str) {
        let sequence = KeySequence::parse(notation).expect("test notation is valid");
        for key in sequence.events() {
            self.event(terminal_key(*key));
        }
    }

    /// Types `text` one character at a time, as printable keys.
    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            let shift = c.is_uppercase();
            self.event(Event::Key(CtKeyEvent::new(
                CtKey::Char(c),
                if shift {
                    KeyModifiers::SHIFT
                } else {
                    KeyModifiers::NONE
                },
            )));
        }
    }

    fn click(&mut self, column: u16, row: u16) {
        self.event(Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }));
    }

    fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        self.event(Event::Resize(width, height));
    }

    /// Lets a pending file finish loading.
    fn release(&mut self, path: &str) {
        queue(&mut self.shared.borrow_mut(), Path::new(path));
        self.app.poll();
    }

    fn started(&self) -> Vec<PathBuf> {
        self.shared.borrow().started.clone()
    }

    /// The rendered screen, one string per row, trailing blanks removed.
    fn screen(&mut self) -> Vec<String> {
        let area = Rect::new(0, 0, self.width, self.height);
        let mut buf = Buffer::empty(area);
        self.app.render(&mut buf);
        (0..self.height)
            .map(|y| {
                let row: String = (0..self.width).map(|x| buf[(x, y)].symbol()).collect();
                row.trim_end().to_string()
            })
            .collect()
    }

    fn status(&mut self) -> String {
        self.screen().pop().unwrap_or_default()
    }

    fn open(&self) -> Option<String> {
        self.app.open_path().map(|p| p.display().to_string())
    }

    fn selected(&self) -> Option<String> {
        self.app
            .model
            .selected()
            .map(|entry| entry.path.display().to_string())
    }

    /// Moves the focus to the sidebar with the forward focus key of the keymap, from the right
    /// pane.
    fn focus_sidebar(&mut self, keymap: KeymapName) {
        match keymap {
            KeymapName::Meld => self.keys("ctrl+o"),
            KeymapName::Vim => self.keys("ctrl+w w"),
        }
        assert_eq!(self.app.focus(), Focus::Sidebar);
    }
}

const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

fn contains(screen: &[String], text: &str) -> bool {
    screen.iter().any(|row| row.contains(text))
}

fn non_blank(screen: &[String]) -> Vec<&String> {
    screen.iter().filter(|row| !row.trim().is_empty()).collect()
}

/// The next-file and previous-file keys of a keymap (D036).
fn file_keys(keymap: KeymapName) -> (&'static str, &'static str) {
    match keymap {
        KeymapName::Meld => ("alt+shift+down", "alt+shift+up"),
        KeymapName::Vim => ("] f", "[ f"),
    }
}

/// The toggle-sidebar key of a keymap (D036).
fn toggle_key(keymap: KeymapName) -> &'static str {
    match keymap {
        KeymapName::Meld => "ctrl+b",
        KeymapName::Vim => "-",
    }
}

// ---- AC1 ----

#[test]
fn ac1_starts_on_first_file_with_right_pane_focused_on_first_change() {
    // Given a review of three files with changes, when mend starts, then the first file is open,
    // the right pane has focus and the status line reads `file 1/3 · change 1/n`.
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        assert_eq!(h.selected().as_deref(), Some("a.rs"), "{keymap:?}");
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::RightPane, "{keymap:?}");
        assert_eq!(h.app.right_cursor_row(), 12, "{keymap:?}");
        assert!(
            h.status().contains("file 1/3 \u{b7} change 1/2"),
            "{keymap:?}: {}",
            h.status()
        );
    }
}

#[test]
fn ac1_reads_only_the_first_file_at_start() {
    // D034: a file's content is read when the file is first shown.
    let h = Harness::new(KeymapName::Meld, 120, 14);
    assert_eq!(h.started(), vec![PathBuf::from("a.rs")]);
}

#[test]
fn ac1_file_without_changes_starts_on_line_1() {
    for keymap in BOTH {
        let text = "one\ntwo\nthree\n".to_string();
        let files = vec![("x.rs", text.clone(), text)];
        let h = Harness::with_files(keymap, 120, 14, files, false);
        assert_eq!(h.open().as_deref(), Some("x.rs"), "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::RightPane, "{keymap:?}");
        assert_eq!(h.app.right_cursor_row(), 0, "{keymap:?}");
        assert_eq!(h.app.right_view_offset(), 0, "{keymap:?}");
    }
}

#[test]
fn ac1_first_file_is_the_first_of_the_sidebar_order() {
    // The sidebar sorts by path, whatever order the files were listed in.
    let files = vec![
        file("z.rs", 10, &[2]),
        file("m.rs", 10, &[4]),
        file("b.rs", 10, &[6]),
    ];
    let h = Harness::with_files(KeymapName::Meld, 120, 14, files, false);
    assert_eq!(h.selected().as_deref(), Some("b.rs"));
    assert_eq!(h.open().as_deref(), Some("b.rs"));
    assert_eq!(h.app.right_cursor_row(), 6);
}

// ---- AC2 ----

#[test]
fn ac2_first_change_line_is_placed_on_the_sync_row() {
    // 14 rows: 11 text rows, sync row 5; line 12 on it gives offset 7.
    let h = Harness::new(KeymapName::Meld, 120, 14);
    assert_eq!(h.app.right_cursor_row(), 12);
    assert_eq!(h.app.right_view_offset(), 7);
}

#[test]
fn ac2_sync_row_follows_the_height_of_the_panes() {
    // 20 rows: 17 text rows, sync row 8; line 12 on it gives offset 4.
    let h = Harness::new(KeymapName::Meld, 120, 20);
    assert_eq!(h.app.right_cursor_row(), 12);
    assert_eq!(h.app.right_view_offset(), 4);
}

#[test]
fn ac2_pane_is_clamped_at_the_top_of_the_file() {
    // b.rs: line 3 would need offset 3 - 5 < 0, so the pane stays at the top.
    let files = vec![file("b.rs", 30, &[3])];
    let h = Harness::with_files(KeymapName::Meld, 120, 14, files, false);
    assert_eq!(h.app.right_cursor_row(), 3);
    assert_eq!(h.app.right_view_offset(), 0);
}

#[test]
fn ac2_pane_is_clamped_at_the_end_of_the_file() {
    // c.rs: 30 lines, 11 text rows; line 28 would need offset 23, the last possible is 19.
    let files = vec![file("c.rs", 30, &[28])];
    let h = Harness::with_files(KeymapName::Meld, 120, 14, files.clone(), false);
    assert_eq!(h.app.right_cursor_row(), 28);
    assert_eq!(h.app.right_view_offset(), 19);
    // 20 rows: 17 text rows; line 28 would need offset 20, the last possible is 13.
    let h = Harness::with_files(KeymapName::Meld, 120, 20, files, false);
    assert_eq!(h.app.right_view_offset(), 13);
}

#[test]
fn ac2_drawing_keeps_the_offset() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    let _ = h.screen();
    assert_eq!(h.app.right_cursor_row(), 12);
    assert_eq!(h.app.right_view_offset(), 7);
}

#[test]
fn ac2_the_changed_line_is_drawn_on_the_sync_row() {
    // Text row 5 of the right pane is screen row 1 (border) + 5 = 6.
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    let screen = h.screen();
    assert!(screen[6].contains("LINE 12"), "{:?}", screen[6]);
}

// ---- AC3 ----

#[test]
fn ac3_focus_next_follows_screen_order_and_wraps() {
    // Sidebar, left pane, right pane, wrapping: from the right pane the next region is the sidebar.
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    for expected in [
        Focus::Sidebar,
        Focus::LeftPane,
        Focus::RightPane,
        Focus::Sidebar,
    ] {
        h.keys("ctrl+o");
        assert_eq!(h.app.focus(), expected);
    }
}

#[test]
fn ac3_focus_previous_follows_screen_order_and_wraps() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    for expected in [
        Focus::LeftPane,
        Focus::Sidebar,
        Focus::RightPane,
        Focus::LeftPane,
    ] {
        h.keys("ctrl+shift+o");
        assert_eq!(h.app.focus(), expected);
    }
}

#[test]
fn ac3_vim_focus_next_and_previous_follow_the_same_order() {
    let mut h = Harness::new(KeymapName::Vim, 120, 14);
    for expected in [Focus::Sidebar, Focus::LeftPane, Focus::RightPane] {
        h.keys("ctrl+w w");
        assert_eq!(h.app.focus(), expected);
    }
    for expected in [Focus::LeftPane, Focus::Sidebar, Focus::RightPane] {
        h.keys("ctrl+w shift+w");
        assert_eq!(h.app.focus(), expected);
    }
}

#[test]
fn ac3_hidden_sidebar_is_skipped_by_focus_next() {
    // 100 columns: the sidebar is hidden at start (D012).
    for keymap in BOTH {
        let next = match keymap {
            KeymapName::Meld => "ctrl+o",
            KeymapName::Vim => "ctrl+w w",
        };
        let mut h = Harness::new(keymap, 100, 14);
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden);
        for expected in [Focus::LeftPane, Focus::RightPane, Focus::LeftPane] {
            h.keys(next);
            assert_eq!(h.app.focus(), expected, "{keymap:?}");
        }
    }
}

#[test]
fn ac3_hidden_sidebar_is_skipped_by_focus_previous() {
    // Given a hidden sidebar, when focus-previous is pressed from the left pane, then the focus
    // goes to the right pane, not the sidebar.
    for keymap in BOTH {
        let (next, previous) = match keymap {
            KeymapName::Meld => ("ctrl+o", "ctrl+shift+o"),
            KeymapName::Vim => ("ctrl+w w", "ctrl+w shift+w"),
        };
        let mut h = Harness::new(keymap, 100, 14);
        h.keys(next);
        assert_eq!(h.app.focus(), Focus::LeftPane, "{keymap:?}");
        h.keys(previous);
        assert_eq!(h.app.focus(), Focus::RightPane, "{keymap:?}");
        h.keys(previous);
        assert_eq!(h.app.focus(), Focus::LeftPane, "{keymap:?}");
    }
}

#[test]
fn ac3_sidebar_hidden_by_toggle_is_skipped() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.keys("ctrl+b");
    assert_eq!(h.app.sidebar_placement(), Placement::Hidden);
    for expected in [Focus::LeftPane, Focus::RightPane, Focus::LeftPane] {
        h.keys("ctrl+o");
        assert_eq!(h.app.focus(), expected);
    }
}

#[test]
fn ac3_focus_actions_work_with_the_sidebar_focused() {
    // Global actions also work with the sidebar focused (D063).
    for keymap in BOTH {
        let (next, previous) = match keymap {
            KeymapName::Meld => ("ctrl+o", "ctrl+shift+o"),
            KeymapName::Vim => ("ctrl+w w", "ctrl+w shift+w"),
        };
        let mut h = Harness::new(keymap, 120, 14);
        h.focus_sidebar(keymap);
        h.keys(next);
        assert_eq!(h.app.focus(), Focus::LeftPane, "{keymap:?}");
        h.keys(previous);
        assert_eq!(h.app.focus(), Focus::Sidebar, "{keymap:?}");
        h.keys(previous);
        assert_eq!(h.app.focus(), Focus::RightPane, "{keymap:?}");
    }
}

// ---- AC4 ----

#[test]
fn ac4_vim_ctrl_w_h_moves_to_the_region_on_the_left() {
    let mut h = Harness::new(KeymapName::Vim, 120, 14);
    for expected in [Focus::LeftPane, Focus::Sidebar, Focus::Sidebar] {
        h.keys("ctrl+w h");
        assert_eq!(h.app.focus(), expected);
    }
}

#[test]
fn ac4_vim_ctrl_w_l_moves_to_the_region_on_the_right() {
    let mut h = Harness::new(KeymapName::Vim, 120, 14);
    h.focus_sidebar(KeymapName::Vim);
    for expected in [Focus::LeftPane, Focus::RightPane, Focus::RightPane] {
        h.keys("ctrl+w l");
        assert_eq!(h.app.focus(), expected);
    }
}

#[test]
fn ac4_vim_ctrl_w_h_stops_at_the_left_pane_when_the_sidebar_is_hidden() {
    let mut h = Harness::new(KeymapName::Vim, 100, 14);
    h.keys("ctrl+w h");
    assert_eq!(h.app.focus(), Focus::LeftPane);
    h.keys("ctrl+w h");
    assert_eq!(h.app.focus(), Focus::LeftPane);
    h.keys("ctrl+w l");
    assert_eq!(h.app.focus(), Focus::RightPane);
}

#[test]
fn ac4_meld_ctrl_o_moves_forward_and_ctrl_shift_o_backward() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.keys("ctrl+o");
    assert_eq!(h.app.focus(), Focus::Sidebar);
    h.keys("ctrl+o");
    assert_eq!(h.app.focus(), Focus::LeftPane);
    h.keys("ctrl+shift+o");
    assert_eq!(h.app.focus(), Focus::Sidebar);
    h.keys("ctrl+shift+o");
    assert_eq!(h.app.focus(), Focus::RightPane);
}

#[test]
fn ac4_meld_ctrl_o_alone_reaches_every_region() {
    // Where the terminal cannot send ctrl+shift+o, it sends ctrl+o, which cycles forward.
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    let mut seen = Vec::new();
    for _ in 0..3 {
        h.keys("ctrl+o");
        seen.push(h.app.focus());
    }
    for region in [Focus::Sidebar, Focus::LeftPane, Focus::RightPane] {
        assert!(seen.contains(&region), "{region:?} not reached: {seen:?}");
    }
    let mut h = Harness::new(KeymapName::Meld, 100, 14);
    let mut seen = Vec::new();
    for _ in 0..2 {
        h.keys("ctrl+o");
        seen.push(h.app.focus());
    }
    for region in [Focus::LeftPane, Focus::RightPane] {
        assert!(seen.contains(&region), "{region:?} not reached: {seen:?}");
    }
}

// ---- AC5 ----

#[test]
fn ac5_up_and_down_move_the_selection_without_opening() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        h.focus_sidebar(keymap);
        h.keys("down");
        assert_eq!(h.selected().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
        h.keys("down");
        assert_eq!(h.selected().as_deref(), Some("c.rs"), "{keymap:?}");
        h.keys("down");
        assert_eq!(h.selected().as_deref(), Some("c.rs"), "{keymap:?}");
        h.keys("up");
        assert_eq!(h.selected().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::Sidebar, "{keymap:?}");
    }
}

#[test]
fn ac5_k_and_j_move_the_selection() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        h.focus_sidebar(keymap);
        h.keys("j");
        assert_eq!(h.selected().as_deref(), Some("b.rs"), "{keymap:?}");
        h.keys("j");
        assert_eq!(h.selected().as_deref(), Some("c.rs"), "{keymap:?}");
        h.keys("k");
        assert_eq!(h.selected().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
    }
}

#[test]
fn ac5_home_and_end_select_the_first_and_last_file() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        h.focus_sidebar(keymap);
        h.keys("end");
        assert_eq!(h.selected().as_deref(), Some("c.rs"), "{keymap:?}");
        h.keys("home");
        assert_eq!(h.selected().as_deref(), Some("a.rs"), "{keymap:?}");
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
    }
}

#[test]
fn ac5_g_and_shift_g_select_the_first_and_last_file() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        h.focus_sidebar(keymap);
        h.keys("G");
        assert_eq!(h.selected().as_deref(), Some("c.rs"), "{keymap:?}");
        h.keys("g");
        assert_eq!(h.selected().as_deref(), Some("a.rs"), "{keymap:?}");
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
    }
}

#[test]
fn ac5_enter_opens_the_selected_file_and_focuses_the_right_pane() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        h.focus_sidebar(keymap);
        h.keys("j");
        h.keys("enter");
        assert_eq!(h.open().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.selected().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::RightPane, "{keymap:?}");
        // A docked sidebar stays.
        assert_eq!(h.app.sidebar_placement(), Placement::Docked, "{keymap:?}");
        assert!(
            h.status().contains("file 2/3 \u{b7} change 1/1"),
            "{keymap:?}"
        );
    }
}

#[test]
fn ac5_enter_hides_a_floating_sidebar() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 100, 14);
        h.keys(toggle_key(keymap));
        assert_eq!(h.app.sidebar_placement(), Placement::Floating, "{keymap:?}");
        h.focus_sidebar(keymap);
        h.keys("j");
        h.keys("enter");
        assert_eq!(h.open().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::RightPane, "{keymap:?}");
    }
}

#[test]
fn ac5_esc_closes_a_floating_sidebar() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 100, 14);
        h.keys(toggle_key(keymap));
        h.focus_sidebar(keymap);
        h.keys("esc");
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
    }
}

#[test]
fn ac5_esc_leaves_a_docked_sidebar_alone() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        h.focus_sidebar(keymap);
        h.keys("esc");
        assert_eq!(h.app.sidebar_placement(), Placement::Docked, "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::Sidebar, "{keymap:?}");
    }
}

// ---- AC6 ----

#[test]
fn ac6_next_file_selects_and_opens_the_next_file_in_the_start_up_state() {
    for keymap in BOTH {
        let (next, _) = file_keys(keymap);
        let mut h = Harness::new(keymap, 120, 14);
        h.keys(next);
        assert_eq!(h.selected().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.open().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::RightPane, "{keymap:?}");
        assert_eq!(h.app.right_cursor_row(), 3, "{keymap:?}");
        assert_eq!(h.app.right_view_offset(), 0, "{keymap:?}");
        assert!(
            h.status().contains("file 2/3 \u{b7} change 1/1"),
            "{keymap:?}"
        );
        h.keys(next);
        assert_eq!(h.open().as_deref(), Some("c.rs"), "{keymap:?}");
        assert_eq!(h.app.right_cursor_row(), 28, "{keymap:?}");
        assert_eq!(h.app.right_view_offset(), 19, "{keymap:?}");
    }
}

#[test]
fn ac6_previous_file_selects_and_opens_the_previous_file() {
    for keymap in BOTH {
        let (next, previous) = file_keys(keymap);
        let mut h = Harness::new(keymap, 120, 14);
        h.keys(next);
        h.keys(next);
        h.keys(previous);
        assert_eq!(h.selected().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.open().as_deref(), Some("b.rs"), "{keymap:?}");
        h.keys(previous);
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
        assert_eq!(h.app.right_cursor_row(), 12, "{keymap:?}");
        assert_eq!(h.app.right_view_offset(), 7, "{keymap:?}");
    }
}

#[test]
fn ac6_next_file_from_the_left_pane_ends_in_the_start_up_state() {
    for keymap in BOTH {
        let (next, _) = file_keys(keymap);
        let mut h = Harness::new(keymap, 120, 14);
        match keymap {
            KeymapName::Meld => h.keys("ctrl+shift+o"),
            KeymapName::Vim => h.keys("ctrl+w h"),
        }
        assert_eq!(h.app.focus(), Focus::LeftPane, "{keymap:?}");
        h.keys(next);
        assert_eq!(h.open().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::RightPane, "{keymap:?}");
        assert_eq!(h.app.right_cursor_row(), 3, "{keymap:?}");
    }
}

#[test]
fn ac6_files_are_read_when_first_shown() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.keys("alt+shift+down");
    assert_eq!(
        h.started(),
        vec![PathBuf::from("a.rs"), PathBuf::from("b.rs")]
    );
}

#[test]
fn ac6_next_file_works_with_the_sidebar_focused() {
    // Global actions also work with the sidebar focused (D063).
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.focus_sidebar(KeymapName::Meld);
    h.keys("alt+shift+down");
    assert_eq!(h.selected().as_deref(), Some("b.rs"));
    assert_eq!(h.open().as_deref(), Some("b.rs"));
}

// ---- AC7 ----

#[test]
fn ac7_toggle_hides_and_shows_a_docked_sidebar() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        assert_eq!(h.app.sidebar_placement(), Placement::Docked, "{keymap:?}");
        assert!(h.screen()[0].contains("files"), "{keymap:?}");
        h.keys(toggle_key(keymap));
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        assert!(!h.screen()[0].contains("files"), "{keymap:?}");
        h.keys(toggle_key(keymap));
        assert_eq!(h.app.sidebar_placement(), Placement::Docked, "{keymap:?}");
        assert!(h.screen()[0].contains("files"), "{keymap:?}");
    }
}

#[test]
fn ac7_toggle_on_a_narrow_terminal_shows_the_sidebar_over_the_comparison() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 100, 14);
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        h.keys(toggle_key(keymap));
        assert_eq!(h.app.sidebar_placement(), Placement::Floating, "{keymap:?}");
        assert!(h.screen()[0].contains("files"), "{keymap:?}");
        h.keys(toggle_key(keymap));
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
    }
}

#[test]
fn ac7_toggle_leaves_focus_on_the_pane() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.keys("ctrl+b");
    assert_eq!(h.app.focus(), Focus::RightPane);
    h.keys("ctrl+b");
    assert_eq!(h.app.focus(), Focus::RightPane);
}

// ---- AC8 ----

#[test]
fn ac8_quit_without_unsaved_edits_exits_with_zero() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    assert_eq!(h.app.exit_code(), None);
    h.keys("ctrl+q");
    assert_eq!(h.app.exit_code(), Some(0));
}

#[test]
fn ac8_vim_q_and_qa_without_unsaved_edits_exit_with_zero() {
    for command in [":q", ":qa"] {
        let mut h = Harness::new(KeymapName::Vim, 120, 14);
        h.typed(command);
        assert_eq!(h.app.exit_code(), None, "{command} runs only on enter");
        h.keys("enter");
        assert_eq!(h.app.exit_code(), Some(0), "{command}");
    }
}

#[test]
fn ac8_quit_works_with_the_sidebar_focused() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.focus_sidebar(KeymapName::Meld);
    h.keys("ctrl+q");
    assert_eq!(h.app.exit_code(), Some(0));
}

#[test]
fn ac8_quit_with_unsaved_edits_opens_the_prompt() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.app.set_unsaved(true);
    h.keys("ctrl+q");
    assert_eq!(h.app.exit_code(), None);
    assert!(h.status().contains(QUIT_PROMPT), "{}", h.status());
}

#[test]
fn ac8_vim_q_and_qa_with_unsaved_edits_open_the_prompt() {
    for command in [":q", ":qa"] {
        let mut h = Harness::new(KeymapName::Vim, 120, 14);
        h.app.set_unsaved(true);
        h.typed(command);
        h.keys("enter");
        assert_eq!(h.app.exit_code(), None, "{command}");
        assert!(
            h.status().contains(QUIT_PROMPT),
            "{command}: {}",
            h.status()
        );
    }
}

#[test]
fn ac8_d_in_the_prompt_quits_discarding_with_zero() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.app.set_unsaved(true);
    h.keys("ctrl+q");
    h.keys("d");
    assert_eq!(h.app.exit_code(), Some(0));
}

#[test]
fn ac8_c_and_esc_cancel_the_prompt() {
    for answer in ["c", "esc"] {
        let mut h = Harness::new(KeymapName::Meld, 120, 14);
        h.app.set_unsaved(true);
        h.keys("ctrl+q");
        h.keys(answer);
        assert_eq!(h.app.exit_code(), None, "{answer}");
        assert!(!h.status().contains("unsaved"), "{answer}: {}", h.status());
        assert!(h.status().contains("file 1/3"), "{answer}: {}", h.status());
        // The application goes on: the prompt can be opened again.
        h.keys("ctrl+q");
        assert!(h.status().contains(QUIT_PROMPT), "{answer}");
    }
}

#[test]
fn ac8_enter_alone_does_nothing_in_the_prompt() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.app.set_unsaved(true);
    h.keys("ctrl+q");
    h.keys("enter");
    assert_eq!(h.app.exit_code(), None);
    assert!(h.status().contains(QUIT_PROMPT), "{}", h.status());
    // The edits are still there to be saved or discarded.
    h.keys("d");
    assert_eq!(h.app.exit_code(), Some(0));
}

#[test]
fn ac8_keys_that_answer_nothing_leave_the_prompt_open() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.app.set_unsaved(true);
    h.keys("ctrl+q");
    h.keys("x");
    assert_eq!(h.app.exit_code(), None);
    assert!(h.status().contains(QUIT_PROMPT), "{}", h.status());
}

#[test]
fn ac8_quit_bang_commands_quit_at_once_discarding() {
    for command in [":q!", ":qa!"] {
        let mut h = Harness::new(KeymapName::Vim, 120, 14);
        h.app.set_unsaved(true);
        h.typed(command);
        h.keys("enter");
        assert_eq!(h.app.exit_code(), Some(0), "{command}");
    }
}

// ---- AC9 ----

#[test]
fn ac9_a_terminal_below_40_columns_shows_only_the_notice() {
    let mut h = Harness::new(KeymapName::Meld, 39, 20);
    let screen = h.screen();
    let rows = non_blank(&screen);
    assert_eq!(rows.len(), 1, "{screen:#?}");
    assert!(rows[0].contains("terminal too small"), "{screen:#?}");
}

#[test]
fn ac9_a_terminal_below_8_rows_shows_only_the_notice() {
    let mut h = Harness::new(KeymapName::Meld, 120, 7);
    let screen = h.screen();
    let rows = non_blank(&screen);
    assert_eq!(rows.len(), 1, "{screen:#?}");
    assert!(rows[0].contains("terminal too small"), "{screen:#?}");
}

#[test]
fn ac9_forty_columns_by_eight_rows_is_large_enough() {
    let mut h = Harness::new(KeymapName::Meld, 40, 8);
    let screen = h.screen();
    assert!(!contains(&screen, "terminal too small"), "{screen:#?}");
    assert!(contains(&screen, "file 1/3"), "{screen:#?}");
}

#[test]
fn ac9_a_resize_makes_the_screen_large_enough_again() {
    let mut h = Harness::new(KeymapName::Meld, 39, 20);
    assert!(contains(&h.screen(), "terminal too small"));
    h.resize(80, 24);
    let screen = h.screen();
    assert!(!contains(&screen, "terminal too small"), "{screen:#?}");
    assert!(contains(&screen, "file 1/3"), "{screen:#?}");
}

#[test]
fn ac9_a_resize_can_make_the_screen_too_small() {
    let mut h = Harness::new(KeymapName::Meld, 80, 24);
    assert!(!contains(&h.screen(), "terminal too small"));
    h.resize(80, 7);
    let screen = h.screen();
    let rows = non_blank(&screen);
    assert_eq!(rows.len(), 1, "{screen:#?}");
    assert!(rows[0].contains("terminal too small"), "{screen:#?}");
}

#[test]
fn ac9_a_resize_across_the_sidebar_threshold_applies_the_start_rule() {
    // D012: crossing 120 columns shows or hides the sidebar as at start.
    let mut h = Harness::new(KeymapName::Meld, 100, 14);
    assert_eq!(h.app.sidebar_placement(), Placement::Hidden);
    h.resize(120, 14);
    assert_eq!(h.app.sidebar_placement(), Placement::Docked);
    assert!(h.screen()[0].contains("files"));
    h.resize(100, 14);
    assert_eq!(h.app.sidebar_placement(), Placement::Hidden);
}

#[test]
fn ac9_a_resize_that_stays_on_one_side_of_the_threshold_keeps_a_manual_toggle() {
    let mut h = Harness::new(KeymapName::Meld, 130, 14);
    h.keys("ctrl+b");
    assert_eq!(h.app.sidebar_placement(), Placement::Hidden);
    h.resize(150, 20);
    assert_eq!(h.app.sidebar_placement(), Placement::Hidden);
}

// ---- AC10 ----

#[test]
fn ac10_the_pane_shows_loading_until_the_content_arrives() {
    let mut h = Harness::held(KeymapName::Meld, 120, 14);
    let screen = h.screen();
    assert!(contains(&screen, "loading\u{2026}"), "{screen:#?}");
    // The sidebar is already there.
    assert!(contains(&screen, "a.rs"), "{screen:#?}");
    h.release("a.rs");
    let screen = h.screen();
    assert!(!contains(&screen, "loading\u{2026}"), "{screen:#?}");
    assert!(contains(&screen, "LINE 12"), "{screen:#?}");
}

#[test]
fn ac10_keys_are_handled_and_the_screen_redrawn_while_loading() {
    let mut h = Harness::held(KeymapName::Meld, 120, 14);
    let _ = h.screen();
    h.keys("ctrl+o");
    assert_eq!(h.app.focus(), Focus::Sidebar);
    h.keys("down");
    assert_eq!(h.selected().as_deref(), Some("b.rs"));
    h.keys("ctrl+b");
    assert_eq!(h.app.sidebar_placement(), Placement::Hidden);
    let screen = h.screen();
    assert!(contains(&screen, "loading\u{2026}"), "{screen:#?}");
    assert!(!screen[0].contains("files"), "{screen:#?}");
}

#[test]
fn ac10_a_resize_while_loading_is_redrawn() {
    let mut h = Harness::held(KeymapName::Meld, 120, 14);
    h.resize(100, 12);
    let screen = h.screen();
    assert_eq!(screen.len(), 12);
    assert!(contains(&screen, "loading\u{2026}"), "{screen:#?}");
}

#[test]
fn ac10_the_arrived_content_takes_the_start_up_state() {
    let mut h = Harness::held(KeymapName::Meld, 120, 14);
    h.release("a.rs");
    assert_eq!(h.app.right_cursor_row(), 12);
    assert_eq!(h.app.right_view_offset(), 7);
    assert_eq!(h.app.focus(), Focus::RightPane);
    assert!(
        h.status().contains("file 1/3 \u{b7} change 1/2"),
        "{}",
        h.status()
    );
}

#[test]
fn ac10_a_file_opened_while_another_loads_shows_loading_until_its_own_content_arrives() {
    let mut h = Harness::held(KeymapName::Meld, 120, 14);
    h.release("a.rs");
    h.keys("alt+shift+down");
    assert_eq!(h.open().as_deref(), Some("b.rs"));
    assert!(contains(&h.screen(), "loading\u{2026}"));
    h.release("b.rs");
    let screen = h.screen();
    assert!(!contains(&screen, "loading\u{2026}"), "{screen:#?}");
    assert_eq!(h.app.right_cursor_row(), 3);
}

// ---- AC11 ----

#[test]
fn ac11_next_file_on_the_last_file_reports_last_file() {
    for keymap in BOTH {
        let (next, _) = file_keys(keymap);
        let mut h = Harness::new(keymap, 120, 14);
        h.keys(next);
        h.keys(next);
        assert_eq!(h.open().as_deref(), Some("c.rs"), "{keymap:?}");
        assert!(!h.status().contains("last file"), "{keymap:?}");
        h.keys(next);
        assert_eq!(h.open().as_deref(), Some("c.rs"), "{keymap:?}");
        assert_eq!(h.selected().as_deref(), Some("c.rs"), "{keymap:?}");
        assert!(
            h.status().contains("last file"),
            "{keymap:?}: {}",
            h.status()
        );
    }
}

#[test]
fn ac11_previous_file_on_the_first_file_reports_first_file() {
    for keymap in BOTH {
        let (_, previous) = file_keys(keymap);
        let mut h = Harness::new(keymap, 120, 14);
        h.keys(previous);
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
        assert_eq!(h.selected().as_deref(), Some("a.rs"), "{keymap:?}");
        assert!(
            h.status().contains("first file"),
            "{keymap:?}: {}",
            h.status()
        );
    }
}

#[test]
fn ac11_neither_wraps_around() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.keys("alt+shift+up");
    assert_eq!(h.open().as_deref(), Some("a.rs"));
    h.keys("alt+shift+down");
    h.keys("alt+shift+down");
    h.keys("alt+shift+down");
    assert_eq!(h.open().as_deref(), Some("c.rs"));
    assert_eq!(h.app.right_cursor_row(), 28);
}

#[test]
fn ac11_the_message_goes_at_the_next_key() {
    // Information messages last until the next key press (D050).
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.keys("alt+shift+up");
    assert!(h.status().contains("first file"));
    h.keys("ctrl+o");
    assert!(!h.status().contains("first file"), "{}", h.status());
}

#[test]
fn ac11_a_single_file_is_both_first_and_last() {
    let files = vec![file("a.rs", 10, &[2])];
    let mut h = Harness::with_files(KeymapName::Meld, 120, 14, files, false);
    h.keys("alt+shift+down");
    assert!(h.status().contains("last file"), "{}", h.status());
    h.keys("alt+shift+up");
    assert!(h.status().contains("first file"), "{}", h.status());
}

// ---- AC12 ----

#[test]
fn ac12_hiding_a_focused_docked_sidebar_focuses_the_right_pane() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        h.focus_sidebar(keymap);
        h.keys(toggle_key(keymap));
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::RightPane, "{keymap:?}");
    }
}

#[test]
fn ac12_hiding_a_focused_floating_sidebar_focuses_the_right_pane() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 100, 14);
        h.keys(toggle_key(keymap));
        h.focus_sidebar(keymap);
        h.keys(toggle_key(keymap));
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::RightPane, "{keymap:?}");
    }
}

#[test]
fn ac12_hiding_the_sidebar_from_the_left_pane_keeps_the_focus_there() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.keys("ctrl+shift+o");
    assert_eq!(h.app.focus(), Focus::LeftPane);
    h.keys("ctrl+b");
    assert_eq!(h.app.sidebar_placement(), Placement::Hidden);
    assert_eq!(h.app.focus(), Focus::LeftPane);
}

#[test]
fn ac12_enter_on_a_row_of_a_floating_sidebar_opens_the_file_and_hides_it() {
    let mut h = Harness::new(KeymapName::Meld, 100, 14);
    h.keys("ctrl+b");
    h.focus_sidebar(KeymapName::Meld);
    h.keys("end");
    h.keys("enter");
    assert_eq!(h.open().as_deref(), Some("c.rs"));
    assert_eq!(h.app.sidebar_placement(), Placement::Hidden);
    assert_eq!(h.app.focus(), Focus::RightPane);
    assert_eq!(h.app.right_cursor_row(), 28);
}

#[test]
fn ac12_a_click_on_a_row_of_a_floating_sidebar_opens_the_file_and_hides_it() {
    let mut h = Harness::new(KeymapName::Meld, 100, 14);
    h.keys("ctrl+b");
    assert_eq!(h.app.sidebar_placement(), Placement::Floating);
    let screen = h.screen();
    let row = screen
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, text)| text.chars().take(40).collect::<String>().contains("b.rs"))
        .map(|(y, _)| y)
        .unwrap_or_else(|| panic!("no sidebar row for b.rs: {screen:#?}"));
    h.click(3, u16::try_from(row).expect("row fits"));
    assert_eq!(h.open().as_deref(), Some("b.rs"));
    assert_eq!(h.selected().as_deref(), Some("b.rs"));
    assert_eq!(h.app.sidebar_placement(), Placement::Hidden);
    assert_eq!(h.app.focus(), Focus::RightPane);
}

/// The screen row of the docked sidebar that lists `path`.
fn sidebar_row(h: &mut Harness, path: &str) -> u16 {
    let screen = h.screen();
    let row = screen
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, text)| text.chars().take(30).collect::<String>().contains(path))
        .map(|(y, _)| y)
        .unwrap_or_else(|| panic!("no sidebar row for {path}: {screen:#?}"));
    u16::try_from(row).expect("row fits")
}

#[test]
fn ac8_a_click_on_a_sidebar_row_behind_the_quit_prompt_changes_nothing() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.app.set_unsaved(true);
    let row = sidebar_row(&mut h, "b.rs");
    h.keys("ctrl+q");
    h.click(3, row);
    assert_eq!(h.open().as_deref(), Some("a.rs"));
    assert_eq!(h.selected().as_deref(), Some("a.rs"));
    assert_eq!(h.app.focus(), Focus::RightPane);
    assert!(h.status().contains(QUIT_PROMPT), "{}", h.status());
    // The prompt still answers.
    h.keys("d");
    assert_eq!(h.app.exit_code(), Some(0));
}

#[test]
fn ac12_a_click_on_a_sidebar_row_while_the_command_line_is_open_changes_nothing() {
    let mut h = Harness::new(KeymapName::Vim, 120, 14);
    let row = sidebar_row(&mut h, "b.rs");
    h.typed(":q");
    h.click(3, row);
    assert_eq!(h.open().as_deref(), Some("a.rs"));
    assert_eq!(h.selected().as_deref(), Some("a.rs"));
    // The command typed so far still runs.
    h.keys("enter");
    assert_eq!(h.app.exit_code(), Some(0));
}

// ---- AC13 ----

#[test]
fn ac13_quitting_without_unsaved_edits_works_on_a_too_small_terminal() {
    let mut h = Harness::new(KeymapName::Meld, 80, 7);
    h.keys("ctrl+q");
    assert_eq!(h.app.exit_code(), Some(0));
}

#[test]
fn ac13_the_quit_prompt_is_on_the_last_row_below_the_notice() {
    let mut h = Harness::new(KeymapName::Meld, 80, 24);
    h.app.set_unsaved(true);
    h.resize(80, 7);
    h.keys("ctrl+q");
    assert_eq!(h.app.exit_code(), None);
    let screen = h.screen();
    let notice = screen
        .iter()
        .position(|row| row.contains("terminal too small"))
        .unwrap_or_else(|| panic!("no notice: {screen:#?}"));
    assert!(notice < screen.len() - 1, "{screen:#?}");
    assert!(
        screen[screen.len() - 1].contains(QUIT_PROMPT),
        "{screen:#?}"
    );
    assert_eq!(non_blank(&screen).len(), 2, "{screen:#?}");
}

#[test]
fn ac13_d_quits_discarding_on_a_too_small_terminal() {
    let mut h = Harness::new(KeymapName::Meld, 80, 7);
    h.app.set_unsaved(true);
    h.keys("ctrl+q");
    h.keys("d");
    assert_eq!(h.app.exit_code(), Some(0));
}

#[test]
fn ac13_c_and_esc_cancel_on_a_too_small_terminal() {
    for answer in ["c", "esc"] {
        let mut h = Harness::new(KeymapName::Meld, 80, 7);
        h.app.set_unsaved(true);
        h.keys("ctrl+q");
        h.keys(answer);
        assert_eq!(h.app.exit_code(), None, "{answer}");
        let screen = h.screen();
        assert!(!contains(&screen, "unsaved"), "{answer}: {screen:#?}");
        assert!(
            contains(&screen, "terminal too small"),
            "{answer}: {screen:#?}"
        );
    }
}

#[test]
fn ac13_enter_does_nothing_on_a_too_small_terminal() {
    let mut h = Harness::new(KeymapName::Meld, 80, 7);
    h.app.set_unsaved(true);
    h.keys("ctrl+q");
    h.keys("enter");
    assert_eq!(h.app.exit_code(), None);
    assert!(h.status().contains(QUIT_PROMPT), "{}", h.status());
}

// ---- AC14 ----

const FIRST_EDIT: &str = "edit one";
const SECOND_EDIT: &str = "edit two";

/// Edits a.rs twice, each as one undo step; returns the text after the first edit and after
/// the second.
fn edit_twice(h: &mut Harness) -> (String, String) {
    let original = h.app.right_text();
    let after_first = original.replacen("line 0", FIRST_EDIT, 1);
    let after_second = after_first.replacen("line 1\n", &format!("{SECOND_EDIT}\n"), 1);
    for text in [&after_first, &after_second] {
        h.app.edit_right(|state| {
            state.capture();
            state.lines = Lines::from(text.as_str());
        });
    }
    h.app.set_unsaved(true);
    (after_first, after_second)
}

#[test]
fn ac14_the_edited_text_survives_switching_to_another_file_and_back() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    let (_, edited) = edit_twice(&mut h);
    assert_eq!(h.app.right_text(), edited);
    h.keys("alt+shift+down");
    assert_eq!(h.open().as_deref(), Some("b.rs"));
    assert_ne!(h.app.right_text(), edited);
    h.keys("alt+shift+up");
    assert_eq!(h.open().as_deref(), Some("a.rs"));
    assert_eq!(h.app.right_text(), edited);
}

#[test]
fn ac14_one_undo_after_returning_reverts_only_the_last_edit() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    let (first, second) = edit_twice(&mut h);
    h.keys("alt+shift+down");
    h.keys("alt+shift+up");
    assert_eq!(h.app.right_text(), second);
    h.app.edit_right(|state| state.undo());
    assert_eq!(h.app.right_text(), first);
}

#[test]
fn ac14_the_unsaved_mark_survives_in_the_sidebar_and_the_title() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    edit_twice(&mut h);
    h.keys("alt+shift+down");
    // While another file is open the sidebar row of a.rs keeps its mark and b.rs has none.
    let screen = h.screen();
    let row_a = screen
        .iter()
        .find(|r| r.contains("M a.rs"))
        .expect("row of a.rs");
    let row_b = screen
        .iter()
        .find(|r| r.contains("M b.rs"))
        .expect("row of b.rs");
    assert!(row_a.contains('\u{25cf}'), "{screen:#?}");
    assert!(!row_b.contains('\u{25cf}'), "{screen:#?}");
    assert!(!screen[0].contains("working tree \u{25cf}"), "{screen:#?}");
    h.keys("alt+shift+up");
    let screen = h.screen();
    let row_a = screen
        .iter()
        .find(|r| r.contains("M a.rs"))
        .expect("row of a.rs");
    assert!(row_a.contains('\u{25cf}'), "{screen:#?}");
    assert!(screen[0].contains("working tree \u{25cf}"), "{screen:#?}");
}

#[test]
fn ac14_the_quit_prompt_counts_the_file_left_behind() {
    // The edited file is not the open one, and quitting still asks (D017).
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    edit_twice(&mut h);
    h.keys("alt+shift+down");
    h.keys("ctrl+q");
    assert_eq!(h.app.exit_code(), None);
    assert!(h.status().contains(QUIT_PROMPT), "{}", h.status());
}

#[test]
fn ac14_the_start_up_state_does_not_replace_a_kept_buffer() {
    // Returning to a file keeps its buffer, so the file is not read again.
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    edit_twice(&mut h);
    h.keys("alt+shift+down");
    h.keys("alt+shift+up");
    assert_eq!(
        h.started(),
        vec![PathBuf::from("a.rs"), PathBuf::from("b.rs")]
    );
}

// ---- M4 exit check: the terminal cursor in the focused pane (Q212, D063) ----

/// Draws the screen and returns the buffer, for reading cells at the cursor's position.
fn drawn(h: &mut Harness) -> Buffer {
    let mut buf = Buffer::empty(Rect::new(0, 0, h.width, h.height));
    h.app.render(&mut buf);
    buf
}

/// The text of `buf` on row `y` from column `x`, `len` cells long.
fn text_at(buf: &Buffer, x: u16, y: u16, len: u16) -> String {
    (x..x + len).map(|x| buf[(x, y)].symbol()).collect()
}

#[test]
fn q212_the_terminal_cursor_is_at_the_right_pane_cursor_at_start() {
    // At start the right pane has focus with its cursor at column 0 of line 13 (`LINE 12`): the
    // terminal cursor is on that line's first character, inside the right pane.
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        let buf = drawn(&mut h);
        let (x, y) = h
            .app
            .cursor_position()
            .expect("a cursor in the focused pane");
        let right = h.app.layout().right;
        assert!(x > right.x && x < right.right() - 1, "{keymap:?}: x {x}");
        assert!(y > right.y && y < right.bottom() - 1, "{keymap:?}: y {y}");
        assert_eq!(text_at(&buf, x, y, 7), "LINE 12", "{keymap:?}");
    }
}

#[test]
fn q212_the_terminal_cursor_follows_the_focus_to_the_left_pane() {
    let mut h = Harness::new(KeymapName::Vim, 120, 14);
    h.keys("ctrl+w h");
    assert_eq!(h.app.focus(), Focus::LeftPane);
    let buf = drawn(&mut h);
    let (x, y) = h
        .app
        .cursor_position()
        .expect("a cursor in the focused pane");
    let left = h.app.layout().left;
    assert!(x > left.x && x < left.right() - 1, "x {x}");
    assert!(y > left.y && y < left.bottom() - 1, "y {y}");
    assert_eq!(text_at(&buf, x, y, 4), "line");
}

#[test]
fn q212_no_terminal_cursor_while_the_sidebar_has_focus() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 120, 14);
        h.focus_sidebar(keymap);
        drawn(&mut h);
        assert_eq!(h.app.cursor_position(), None, "{keymap:?}");
    }
}

#[test]
fn q212_no_terminal_cursor_while_a_prompt_is_open() {
    // The go-to-line prompt (meld) and the command line (vim) draw their own cursor on the status
    // line.
    for (keymap, key) in [(KeymapName::Meld, "ctrl+l"), (KeymapName::Vim, ":")] {
        let mut h = Harness::new(keymap, 120, 14);
        h.keys(key);
        drawn(&mut h);
        assert_eq!(h.app.cursor_position(), None, "{keymap:?}");
    }
}

#[test]
fn q212_no_terminal_cursor_on_a_terminal_too_small() {
    let mut h = Harness::new(KeymapName::Meld, 120, 14);
    h.resize(30, 6);
    drawn(&mut h);
    assert_eq!(h.app.cursor_position(), None);
}

#[test]
fn q212_no_terminal_cursor_under_a_floating_sidebar() {
    // At 100 columns the toggle floats the sidebar over the comparison, the right pane keeping
    // the focus; moving the focus on through the sidebar to the left pane leaves the sidebar open
    // over the left pane's cursor, which is then not shown.
    let mut h = Harness::new(KeymapName::Meld, 100, 14);
    h.keys(toggle_key(KeymapName::Meld));
    assert_eq!(h.app.sidebar.placement(), Placement::Floating);
    h.keys("ctrl+o");
    assert_eq!(h.app.focus(), Focus::Sidebar);
    h.keys("ctrl+o");
    assert_eq!(h.app.focus(), Focus::LeftPane);
    assert_eq!(h.app.sidebar.placement(), Placement::Floating);
    drawn(&mut h);
    assert_eq!(h.app.cursor_position(), None);
}
