//! S049 tests: linked vertical and horizontal scrolling (D033, D039, D045, D055, D061, D063).
//!
//! The application is driven the way the loop drives it: events, then `poll` and a draw. A test
//! that scrolls a pane without a key sets that pane's offset and cursor on the state, as the
//! story says, and then lets the application draw, which is where edtui settles its offsets.
//!
//! Geometry, worked out by hand. A screen `h` rows high has `h - 1` rows of panes and
//! `h - 3` text rows inside their borders; the sync row is text row `(h - 3) / 2` (D045):
//!
//! | screen rows | text rows | sync row |
//! |-------------|-----------|----------|
//! | 14          | 11        | 5        |
//! | 15          | 12        | 6        |
//! | 20          | 17        | 8        |
//!
//! A pane's text row `r` is screen row `r + 1` (the top border). With the line-number column
//! of D061 (digits of the larger line count, plus one column for the marker) the text of a line
//! starts that many columns after the pane's left border.
//!
//! The files, all with the lines `line 0`, `line 1`, ... unless said otherwise:
//!
//! * [`equal`]: both sides alike, no changes.
//! * [`shifted`]: the right side has three extra lines `new a`, `new b`, `new c` first, so
//!   left line `l` sits at right line `l + 3` (one added change, then an equal run).
//! * [`replaced`]: 20 common lines, then 10 lines `old i` on the left against 4 lines `new i` on
//!   the right (the change `[20, 30)` against `[20, 24)`), then 20 common lines.

use std::path::{Path, PathBuf};

use crossterm::event::{
    Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use edtui::{EditorMode, Index2};
use mend_core::compare::{Side, sync_row};
use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile};
use mend_core::keymap::Focus;
use mend_core::review::ReviewModel;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{App, Look, Setup};
use crate::app::loader::{Loaded, Loader};

/// A loader that answers every start at once with the given texts.
struct Instant {
    left: String,
    right: String,
    loaded: Vec<Loaded>,
}

