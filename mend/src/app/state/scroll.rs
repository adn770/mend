//! Linked scrolling: the pane being scrolled drives the other one through the sync row, both
//! share one horizontal offset, page keys and go-to-line (S049; D033, D039, D045, D055, D061,
//! D063).

use edtui::{EditorMode, EditorState, Index2, RowIndex};
use mend_core::compare::{Side, sync_line, sync_offset, sync_row};
use mend_core::config::KeymapName;
use mend_core::keymap::{Focus, KeyCode, KeyEvent, Modifiers, VimMode};
use ratatui::layout::Rect;

use super::App;
use super::file::FileView;
use crate::ui::pane::{settle, text_area};
use crate::ui::summary::is_too_small;

/// Both panes' viewport offsets, `(x, y)`, after the other pane last followed the driving one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Linked {
    left: (usize, usize),
    right: (usize, usize),
}

impl Linked {
    fn of(self, side: Side) -> (usize, usize) {
        match side {
            Side::Left => self.left,
            Side::Right => self.right,
        }
    }
}

/// Both cursors, left and right, as the last sideways wheel step left them, possibly out of view:
/// while the driving pane's cursor stays there, drawing keeps the shared offset the wheel set
/// (D063, Q235).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct WheelHold(Option<(Index2, Index2)>);

impl WheelHold {
    /// Holds the offset a sideways wheel step just set, the cursors standing at `left` and
    /// `right`.
    fn arm(&mut self, left: Index2, right: Index2) {
        self.0 = Some((left, right));
    }

    /// Keeps holding an offset after the wheel moved the cursors to `left` and `right` without a
    /// key: the wheel is not a key (D063, Q235).
    fn follow(&mut self, left: Index2, right: Index2) {
        if self.0.is_some() {
            self.arm(left, right);
        }
    }

    /// Stops holding the offset, as when the buffers or the place in them change.
    pub(super) fn release(&mut self) {
        self.0 = None;
    }

    /// Whether the offset is still held with the cursor of the pane on `side` at `cursor`; a
    /// cursor that moved since releases it, so that the view comes back to it.
    fn holds(&mut self, side: Side, cursor: Index2) -> bool {
        let held = self.0.is_some_and(|(left, right)| {
            cursor
                == match side {
                    Side::Left => left,
                    Side::Right => right,
                }
        });
        if !held {
            self.release();
        }
        held
    }
}

/// Where the longest line of each buffer ends, in screen columns, measured at the buffers'
/// revisions, so that sideways wheel steps do not measure every line again (D063).
#[derive(Clone, Copy, Debug)]
pub(super) struct LongestLines {
    /// The left and right buffers' revisions when measured.
    revisions: (u64, u64),
    /// The left and right buffers' longest line ends.
    ends: (usize, usize),
}

