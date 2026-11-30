//! S050 tests: change navigation and taking changes (AC1 to AC13; D006, D021, D036, D043, D045,
//! D046, D056, D063).
//!
//! The application is driven with key events the way the loop drives it (an event, `poll`, a
//! draw) and its buffers, cursors, offsets and rendered status line are read back.
//!
//! Geometry, worked out by hand. A screen `h` rows high has `h - 1` rows of panes and `h - 3` text
//! rows inside their borders; the sync row is text row `(h - 3) / 2` (D045):
//!
//! | screen rows | text rows | sync row |
//! |-------------|-----------|----------|
//! | 14          | 11        | 5        |
//! | 20          | 17        | 8        |
//!
//! The files (lines are `line 0`, `line 1`, ...; a changed line reads `LINE n`):
//!
//! * [`numbered`]`(40, &[10, 20, 30])`: 40 lines on both sides, three one-line changes. The right
//!   cursor starts on the first change (row 10, D061).
//! * [`gap`]: 20 lines on the left; the right side has two extra lines `ins a`, `ins b` after
//!   `line 9`, so the change is left `[10, 10)` against right `[10, 12)`: nothing on the left.
//! * [`top_gap`]: the left side's 20 lines; the right side has `ins a`, `ins b` first and
//!   `line 15` as `LINE 15`: changes left `[0, 0)` / right `[0, 2)` and left `[15, 16)` / right
//!   `[17, 18)`.
//! * [`replaced`]: 20 common lines, then 10 lines `old i` on the left against 4 lines `new i` on
//!   the right (left `[20, 30)`, right `[20, 24)`), then 20 common lines.

use std::path::{Path, PathBuf};

use crossterm::event::{Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers};
use edtui::{EditorMode, Index2};
use mend_core::compare::Side;
use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile, SubmoduleSummary};
use mend_core::keymap::{Focus, KeyCode, KeyEvent, KeySequence};
use mend_core::review::{ReadOnlyReason, ReviewModel};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{App, Look, Setup, SideNames};
use crate::app::loader::{Loaded, Loader, Placeholder, Unshown};
use crate::ui::summary::Summary;

const WIDTH: u16 = 120;
const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];
const DASH: &str = "\u{2013}";

/// A loader that answers every start at once, with text or with a placeholder.
struct Instant {
    left: String,
    right: String,
    right_read_only: Option<ReadOnlyReason>,
    placeholder: Option<Placeholder>,
    loaded: Vec<Loaded>,
    unshown: Vec<Unshown>,
}

impl Loader for Instant {
    fn start(&mut self, path: &Path) {
        if let Some(placeholder) = &self.placeholder {
            self.unshown.push(Unshown {
                path: path.to_path_buf(),
                placeholder: placeholder.clone(),
            });
            return;
        }
        self.loaded.push(Loaded {
            path: path.to_path_buf(),
            left: self.left.clone(),
            right: self.right.clone(),
            right_read_only: self.right_read_only,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.loaded)
    }

    fn unshown(&mut self) -> Vec<Unshown> {
        std::mem::take(&mut self.unshown)
    }
}

fn lines(range: std::ops::Range<usize>, prefix: &str) -> String {
    range.map(|i| format!("{prefix} {i}\n")).collect()
}

/// `total` lines `line i` on the left; the right side has `LINE i` at each of `changed`, which
/// must not touch each other.
fn numbered(total: usize, changed: &[usize]) -> (String, String) {
    let left = lines(0..total, "line");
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

/// See the module documentation.
fn gap() -> (String, String) {
    let right = format!(
        "{}ins a\nins b\n{}",
        lines(0..10, "line"),
        lines(10..20, "line")
    );
    (lines(0..20, "line"), right)
}

/// See the module documentation.
fn top_gap() -> (String, String) {
    let right = format!(
        "ins a\nins b\n{}LINE 15\n{}",
        lines(0..15, "line"),
        lines(16..20, "line")
    );
    (lines(0..20, "line"), right)
}

/// See the module documentation.
fn replaced() -> (String, String) {
    let left = format!(
        "{}{}{}",
        lines(0..20, "same"),
        lines(0..10, "old"),
        lines(20..40, "same")
    );
    let right = format!(
        "{}{}{}",
        lines(0..20, "same"),
        lines(0..4, "new"),
        lines(20..40, "same")
    );
    (left, right)
}

/// What a test sets up besides the two texts.
struct Options {
    height: u16,
    status: ChangeStatus,
    staged: bool,
    right_read_only: Option<ReadOnlyReason>,
    placeholder: Option<Placeholder>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            height: 14,
            status: ChangeStatus::Modified,
            staged: false,
            right_read_only: None,
            placeholder: None,
        }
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
        other => panic!("test helper has no terminal key for {other:?}"),
    };
    Event::Key(CtKeyEvent::new(code, modifiers))
}