impl Loader for Instant {
    fn start(&mut self, path: &Path) {
        self.loaded.push(Loaded {
            path: path.to_path_buf(),
            left: self.left.clone(),
            right: self.right.clone(),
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

/// `total` lines on both sides, no changes.
fn equal(total: usize) -> (String, String) {
    (lines(0..total, "line"), lines(0..total, "line"))
}

/// Left `line 0..total`; right the same after three extra lines at the top.
fn shifted(total: usize) -> (String, String) {
    let right = format!("new a\nnew b\nnew c\n{}", lines(0..total, "line"));
    (lines(0..total, "line"), right)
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

struct Harness {
    app: App,
    width: u16,
    height: u16,
}

impl Harness {
    fn new(keymap: KeymapName, height: u16, files: (String, String)) -> Harness {
        let width = 120;
        let mut model = ReviewModel::new();
        model.refresh(
            &[ChangedFile {
                status: ChangeStatus::Modified,
                path: PathBuf::from("a.rs"),
                old_path: None,
                old_mode: Some(0o100644),
                new_mode: Some(0o100644),
                old_id: None,
                binary: false,
            }],
            &[],
            &[],
            &[],
        );
        let config = Config {
            keymap,
            ..Config::default()
        };
        let loader = Instant {
            left: files.0,
            right: files.1,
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

    /// A meld-keymap application on a 14-row screen.
    fn meld(files: (String, String)) -> Harness {
        Harness::new(KeymapName::Meld, 14, files)
    }

    /// A vim-keymap application on a 14-row screen.
    fn vim(files: (String, String)) -> Harness {
        Harness::new(KeymapName::Vim, 14, files)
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

    fn press(&mut self, code: CtKey, modifiers: KeyModifiers) {
        self.event(Event::Key(CtKeyEvent::new(code, modifiers)));
    }

    fn ctrl(&mut self, c: char) {
        self.press(CtKey::Char(c), KeyModifiers::CONTROL);
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.press(CtKey::Char(c), KeyModifiers::NONE);
        }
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

    fn focus(&mut self, side: Side) {
        self.app.set_focus(match side {
            Side::Left => Focus::LeftPane,
            Side::Right => Focus::RightPane,
        });
    }

    fn rows(&self) -> usize {
        self.app.text_rows()
    }

    fn state(&mut self, side: Side) -> &mut edtui::EditorState {
        let view = self.app.open_file_mut().expect("a file is open");
        match side {
            Side::Left => &mut view.left,
            Side::Right => &mut view.right,
        }
    }

    /// The first line the pane shows.
    fn offset(&mut self, side: Side) -> usize {
        self.state(side).viewport_offset().1
    }

    /// The first column the pane shows.
    fn hoffset(&mut self, side: Side) -> usize {
        self.state(side).viewport_offset().0
    }

    fn cursor(&mut self, side: Side) -> (usize, usize) {
        let cursor = self.state(side).cursor;
        (cursor.row, cursor.col)
    }

    /// Scrolls `side` (which must be the focused pane) to `offset` with its cursor at
    /// (`row`, `col`), then draws.
    fn scroll(&mut self, side: Side, offset: usize, row: usize, col: usize) {
        self.focus(side);
        let x = self.hoffset(side);
        let state = self.state(side);
        state.set_viewport_offset(x, offset);
        state.cursor = Index2::new(row, col);
        self.settle();
    }

    /// Moves `side`'s cursor, then draws: edtui settles the offsets as it does for a key.
    fn move_cursor(&mut self, side: Side, row: usize, col: usize) {
        self.focus(side);
        self.state(side).cursor = Index2::new(row, col);
        self.settle();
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
        let start = usize::from(pane.x) + 1 + self.number_width();
        let end = usize::from(pane.right()) - 1;
        line.chars()
            .skip(start)
            .take(end - start)
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    /// The width of the line-number column plus marker (D061).
    fn number_width(&mut self) -> usize {
        let view = self.app.open_file().expect("a file is open");
        let largest = view.diff.left_lines.max(view.diff.right_lines);
        largest.to_string().len() + 1
    }
}

const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

fn other(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

// ---- AC1 ----

#[test]
fn ac1_the_sync_row_is_the_middle_row_of_the_panes() {
    // Screen rows 14, 15 and 20 give sync rows 5, 6 and 8. With the left pane's line 25 + sync
    // on the sync row, both panes show `line (20 + sync)` on that row, whatever the shift.
    for (height, sync) in [(14, 5), (15, 6), (20, 8)] {
        let mut h = Harness::new(KeymapName::Meld, height, shifted(60));
        assert_eq!(h.rows() / 2, sync, "height {height}");
        h.scroll(Side::Left, 20, 20 + sync, 0);
        let expected = format!("line {}", 20 + sync);
        assert_eq!(h.text(Side::Left, sync), expected, "left, height {height}");
        assert_eq!(
            h.text(Side::Right, sync),
            expected,
            "right, height {height}"
        );
    }
}

#[test]
fn ac1_the_focused_pane_drives_whichever_it_is() {
    // Right pane focused: its line 28 on the sync row (offset 23) is left line 25 (offset 20).
    let mut h = Harness::meld(shifted(60));
    h.scroll(Side::Right, 23, 28, 0);
    assert_eq!(h.offset(Side::Right), 23);
    assert_eq!(h.offset(Side::Left), 20);
    // Left pane focused: its line 40 on the sync row (offset 35) is right line 43 (offset 38).
    h.scroll(Side::Left, 35, 40, 0);
    assert_eq!(h.offset(Side::Left), 35);
    assert_eq!(h.offset(Side::Right), 38);
}

#[test]
fn ac1_a_cursor_that_leaves_the_view_drives_the_other_pane() {
    // The right pane starts at offset 0 with the cursor on line 0. Moving the cursor to line 30
    // makes edtui scroll the pane until the cursor is on its last row, offset 20; the other pane
    // follows from that offset: right line 25 on the sync row is left line 22, offset 17.
    let mut h = Harness::meld(shifted(60));
    h.focus(Side::Right);
    h.move_cursor(Side::Right, 30, 0);
    assert_eq!(h.offset(Side::Right), 20);
    assert_eq!(h.offset(Side::Left), 17);
}

// ---- AC2 ----

#[test]
fn ac2_story_example_equal_run_shifted_by_three() {
    // 20-row screen, sync row 8: right starts 3 lines later. Left line 40 on row 8 (offset 32)
    // puts right line 43 on row 8 (offset 35).
    let mut h = Harness::new(KeymapName::Meld, 20, shifted(80));
    h.scroll(Side::Left, 32, 40, 0);
    assert_eq!(h.offset(Side::Left), 32);
    assert_eq!(h.offset(Side::Right), 35);
    assert_eq!(h.text(Side::Right, 8), "line 40");
}

#[test]
fn ac2_story_example_change_interpolates_and_rounds_down() {
    // Change [20, 30) on the left against [20, 24) on the right. Driving line a + 5 = 25 gives
    // right line 20 + 5 * 4 / 10 = 22, offset 22 - 5 = 17.
    let mut h = Harness::meld(replaced());
    let changes = h.app.open_file().expect("open").diff.changes.clone();
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (changes[0].left.clone(), changes[0].right.clone()),
        (20..30, 20..24)
    );
    h.scroll(Side::Left, 20, 25, 0);
    assert_eq!(h.offset(Side::Right), 17);
    // a + 9 = 29: 20 + 9 * 4 / 10 = 23 (rounded down from 23.6), offset 18.
    h.scroll(Side::Left, 24, 29, 0);
    assert_eq!(h.offset(Side::Right), 18);
}

#[test]
fn ac2_the_right_pane_drives_through_the_same_mapping_backwards() {
    // Right line 22 on the sync row (offset 17): right [20, 24) against left [20, 30), so the
    // left line is 20 + (22 - 20) * 10 / 4 = 25, offset 20.
    let mut h = Harness::meld(replaced());
    h.scroll(Side::Right, 17, 22, 0);
    assert_eq!(h.offset(Side::Left), 20);
}

#[test]
fn ac2_a_short_other_file_stays_at_the_top() {
    // 20-row screen: a 6-line right file (the first 6 left lines) needs offset 0 whatever the
    // left pane shows.
    let (left, _) = equal(50);
    let right = lines(0..6, "line");
    let mut h = Harness::new(KeymapName::Meld, 20, (left, right));
    h.scroll(Side::Right, 0, 2, 0);
    h.scroll(Side::Left, 20, 28, 0);
    assert_eq!(h.offset(Side::Left), 20);
    assert_eq!(h.offset(Side::Right), 0);
    // The mapped line 25 is clamped to the right file's last line, 5 (S027).
    assert_eq!(h.cursor(Side::Right).0, 5);
}

#[test]
fn ac2_the_offset_is_the_mapped_line_minus_the_sync_row() {
    // Equal files: whichever pane drives, the other shows the same range.
    for side in [Side::Left, Side::Right] {
        let mut h = Harness::meld(equal(60));
        h.scroll(side, 17, 20, 0);
        assert_eq!(h.offset(other(side)), 17, "{side:?}");
    }
}

// ---- AC3 ----

#[test]
fn ac3_the_other_pane_stops_at_the_end_of_its_file() {
    // The left file has 40 lines, the right one only its first 12 (11 text rows, so its last
    // offset is 1). Left offset 5 maps line 10 to right offset 5, clamped to 1; the sync row is
    // not kept on both sides.
    let (left, _) = equal(40);
    let right = lines(0..12, "line");
    let mut h = Harness::meld((left, right));
    // Start from the top of the right file so that the stop at 1 is the pane's doing.
    h.scroll(Side::Right, 0, 5, 0);
    assert_eq!(h.offset(Side::Right), 0);
    h.scroll(Side::Left, 5, 10, 0);
    assert_eq!(h.offset(Side::Left), 5);
    assert_eq!(h.offset(Side::Right), 1);
    // Scrolling further does not move it.
    h.scroll(Side::Left, 25, 30, 0);
    assert_eq!(h.offset(Side::Right), 1);
}

#[test]
fn ac3_the_other_pane_stops_at_the_top_of_its_file() {
    // The left file has four extra lines at the top, so right line l is left line l + 4. After
    // scrolling to left offset 20 (right offset 20 + 5 - 4 - 5 = 16), left offset 0 would need
    // right offset -4 and stops at 0.
    let left = format!("x a\nx b\nx c\nx d\n{}", lines(0..30, "line"));
    let right = lines(0..30, "line");
    let mut h = Harness::meld((left, right));
    h.scroll(Side::Left, 20, 25, 0);
    assert_eq!(h.offset(Side::Right), 16);
    h.scroll(Side::Left, 0, 5, 0);
    assert_eq!(h.offset(Side::Right), 0);
    // Left offset 2 maps its line 7 to right line 3: still above the sync row.
    h.scroll(Side::Left, 2, 7, 0);
    assert_eq!(h.offset(Side::Right), 0);
}

#[test]
fn ac3_the_other_pane_stops_at_the_end_of_an_equal_file() {
    // 30 equal lines: the last offset is 19 on both sides.
    let mut h = Harness::meld(equal(30));
    h.scroll(Side::Left, 19, 29, 0);
    assert_eq!(h.offset(Side::Right), 19);
}

// ---- AC4 ----

#[test]
fn ac4_the_other_cursor_moves_to_the_mapped_line() {
    // Left line 40 on the sync row of 20 rows: right cursor on line 43.
    let mut h = Harness::new(KeymapName::Meld, 20, shifted(80));
    h.scroll(Side::Left, 32, 40, 0);
    assert_eq!(h.cursor(Side::Right).0, 43);
    // And the cursor of the right pane is inside its view.
    let offset = h.offset(Side::Right);
    assert!((offset..offset + h.rows()).contains(&43));
}

#[test]
fn ac12_the_other_cursor_keeps_its_own_column() {
    // Equal lines `line 25` are 7 characters long. The right cursor sits at column 2 of its own;
    // the driver's column 4 is not copied.
    let mut h = Harness::meld(equal(60));
    h.move_cursor(Side::Right, 0, 2);
    h.scroll(Side::Left, 20, 25, 4);
    assert_eq!(h.cursor(Side::Right), (25, 2));
}

/// [`replaced`] with left line 25 (inside the change) 30 characters long, and the panes'
/// change checked: left `[20, 30)` against right `[20, 24)`, so left line 25 maps to right line
/// 22, `new 2`, 5 characters long.
fn replaced_with_long_left_25(keymap: KeymapName) -> Harness {
    let (_, right) = replaced();
    let long = "o".repeat(30);
    let left = format!(
        "{}{}{long}\n{}{}",
        lines(0..20, "same"),
        lines(0..5, "old"),
        lines(6..10, "old"),
        lines(20..40, "same")
    );
    let h = Harness::new(keymap, 14, (left, right));
    let changes = h.app.open_file().expect("open").diff.changes.clone();
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (changes[0].left.clone(), changes[0].right.clone()),
        (20..30, 20..24)
    );
    h
}

#[test]
fn ac12_the_other_cursor_column_is_cut_to_the_line() {
    // The right cursor sits at column 6 of `same 10` (7 characters); the driver is at column 1
    // of its line 25. The mapped right line 22, `new 2`, has 5 characters: the own column 6 is
    // cut to it, in vim's normal mode to its last character, column 4 (edtui's limit there), and
    // the driver's column 1 is not used.
    let mut h = replaced_with_long_left_25(KeymapName::Vim);
    h.move_cursor(Side::Right, 10, 6);
    h.scroll(Side::Left, 20, 25, 1);
    assert_eq!(h.cursor(Side::Right), (22, 4));
}

#[test]
fn ac12_in_insert_mode_the_column_is_cut_to_the_end_of_the_line() {
    // As above with the right pane in vim's insert mode, where the cursor may stand after the
    // last character: the own column 6 is cut to column 5.
    let mut h = replaced_with_long_left_25(KeymapName::Vim);
    h.move_cursor(Side::Right, 10, 6);
    h.state(Side::Right).mode = EditorMode::Insert;
    h.scroll(Side::Left, 20, 25, 1);
    assert_eq!(h.cursor(Side::Right), (22, 5));
}

/// S047 AC16 (Q211): the meld keymap keeps its panes in edtui's insert mode, so the column is cut
/// to the end of the line, after its last character, as in vim's insert mode.
#[test]
fn ac12_in_the_meld_keymap_the_column_is_cut_to_the_end_of_the_line() {
    let mut h = replaced_with_long_left_25(KeymapName::Meld);
    h.move_cursor(Side::Right, 10, 6);
    h.scroll(Side::Left, 20, 25, 1);
    assert_eq!(h.cursor(Side::Right), (22, 5));
}

#[test]
fn ac12_a_kept_column_outside_the_shared_view_is_brought_into_it() {
    // Every line is long. The view is scrolled sideways to the driver's column 100; the right
    // cursor's own column 2 is left of the shared columns, so after a linked vertical scroll it
    // is moved to the first shared column, not to the driver's column.
    let text = format!("{}\n", digits('L')).repeat(40);
    let mut h = Harness::meld((text.clone(), text));
    h.move_cursor(Side::Left, 3, 100);
    let offset = h.hoffset(Side::Left);
    assert!(offset > 2, "scrolled sideways to {offset}");
    assert!(
        offset < 100,
        "the driver's column {offset} is not the first one shown"
    );
    h.state(Side::Right).cursor = Index2::new(3, 2);
    h.scroll(Side::Left, 10, 15, 100);
    assert_eq!(h.hoffset(Side::Right), offset);
    assert_eq!(h.cursor(Side::Right), (15, offset));
}

#[test]
fn ac12_a_kept_column_inside_the_shared_view_stays() {
    // As above with the right cursor's own column one right of the first shared column: it is
    // inside the shared columns, so it is kept, not replaced by the driver's column 100.
    let text = format!("{}\n", digits('L')).repeat(40);
    let mut h = Harness::meld((text.clone(), text));
    h.move_cursor(Side::Left, 3, 100);
    let offset = h.hoffset(Side::Left);
    let own = offset + 1;
    assert!(own < 100, "column {own} is not the driver's");
    h.state(Side::Right).cursor = Index2::new(3, own);
    h.scroll(Side::Left, 10, 15, 100);
    assert_eq!(h.hoffset(Side::Right), offset);
    assert_eq!(h.cursor(Side::Right), (15, own));
}

#[test]
fn ac4_the_left_cursor_keeps_its_column_when_the_right_pane_drives() {
    // Right line 28 on the sync row (offset 23) is left line 25: the left cursor moves there
    // and keeps its own column 3 (`line 25` has 7 characters).
    let mut h = Harness::meld(shifted(60));
    h.move_cursor(Side::Left, 2, 3);
    h.scroll(Side::Right, 23, 28, 5);
    assert_eq!(h.offset(Side::Left), 20);
    assert_eq!(h.cursor(Side::Left), (25, 3));
}

#[test]
fn ac4_the_other_cursor_is_inside_the_view_so_the_offset_stays() {
    // After more draws the offset the pane was given is still there.
    let mut h = Harness::meld(shifted(60));
    h.scroll(Side::Left, 20, 25, 0);
    let before = h.offset(Side::Right);
    assert_eq!(before, 23);
    h.settle();
    h.settle();
    assert_eq!(h.offset(Side::Right), before);
    let (row, _) = h.cursor(Side::Right);
    assert!((before..before + h.rows()).contains(&row));
}

// ---- AC5 ----

#[test]
fn ac5_page_down_and_page_up_move_the_focused_pane_by_height_minus_one() {
    // 14 rows: 11 text rows, so a page is 10 lines. Left offset 20 is right offset 23.
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 14, shifted(100));
        h.scroll(Side::Left, 20, 25, 0);
        h.press(CtKey::PageDown, KeyModifiers::NONE);
        assert_eq!(h.offset(Side::Left), 30, "{keymap:?} down");
        assert_eq!(h.offset(Side::Right), 33, "{keymap:?} down, other follows");
        h.press(CtKey::PageUp, KeyModifiers::NONE);
        assert_eq!(h.offset(Side::Left), 20, "{keymap:?} up");
        assert_eq!(h.offset(Side::Right), 23, "{keymap:?} up, other follows");
    }
}

#[test]
fn ac5_the_page_is_the_height_of_the_view_minus_one() {
    // 20 rows: 17 text rows, a page is 16 lines.
    let mut h = Harness::new(KeymapName::Meld, 20, shifted(100));
    h.scroll(Side::Left, 20, 28, 0);
    h.press(CtKey::PageDown, KeyModifiers::NONE);
    assert_eq!(h.offset(Side::Left), 36);
    assert_eq!(h.offset(Side::Right), 39);
}

#[test]
fn ac5_the_right_pane_can_be_paged_and_the_left_follows() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 14, shifted(100));
        h.scroll(Side::Right, 33, 38, 0);
        h.press(CtKey::PageUp, KeyModifiers::NONE);
        assert_eq!(h.offset(Side::Right), 23, "{keymap:?}");
        assert_eq!(h.offset(Side::Left), 20, "{keymap:?}");
        let (row, _) = h.cursor(Side::Right);
        assert!(
            (23..34).contains(&row),
            "{keymap:?}: the cursor stays in the view"
        );
    }
}

#[test]
fn ac5_the_focused_cursor_stays_inside_the_view() {
    let mut h = Harness::meld(shifted(100));
    h.scroll(Side::Left, 20, 25, 0);
    h.press(CtKey::PageDown, KeyModifiers::NONE);
    let (row, _) = h.cursor(Side::Left);
    assert!((30..41).contains(&row), "cursor row {row}");
    let (row, _) = h.cursor(Side::Right);
    assert!((33..44).contains(&row), "other cursor row {row}");
}

#[test]
fn ac5_paging_stops_at_the_ends_of_the_file() {
    // 100 left lines in 11 text rows: the last left offset is 89. From offset 85 a page down
    // stops there, with the cursor (line 90 + 10) on the last line, 99; the right pane follows
    // the left line 94 on the sync row to right line 97, offset 92, its own last offset.
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 14, shifted(100));
        h.scroll(Side::Left, 85, 90, 0);
        h.press(CtKey::PageDown, KeyModifiers::NONE);
        assert_eq!(h.offset(Side::Left), 89, "{keymap:?} down");
        assert_eq!(h.cursor(Side::Left).0, 99, "{keymap:?} down");
        assert_eq!(h.offset(Side::Right), 92, "{keymap:?} down, other follows");
        // From offset 5 a page up stops at the top, the cursor (line 10 - 10) on line 0; left
        // line 5 on the sync row is right line 8, offset 3.
        h.scroll(Side::Left, 5, 10, 0);
        h.press(CtKey::PageUp, KeyModifiers::NONE);
        assert_eq!(h.offset(Side::Left), 0, "{keymap:?} up");
        assert_eq!(h.cursor(Side::Left).0, 0, "{keymap:?} up");
        assert_eq!(h.offset(Side::Right), 3, "{keymap:?} up, other follows");
    }
}

// ---- AC6 ----

/// A 300-character line of repeating digits, with its first character replaced on one side so
/// that the two sides differ and each column of the rest can be told apart.
fn digits(first: char) -> String {
    let mut text: Vec<char> = "0123456789".repeat(30).chars().collect();
    text[0] = first;
    text.into_iter().collect()
}

/// 30 lines whose line 3 is `left` on the left side and `right` on the right side.
fn with_line_3(left: &str, right: &str) -> (String, String) {
    let build = |text: &str| {
        let mut out = lines(0..3, "line");
        out.push_str(text);
        out.push('\n');
        out + &lines(4..30, "line")
    };
    (build(left), build(right))
}

#[test]
fn ac6_a_long_cursor_move_scrolls_both_panes_by_the_same_columns() {
    // The first change is line 3, which both panes show on text row 3 from the top of the
    // file. Moving the focused cursor to column 100 scrolls its view sideways; the other pane
    // gets the same offset.
    for focused in [Side::Right, Side::Left] {
        let mut h = Harness::meld(with_line_3(&digits('L'), &digits('R')));
        assert_eq!((h.hoffset(Side::Left), h.hoffset(Side::Right)), (0, 0));
        h.move_cursor(focused, 3, 100);
        let offset = h.hoffset(focused);
        assert!(offset > 0, "{focused:?} scrolled sideways");
        assert_eq!(h.hoffset(other(focused)), offset, "{focused:?}");
        // Same columns: the text of the two panes on the line is identical over the narrower
        // pane's width (their first characters, which differ, are scrolled out of view; at an
        // odd comparison width the right pane is one column wider).
        let (left, right) = (h.text(Side::Left, 3), h.text(Side::Right, 3));
        assert!(!left.is_empty(), "{focused:?}");
        let shown = left.chars().count().min(right.chars().count());
        let cut = |t: &str| t.chars().take(shown).collect::<String>();
        assert_eq!(cut(&left), cut(&right), "{focused:?}");
        // The cursor of the other pane is in view.
        let (_, col) = h.cursor(other(focused));
        let width = left.chars().count();
        assert!((offset..offset + width).contains(&col), "column {col}");
    }
}

#[test]
fn ac6_the_columns_shown_are_those_of_the_text() {
    // The view starts at column `offset`, so the first character shown is digit `offset % 10`.
    let mut h = Harness::meld(with_line_3(&digits('L'), &digits('R')));
    h.move_cursor(Side::Right, 3, 100);
    let offset = h.hoffset(Side::Right);
    let expected = char::from_digit((offset % 10) as u32, 10).expect("digit");
    assert_eq!(h.text(Side::Left, 3).chars().next(), Some(expected));
    assert_eq!(h.text(Side::Right, 3).chars().next(), Some(expected));
}

#[test]
fn ac6_moving_back_scrolls_both_panes_back() {
    let mut h = Harness::meld(with_line_3(&digits('L'), &digits('R')));
    h.move_cursor(Side::Right, 3, 100);
    assert!(h.hoffset(Side::Right) > 0);
    assert_eq!(h.hoffset(Side::Left), h.hoffset(Side::Right));
    h.move_cursor(Side::Right, 3, 0);
    assert_eq!(h.hoffset(Side::Right), 0);
    assert_eq!(h.hoffset(Side::Left), 0);
}

#[test]
fn ac6_the_vertical_links_are_not_disturbed_by_sideways_scrolling() {
    let mut h = Harness::meld(with_line_3(&digits('L'), &digits('R')));
    let (left, right) = (h.offset(Side::Left), h.offset(Side::Right));
    h.move_cursor(Side::Right, 3, 100);
    assert!(h.hoffset(Side::Right) > 0);
    assert_eq!(h.hoffset(Side::Left), h.hoffset(Side::Right));
    assert_eq!((h.offset(Side::Left), h.offset(Side::Right)), (left, right));
}

// ---- AC7 ----

#[test]
fn ac7_the_shorter_pane_shows_blank_columns_and_keeps_the_offset() {
    // Only the right side has a long line; the left line 12 is short. Moving the right cursor to
    // column 250 scrolls far past the end of every left line: the left pane shows nothing, and
    // its offset stays the same as the right pane's.
    let mut h = Harness::meld(with_line_3("short", &digits('R')));
    h.move_cursor(Side::Right, 3, 250);
    let offset = h.hoffset(Side::Right);
    assert!(offset > 100, "the right pane scrolled to column {offset}");
    assert_eq!(h.hoffset(Side::Left), offset);
    for row in 0..h.rows() {
        assert_eq!(h.text(Side::Left, row), "", "left text row {row}");
    }
    assert!(!h.text(Side::Right, 3).is_empty());
    // Drawing again keeps the offset of the left pane.
    h.settle();
    assert_eq!(h.hoffset(Side::Left), offset);
}

#[test]
fn ac7_the_long_line_can_be_on_the_left_only() {
    let mut h = Harness::meld(with_line_3(&digits('L'), "short"));
    h.move_cursor(Side::Left, 3, 250);
    let offset = h.hoffset(Side::Left);
    assert!(offset > 100);
    assert_eq!(h.hoffset(Side::Right), offset);
    for row in 0..h.rows() {
        assert_eq!(h.text(Side::Right, row), "", "right text row {row}");
    }
}

#[test]
fn ac7_scrolling_back_shows_the_short_text_again() {
    let mut h = Harness::meld(with_line_3("short", &digits('R')));
    h.move_cursor(Side::Right, 3, 250);
    assert_eq!(h.text(Side::Left, 3), "");
    h.move_cursor(Side::Right, 3, 0);
    assert_eq!(h.hoffset(Side::Left), 0);
    assert_eq!(h.text(Side::Left, 3), "short");
}

// ---- AC8 ----

#[test]
fn ac8_a_file_without_changes_keeps_both_panes_on_the_same_lines() {
    for side in [Side::Left, Side::Right] {
        let mut h = Harness::meld(equal(60));
        for offset in [3, 17, 40, 49] {
            h.scroll(side, offset, offset + 5, 0);
            for row in 0..h.rows() {
                assert_eq!(
                    h.text(Side::Left, row),
                    h.text(Side::Right, row),
                    "{side:?} offset {offset} row {row}"
                );
            }
            assert_eq!(h.text(Side::Left, 0), format!("line {offset}"));
        }
    }
}

#[test]
fn ac8_a_deletion_keeps_the_right_pane_on_the_line_after_the_gap() {
    // Left lines 10..15 are deleted on the right: right line 10 is `line 15`. While the left
    // sync row is in the gap (left offsets 5 to 9), the right pane stays on its line 10, offset
    // 5, and shows `line 15` on its sync row.
    let (left, _) = equal(40);
    let right = format!("{}{}", lines(0..10, "line"), lines(15..40, "line"));
    let mut h = Harness::meld((left, right));
    let changes = h.app.open_file().expect("open").diff.changes.clone();
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (changes[0].left.clone(), changes[0].right.clone()),
        (10..15, 10..10)
    );
    for offset in 5..=9 {
        h.scroll(Side::Left, offset, offset + 5, 0);
        assert_eq!(h.offset(Side::Right), 5, "left offset {offset}");
        assert_eq!(
            h.text(Side::Right, sync_row(h.rows())),
            "line 15",
            "left offset {offset}"
        );
    }
    // One line further the left sync row is `line 15`, which is right line 10 and offset 5...
    h.scroll(Side::Left, 10, 15, 0);
    assert_eq!(h.offset(Side::Right), 5);
    // ...and one more moves the right pane by a line.
    h.scroll(Side::Left, 11, 16, 0);
    assert_eq!(h.offset(Side::Right), 6);
}

