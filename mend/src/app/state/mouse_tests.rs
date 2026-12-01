//! S058 tests: the mouse, fed into the application as events at screen coordinates (D037, D039,
//! D055, D061, D063).
//!
//! Geometry at 120 columns by 14 rows, worked out by hand (D009, D012, D035, D061, D063):
//!
//! * the sidebar is docked, `120 / 4 = 30` columns wide (x 0 to 29): its border is column 0 and
//!   row 0, its file rows are the screen rows 1 to 11 (11 rows) at columns 1 to 28;
//! * the gutter is 5 columns wide at 120 columns, so the panes share `120 - 30 - 5 = 85`: the
//!   left pane is x 30 to 71 (42 columns), the gutter x 72 to 76, the right pane x 77 to 119
//!   (43 columns);
//! * a pane has 13 rows (0 to 12): its top border and title are row 0, its bottom border row
//!   12, its text rows are the screen rows 1 to 11 (text row `r` is screen row `r + 1`), the
//!   status line is row 13;
//! * a pane's border is its first and last column; then comes the line-number column, the digits
//!   of the larger line count plus one column for the change marker: 3 columns for 40 or 60
//!   lines. So the left text starts at x 34 and the right text at x 81.
//!
//! At 80 columns (narrow) the sidebar is hidden at start and floats when toggled, `80 * 3 / 5 =
//! 48` clamped to 40 columns wide.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crossterm::event::{
    Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use edtui::Index2;
use mend_core::compare::Side;
use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile};
use mend_core::keymap::{Action, Focus};
use mend_core::review::ReviewModel;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{App, Look, Setup};
use crate::app::loader::{Loaded, Loader};
use crate::ui::screen::Placement;

/// The columns where the panes' text starts, with a 3-column line-number column.
const LEFT_TEXT: u16 = 34;
const RIGHT_TEXT: u16 = 81;

type Texts = (String, String);

/// A loader that answers every start at once, with the texts of the path.
struct ByPath {
    texts: HashMap<PathBuf, Texts>,
    loaded: Vec<Loaded>,
}

impl Loader for ByPath {
    fn start(&mut self, path: &Path) {
        let (left, right) = self.texts[path].clone();
        self.loaded.push(Loaded {
            path: path.to_path_buf(),
            left,
            right,
            right_read_only: None,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.loaded)
    }
}

fn lines(range: std::ops::Range<usize>, prefix: &str) -> String {
    range.map(|i| format!("{prefix} {i}\n")).collect()
}

/// `total` lines `line 0`, `line 1`, ... on both sides, no changes.
fn equal(total: usize) -> Texts {
    (lines(0..total, "line"), lines(0..total, "line"))
}

/// Left `line 0..total`; right the same after three extra lines `new a`, `new b`, `new c` at the
/// top, so that left line `l` sits at right line `l + 3`.
fn shifted(total: usize) -> Texts {
    let right = format!("new a\nnew b\nnew c\n{}", lines(0..total, "line"));
    (lines(0..total, "line"), right)
}

/// 40 identical lines of 300 characters, `L` then repeating digits, so that the character at
/// column `c > 0` is the digit `c % 10`.
fn long_lines() -> Texts {
    let mut line: Vec<char> = "0123456789".repeat(30).chars().collect();
    line[0] = 'L';
    let line: String = line.into_iter().collect();
    let text = format!("{line}\n").repeat(40);
    (text.clone(), text)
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

struct Harness {
    app: App,
    width: u16,
    height: u16,
}

impl Harness {
    /// An application of `files` (path and texts, listed in path order) on a screen `width` by
    /// `height`.
    fn build(config: Config, width: u16, height: u16, files: Vec<(String, Texts)>) -> Harness {
        let mut model = ReviewModel::new();
        let changed: Vec<ChangedFile> = files.iter().map(|(path, _)| modified(path)).collect();
        model.refresh(&changed, &[], &[], &[]);
        let loader = ByPath {
            texts: files
                .into_iter()
                .map(|(path, texts)| (PathBuf::from(path), texts))
                .collect(),
            loaded: Vec::new(),
        };
        let mut app = App::new(Setup {
            config,
            model,
            loader: Box::new(loader),
            size: (width, height),
            look: Look::default(),
        });
        app.poll();
        let mut h = Harness { app, width, height };
        h.settle();
        h
    }

    fn config(keymap: KeymapName) -> Config {
        Config {
            keymap,
            ..Config::default()
        }
    }

    /// One file `a.rs` with `texts`, at 120 columns by 14 rows.
    fn one(keymap: KeymapName, texts: Texts) -> Harness {
        let h = Harness::build(
            Harness::config(keymap),
            120,
            14,
            vec![("a.rs".to_string(), texts)],
        );
        let layout = h.app.layout();
        assert_eq!(layout.sidebar, Some(Rect::new(0, 0, 30, 13)));
        assert_eq!(layout.left, Rect::new(30, 0, 42, 13));
        assert_eq!(layout.gutter, Rect::new(72, 0, 5, 13));
        assert_eq!(layout.right, Rect::new(77, 0, 43, 13));
        h
    }

    /// Files `a.rs`, `b.rs` and `c.rs`, all `equal(40)`, at the given size.
    fn three(keymap: KeymapName, width: u16) -> Harness {
        let files = ["a.rs", "b.rs", "c.rs"]
            .into_iter()
            .map(|path| (path.to_string(), equal(40)))
            .collect();
        Harness::build(Harness::config(keymap), width, 14, files)
    }

    /// What the loop does between events: take what arrived and draw.
    fn settle(&mut self) {
        let _ = self.screen();
        self.app.poll();
        let _ = self.screen();
    }

    fn event(&mut self, event: Event) {
        self.app.handle(event);
        self.settle();
    }

    fn mouse(&mut self, kind: MouseEventKind, column: u16, row: u16) {
        self.event(Event::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }));
    }

    fn click(&mut self, column: u16, row: u16) {
        self.mouse(MouseEventKind::Down(MouseButton::Left), column, row);
        self.mouse(MouseEventKind::Up(MouseButton::Left), column, row);
    }