struct Harness {
    app: App,
    keymap: KeymapName,
    height: u16,
}

/// The keys of an action in a keymap, as in D036's table.
fn next_key(keymap: KeymapName) -> &'static str {
    match keymap {
        KeymapName::Meld => "alt+down",
        KeymapName::Vim => "] c",
    }
}

fn previous_key(keymap: KeymapName) -> &'static str {
    match keymap {
        KeymapName::Meld => "alt+up",
        KeymapName::Vim => "[ c",
    }
}

fn take_key(keymap: KeymapName) -> &'static str {
    match keymap {
        KeymapName::Meld => "alt+shift+right",
        KeymapName::Vim => "d o",
    }
}

fn put_key(keymap: KeymapName) -> &'static str {
    match keymap {
        KeymapName::Meld => "alt+right",
        KeymapName::Vim => "d p",
    }
}

impl Harness {
    fn new(keymap: KeymapName, files: (String, String)) -> Harness {
        Harness::with(keymap, files, Options::default())
    }

    fn with(keymap: KeymapName, files: (String, String), options: Options) -> Harness {
        let mut model = ReviewModel::new();
        let deleted = options.status == ChangeStatus::Deleted;
        model.refresh(
            &[ChangedFile {
                status: options.status,
                path: PathBuf::from("a.rs"),
                old_path: None,
                old_mode: Some(0o100644),
                new_mode: (!deleted).then_some(0o100644),
                old_id: None,
                binary: false,
            }],
            &[],
            &[],
            &[],
        );
        let loader = Instant {
            left: files.0,
            right: files.1,
            right_read_only: options.right_read_only,
            placeholder: options.placeholder,
            loaded: Vec::new(),
            unshown: Vec::new(),
        };
        let look = Look {
            sides: SideNames::new("HEAD", options.staged),
            ..Look::default()
        };
        let config = Config {
            keymap,
            ..Config::default()
        };
        let mut app = App::new(Setup {
            config,
            model,
            loader: Box::new(loader),
            size: (WIDTH, options.height),
            look,
        });
        if options.staged {
            app.set_staged(true);
        }
        app.poll();
        let mut h = Harness {
            app,
            keymap,
            height: options.height,
        };
        h.settle();
        h
    }

    /// What the loop does between events: take what arrived and draw.
    fn settle(&mut self) {
        let _ = self.screen();
        self.app.poll();
        let _ = self.screen();
    }