#[test]
fn ac8_an_insertion_keeps_the_left_pane_on_the_line_after_the_gap() {
    // The mirror: right lines 10..15 are added, so the left pane stays on its line 10 while the
    // right sync row is inside them.
    let (_, right) = equal(40);
    let left = format!("{}{}", lines(0..10, "line"), lines(15..40, "line"));
    let mut h = Harness::meld((left, right));
    let changes = h.app.open_file().expect("open").diff.changes.clone();
    assert_eq!(
        (changes[0].left.clone(), changes[0].right.clone()),
        (10..10, 10..15)
    );
    for offset in 5..=9 {
        h.scroll(Side::Right, offset, offset + 5, 0);
        assert_eq!(h.offset(Side::Left), 5, "right offset {offset}");
        assert_eq!(
            h.text(Side::Left, sync_row(h.rows())),
            "line 15",
            "right offset {offset}"
        );
    }
}

// ---- AC9 ----

#[test]
fn ac9_vim_page_keys_scroll_by_a_page_and_the_other_pane_follows() {
    // 11 text rows: ctrl+f / ctrl+b move 10 lines, ctrl+d / ctrl+u half a page, 5 lines.
    let mut h = Harness::vim(shifted(100));
    h.scroll(Side::Left, 20, 25, 0);
    let steps = [
        ('f', 30, 33),
        ('b', 20, 23),
        ('d', 25, 28),
        ('u', 20, 23),
        ('d', 25, 28),
        ('f', 35, 38),
        ('u', 30, 33),
        ('b', 20, 23),
    ];
    for (key, left, right) in steps {
        h.ctrl(key);
        assert_eq!(h.offset(Side::Left), left, "after ctrl+{key}");
        assert_eq!(h.offset(Side::Right), right, "after ctrl+{key}");
    }
}