    /// A press at `from`, a drag to `to` and the release there.
    fn drag(&mut self, from: (u16, u16), to: (u16, u16)) {
        self.mouse(MouseEventKind::Down(MouseButton::Left), from.0, from.1);
        self.mouse(MouseEventKind::Drag(MouseButton::Left), to.0, to.1);
        self.mouse(MouseEventKind::Up(MouseButton::Left), to.0, to.1);
    }

    fn wheel(&mut self, kind: MouseEventKind, column: u16, row: u16) {
        self.mouse(kind, column, row);
    }

    fn press(&mut self, code: CtKey, modifiers: KeyModifiers) {
        self.event(Event::Key(CtKeyEvent::new(code, modifiers)));
    }

    /// The rendered screen, one string of exactly `width` characters per row.
    fn screen(&mut self) -> Vec<String> {
        let area = Rect::new(0, 0, self.width, self.height);
        let mut buf = Buffer::empty(area);
        self.app.render(&mut buf);
        (0..self.height)
            .map(|y| (0..self.width).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    /// The docked sidebar's file rows as drawn: screen rows 1 to 11, columns 1 to 28.
    fn sidebar_rows(&mut self) -> Vec<String> {
        self.screen()[1..12]
            .iter()
            .map(|row| row.chars().skip(1).take(28).collect::<String>())
            .collect()
    }

    fn focus(&self) -> Focus {
        self.app.focus()
    }

    fn set_focus(&mut self, side: Side) {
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

    fn offset(&mut self, side: Side) -> usize {
        self.state(side).viewport_offset().1
    }

    fn hoffset(&mut self, side: Side) -> usize {
        self.state(side).viewport_offset().0
    }

    fn cursor(&mut self, side: Side) -> (usize, usize) {
        let cursor = self.state(side).cursor;
        (cursor.row, cursor.col)
    }

    fn selection(&mut self, side: Side) -> Option<((usize, usize), (usize, usize))> {
        self.state(side)
            .selection
            .as_ref()
            .map(|s| ((s.start.row, s.start.col), (s.end.row, s.end.col)))
    }

    fn text(&mut self, side: Side) -> String {
        self.state(side).lines.to_string()
    }

    /// Scrolls `side` to `offset` with its cursor at (`row`, `col`), focuses it and draws.
    fn scroll(&mut self, side: Side, offset: usize, row: usize, col: usize) {
        self.set_focus(side);
        let x = self.hoffset(side);
        let state = self.state(side);
        state.set_viewport_offset(x, offset);
        state.cursor = Index2::new(row, col);
        self.settle();
    }

    /// Moves `side`'s cursor, which focuses it, then draws: edtui settles the offsets.
    fn move_cursor(&mut self, side: Side, row: usize, col: usize) {
        self.set_focus(side);
        self.state(side).cursor = Index2::new(row, col);
        self.settle();
    }

    fn open(&self) -> Option<String> {
        self.app.open_path().map(|p| p.display().to_string())
    }
}

const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

fn down() -> MouseEventKind {
    MouseEventKind::ScrollDown
}

fn up() -> MouseEventKind {
    MouseEventKind::ScrollUp
}

/// The toggle-sidebar key of a keymap (D036).
fn toggle(h: &mut Harness, keymap: KeymapName) {
    match keymap {
        KeymapName::Meld => h.press(CtKey::Char('b'), KeyModifiers::CONTROL),
        KeymapName::Vim => h.press(CtKey::Char('-'), KeyModifiers::NONE),
    }
}

// ---- AC1 ----

#[test]
fn ac1_a_click_in_the_right_pane_focuses_it_and_places_the_cursor() {
    // Right pane scrolled to offset 10; text row 3 (screen row 4) is line 13; the click is on
    // text column 4 (screen column 81 + 4), which is the character at column 4 of `line 13`.
    for keymap in BOTH {
        let mut h = Harness::one(keymap, equal(60));
        h.scroll(Side::Right, 10, 10, 0);
        h.set_focus(Side::Left);
        h.click(RIGHT_TEXT + 4, 4);
        assert_eq!(h.focus(), Focus::RightPane, "{keymap:?}");
        assert_eq!(h.cursor(Side::Right), (13, 4), "{keymap:?}");
    }
}

#[test]
fn ac1_a_click_in_the_left_pane_focuses_it_and_places_the_cursor() {
    // Both panes are at offset 10 (equal texts); text row 1 (screen row 2) is line 11.
    for keymap in BOTH {
        let mut h = Harness::one(keymap, equal(60));
        h.scroll(Side::Right, 10, 10, 0);
        assert_eq!(h.offset(Side::Left), 10);
        h.click(LEFT_TEXT + 2, 2);
        assert_eq!(h.focus(), Focus::LeftPane, "{keymap:?}");
        assert_eq!(h.cursor(Side::Left), (11, 2), "{keymap:?}");
    }
}

#[test]
fn ac1_a_click_takes_the_shared_horizontal_offset_into_account() {
    // The view is scrolled sideways by `offset` columns in both panes; a click on text column 5
    // of the left pane is on character `offset + 5` of line 3, and on the right pane too.
    for keymap in BOTH {
        let mut h = Harness::one(keymap, long_lines());
        h.move_cursor(Side::Right, 3, 100);
        let offset = h.hoffset(Side::Right);
        assert!(offset > 0, "scrolled sideways to {offset}");
        assert_eq!(h.hoffset(Side::Left), offset);
        h.click(LEFT_TEXT + 5, 4);
        assert_eq!(h.cursor(Side::Left), (3, offset + 5), "{keymap:?}");
        h.click(RIGHT_TEXT + 7, 4);
        assert_eq!(h.cursor(Side::Right), (3, offset + 7), "{keymap:?}");
    }
}

#[test]
fn ac1_a_click_on_the_first_text_cell_is_the_first_visible_character() {
    // Nothing scrolled: text column 0 of text row 0 is line 0, column 0.
    for keymap in BOTH {
        let mut h = Harness::one(keymap, equal(60));
        h.click(LEFT_TEXT, 1);
        assert_eq!(h.focus(), Focus::LeftPane, "{keymap:?}");
        assert_eq!(h.cursor(Side::Left), (0, 0), "{keymap:?}");
    }
}

#[test]
fn ac1_a_click_in_the_sidebar_below_the_files_focuses_it_and_opens_nothing() {
    // One file: its row is screen row 1; row 8 is inside the sidebar, below the last file.
    for keymap in BOTH {
        let mut h = Harness::one(keymap, equal(60));
        assert_eq!(h.focus(), Focus::RightPane);
        h.click(5, 8);
        assert_eq!(h.focus(), Focus::Sidebar, "{keymap:?}");
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
    }
}

#[test]
fn ac1_a_click_on_a_pane_text_drops_that_pane_meld_selection() {
    // The meld keymap selects with shift and an arrow; a click places the cursor as an arrow
    // without shift does, which drops the selection (D054).
    let mut h = Harness::one(KeymapName::Meld, equal(60));
    h.move_cursor(Side::Right, 2, 1);
    h.press(CtKey::Right, KeyModifiers::SHIFT);
    h.press(CtKey::Right, KeyModifiers::SHIFT);
    assert!(h.selection(Side::Right).is_some());
    h.click(RIGHT_TEXT + 4, 6);
    assert_eq!(h.selection(Side::Right), None);
    assert_eq!(h.cursor(Side::Right), (5, 4));
}

/// The column of text column 20 of the pane on `side`, past the end of every `line n`.
fn past_the_end(side: Side) -> u16 {
    match side {
        Side::Left => LEFT_TEXT + 20,
        Side::Right => RIGHT_TEXT + 20,
    }
}

#[test]
fn ac1_a_click_past_the_end_of_a_line_puts_the_cursor_at_its_end() {
    // Text row 3 is `line 3`, 6 characters: the cursor lands on that line, on its last
    // character or after it, as edtui clamps the position (the story leaves the mapping of a
    // click beyond the text to edtui).
    for keymap in BOTH {
        for side in [Side::Left, Side::Right] {
            let mut h = Harness::one(keymap, equal(60));
            h.click(past_the_end(side), 4);
            let focused = match side {
                Side::Left => Focus::LeftPane,
                Side::Right => Focus::RightPane,
            };
            assert_eq!(h.focus(), focused, "{keymap:?} {side:?}");
            let (row, column) = h.cursor(side);
            assert_eq!(row, 3, "{keymap:?} {side:?}");
            assert!((5..=6).contains(&column), "{column}, {keymap:?} {side:?}");
        }
    }
}

#[test]
fn ac1_a_click_below_the_last_line_puts_the_cursor_on_the_last_line() {
    // Five lines `line 0` to `line 4`, without a final newline, fill text rows 0 to 4; the click
    // is on text row 8, below them.
    let text = lines(0..5, "line").trim_end().to_string();
    for keymap in BOTH {
        for side in [Side::Left, Side::Right] {
            let mut h = Harness::one(keymap, (text.clone(), text.clone()));
            h.click(past_the_end(side), 9);
            let (row, column) = h.cursor(side);
            assert_eq!(row, 4, "{keymap:?} {side:?}");
            assert!((5..=6).contains(&column), "{column}, {keymap:?} {side:?}");
        }
    }
}

// ---- AC2 ----

#[test]
fn ac2_a_click_on_the_second_sidebar_row_opens_that_file() {
    // The rows are a.rs, b.rs, c.rs at screen rows 1, 2 and 3.
    for keymap in BOTH {
        let mut h = Harness::three(keymap, 120);
        assert_eq!(h.open().as_deref(), Some("a.rs"));
        h.click(5, 2);
        assert_eq!(h.open().as_deref(), Some("b.rs"), "{keymap:?}");
    }
}

#[test]
fn ac2_a_click_on_a_floating_sidebar_row_opens_the_file_hides_it_and_focuses_the_right_pane() {
    for keymap in BOTH {
        let mut h = Harness::three(keymap, 80);
        toggle(&mut h, keymap);
        assert_eq!(h.app.sidebar_placement(), Placement::Floating);
        h.set_focus(Side::Left);
        h.click(5, 2);
        assert_eq!(h.open().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        assert_eq!(h.focus(), Focus::RightPane, "{keymap:?}");
    }
}

// ---- AC3 ----

#[test]
fn ac3_one_wheel_step_over_the_left_pane_scrolls_it_3_lines_and_the_right_follows() {
    // The right text has three extra lines first, so left line l is right line l + 3. At offsets
    // 0 and 0 the sync row (5) holds left line 5; after the step the left pane starts at line 3
    // and its line 8 is on the sync row, which is right line 11: the right offset is 11 - 5 = 6.
    for keymap in BOTH {
        let mut h = Harness::one(keymap, shifted(60));
        assert_eq!((h.offset(Side::Left), h.offset(Side::Right)), (0, 0));
        h.wheel(down(), LEFT_TEXT + 3, 5);
        assert_eq!(h.offset(Side::Left), 3, "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 6, "{keymap:?}");
    }
}

#[test]
fn ac3_the_pane_under_the_pointer_drives_whichever_pane_has_the_focus() {
    // The left pane has the focus; the pointer is over the right pane, which scrolls 3 lines
    // from offset 0 and then 3 more. At right offset 6 its line 11 is on the sync row, which is
    // left line 8 (right line = left line + 3), so the left offset is 8 - 5 = 3.
    for keymap in BOTH {
        let mut h = Harness::one(keymap, shifted(60));
        h.set_focus(Side::Left);
        h.settle();
        h.wheel(down(), RIGHT_TEXT + 3, 5);
        assert_eq!(h.offset(Side::Right), 3, "{keymap:?}");
        h.wheel(down(), RIGHT_TEXT + 3, 5);
        assert_eq!(h.offset(Side::Right), 6, "{keymap:?}");
        assert_eq!(h.offset(Side::Left), 3, "{keymap:?}");
    }
}

#[test]
fn ac3_each_wheel_step_is_3_lines_and_the_wheel_up_goes_back() {
    for keymap in BOTH {
        let mut h = Harness::one(keymap, equal(60));
        h.wheel(down(), LEFT_TEXT + 3, 5);
        h.wheel(down(), LEFT_TEXT + 3, 5);
        assert_eq!(h.offset(Side::Left), 6, "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 6, "{keymap:?}");
        h.wheel(up(), LEFT_TEXT + 3, 5);
        assert_eq!(h.offset(Side::Left), 3, "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 3, "{keymap:?}");
    }
}

#[test]
fn ac3_the_wheel_stops_at_the_top_and_at_the_end_of_the_text() {
    // 60 lines in 11 rows: the last offset is 49.
    let mut h = Harness::one(KeymapName::Meld, equal(60));
    h.wheel(up(), RIGHT_TEXT + 3, 5);
    assert_eq!(h.offset(Side::Right), 0);
    for _ in 0..30 {
        h.wheel(down(), RIGHT_TEXT + 3, 5);
    }
    assert_eq!(h.offset(Side::Right), 49);
    assert_eq!(h.offset(Side::Left), 49);
}

#[test]
fn ac3_the_wheel_over_the_text_does_not_edit_or_select_anything() {
    let mut h = Harness::one(KeymapName::Vim, equal(60));
    let (left, right) = (h.text(Side::Left), h.text(Side::Right));
    h.wheel(down(), LEFT_TEXT + 3, 5);
    assert_eq!((h.text(Side::Left), h.text(Side::Right)), (left, right));
    assert_eq!(h.selection(Side::Left), None);
    assert_eq!(h.selection(Side::Right), None);
}

// ---- AC4 ----

#[test]
fn ac4_a_wheel_to_the_right_scrolls_both_panes_sideways_by_the_same_offset() {
    for keymap in BOTH {
        for column in [LEFT_TEXT + 3, RIGHT_TEXT + 3] {
            let mut h = Harness::one(keymap, long_lines());
            assert_eq!((h.hoffset(Side::Left), h.hoffset(Side::Right)), (0, 0));
            h.wheel(MouseEventKind::ScrollRight, column, 5);
            let offset = h.hoffset(Side::Left);
            assert!(offset > 0, "scrolled right to {offset}, {keymap:?}");
            assert_eq!(h.hoffset(Side::Right), offset, "{keymap:?}");
        }
    }
}

#[test]
fn ac4_a_wheel_to_the_left_scrolls_both_panes_back_and_stops_at_zero() {
    for keymap in BOTH {
        let mut h = Harness::one(keymap, long_lines());
        h.wheel(MouseEventKind::ScrollRight, LEFT_TEXT + 3, 5);
        h.wheel(MouseEventKind::ScrollRight, LEFT_TEXT + 3, 5);
        let two = h.hoffset(Side::Left);
        h.wheel(MouseEventKind::ScrollLeft, RIGHT_TEXT + 3, 5);
        let one = h.hoffset(Side::Left);
        assert!(one < two, "{one} < {two}, {keymap:?}");
        assert_eq!(h.hoffset(Side::Right), one, "{keymap:?}");
        for _ in 0..5 {
            h.wheel(MouseEventKind::ScrollLeft, RIGHT_TEXT + 3, 5);
        }
        assert_eq!((h.hoffset(Side::Left), h.hoffset(Side::Right)), (0, 0));
    }
}

#[test]
fn ac4_a_sideways_wheel_leaves_the_vertical_offsets_alone() {
    let mut h = Harness::one(KeymapName::Meld, long_lines());
    h.scroll(Side::Right, 10, 10, 0);
    h.wheel(MouseEventKind::ScrollRight, LEFT_TEXT + 3, 5);
    assert_eq!((h.offset(Side::Left), h.offset(Side::Right)), (10, 10));
}

// ---- AC12 ----

fn right() -> MouseEventKind {
    MouseEventKind::ScrollRight
}

fn left() -> MouseEventKind {
    MouseEventKind::ScrollLeft
}

/// Both panes' horizontal offsets.
fn hoffsets(h: &mut Harness) -> (usize, usize) {
    (h.hoffset(Side::Left), h.hoffset(Side::Right))
}

#[test]
fn ac12_each_sideways_wheel_step_moves_both_panes_3_columns() {
    // The lines are 300 characters long, far wider than either pane.
    for keymap in BOTH {
        for column in [LEFT_TEXT + 3, RIGHT_TEXT + 3] {
            let mut h = Harness::one(keymap, long_lines());
            h.wheel(right(), column, 5);
            assert_eq!(hoffsets(&mut h), (3, 3), "{keymap:?} at {column}");
            h.wheel(right(), column, 5);
            assert_eq!(hoffsets(&mut h), (6, 6), "{keymap:?} at {column}");
            h.wheel(left(), column, 5);
            assert_eq!(hoffsets(&mut h), (3, 3), "{keymap:?} at {column}");
        }
    }
}

#[test]
fn ac12_scrolling_left_stops_at_column_0() {
    for keymap in BOTH {
        let mut h = Harness::one(keymap, long_lines());
        h.wheel(left(), LEFT_TEXT + 3, 5);
        assert_eq!(hoffsets(&mut h), (0, 0), "{keymap:?}");
        h.wheel(right(), LEFT_TEXT + 3, 5);
        h.wheel(left(), RIGHT_TEXT + 3, 5);
        h.wheel(left(), RIGHT_TEXT + 3, 5);
        assert_eq!(hoffsets(&mut h), (0, 0), "{keymap:?}");
    }
}

#[test]
fn ac12_the_sideways_offset_holds_on_the_next_draw_with_either_pane_focused() {
    // The cursor stays at column 0 of line 0 until the wheel moves the view; edtui must not pull
    // the offset back to it when the screen is drawn again.
    for keymap in BOTH {
        for side in [Side::Left, Side::Right] {
            let mut h = Harness::one(keymap, long_lines());
            h.set_focus(side);
            h.settle();
            for _ in 0..4 {
                h.wheel(right(), LEFT_TEXT + 3, 5);
            }
            h.settle();
            assert_eq!(hoffsets(&mut h), (12, 12), "{keymap:?} {side:?}");
        }
    }
}

// ---- AC13 ----

/// 40 lines `line 0` to `line 39`, except line 30 (below the first view), which is `long`.
fn with_line_30(long: &str) -> String {
    (0..40)
        .map(|i| {
            if i == 30 {
                format!("{long}\n")
            } else {
                format!("line {i}\n")
            }
        })
        .collect()
}

/// A file whose line 30 is `left` characters wide on the left and `right` on the right.
fn widths(left: usize, right: usize) -> Texts {
    (
        with_line_30(&"x".repeat(left)),
        with_line_30(&"y".repeat(right)),
    )
}

/// Many sideways steps to the right, over `column`.
fn far_right(h: &mut Harness, column: u16) {
    for _ in 0..60 {
        h.wheel(right(), column, 5);
    }
}

#[test]
fn ac13_scrolling_right_stops_where_the_longest_left_line_ends_at_its_pane_edge() {
    // The left text is 37 columns wide, the right one 38. A 100-character left line ends at the
    // left edge after 100 - 37 = 63 columns; the 60-character right line would stop at 22.
    for keymap in BOTH {
        for column in [LEFT_TEXT + 3, RIGHT_TEXT + 3] {
            let mut h = Harness::one(keymap, widths(100, 60));
            far_right(&mut h, column);
            assert_eq!(hoffsets(&mut h), (63, 63), "{keymap:?} at {column}");
        }
    }
}

#[test]
fn ac13_scrolling_right_stops_where_the_longest_right_line_ends_at_its_pane_edge() {
    // A 100-character right line ends at the right pane's edge (38 columns) after 62 columns.
    for keymap in BOTH {
        for column in [LEFT_TEXT + 3, RIGHT_TEXT + 3] {
            let mut h = Harness::one(keymap, widths(60, 100));
            far_right(&mut h, column);
            assert_eq!(hoffsets(&mut h), (62, 62), "{keymap:?} at {column}");
        }
    }
}

#[test]
fn ac13_the_last_step_to_the_right_stops_short_at_the_edge() {
    // 63 columns of scroll: 21 steps of 3 reach it exactly, so a line one column longer needs a
    // 22nd step of only 1 column.
    for keymap in BOTH {
        let mut h = Harness::one(keymap, widths(101, 60));
        for _ in 0..21 {
            h.wheel(right(), LEFT_TEXT + 3, 5);
        }
        assert_eq!(hoffsets(&mut h), (63, 63), "{keymap:?}");
        h.wheel(right(), LEFT_TEXT + 3, 5);
        assert_eq!(hoffsets(&mut h), (64, 64), "{keymap:?}");
        h.wheel(right(), LEFT_TEXT + 3, 5);
        assert_eq!(hoffsets(&mut h), (64, 64), "{keymap:?}");
    }
}

#[test]
fn ac13_files_whose_lines_all_fit_do_not_scroll_sideways() {
    // Every line fits: the widest left line fills the left text exactly (37 columns), the widest
    // right line the right text (38 columns).
    for keymap in BOTH {
        for texts in [equal(40), widths(37, 38)] {
            let mut h = Harness::one(keymap, texts);
            far_right(&mut h, LEFT_TEXT + 3);
            far_right(&mut h, RIGHT_TEXT + 3);
            assert_eq!(hoffsets(&mut h), (0, 0), "{keymap:?}");
        }
    }
}

#[test]
fn ac13_tabs_count_as_the_columns_they_are_drawn_in() {
    // With a tab width of 4, ten tabs and an `x` are 41 columns wide but only 11 characters:
    // the left line ends at the left edge (37 columns) after 4 columns.
    for keymap in BOTH {
        let tabs = format!("{}x", "\t".repeat(10));
        let texts = (with_line_30(&tabs), with_line_30(&tabs));
        let config = Config {
            tab_width: 4,
            ..Harness::config(keymap)
        };
        let mut h = Harness::build(config, 120, 14, vec![("a.rs".to_string(), texts)]);
        far_right(&mut h, LEFT_TEXT + 3);
        assert_eq!(hoffsets(&mut h), (4, 4), "{keymap:?}");
    }
}

#[test]
fn ac13_the_stop_follows_an_edit_that_lengthens_the_longest_line() {
    // Both line 30s are 60 characters: the view stops at 60 - 37 = 23. Typing 40 characters at
    // the end of the right one makes it 100 wide, which stops at 100 - 38 = 62. The stop is
    // worked out again from the edited text, not kept from before the edit.
    let mut h = Harness::one(KeymapName::Meld, widths(60, 60));
    far_right(&mut h, RIGHT_TEXT + 3);
    assert_eq!(hoffsets(&mut h), (23, 23));
    h.move_cursor(Side::Right, 30, 60);
    for _ in 0..40 {
        h.press(CtKey::Char('z'), KeyModifiers::NONE);
    }
    // Back to the start of the line, so that the view scrolls from column 0 again.
    h.press(CtKey::Home, KeyModifiers::NONE);
    assert_eq!(hoffsets(&mut h), (0, 0));
    far_right(&mut h, RIGHT_TEXT + 3);
    assert_eq!(hoffsets(&mut h), (62, 62));
}

// ---- AC14 ----

/// The focused `side`'s cursor on the short line 30 of a file whose other side has a line 100
/// columns wide, the wheel turned far to the right over that pane.
fn past_the_cursor_line(keymap: KeymapName, side: Side) -> Harness {
    let texts = match side {
        Side::Left => widths(60, 100),
        Side::Right => widths(100, 60),
    };
    let mut h = Harness::one(keymap, texts);
    h.move_cursor(side, 30, 0);
    let column = match side {
        Side::Left => LEFT_TEXT + 3,
        Side::Right => RIGHT_TEXT + 3,
    };
    far_right(&mut h, column);
    h
}

#[test]
fn ac14_past_the_focused_cursor_line_the_panes_stay_aligned_and_the_cursor_is_not_drawn() {
    // The other side's 100-column line stops the view at 63 (left text 37 wide) or 62 (right
    // text 38 wide), past the end of the focused cursor's 60-column line.
    for keymap in BOTH {
        for (side, stop) in [(Side::Right, 63), (Side::Left, 62)] {
            let mut h = past_the_cursor_line(keymap, side);
            assert_eq!(hoffsets(&mut h), (stop, stop), "{keymap:?} {side:?}");
            assert_eq!(h.app.cursor_position(), None, "{keymap:?} {side:?}");
            h.settle();
            assert_eq!(hoffsets(&mut h), (stop, stop), "{keymap:?} {side:?}");
            assert_eq!(h.app.cursor_position(), None, "{keymap:?} {side:?}");
        }
    }
}

#[test]
fn ac14_a_vertical_wheel_step_is_not_a_key_and_keeps_the_view_past_the_cursor_line() {
    // The wheel moves the cursor down with the view (AC3), but only a key brings the view back.
    for keymap in BOTH {
        for (side, stop) in [(Side::Right, 63), (Side::Left, 62)] {
            let mut h = past_the_cursor_line(keymap, side);
            let column = match side {
                Side::Left => LEFT_TEXT + 3,
                Side::Right => RIGHT_TEXT + 3,
            };
            h.wheel(down(), column, 5);
            assert_eq!(hoffsets(&mut h), (stop, stop), "{keymap:?} {side:?}");
        }
    }
}

#[test]
fn ac14_the_next_key_that_moves_the_cursor_brings_the_view_back_to_it() {
    // The cursor's line ends at column 60 and line 31 below it at column 7: once a key moves the
    // cursor down, the view comes back far enough to show it, and both panes share the offset.
    for keymap in BOTH {
        for side in [Side::Right, Side::Left] {
            let mut h = past_the_cursor_line(keymap, side);
            h.press(CtKey::Down, KeyModifiers::NONE);
            let (row, column) = h.cursor(side);
            assert_eq!(row, 31, "the key moved the cursor, {keymap:?} {side:?}");
            let (offset, other) = hoffsets(&mut h);
            assert_eq!(offset, other, "{keymap:?} {side:?}");
            assert!(
                offset <= column,
                "view back to the cursor at {column}: {offset}, {keymap:?} {side:?}"
            );
            assert!(h.app.cursor_position().is_some(), "{keymap:?} {side:?}");
        }
    }
}

// ---- AC5 ----

#[test]
fn ac5_a_drag_in_the_left_pane_selects_text_and_changes_none() {
    // Text row 2 (screen row 3) is line 2, `line 2`, 6 characters; from text column 2 to 4.
    for keymap in BOTH {
        let mut h = Harness::one(keymap, equal(60));
        let (left, right) = (h.text(Side::Left), h.text(Side::Right));
        h.drag((LEFT_TEXT + 2, 3), (LEFT_TEXT + 4, 3));
        assert_eq!(h.focus(), Focus::LeftPane, "{keymap:?}");
        assert_eq!(
            h.selection(Side::Left),
            Some(((2, 2), (2, 4))),
            "{keymap:?}"
        );
        assert_eq!((h.text(Side::Left), h.text(Side::Right)), (left, right));
    }
}

#[test]
fn ac5_a_drag_in_the_right_pane_selects_text() {
    for keymap in BOTH {
        let mut h = Harness::one(keymap, equal(60));
        h.drag((RIGHT_TEXT + 1, 2), (RIGHT_TEXT + 4, 4));
        assert_eq!(h.focus(), Focus::RightPane, "{keymap:?}");
        assert_eq!(
            h.selection(Side::Right),
            Some(((1, 1), (3, 4))),
            "{keymap:?}"
        );
        assert_eq!(h.selection(Side::Left), None, "{keymap:?}");
    }
}

#[test]
fn ac5_a_drag_after_a_key_opened_another_file_selects_nothing() {
    // The press was on `a.rs`; the drag that follows the switch to `b.rs` does not select from it.
    for keymap in BOTH {
        let mut h = Harness::three(keymap, 120);
        h.mouse(MouseEventKind::Down(MouseButton::Left), RIGHT_TEXT + 1, 2);
        match keymap {
            KeymapName::Meld => h.press(CtKey::Down, KeyModifiers::ALT | KeyModifiers::SHIFT),
            KeymapName::Vim => {
                h.press(CtKey::Char(']'), KeyModifiers::NONE);
                h.press(CtKey::Char('f'), KeyModifiers::NONE);
            }
        }
        assert_eq!(h.open().as_deref(), Some("b.rs"), "{keymap:?}");
        h.mouse(MouseEventKind::Drag(MouseButton::Left), RIGHT_TEXT + 4, 4);
        h.mouse(MouseEventKind::Up(MouseButton::Left), RIGHT_TEXT + 4, 4);
        assert_eq!(h.selection(Side::Right), None, "{keymap:?}");
        assert_eq!(h.selection(Side::Left), None, "{keymap:?}");
    }
}

// ---- AC6 ----

#[test]
fn ac6_a_click_on_the_gutter_changes_no_text_and_no_selection() {
    // The gutter is columns 72 to 76. A selection made before the click stays as it was.
    for keymap in BOTH {
        let mut h = Harness::one(keymap, shifted(60));
        h.state(Side::Right).selection =
            Some(edtui::Selection::new(Index2::new(5, 1), Index2::new(5, 4)));
        let selected = h.selection(Side::Right);
        assert!(selected.is_some());
        let (left, right) = (h.text(Side::Left), h.text(Side::Right));
        for row in [1, 4, 6, 11] {
            h.click(74, row);
        }
        assert_eq!((h.text(Side::Left), h.text(Side::Right)), (left, right));
        assert_eq!(h.selection(Side::Right), selected, "{keymap:?}");
        assert_eq!(h.selection(Side::Left), None, "{keymap:?}");
        assert!(!h.app.open_file().is_some_and(|view| view.unsaved));
    }
}

// ---- AC7 ----

fn without_mouse(keymap: KeymapName, files: Vec<(String, Texts)>) -> Harness {
    let config = Config {
        keymap,
        mouse: false,
        ..Config::default()
    };
    Harness::build(config, 120, 14, files)
}

fn three_files(texts: fn() -> Texts) -> Vec<(String, Texts)> {
    ["a.rs", "b.rs", "c.rs"]
        .into_iter()
        .map(|path| (path.to_string(), texts()))
        .collect()
}

#[test]
fn ac7_without_the_mouse_a_click_on_a_sidebar_row_opens_nothing() {
    for keymap in BOTH {
        let mut h = without_mouse(keymap, three_files(|| equal(40)));
        h.click(5, 2);
        assert_eq!(h.open().as_deref(), Some("a.rs"), "{keymap:?}");
        assert_eq!(h.focus(), Focus::RightPane, "{keymap:?}");
    }
}

#[test]
fn ac7_without_the_mouse_a_click_in_a_pane_changes_neither_focus_nor_cursor() {
    for keymap in BOTH {
        let mut h = without_mouse(keymap, vec![("a.rs".to_string(), equal(60))]);
        h.set_focus(Side::Left);
        let (left, right) = (h.cursor(Side::Left), h.cursor(Side::Right));
        h.click(RIGHT_TEXT + 4, 4);
        assert_eq!(h.focus(), Focus::LeftPane, "{keymap:?}");
        assert_eq!((h.cursor(Side::Left), h.cursor(Side::Right)), (left, right));
    }
}

#[test]
fn ac7_without_the_mouse_the_wheel_and_a_drag_change_nothing() {
    for keymap in BOTH {
        let mut h = without_mouse(keymap, vec![("a.rs".to_string(), long_lines())]);
        h.wheel(down(), LEFT_TEXT + 3, 5);
        h.wheel(MouseEventKind::ScrollRight, LEFT_TEXT + 3, 5);
        h.drag((LEFT_TEXT + 2, 3), (LEFT_TEXT + 6, 3));
        assert_eq!((h.offset(Side::Left), h.offset(Side::Right)), (0, 0));
        assert_eq!((h.hoffset(Side::Left), h.hoffset(Side::Right)), (0, 0));
        assert_eq!(h.selection(Side::Left), None, "{keymap:?}");
        assert_eq!(h.focus(), Focus::RightPane, "{keymap:?}");
    }
}

// ---- AC8 ----

#[test]
fn ac8_no_action_switches_the_mouse_capture() {
    // Every bindable action is in the table; none is about the mouse, so no key can be bound to
    // switch the capture, and a user cannot bind one either.
    for action in Action::all() {
        let text = format!("{} {}", action.name(), action.label()).to_lowercase();
        assert!(
            !text.contains("mouse") && !text.contains("capture"),
            "{}",
            action.name()
        );
    }
    for name in [
        "toggle-mouse",
        "mouse",
        "mouse-capture",
        "toggle-mouse-capture",
    ] {
        assert!(Action::parse(name).is_err(), "{name}");
    }
}

// ---- AC9 ----

#[test]
fn ac9_a_click_on_a_pane_title_or_border_focuses_it_without_moving_the_cursor() {
    // Left pane: top border and title row 0, bottom border row 12, side borders columns 30 and
    // 71. Right pane: columns 77 and 119.
    let left = [(40, 0), (30, 5), (71, 5), (40, 12)];
    let right = [(100, 0), (77, 5), (119, 5), (100, 12)];
    for keymap in BOTH {
        for (side, points, other) in [
            (Side::Left, left, Side::Right),
            (Side::Right, right, Side::Left),
        ] {
            for (column, row) in points {
                let mut h = Harness::one(keymap, equal(60));
                h.scroll(Side::Right, 10, 12, 3);
                h.scroll(Side::Left, 10, 14, 2);
                h.set_focus(other);
                let cursors = (h.cursor(Side::Left), h.cursor(Side::Right));
                h.click(column, row);
                let focused = match side {
                    Side::Left => Focus::LeftPane,
                    Side::Right => Focus::RightPane,
                };
                assert_eq!(h.focus(), focused, "{keymap:?} {column},{row}");
                assert_eq!(
                    (h.cursor(Side::Left), h.cursor(Side::Right)),
                    cursors,
                    "{keymap:?} {column},{row}"
                );
            }
        }
    }
}

#[test]
fn ac9_a_click_on_the_line_number_column_puts_the_cursor_at_the_start_of_that_line() {
    // The number column is the 3 columns after the border: x 31 to 33 on the left, 78 to 80 on
    // the right. Both panes are at offset 10; text row 2 (screen row 3) is line 12.
    for keymap in BOTH {
        for column in [31, 32, 33] {
            let mut h = Harness::one(keymap, equal(60));
            h.scroll(Side::Right, 10, 10, 4);
            h.set_focus(Side::Right);
            h.click(column, 3);
            assert_eq!(h.focus(), Focus::LeftPane, "{keymap:?} {column}");
            assert_eq!(h.cursor(Side::Left), (12, 0), "{keymap:?} {column}");
        }
        for column in [78, 79, 80] {
            let mut h = Harness::one(keymap, equal(60));
            h.scroll(Side::Right, 10, 10, 4);
            h.set_focus(Side::Left);
            h.click(column, 3);
            assert_eq!(h.focus(), Focus::RightPane, "{keymap:?} {column}");
            assert_eq!(h.cursor(Side::Right), (12, 0), "{keymap:?} {column}");
        }
    }
}

#[test]
fn ac9_a_click_on_the_gutter_does_nothing() {
    for keymap in BOTH {
        let mut h = Harness::one(keymap, shifted(60));
        h.scroll(Side::Right, 10, 12, 3);
        h.set_focus(Side::Left);
        let cursors = (h.cursor(Side::Left), h.cursor(Side::Right));
        let offsets = (h.offset(Side::Left), h.offset(Side::Right));
        for column in 72..77 {
            h.click(column, 5);
        }
        assert_eq!(h.focus(), Focus::LeftPane, "{keymap:?}");
        assert_eq!((h.cursor(Side::Left), h.cursor(Side::Right)), cursors);
        assert_eq!((h.offset(Side::Left), h.offset(Side::Right)), offsets);
    }
}

// ---- AC10 ----

/// 30 files `f00.rs` to `f29.rs`, the sidebar showing 11 rows of them.
fn many_files() -> Harness {
    let files = (0..30)
        .map(|i| (format!("f{i:02}.rs"), equal(40)))
        .collect();
    Harness::build(Harness::config(KeymapName::Meld), 120, 14, files)
}

fn first_row(h: &mut Harness) -> String {
    h.sidebar_rows().remove(0)
}

#[test]
fn ac10_the_wheel_over_the_sidebar_scrolls_the_list_3_rows_per_step() {
    let mut h = many_files();
    assert!(first_row(&mut h).contains("f00.rs"));
    h.wheel(down(), 5, 5);
    assert!(
        first_row(&mut h).contains("f03.rs"),
        "{:?}",
        h.sidebar_rows()
    );
    h.wheel(down(), 5, 5);
    assert!(
        first_row(&mut h).contains("f06.rs"),
        "{:?}",
        h.sidebar_rows()
    );
    h.wheel(up(), 5, 5);
    assert!(
        first_row(&mut h).contains("f03.rs"),
        "{:?}",
        h.sidebar_rows()
    );
}

#[test]
fn ac10_the_wheel_over_the_sidebar_leaves_the_selection_and_the_panes_alone() {
    let mut h = many_files();
    let offsets = (h.offset(Side::Left), h.offset(Side::Right));
    let focus = h.focus();
    for _ in 0..4 {
        h.wheel(down(), 5, 5);
    }
    assert_eq!(h.open().as_deref(), Some("f00.rs"));
    assert_eq!(
        h.app.model.selected().map(|e| e.path.display().to_string()),
        Some("f00.rs".to_string())
    );
    assert_eq!(h.focus(), focus);
    assert_eq!((h.offset(Side::Left), h.offset(Side::Right)), offsets);
}

#[test]
fn ac10_the_list_stops_scrolling_at_its_last_file() {
    let mut h = many_files();
    for _ in 0..30 {
        h.wheel(down(), 5, 5);
    }
    let rows = h.sidebar_rows();
    assert!(rows.iter().any(|row| row.contains("f29.rs")), "{rows:?}");
    assert!(!rows.iter().any(|row| row.contains("f00.rs")), "{rows:?}");
    for _ in 0..30 {
        h.wheel(up(), 5, 5);
    }
    assert!(first_row(&mut h).contains("f00.rs"));
}

#[test]
fn ac10_a_keyboard_move_brings_the_selection_back_into_view() {
    // The wheel scrolled the list away from the selection (f00); the next key move selects f01
    // and the list shows it again.
    let mut h = many_files();
    for _ in 0..4 {
        h.wheel(down(), 5, 5);
    }
    assert!(!h.sidebar_rows().iter().any(|row| row.contains("f01.rs")));
    h.press(CtKey::Char('o'), KeyModifiers::CONTROL);
    assert_eq!(h.focus(), Focus::Sidebar);
    h.press(CtKey::Down, KeyModifiers::NONE);
    let rows = h.sidebar_rows();
    assert!(rows.iter().any(|row| row.contains("f01.rs")), "{rows:?}");
}

// ---- AC15 ----

/// 30 files `f00.rs` to `f29.rs` (the first selected) at `width` columns.
fn many_files_at(keymap: KeymapName, width: u16) -> Harness {
    let files = (0..30)
        .map(|i| (format!("f{i:02}.rs"), equal(40)))
        .collect();
    Harness::build(Harness::config(keymap), width, 14, files)
}

/// Whether the selected file `f00.rs` is drawn in the left 30 columns of the screen.
fn selected_drawn(h: &mut Harness) -> bool {
    h.screen()
        .iter()
        .any(|row| row.chars().take(30).collect::<String>().contains("f00.rs"))
}

#[test]
fn ac15_showing_a_docked_sidebar_again_opens_it_with_the_selection_in_view() {
    for keymap in BOTH {
        let mut h = many_files_at(keymap, 120);
        assert_eq!(h.app.sidebar_placement(), Placement::Docked);
        for _ in 0..4 {
            h.wheel(down(), 5, 5);
        }
        assert!(!selected_drawn(&mut h), "{keymap:?}");
        toggle(&mut h, keymap);
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        toggle(&mut h, keymap);
        assert_eq!(h.app.sidebar_placement(), Placement::Docked, "{keymap:?}");
        assert!(selected_drawn(&mut h), "{keymap:?}");
    }
}

#[test]
fn ac15_showing_a_floating_sidebar_again_opens_it_with_the_selection_in_view() {
    for keymap in BOTH {
        let mut h = many_files_at(keymap, 80);
        toggle(&mut h, keymap);
        assert_eq!(h.app.sidebar_placement(), Placement::Floating, "{keymap:?}");
        for _ in 0..4 {
            h.wheel(down(), 5, 5);
        }
        assert!(!selected_drawn(&mut h), "{keymap:?}");
        toggle(&mut h, keymap);
        assert_eq!(h.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        toggle(&mut h, keymap);
        assert_eq!(h.app.sidebar_placement(), Placement::Floating, "{keymap:?}");
        assert!(selected_drawn(&mut h), "{keymap:?}");
    }
}

// ---- AC11 ----

#[test]
fn ac11_a_click_on_a_docked_sidebar_row_opens_the_file_and_keeps_the_focus_in_the_sidebar() {
    for keymap in BOTH {
        let mut h = Harness::three(keymap, 120);
        assert_eq!(h.app.sidebar_placement(), Placement::Docked);
        h.click(5, 3);
        assert_eq!(h.open().as_deref(), Some("c.rs"), "{keymap:?}");
        assert_eq!(h.focus(), Focus::Sidebar, "{keymap:?}");
        assert_eq!(h.app.sidebar_placement(), Placement::Docked, "{keymap:?}");
    }
}

#[test]
fn ac11_a_click_on_a_docked_row_from_a_pane_moves_the_focus_to_the_sidebar() {
    for keymap in BOTH {
        let mut h = Harness::three(keymap, 120);
        assert_eq!(h.focus(), Focus::RightPane);
        h.click(5, 2);
        assert_eq!(h.open().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(h.focus(), Focus::Sidebar, "{keymap:?}");
    }
}