    fn screen(&mut self) -> Vec<String> {
        let area = Rect::new(0, 0, WIDTH, self.height);
        let mut buf = Buffer::empty(area);
        self.app.render(&mut buf);
        (0..self.height)
            .map(|y| (0..WIDTH).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    /// The status line, the last row of the screen.
    fn status(&mut self) -> String {
        self.screen().pop().unwrap_or_default()
    }

    /// Presses the keys of `notation`, such as `alt+down` or `3 ] c`, one after the other.
    fn keys(&mut self, notation: &str) {
        let sequence = KeySequence::parse(notation).expect("test notation is valid");
        for key in sequence.events() {
            self.app.handle(terminal_key(*key));
            self.settle();
        }
    }

    fn next(&mut self) {
        self.keys(next_key(self.keymap));
    }

    fn previous(&mut self) {
        self.keys(previous_key(self.keymap));
    }

    fn take(&mut self) {
        self.keys(take_key(self.keymap));
    }

    fn put(&mut self) {
        self.keys(put_key(self.keymap));
    }

    /// One undo in the focused pane: `u` in the vim keymap, `ctrl+z` in the meld one.
    fn undo(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+z"),
            KeymapName::Vim => self.keys("u"),
        }
    }

    /// `n` lines down with the keymap's own key.
    fn down(&mut self, n: usize) {
        for _ in 0..n {
            match self.keymap {
                KeymapName::Meld => self.keys("down"),
                KeymapName::Vim => self.keys("j"),
            }
        }
    }

    fn focus(&mut self, side: Side) {
        self.app.set_focus(match side {
            Side::Left => Focus::LeftPane,
            Side::Right => Focus::RightPane,
        });
    }

    fn state(&mut self, side: Side) -> &mut edtui::EditorState {
        let view = self.app.open_file_mut().expect("a file is open");
        match side {
            Side::Left => &mut view.left,
            Side::Right => &mut view.right,
        }
    }

    /// Focuses `side` and puts its cursor at the start of line `row`.
    fn cursor_to(&mut self, side: Side, row: usize) {
        self.focus(side);
        self.state(side).cursor = Index2::new(row, 0);
        self.settle();
    }

    /// Focuses `side` and scrolls it to `offset` with its cursor at (`row`, 0).
    fn scroll(&mut self, side: Side, offset: usize, row: usize) {
        self.focus(side);
        let state = self.state(side);
        state.set_viewport_offset(0, offset);
        state.cursor = Index2::new(row, 0);
        self.settle();
    }

    fn cursor(&mut self, side: Side) -> (usize, usize) {
        let cursor = self.state(side).cursor;
        (cursor.row, cursor.col)
    }

    fn offset(&mut self, side: Side) -> usize {
        self.state(side).viewport_offset().1
    }

    fn right_text(&self) -> String {
        self.app.right_text()
    }

    fn left_text(&self) -> String {
        self.app
            .open_file()
            .map(|view| view.left.lines.to_string())
            .unwrap_or_default()
    }

    /// The number of changes of the comparison.
    fn changes(&self) -> usize {
        self.app
            .open_file()
            .map_or(0, |view| view.diff.changes.len())
    }

    /// The trimmed text of text row `row` of the pane on `side`, without its line number.
    fn text(&mut self, side: Side, row: usize) -> String {
        let layout = self.app.layout();
        let pane = match side {
            Side::Left => layout.left,
            Side::Right => layout.right,
        };
        let screen = self.screen();
        let line = &screen[usize::from(pane.y) + 1 + row];
        let view = self.app.open_file().expect("a file is open");
        let largest = view.diff.left_lines.max(view.diff.right_lines);
        let start = usize::from(pane.x) + 1 + largest.to_string().len() + 1;
        let end = usize::from(pane.right()) - 1;
        line.chars()
            .skip(start)
            .take(end - start)
            .collect::<String>()
            .trim_end()
            .to_string()
    }
}

// ---- AC1: navigation puts the change on the sync row ----

#[test]
fn ac1_next_change_moves_the_cursor_and_puts_the_change_on_the_sync_row() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        h.cursor_to(Side::Right, 0);
        h.next();
        assert_eq!(h.cursor(Side::Right), (10, 0), "{keymap:?}");
        // Sync row 5: the change's line 10 is on text row 5, so the offset is 5.
        assert_eq!(h.offset(Side::Right), 5, "{keymap:?}");
        assert_eq!(h.text(Side::Right, 5), "LINE 10", "{keymap:?}");
        assert_eq!(
            h.offset(Side::Left),
            5,
            "{keymap:?}: the other pane follows"
        );
        assert_eq!(h.text(Side::Left, 5), "line 10", "{keymap:?}");
        h.next();
        assert_eq!(h.cursor(Side::Right), (20, 0), "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 15, "{keymap:?}");
        assert_eq!(h.text(Side::Right, 5), "LINE 20", "{keymap:?}");
        assert_eq!(h.offset(Side::Left), 15, "{keymap:?}");
    }
}

#[test]
fn ac1_previous_change_moves_the_cursor_and_puts_the_change_on_the_sync_row() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        h.cursor_to(Side::Right, 35);
        h.previous();
        assert_eq!(h.cursor(Side::Right), (30, 0), "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 25, "{keymap:?}");
        assert_eq!(h.text(Side::Right, 5), "LINE 30", "{keymap:?}");
        assert_eq!(h.offset(Side::Left), 25, "{keymap:?}");
        h.previous();
        assert_eq!(h.cursor(Side::Right), (20, 0), "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 15, "{keymap:?}");
        assert_eq!(h.text(Side::Right, 5), "LINE 20", "{keymap:?}");
    }
}

#[test]
fn ac1_the_left_pane_navigates_and_the_right_pane_follows() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        h.cursor_to(Side::Left, 0);
        h.next();
        assert_eq!(h.cursor(Side::Left), (10, 0), "{keymap:?}");
        assert_eq!(h.offset(Side::Left), 5, "{keymap:?}");
        assert_eq!(h.text(Side::Left, 5), "line 10", "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 5, "{keymap:?}");
        assert_eq!(h.text(Side::Right, 5), "LINE 10", "{keymap:?}");
        assert_eq!(
            h.cursor(Side::Right).0,
            10,
            "{keymap:?}: the right cursor follows"
        );
    }
}

// ---- AC2: a change with no lines on the focused side ----

#[test]
fn ac2_a_gap_on_the_focused_side_puts_the_cursor_on_the_row_above() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, gap());
        h.cursor_to(Side::Left, 0);
        h.next();
        assert_eq!(h.cursor(Side::Left), (9, 0), "{keymap:?} next");
        h.cursor_to(Side::Left, 15);
        h.previous();
        assert_eq!(h.cursor(Side::Left), (9, 0), "{keymap:?} previous");
    }
}

#[test]
fn ac2_the_same_change_is_on_its_first_line_in_the_pane_that_has_lines() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, gap());
        h.cursor_to(Side::Right, 0);
        h.next();
        assert_eq!(h.cursor(Side::Right), (10, 0), "{keymap:?}");
    }
}