#[test]
fn ac9_vim_page_keys_work_in_the_right_pane_too() {
    let mut h = Harness::vim(shifted(100));
    h.scroll(Side::Right, 33, 38, 0);
    h.ctrl('b');
    assert_eq!(h.offset(Side::Right), 23);
    assert_eq!(h.offset(Side::Left), 20);
    h.ctrl('d');
    assert_eq!(h.offset(Side::Right), 28);
    assert_eq!(h.offset(Side::Left), 25);
}

#[test]
fn ac9_a_page_follows_the_height_of_the_view() {
    // 20 rows: 17 text rows, a page is 16 lines and half a page 8 lines.
    let mut h = Harness::new(KeymapName::Vim, 20, shifted(100));
    h.scroll(Side::Left, 20, 28, 0);
    h.ctrl('f');
    assert_eq!(h.offset(Side::Left), 36);
    h.ctrl('u');
    assert_eq!(h.offset(Side::Left), 28);
    assert_eq!(h.offset(Side::Right), 31);
}

#[test]
fn ac9_half_pages_stop_at_the_ends_of_the_file() {
    // As for the page keys: ctrl+d from offset 87 stops at the last offset, 89 (right 92), and
    // ctrl+u from offset 2 stops at the top (right 3).
    let mut h = Harness::vim(shifted(100));
    h.scroll(Side::Left, 87, 92, 0);
    h.ctrl('d');
    assert_eq!(h.offset(Side::Left), 89);
    assert_eq!(h.offset(Side::Right), 92);
    h.scroll(Side::Left, 2, 7, 0);
    h.ctrl('u');
    assert_eq!(h.offset(Side::Left), 0);
    assert_eq!(h.offset(Side::Right), 3);
    // ctrl+f and ctrl+b stop there too.
    h.scroll(Side::Left, 85, 90, 0);
    h.ctrl('f');
    assert_eq!(h.offset(Side::Left), 89);
    assert_eq!(h.offset(Side::Right), 92);
    h.scroll(Side::Left, 5, 10, 0);
    h.ctrl('b');
    assert_eq!(h.offset(Side::Left), 0);
    assert_eq!(h.offset(Side::Right), 3);
}