/// The pane opposite `side`.
fn other(side: Side) -> Side {
    match side {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

impl FileView {
    pub(super) fn pane(&self, side: Side) -> &EditorState {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
        }
    }

    pub(super) fn pane_mut(&mut self, side: Side) -> &mut EditorState {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }

    /// The lines of the text on `side`, as the comparison counts them.
    pub(super) fn line_count(&self, side: Side) -> usize {
        match side {
            Side::Left => self.diff.left_lines,
            Side::Right => self.diff.right_lines,
        }
    }

    /// Makes the other pane follow the `driving` one in a view `rows` high, when the driving
    /// pane's offsets changed since the panes were last linked: vertically through the sync row
    /// (D045), sideways to the same offset in a view `other_width` columns wide (D039). Moving
    /// the cursor within the view leaves the other pane alone (D063).
    pub(super) fn link(&mut self, driving: Side, rows: usize, other_width: usize) {
        let (x, y) = self.pane(driving).viewport_offset();
        let seen = self.linked.map(|linked| linked.of(driving));
        if seen.map(|(_, seen_y)| seen_y) != Some(y) {
            self.follow_vertically(driving, y.saturating_add(sync_row(rows)), rows, other_width);
        }
        if seen.map(|(seen_x, _)| seen_x) != Some(x) {
            self.follow_sideways(driving, x, other_width);
        }
        self.linked = Some(Linked {
            left: self.left.viewport_offset(),
            right: self.right.viewport_offset(),
        });
    }

    /// After a take or a put changed the right text under unchanged offsets: the `driving` pane
    /// keeps its offsets and the other one is mapped again through the sync row, which moves it
    /// only if line counts changed above the sync row. The right cursor stays on the replaced
    /// lines, even when the right pane is the one that follows (D045, D046, D063).
    pub(super) fn relink(&mut self, driving: Side, rows: usize, other_width: usize) {
        let y = self.pane(driving).viewport_offset().1;
        let right_cursor = self.right.cursor;
        self.follow_vertically(driving, y.saturating_add(sync_row(rows)), rows, other_width);
        self.right.cursor = right_cursor;
        self.linked = Some(Linked {
            left: self.left.viewport_offset(),
            right: self.right.viewport_offset(),
        });
    }

    /// Puts the line of the other pane that maps to the driving pane's `line` on the sync row,
    /// clamped to the other text. The other cursor goes to that line at its own column (D045),
    /// cut to the line as edtui allows in the pane's mode and moved into the `width` shared
    /// columns (D039). The cursor is then in view, so edtui keeps the offset (D033, D045).
    fn follow_vertically(&mut self, driving: Side, line: usize, rows: usize, width: usize) {
        let offset = sync_offset(&self.diff, driving, line, rows);
        let mapped = sync_line(&self.diff, driving, line);
        let state = self.pane_mut(other(driving));
        let length = state.lines.get(RowIndex::new(mapped)).map_or(0, Vec::len);
        // Normal mode stands on a character; other modes may stand after the last one.
        let last = match state.mode {
            EditorMode::Normal => length.saturating_sub(1),
            _ => length,
        };
        let (x, _) = state.viewport_offset();
        state.set_viewport_offset(x, offset);
        state.cursor = Index2::new(mapped, state.cursor.col.min(last));
        keep_column_in_view(state, x, width);
    }

    /// Gives the other pane the horizontal offset `x`, moving its cursor's column into the
    /// `width` columns shown (D039).
    fn follow_sideways(&mut self, driving: Side, x: usize, width: usize) {
        let state = self.pane_mut(other(driving));
        state.set_viewport_offset(x, state.viewport_offset().1);
        keep_column_in_view(state, x, width);
    }

    /// Scrolls the pane on `side`, `rows` high, by `delta` lines, clamped to its text, and moves
    /// its cursor by as much, kept inside the view (D061).
    fn scroll_by(&mut self, side: Side, delta: isize, rows: usize) {
        let lines = self.line_count(side);
        let state = self.pane_mut(side);
        let (x, y) = state.viewport_offset();
        let offset = y
            .saturating_add_signed(delta)
            .min(lines.saturating_sub(rows));
        let bottom = offset
            .saturating_add(rows.saturating_sub(1))
            .min(lines.saturating_sub(1));
        let row = state
            .cursor
            .row
            .saturating_add_signed(delta)
            .clamp(offset.min(bottom), bottom);
        state.set_viewport_offset(x, offset);
        state.cursor.row = row;
    }

    /// Lets edtui settle the `driving` pane's offsets around its cursor in its `text` area, except
    /// for the shared horizontal offset a sideways wheel step left while that cursor has not moved
    /// since (D063, Q235).
    fn settle_driving(&mut self, driving: Side, text: Rect, tab_width: usize) {
        let cursor = self.pane(driving).cursor;
        let held = self
            .wheel_hold
            .holds(driving, cursor)
            .then(|| self.pane(driving).viewport_offset().0);
        let state = self.pane_mut(driving);
        settle(state, text, tab_width);
        if let Some(x) = held {
            state.set_viewport_offset(x, state.viewport_offset().1);
        }
    }

    /// Scrolls both panes sideways by `delta` columns from the offset of the pane on `side`,
    /// stopping at column 0 and where the longest line of either text ends at the right edge of
    /// its pane, `widths` the left and right text columns. Each cursor is moved into the columns
    /// shown, so that edtui keeps the shared offset (D039, D063).
    fn scroll_sideways(&mut self, side: Side, delta: isize, widths: (usize, usize)) {
        let ends = self.longest_line_ends();
        let last = ends
            .0
            .saturating_sub(widths.0)
            .max(ends.1.saturating_sub(widths.1));
        let (x, _) = self.pane(side).viewport_offset();
        let offset = if delta < 0 {
            x.saturating_add_signed(delta)
        } else if x < last {
            x.saturating_add_signed(delta).min(last)
        } else {
            x
        };
        for (state, width) in [(&mut self.left, widths.0), (&mut self.right, widths.1)] {
            state.set_viewport_offset(offset, state.viewport_offset().1);
            keep_column_in_view(state, offset, width);
        }
        self.linked = Some(Linked {
            left: self.left.viewport_offset(),
            right: self.right.viewport_offset(),
        });
        // Past the end of a cursor's line no column of it is in view: the wheel's offset holds
        // until that cursor moves (D063, Q235).
        self.wheel_hold.arm(self.left.cursor, self.right.cursor);
    }

    /// Where the longest line of the left and of the right buffer ends, in screen columns,
    /// measured again only once a buffer's revision has changed.
    fn longest_line_ends(&mut self) -> (usize, usize) {
        let revisions = (self.left.revision(), self.right.revision());
        match self.longest {
            Some(longest) if longest.revisions == revisions => longest.ends,
            _ => {
                let ends = (longest_line_end(&self.left), longest_line_end(&self.right));
                self.longest = Some(LongestLines { revisions, ends });
                ends
            }
        }
    }

    /// Moves the cursor of the pane on `side` to the start of line `number`, counted from 1: 0
    /// goes to line 1 and a number beyond the end to the last line (D063).
    fn go_to_line(&mut self, side: Side, number: usize) {
        let last = self.line_count(side).saturating_sub(1);
        let line = number.saturating_sub(1).min(last);
        self.pane_mut(side).cursor = Index2::new(line, 0);
    }
}

/// Moves the cursor of `state` to the character drawn at screen column `x` unless it already
/// starts among the `width` screen columns shown from `x`, so that edtui keeps the shared
/// horizontal offset (D039, D063). Tabs and wide characters make a character index differ from
/// its screen column, so both sides of the check count screen columns.
fn keep_column_in_view(state: &mut EditorState, x: usize, width: usize) {
    let row = state.cursor.row;
    // A row past the text has no tabs or wide characters: one column per position.
    let start = state
        .display_cell(row, state.cursor.col)
        .map_or(state.cursor.col, |(start, _)| start);
    if !(x..x.saturating_add(width)).contains(&start) {
        state.cursor.col = state.char_at_column(row, x).unwrap_or(x);
    }
}

/// Where the longest line of `state` ends, in screen columns with tabs expanded; 0 without text
/// (D063).
fn longest_line_end(state: &EditorState) -> usize {
    (0..state.lines.len())
        .filter_map(|row| {
            let length = state.lines.len_col(row)?;
            state.display_cell(row, length).map(|(end, _)| end)
        })
        .max()
        .unwrap_or(0)
}

/// How far a key scrolls: a page is the view's height minus one line (D061, D063).
enum Amount {
    PageDown,
    PageUp,
    HalfPageDown,
    HalfPageUp,
}

impl App {
    /// The pane that drives linked scrolling: the focused pane, the right one while the
    /// sidebar has the focus, as for the change counter (D045).
    pub(super) fn driving_side(&self) -> Side {
        match self.focus {
            Focus::LeftPane => Side::Left,
            Focus::RightPane | Focus::Sidebar | Focus::CommitList | Focus::MessagePanel => {
                Side::Right
            }
        }
    }

    /// Before drawing: lets edtui settle the driving pane's offsets around its cursor, then
    /// makes the other pane follow it (D033, D039, D045).
    pub(super) fn link_panes(&mut self) {
        if is_too_small(self.size.0, self.size.1) {
            return;
        }
        let rows = self.text_rows();
        let tab_width = self.tab_width;
        let driving = self.driving_side();
        let (driving_area, other_area) = self.pane_areas(driving);
        let Some(view) = self.open_file_mut() else {
            return;
        };
        let text = text_area(driving_area, &view.diff);
        let other_width = usize::from(text_area(other_area, &view.diff).width);
        view.settle_driving(driving, text, tab_width);
        view.link(driving, rows, other_width);
    }

    /// The areas of the `driving` pane and of the other one.
    fn pane_areas(&self, driving: Side) -> (Rect, Rect) {
        let layout = self.layout();
        match driving {
            Side::Left => (layout.left, layout.right),
            Side::Right => (layout.right, layout.left),
        }
    }

    /// After a take or a put: the focused pane keeps its offsets and the other one is mapped
    /// again through the sync row (D045, D063).
    pub(super) fn relink_panes(&mut self) {
        let rows = self.text_rows();
        let driving = self.driving_side();
        let (_, other_area) = self.pane_areas(driving);
        if let Some(view) = self.open_file_mut() {
            let other_width = usize::from(text_area(other_area, &view.diff).width);
            view.relink(driving, rows, other_width);
        }
    }

    /// Scrolls the focused pane by `amount`; the other pane follows when the screen is next
    /// drawn (D045, D061).
    fn scroll_focused(&mut self, amount: Amount) {
        let rows = self.text_rows();
        let page = isize::try_from(rows.saturating_sub(1)).unwrap_or(isize::MAX);
        let delta = match amount {
            Amount::PageDown => page,
            Amount::PageUp => -page,
            Amount::HalfPageDown => page / 2,
            Amount::HalfPageUp => -(page / 2),
        };
        let side = self.driving_side();
        if let Some(view) = self.open_file_mut() {
            view.scroll_by(side, delta, rows);
        }
    }

    /// One wheel step over the pane on `side`, `delta` lines: that pane scrolls and drives the
    /// other one, whichever pane has the focus (D037, D045, D061).
    pub(super) fn wheel_pane(&mut self, side: Side, delta: isize) {
        let rows = self.text_rows();
        let (_, other_area) = self.pane_areas(side);
        if let Some(view) = self.open_file_mut() {
            let other_width = usize::from(text_area(other_area, &view.diff).width);
            view.scroll_by(side, delta, rows);
            view.link(side, rows, other_width);
            view.wheel_hold.follow(view.left.cursor, view.right.cursor);
        }
    }

    /// One sideways wheel step over the pane on `side`, `delta` columns: both panes scroll by
    /// the same offset (D037, D039, D063).
    pub(super) fn wheel_pane_sideways(&mut self, side: Side, delta: isize) {
        let layout = self.layout();
        if let Some(view) = self.open_file_mut() {
            let left = usize::from(text_area(layout.left, &view.diff).width);
            let right = usize::from(text_area(layout.right, &view.diff).width);
            view.scroll_sideways(side, delta, (left, right));
        }
    }

    /// A key mend passes to the editor that scrolls instead: `pageup` and `pagedown` in both
    /// keymaps (in every vim mode), and in the vim keymap outside insert mode `ctrl+f` / `ctrl+b`
    /// a page and `ctrl+d` / `ctrl+u` half a page (D061, D063). Whether the key scrolled; every
    /// other key goes on to the editor (S047).
    pub(super) fn scroll_key(&mut self, event: KeyEvent, mode: VimMode) -> bool {
        let plain = event.modifiers == Modifiers::default();
        let ctrl = event.modifiers
            == Modifiers {
                ctrl: true,
                ..Modifiers::default()
            };
        let amount = match event.code {
            KeyCode::PageDown if plain => Amount::PageDown,
            KeyCode::PageUp if plain => Amount::PageUp,
            _ if !ctrl || self.keymap != KeymapName::Vim || mode == VimMode::Insert => {
                return false;
            }
            KeyCode::Char('f') => Amount::PageDown,
            KeyCode::Char('b') => Amount::PageUp,
            KeyCode::Char('d') => Amount::HalfPageDown,
            KeyCode::Char('u') => Amount::HalfPageUp,
            _ => return false,
        };
        self.scroll_focused(amount);
        true
    }

    /// `go-to-line` with `number`, counted from 1, in the focused pane; the other pane follows
    /// when the screen is next drawn (D055, D063).
    pub(super) fn go_to_line(&mut self, number: usize) {
        let side = self.driving_side();
        if let Some(view) = self.open_file_mut() {
            view.go_to_line(side, number);
        }
    }
}