#[test]
fn ac2_a_gap_at_the_start_of_the_file_goes_to_row_0() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, top_gap());
        h.cursor_to(Side::Left, 18);
        h.previous();
        assert_eq!(
            h.cursor(Side::Left),
            (15, 0),
            "{keymap:?}: the second change"
        );
        h.previous();
        assert_eq!(
            h.cursor(Side::Left),
            (0, 0),
            "{keymap:?}: the gap at the top"
        );
    }
}

// ---- AC3: the ends of the file ----

#[test]
fn ac3_next_change_at_the_last_change_stops_and_says_last_change() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        h.cursor_to(Side::Right, 30);
        h.next();
        assert_eq!(h.cursor(Side::Right), (30, 0), "{keymap:?}");
        assert!(
            h.status().contains("last change"),
            "{keymap:?}: {}",
            h.status()
        );
        h.next();
        assert_eq!(
            h.cursor(Side::Right),
            (30, 0),
            "{keymap:?}: it does not wrap"
        );
    }
}

#[test]
fn ac3_previous_change_at_the_first_change_stops_and_says_first_change() {
    for keymap in BOTH {
        // The cursor starts on the first change (D061).
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        assert_eq!(h.cursor(Side::Right), (10, 0), "{keymap:?}");
        h.previous();
        assert_eq!(h.cursor(Side::Right), (10, 0), "{keymap:?}");
        assert!(
            h.status().contains("first change"),
            "{keymap:?}: {}",
            h.status()
        );
    }
}

#[test]
fn ac3_a_file_without_changes_says_no_changes_both_ways() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(20, &[]));
        h.cursor_to(Side::Right, 7);
        h.next();
        assert!(
            h.status().contains("no changes"),
            "{keymap:?}: {}",
            h.status()
        );
        assert_eq!(h.cursor(Side::Right), (7, 0), "{keymap:?}");
        h.down(1);
        h.previous();
        assert!(
            h.status().contains("no changes"),
            "{keymap:?}: {}",
            h.status()
        );
        assert_eq!(h.cursor(Side::Right), (8, 0), "{keymap:?}");
    }
}

// ---- AC4: the counter ----

#[test]
fn ac4_the_counter_reads_change_j_of_m() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        h.cursor_to(Side::Right, 0);
        assert!(
            h.status().contains(&format!("change {DASH}/3")),
            "{keymap:?}"
        );
        h.next();
        assert!(
            h.status().contains("change 1/3"),
            "{keymap:?}: {}",
            h.status()
        );
        h.next();
        assert!(
            h.status().contains("change 2/3"),
            "{keymap:?}: {}",
            h.status()
        );
        // Below the change's line: the last change before the cursor.
        h.down(3);
        assert_eq!(h.cursor(Side::Right), (23, 0), "{keymap:?}");
        assert!(
            h.status().contains("change 2/3"),
            "{keymap:?}: {}",
            h.status()
        );
        h.next();
        assert!(
            h.status().contains("change 3/3"),
            "{keymap:?}: {}",
            h.status()
        );
    }
}

#[test]
fn ac4_a_dash_stands_before_the_first_change() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        h.cursor_to(Side::Right, 25);
        h.previous();
        h.previous();
        assert!(
            h.status().contains("change 1/3"),
            "{keymap:?}: {}",
            h.status()
        );
        h.cursor_to(Side::Right, 4);
        assert!(
            h.status().contains(&format!("change {DASH}/3")),
            "{keymap:?}"
        );
        h.next();
        assert!(
            h.status().contains("change 1/3"),
            "{keymap:?}: {}",
            h.status()
        );
    }
}

// ---- AC5: taking and putting ----

/// The right text of `numbered(40, &[10, 20, 30])` after line 20 is taken from the left.
fn after_taking_line_20(before: &str) -> String {
    before.replace("LINE 20", "line 20")
}

#[test]
fn ac5_take_change_replaces_the_right_lines_and_undo_restores_them() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        let before = h.right_text();
        h.cursor_to(Side::Right, 20);
        h.take();
        assert_eq!(h.right_text(), after_taking_line_20(&before), "{keymap:?}");
        assert_eq!(
            h.cursor(Side::Right).0,
            20,
            "{keymap:?}: the first replaced line"
        );
        h.undo();
        assert_eq!(h.right_text(), before, "{keymap:?}: one undo step");
    }
}

#[test]
fn ac5_take_change_with_different_line_counts_is_one_step() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, replaced());
        let before = h.right_text();
        h.cursor_to(Side::Right, 22);
        h.take();
        assert_eq!(h.right_text(), h.left_text(), "{keymap:?}");
        assert_eq!(
            h.cursor(Side::Right).0,
            20,
            "{keymap:?}: the first replaced line"
        );
        h.undo();
        assert_eq!(h.right_text(), before, "{keymap:?}: one undo step");
    }
}