// ---- AC10 ----

#[test]
fn ac10_the_other_pane_is_recomputed_when_the_focused_offset_changes() {
    let mut h = Harness::meld(shifted(100));
    for offset in [10, 22, 41, 7, 60] {
        h.scroll(Side::Left, offset, offset + 5, 0);
        assert_eq!(h.offset(Side::Left), offset);
        assert_eq!(h.offset(Side::Right), offset + 3, "left offset {offset}");
    }
}

#[test]
fn ac10_a_cursor_move_inside_the_view_leaves_the_other_pane_alone() {
    let mut h = Harness::meld(shifted(100));
    h.scroll(Side::Left, 20, 25, 0);
    let right_offset = h.offset(Side::Right);
    let right_cursor = h.cursor(Side::Right);
    assert_eq!(right_offset, 23);
    // Rows 20..=30 are in view: move the cursor up, down and to the edges.
    for row in [26, 27, 30, 20, 21] {
        h.move_cursor(Side::Left, row, 0);
        assert_eq!(h.offset(Side::Left), 20, "row {row}");
        assert_eq!(h.offset(Side::Right), right_offset, "row {row}");
        assert_eq!(h.cursor(Side::Right), right_cursor, "row {row}");
    }
}

#[test]
fn ac10_a_cursor_move_that_scrolls_the_pane_recomputes_the_other_pane() {
    let mut h = Harness::meld(shifted(100));
    h.scroll(Side::Left, 20, 25, 0);
    // Row 31 is one below the view: edtui scrolls the pane by one line.
    h.move_cursor(Side::Left, 31, 0);
    assert_eq!(h.offset(Side::Left), 21);
    assert_eq!(h.offset(Side::Right), 24);
}