#[test]
fn ac5_a_change_that_becomes_empty_puts_the_cursor_on_the_row_above() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, gap());
        let before = h.right_text();
        h.cursor_to(Side::Right, 11);
        h.take();
        assert_eq!(h.right_text(), h.left_text(), "{keymap:?}");
        assert_eq!(
            h.cursor(Side::Right).0,
            9,
            "{keymap:?}: the row above the gap"
        );
        h.undo();
        assert_eq!(h.right_text(), before, "{keymap:?}: one undo step");
    }
}

#[test]
fn ac5_a_change_that_becomes_empty_at_the_top_leaves_the_cursor_on_row_0() {
    for keymap in BOTH {
        let left = lines(0..20, "line");
        let right = format!("ins a\nins b\n{left}");
        let mut h = Harness::new(keymap, (left, right));
        h.cursor_to(Side::Right, 1);
        h.take();
        assert_eq!(h.right_text(), h.left_text(), "{keymap:?}");
        assert_eq!(h.cursor(Side::Right), (0, 0), "{keymap:?}");
    }
}

#[test]
fn ac5_put_change_with_the_left_pane_focused_replaces_the_right_lines() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        let before = h.right_text();
        h.cursor_to(Side::Left, 20);
        h.put();
        assert_eq!(h.right_text(), after_taking_line_20(&before), "{keymap:?}");
        assert_eq!(
            h.cursor(Side::Right).0,
            20,
            "{keymap:?}: the first replaced line"
        );
        // The left pane is read-only, so the undo is the right pane's: S047's rule.
        h.focus(Side::Right);
        h.undo();
        assert_eq!(h.right_text(), before, "{keymap:?}: one undo step");
    }
}

#[test]
fn ac5_the_edit_marks_the_file_unsaved() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        assert!(h.app.unsaved_paths().is_empty(), "{keymap:?}");
        h.cursor_to(Side::Right, 20);
        h.take();
        assert_eq!(h.app.unsaved_paths().len(), 1, "{keymap:?}");
        h.undo();
        assert!(
            h.app.unsaved_paths().is_empty(),
            "{keymap:?}: clean again after the undo"
        );
    }
}

#[test]
fn ac5_a_meld_selection_does_not_outlive_the_replaced_lines() {
    let mut h = Harness::new(KeymapName::Meld, replaced());
    // Select from right line 30 up into the change [20, 24): rows 22 to 30.
    h.cursor_to(Side::Right, 30);
    for _ in 0..8 {
        h.keys("shift+up");
    }
    assert_eq!(h.cursor(Side::Right), (22, 0));
    h.take();
    assert_eq!(h.right_text(), h.left_text());
    assert_eq!(h.cursor(Side::Right), (20, 0));
    // The selection named lines that are gone, so a typed key only inserts.
    h.keys("x");
    assert_eq!(h.right_text(), h.left_text().replacen("old 0", "xold 0", 1));
}

#[test]
fn ac5_a_vim_visual_selection_does_not_outlive_the_replaced_lines() {
    let mut h = Harness::new(KeymapName::Vim, replaced());
    // A visual selection in the right pane from line 30 up to line 22, then a put from the left.
    h.cursor_to(Side::Right, 30);
    h.keys("v");
    for _ in 0..8 {
        h.keys("k");
    }
    h.cursor_to(Side::Left, 25);
    h.put();
    assert_eq!(h.right_text(), h.left_text());
    // Back in the right pane `x` deletes one character, not the old selection.
    h.focus(Side::Right);
    h.settle();
    assert_eq!(h.cursor(Side::Right), (20, 0));
    h.keys("x");
    assert_eq!(h.right_text(), h.left_text().replacen("old 0", "ld 0", 1));
}

#[test]
fn ac5_taking_every_line_leaves_one_empty_row_like_an_empty_file() {
    for keymap in BOTH {
        let empty = Harness::new(keymap, (String::new(), String::new()));
        let rows = empty.app.open_file().map(|view| view.right.lines.len());
        let mut h = Harness::new(keymap, (String::new(), "a".to_string()));
        h.cursor_to(Side::Right, 0);
        h.take();
        assert_eq!(h.right_text(), "", "{keymap:?}");
        let taken = h.app.open_file().map(|view| view.right.lines.len());
        assert_eq!(taken, rows, "{keymap:?}: the rows of an empty file");
        assert_eq!(h.cursor(Side::Right), (0, 0), "{keymap:?}");
    }
}

// ---- AC6: the keys act only in their pane ----