// ---- AC11 ----

/// Opens the go-to-line input of `keymap`, types `number` and confirms.
fn go_to(h: &mut Harness, keymap: KeymapName, number: &str) {
    match keymap {
        KeymapName::Vim => h.typed(&format!(":{number}")),
        KeymapName::Meld => {
            h.ctrl('l');
            h.typed(number);
        }
    }
    h.press(CtKey::Enter, KeyModifiers::NONE);
}

#[test]
fn ac11_go_to_line_moves_the_focused_cursor_and_the_other_pane_follows() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 14, shifted(100));
        h.focus(Side::Left);
        go_to(&mut h, keymap, "42");
        // Line 42 is left line 41; edtui scrolls the left pane from the top until it is on the
        // last of the 11 text rows, offset 31. Left line 36 on the sync row is right line 39,
        // offset 34, where the right cursor goes.
        assert_eq!(h.cursor(Side::Left), (41, 0), "{keymap:?}");
        assert_eq!(h.offset(Side::Left), 31, "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 34, "{keymap:?}");
        assert_eq!(h.cursor(Side::Right).0, 39, "{keymap:?}");
    }
}

#[test]
fn ac11_go_to_line_works_in_the_right_pane() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 14, shifted(100));
        h.focus(Side::Right);
        go_to(&mut h, keymap, "50");
        // Right line 49 on the last text row: offset 39. Right line 44 on the sync row is left
        // line 41, offset 36.
        assert_eq!(h.cursor(Side::Right), (49, 0), "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 39, "{keymap:?}");
        assert_eq!(h.offset(Side::Left), 36, "{keymap:?}");
        assert_eq!(h.cursor(Side::Left).0, 41, "{keymap:?}");
    }
}