#[test]
fn ac6_a_take_key_in_the_left_pane_does_not_take_but_reaches_the_editor() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        let before = h.right_text();
        h.cursor_to(Side::Left, 20);
        h.state(Side::Left).cursor = Index2::new(20, 2);
        let mode = h.state(Side::Left).mode;
        h.take();
        assert_eq!(h.right_text(), before, "{keymap:?}: nothing was taken");
        assert!(
            !h.status().contains("not on a change"),
            "{keymap:?}: {}",
            h.status()
        );
        // The read-only left pane's editor has no binding for `alt+shift+right` (S047 keeps the
        // alt word keys out of it) nor for vim's `d o`, so what it shows is a pane left as it
        // was: same cursor, same mode, same text.
        assert_eq!(h.cursor(Side::Left), (20, 2), "{keymap:?}");
        assert_eq!(h.state(Side::Left).mode, mode, "{keymap:?}");
        assert_eq!(h.left_text(), numbered(40, &[10, 20, 30]).0, "{keymap:?}");
        // With the right pane focused the same key takes.
        h.cursor_to(Side::Right, 20);
        h.take();
        assert_eq!(h.right_text(), after_taking_line_20(&before), "{keymap:?}");
    }
}

#[test]
fn ac6_a_put_key_in_the_right_pane_does_not_put_but_reaches_the_editor() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        let before = h.right_text();
        h.cursor_to(Side::Right, 20);
        h.put();
        assert_eq!(h.right_text(), before, "{keymap:?}: nothing was put");
        assert!(
            !h.status().contains("not on a change"),
            "{keymap:?}: {}",
            h.status()
        );
        match keymap {
            KeymapName::Meld => {
                // `alt+right` moves by word in the right pane: `LINE` ends at column 4, the next
                // word starts at 5 (S047 leaves both readings open).
                let col = h.cursor(Side::Right).1;
                assert!((4..=5).contains(&col), "column {col}");
            }
            KeymapName::Vim => {
                // edtui's vim table has no `d p`: the editor leaves the pane in normal mode with
                // its cursor where it was.
                assert_eq!(h.cursor(Side::Right), (20, 0));
                assert_eq!(h.state(Side::Right).mode, EditorMode::Normal);
            }
        }
        // With the left pane focused the same key puts.
        h.cursor_to(Side::Left, 20);
        h.put();
        assert_eq!(h.right_text(), after_taking_line_20(&before), "{keymap:?}");
    }
}

// ---- AC7 and AC11: nothing to do, and why ----

#[test]
fn ac7_ac11_off_a_change_take_and_put_do_nothing_and_say_not_on_a_change() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        let before = h.right_text();
        h.cursor_to(Side::Right, 15);
        h.take();
        assert_eq!(h.right_text(), before, "{keymap:?}");
        assert!(
            h.status().contains("not on a change"),
            "{keymap:?}: {}",
            h.status()
        );
        assert!(h.app.unsaved_paths().is_empty(), "{keymap:?}");
        h.cursor_to(Side::Left, 15);
        h.put();
        assert_eq!(h.right_text(), before, "{keymap:?}");
        assert!(
            h.status().contains("not on a change"),
            "{keymap:?}: {}",
            h.status()
        );
    }
}

#[test]
fn ac7_ac11_under_staged_take_and_put_do_nothing_and_say_read_only() {
    for keymap in BOTH {
        let options = Options {
            staged: true,
            ..Options::default()
        };
        let mut h = Harness::with(keymap, numbered(40, &[10, 20, 30]), options);
        let before = h.right_text();
        h.cursor_to(Side::Right, 20);
        h.take();
        assert_eq!(h.right_text(), before, "{keymap:?}");
        assert!(
            h.status().contains("right side is read-only"),
            "{keymap:?}: {}",
            h.status()
        );
        h.cursor_to(Side::Left, 20);
        h.put();
        assert_eq!(h.right_text(), before, "{keymap:?}");
        assert!(
            h.status().contains("right side is read-only"),
            "{keymap:?}: {}",
            h.status()
        );
        assert!(h.app.unsaved_paths().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac7_a_file_that_is_not_editable_is_read_only_for_taking() {
    for reason in [ReadOnlyReason::NotUtf8, ReadOnlyReason::MixedLineEndings] {
        for keymap in BOTH {
            let options = Options {
                right_read_only: Some(reason),
                ..Options::default()
            };
            let mut h = Harness::with(keymap, numbered(40, &[10, 20, 30]), options);
            let before = h.right_text();
            h.cursor_to(Side::Right, 20);
            h.take();
            assert_eq!(h.right_text(), before, "{keymap:?} {reason:?}");
            assert!(
                h.status().contains("right side is read-only"),
                "{keymap:?} {reason:?}: {}",
                h.status()
            );
        }
    }
}

#[test]
fn ac7_the_empty_right_pane_of_a_deleted_file_is_read_only_for_putting() {
    for keymap in BOTH {
        let options = Options {
            status: ChangeStatus::Deleted,
            ..Options::default()
        };
        let mut h = Harness::with(keymap, (lines(0..5, "line"), String::new()), options);
        let before = h.right_text();
        h.cursor_to(Side::Left, 2);
        h.put();
        assert_eq!(h.right_text(), before, "{keymap:?}");
        assert!(
            h.status().contains("right side is read-only"),
            "{keymap:?}: {}",
            h.status()
        );
        assert!(h.app.unsaved_paths().is_empty(), "{keymap:?}");
    }
}

// ---- AC8: the comparison is recomputed ----

#[test]
fn ac8_the_taken_change_disappears_from_the_counter_and_the_bands() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        h.cursor_to(Side::Right, 20);
        assert_eq!(h.changes(), 3, "{keymap:?}");
        h.take();
        // The bands are drawn from the comparison's change list.
        assert_eq!(h.changes(), 2, "{keymap:?}");
        let ranges: Vec<_> = h
            .app
            .open_file()
            .expect("a file is open")
            .diff
            .changes
            .iter()
            .map(|change| change.right.clone())
            .collect();
        assert_eq!(ranges, vec![10..11, 30..31], "{keymap:?}");
        // The cursor on line 20 is now after the first change.
        assert!(
            h.status().contains("change 1/2"),
            "{keymap:?}: {}",
            h.status()
        );
    }
}

#[test]
fn ac8_a_single_undo_brings_the_change_and_the_old_lines_back() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        let before = h.right_text();
        h.cursor_to(Side::Right, 20);
        h.take();
        assert_eq!(h.changes(), 2, "{keymap:?}");
        h.undo();
        assert_eq!(h.right_text(), before, "{keymap:?}");
        assert_eq!(h.changes(), 3, "{keymap:?}");
        assert!(
            h.status().contains("change 2/3"),
            "{keymap:?}: {}",
            h.status()
        );
    }
}

// ---- AC9: the default keys ----

#[test]
fn ac9_every_default_navigation_key_works() {
    let cases: [(KeymapName, &[&str], &[&str]); 2] = [
        (
            KeymapName::Meld,
            &["alt+down", "ctrl+d"],
            &["alt+up", "ctrl+e"],
        ),
        (KeymapName::Vim, &["] c"], &["[ c"]),
    ];
    for (keymap, nexts, previouses) in cases {
        for key in nexts {
            let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
            h.cursor_to(Side::Right, 0);
            h.keys(key);
            assert_eq!(h.cursor(Side::Right), (10, 0), "{keymap:?} {key}");
        }
        for key in previouses {
            let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
            h.cursor_to(Side::Right, 35);
            h.keys(key);
            assert_eq!(h.cursor(Side::Right), (30, 0), "{keymap:?} {key}");
        }
    }
}

#[test]
fn ac9_the_default_take_and_put_keys_work() {
    for (keymap, take, put) in [
        (KeymapName::Meld, "alt+shift+right", "alt+right"),
        (KeymapName::Vim, "d o", "d p"),
    ] {
        let mut h = Harness::new(keymap, numbered(40, &[10, 20, 30]));
        let before = h.right_text();
        h.cursor_to(Side::Right, 20);
        h.keys(take);
        assert_eq!(
            h.right_text(),
            after_taking_line_20(&before),
            "{keymap:?} {take}"
        );
        h.undo();
        assert_eq!(h.right_text(), before, "{keymap:?}");
        h.cursor_to(Side::Left, 30);
        h.keys(put);
        assert_eq!(
            h.right_text(),
            before.replace("LINE 30", "line 30"),
            "{keymap:?} {put}"
        );
    }
}

#[test]
fn ac9_a_count_repeats_navigation_in_the_vim_keymap() {
    let mut h = Harness::new(KeymapName::Vim, numbered(40, &[10, 20, 30]));
    h.cursor_to(Side::Right, 0);
    h.keys("3 ] c");
    assert_eq!(h.cursor(Side::Right), (30, 0));
    assert!(h.status().contains("change 3/3"), "{}", h.status());
    h.keys("2 [ c");
    assert_eq!(h.cursor(Side::Right), (10, 0));
    h.keys("2 ] c");
    assert_eq!(h.cursor(Side::Right), (30, 0));
}

// ---- AC10: a single equal line separates two changes ----