#[test]
fn ac11_zero_goes_to_line_1() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 14, equal(100));
        h.scroll(Side::Right, 40, 45, 0);
        go_to(&mut h, keymap, "0");
        assert_eq!(h.cursor(Side::Right).0, 0, "{keymap:?}");
        assert_eq!(h.offset(Side::Right), 0, "{keymap:?}");
        assert_eq!(h.offset(Side::Left), 0, "{keymap:?}");
        // Right line 5 on the sync row is left line 5.
        assert_eq!(h.cursor(Side::Left).0, 5, "{keymap:?}");
    }
}

#[test]
fn ac11_a_number_beyond_the_end_goes_to_the_last_line() {
    for keymap in BOTH {
        for number in ["100", "101", "500", "99999999999999999999999"] {
            let mut h = Harness::new(keymap, 14, equal(100));
            go_to(&mut h, keymap, number);
            // Line 99 on the last text row: offset 89 on both sides, the left cursor on the
            // line on the sync row, 94.
            assert_eq!(h.cursor(Side::Right).0, 99, "{keymap:?} {number}");
            assert_eq!(h.offset(Side::Right), 89, "{keymap:?} {number}");
            assert_eq!(h.offset(Side::Left), 89, "{keymap:?} {number}");
            assert_eq!(h.cursor(Side::Left).0, 94, "{keymap:?} {number}");
        }
    }
}

#[test]
fn ac11_the_clamp_uses_the_focused_pane_s_file() {
    // The left file has 100 lines, the right file 40 (its first 40): going to line 500 in each
    // pane stops at that pane's last line.
    for keymap in BOTH {
        let mut h = Harness::new(keymap, 14, (equal(100).0, lines(0..40, "line")));
        h.focus(Side::Right);
        go_to(&mut h, keymap, "500");
        assert_eq!(h.cursor(Side::Right).0, 39, "{keymap:?} right");
        let mut h = Harness::new(keymap, 14, (equal(100).0, lines(0..40, "line")));
        h.focus(Side::Left);
        go_to(&mut h, keymap, "500");
        assert_eq!(h.cursor(Side::Left).0, 99, "{keymap:?} left");
    }
}

#[test]
fn ac11_the_meld_prompt_shows_the_digits_and_esc_cancels() {
    let mut h = Harness::meld(equal(100));
    h.ctrl('l');
    h.typed("42");
    let status = h.screen().pop().expect("status row");
    assert!(status.contains("line: 42"), "{status:?}");
    h.press(CtKey::Esc, KeyModifiers::NONE);
    assert_eq!(h.cursor(Side::Right).0, 0);
    let status = h.screen().pop().expect("status row");
    assert!(!status.contains("line: "), "{status:?}");
    // The prompt was really open: enter after a number goes there.
    h.ctrl('l');
    h.typed("7");
    h.press(CtKey::Enter, KeyModifiers::NONE);
    assert_eq!(h.cursor(Side::Right).0, 6);
}

#[test]
fn ac11_a_click_while_the_command_line_is_open_keeps_the_number() {
    // A click changes nothing while the command line is open (S046), so the number typed is
    // still the target when enter comes.
    let mut h = Harness::vim(equal(100));
    h.typed(":42");
    h.event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 1,
        row: 3,
        modifiers: KeyModifiers::NONE,
    }));
    h.press(CtKey::Enter, KeyModifiers::NONE);
    assert_eq!(h.cursor(Side::Right).0, 41);
}

#[test]
fn ac11_go_to_line_counts_lines_from_one() {
    let mut h = Harness::vim(equal(100));
    go_to(&mut h, KeymapName::Vim, "1");
    assert_eq!(h.cursor(Side::Right).0, 0);
    go_to(&mut h, KeymapName::Vim, "100");
    assert_eq!(h.cursor(Side::Right).0, 99);
}

// S065: the other pane's cursor is kept inside the shared columns measured in screen columns
// (D039, D063). The tab width is the application's default, 4; the width of the shared view is
// given to `link` directly, so the tests do not depend on the screen size.

/// A meld application whose right line 0 is `line` and whose left line 0 is long, with the left
/// pane scrolled sideways to `offset` and linked to the right pane showing `width` columns. The
/// right cursor stands on character `cursor` of its line 0 before linking.
fn linked_sideways(line: &str, cursor: usize, offset: usize, width: usize) -> Harness {
    let left = format!("{}\nsecond\nthird\n", "0123456789".repeat(3));
    let right = format!("{line}\nsecond\nthird\n");
    let mut h = Harness::meld((left, right));
    h.focus(Side::Left);
    h.state(Side::Right).cursor = Index2::new(0, cursor);
    let rows = h.rows();
    let view = h.app.open_file_mut().expect("a file is open");
    view.left.set_viewport_offset(offset, 0);
    view.link(Side::Left, rows, width);
    h
}

#[test]
fn ac1_story_example_a_cursor_inside_the_columns_after_tabs_stays() {
    // `\t\tx` with tab width 4: `x` is character 2 and starts at screen column 8, inside the
    // 10 columns [6, 16) shown from offset 6. The cursor stays on it; the character index 2
    // alone would have looked outside the view and moved it.
    let mut h = linked_sideways("\t\tx", 2, 6, 10);
    assert_eq!(h.state(Side::Right).display_cell(0, 2), Some((8, 1)));
    assert_eq!(h.hoffset(Side::Right), 6);
    assert_eq!(h.cursor(Side::Right), (0, 2));
}

#[test]
fn ac1_a_cursor_left_of_the_columns_moves_to_the_character_at_the_first_column() {
    // The cursor on the first tab (columns 0..4) is outside [6, 16). Column 6 is drawn by the
    // second tab (columns 4..8), character 1, not by character 6.
    let mut h = linked_sideways("\t\tx", 0, 6, 10);
    assert_eq!(h.state(Side::Right).char_at_column(0, 6), Some(1));
    assert_eq!(h.cursor(Side::Right), (0, 1));
}

#[test]
fn ac1_a_cursor_right_of_the_columns_moves_to_the_character_at_the_first_column() {
    // `x` starts at screen column 8, outside the 2 columns [4, 6) shown from offset 4. The
    // character drawn at column 4 is character 1, the second tab (columns 4..8).
    let mut h = linked_sideways("\t\tx", 2, 4, 2);
    assert_eq!(h.cursor(Side::Right), (0, 1));
}

#[test]
fn ac1_wide_characters_before_the_cursor_count_two_columns() {
    // `中中中x`: the characters start at columns 0, 2, 4 and `x` at 6. From offset 4 with 4
    // columns shown ([4, 8)) the cursor on `x` (character 3) is inside and stays; the
    // character index 3 alone is outside [4, 8) and would have moved it.
    let mut h = linked_sideways("中中中x", 3, 4, 4);
    assert_eq!(h.state(Side::Right).display_cell(0, 3), Some((6, 1)));
    assert_eq!(h.cursor(Side::Right), (0, 3));
}

#[test]
fn ac1_wide_characters_a_cursor_outside_moves_to_the_character_at_the_first_column() {
    // Column 3 is the second half of the second wide character (columns 2..4): the character
    // drawn there is character 1.
    let mut h = linked_sideways("中中中x", 0, 3, 4);
    assert_eq!(h.state(Side::Right).char_at_column(0, 3), Some(1));
    assert_eq!(h.cursor(Side::Right), (0, 1));
}

#[test]
fn ac1_a_tab_starting_inside_the_columns_and_ending_past_them_stays() {
    // `\t中`: the tab takes columns 0..4 and `中` columns 4..6. From offset 2 with 3 columns
    // shown ([2, 5)) the cursor on `中` (character 1) starts inside and ends past the view; the
    // start column decides, so it stays.
    let mut h = linked_sideways("\t中", 1, 2, 3);
    assert_eq!(h.state(Side::Right).display_cell(0, 1), Some((4, 2)));
    assert_eq!(h.cursor(Side::Right), (0, 1));
}

#[test]
fn ac1_a_wide_character_starting_before_the_columns_and_ending_inside_them_is_the_one_drawn() {
    // `中中x`: the second `中` (character 1) takes columns 2..4. From offset 3 its start is left
    // of the view, so the cursor moves to the character drawn at column 3: the same `中`.
    let mut h = linked_sideways("中中x", 1, 3, 4);
    assert_eq!(h.state(Side::Right).display_cell(0, 1), Some((2, 2)));
    assert_eq!(h.cursor(Side::Right), (0, 1));
}

#[test]
fn ac1_a_tab_starting_before_the_columns_and_ending_inside_them_is_the_one_drawn() {
    // `a\tx`: the tab (character 1) takes columns 1..4. From offset 2 it is the character drawn
    // at the view's first column, so the cursor on it ends on it.
    let mut h = linked_sideways("a\tx", 1, 2, 4);
    assert_eq!(h.cursor(Side::Right), (0, 1));
}

#[test]
fn ac1_a_cursor_after_a_tabbed_line_counts_the_columns_of_the_tab() {
    // `\tx` is 5 columns wide; the meld keymap's insert mode lets the cursor stand after `x`, at
    // character 2 and screen column 5, inside [4, 8) shown from offset 4: it stays.
    let mut h = linked_sideways("\tx", 2, 4, 4);
    assert_eq!(h.state(Side::Right).display_cell(0, 2), Some((5, 1)));
    assert_eq!(h.cursor(Side::Right), (0, 2));
}

#[test]
fn ac1_a_tabbed_line_shorter_than_the_offset_counts_one_character_per_column_past_its_end() {
    // `\tx` ends at column 5. Offset 10 is past it: the columns after the end count one position
    // each, so the first column shown is position 2 + (10 - 5) = 7.
    let mut h = linked_sideways("\tx", 0, 10, 4);
    assert_eq!(h.state(Side::Right).char_at_column(0, 10), Some(7));
    assert_eq!(h.cursor(Side::Right), (0, 7));
}

#[test]
fn ac2_a_plain_line_shorter_than_the_offset_moves_the_cursor_to_the_offset_column() {
    // `ab` with the cursor after it (column 2), left of [6, 16): as in S049 it moves to the
    // offset's column 6.
    let mut h = linked_sideways("ab", 2, 6, 10);
    assert_eq!(h.cursor(Side::Right), (0, 6));
}

#[test]
fn ac2_an_empty_line_moves_the_cursor_to_the_offset_column() {
    // An empty line has no characters: the cursor at column 0 is left of [6, 16) and moves to
    // column 6, as in S049.
    let mut h = linked_sideways("", 0, 6, 10);
    assert_eq!(h.cursor(Side::Right), (0, 6));
}