#[test]
fn ac10_two_changes_with_one_equal_line_between_are_separate_for_navigation() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, numbered(20, &[5, 7]));
        assert_eq!(h.changes(), 2, "{keymap:?}");
        h.cursor_to(Side::Right, 0);
        h.next();
        assert_eq!(h.cursor(Side::Right), (5, 0), "{keymap:?}");
        assert!(
            h.status().contains("change 1/2"),
            "{keymap:?}: {}",
            h.status()
        );
        h.next();
        assert_eq!(h.cursor(Side::Right), (7, 0), "{keymap:?}");
        assert!(
            h.status().contains("change 2/2"),
            "{keymap:?}: {}",
            h.status()
        );
        h.next();
        assert!(
            h.status().contains("last change"),
            "{keymap:?}: {}",
            h.status()
        );
    }
}

// ---- AC12: scrolling after a take or a put ----

fn tall(keymap: KeymapName) -> Harness {
    let options = Options {
        height: 20,
        ..Options::default()
    };
    Harness::with(keymap, replaced(), options)
}

#[test]
fn ac12_take_keeps_the_focused_offset_and_remaps_the_other_pane() {
    for keymap in BOTH {
        let mut h = tall(keymap);
        // 20 rows: 17 text rows, sync row 8. Right offset 16 puts right line 24 on the sync row,
        // the first line after the change [20, 24): left line 30, left offset 22.
        h.scroll(Side::Right, 16, 21);
        assert_eq!(h.offset(Side::Right), 16, "{keymap:?}");
        assert_eq!(h.offset(Side::Left), 22, "{keymap:?}");
        h.take();
        assert_eq!(h.right_text(), h.left_text(), "{keymap:?}");
        assert_eq!(
            h.offset(Side::Right),
            16,
            "{keymap:?}: the focused pane keeps its offset"
        );
        // Both sides are alike now, so the sync row's line 24 is left line 24: offset 16.
        assert_eq!(
            h.offset(Side::Left),
            16,
            "{keymap:?}: the other pane is remapped"
        );
    }
}

#[test]
fn ac12_the_other_pane_stays_when_nothing_above_the_sync_row_changed_length() {
    for keymap in BOTH {
        let mut h = tall(keymap);
        // Right offset 10: sync line 18, in the equal run before the change, left offset 10.
        h.scroll(Side::Right, 10, 21);
        assert_eq!(h.offset(Side::Left), 10, "{keymap:?}");
        h.take();
        assert_eq!(h.right_text(), h.left_text(), "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 10, "{keymap:?}");
        assert_eq!(h.offset(Side::Left), 10, "{keymap:?}");
    }
}

#[test]
fn ac12_put_keeps_the_left_offset_and_remaps_the_right_pane() {
    for keymap in BOTH {
        let mut h = tall(keymap);
        // Left offset 17 puts left line 25 on the sync row, inside the change [20, 30) against
        // [20, 24): right line 20 + 5 * 4 / 10 = 22, right offset 14.
        h.scroll(Side::Left, 17, 25);
        assert_eq!(h.offset(Side::Left), 17, "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 14, "{keymap:?}");
        h.put();
        assert_eq!(h.right_text(), h.left_text(), "{keymap:?}");
        assert_eq!(
            h.offset(Side::Left),
            17,
            "{keymap:?}: the focused pane keeps its offset"
        );
        assert_eq!(
            h.offset(Side::Right),
            17,
            "{keymap:?}: the other pane is remapped"
        );
    }
}

// ---- AC13: entries without a text comparison ----

#[test]
fn ac13_binary_too_large_and_submodule_entries_have_no_changes() {
    let summaries = [
        Summary::Binary {
            old: Some(12_480),
            new: Some(13_102),
        },
        Summary::TooLarge {
            old: Some(25_300_000),
            new: Some(25_400_000),
        },
        Summary::Submodule(SubmoduleSummary {
            old: Some("a".repeat(40)),
            new: Some("b".repeat(40)),
            dirty: false,
        }),
    ];
    for summary in summaries {
        for keymap in BOTH {
            let options = Options {
                placeholder: Some(Placeholder::Summary(summary.clone())),
                ..Options::default()
            };
            let mut h = Harness::with(keymap, (String::new(), String::new()), options);
            assert!(
                h.app.open_file().is_none(),
                "{keymap:?} {summary:?}: no panes"
            );
            // Nothing moves: every row of the screen above the status line stays as it was.
            let mut panes = h.screen();
            panes.pop();
            h.next();
            assert!(
                h.status().contains("no changes"),
                "{keymap:?} {summary:?} next: {}",
                h.status()
            );
            h.previous();
            assert!(
                h.status().contains("no changes"),
                "{keymap:?} {summary:?} previous: {}",
                h.status()
            );
            assert_eq!(h.app.open_path(), Some(PathBuf::from("a.rs")), "{keymap:?}");
            let mut after = h.screen();
            after.pop();
            assert_eq!(after, panes, "{keymap:?} {summary:?}: nothing moved");
        }
    }
}
