//! The mouse: a click focuses the region under it and places the cursor, a click on a sidebar row
//! opens that file, the wheel scrolls the pane or the list under the pointer, and a drag selects
//! text through edtui (S058; D037, D055, D061, D063).

use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use edtui::events::MouseEventHandler;
use edtui::{EditorMode, Index2, Selection};
use mend_core::compare::Side;
use mend_core::config::KeymapName;
use mend_core::keymap::{Focus, Interrupt};
use ratatui::layout::{Position, Rect};

use super::App;
use crate::ui::navigator::panels;
use crate::ui::pane::{number_area, text_area};
use crate::ui::screen::Placement;
use crate::ui::sidebar;
use crate::ui::summary::is_too_small;

/// How far one wheel step scrolls: 3 lines of a pane, 3 rows of the sidebar, 3 columns sideways
/// (D061, D063).
const WHEEL_STEP: isize = 3;

/// What lies under the pointer.
enum Spot {
    /// The sidebar, drawn in this area; a floating one covers the panes (D063).
    Sidebar(Rect),
    /// A pane, border included, drawn in this area.
    Pane(Side, Rect),
    /// The navigator's commit list, border included, drawn in this area (D076).
    CommitList(Rect),
    /// The navigator's message panel (D076).
    MessagePanel,
    /// The gutter or the status line.
    Elsewhere,
}

/// A press of the left button on a pane's text, which a drag that follows selects from (D037).
#[derive(Clone, Copy)]
pub(super) struct DragStart {
    /// The pane pressed in.
    side: Side,
    /// Where the press put the cursor.
    at: Index2,
}

impl App {
    /// One mouse event. Nothing changes with `mouse = false`, while a prompt or an input line is
    /// open ([`App::input_open`]), or while only the `terminal too small` notice is drawn (D037,
    /// D051). While the keys overlay is open the wheel scrolls it and nothing else (D063).
    pub(super) fn mouse(&mut self, event: MouseEvent) {
        if !self.mouse {
            return;
        }
        let press = event.kind == MouseEventKind::Down(MouseButton::Left);
        if press {
            self.matcher.interrupt(Interrupt::MouseClick);
        }
        if is_too_small(self.size.0, self.size.1) {
            return;
        }
        // The keys overlay scrolls with the wheel; nothing behind it moves (D063).
        if let Some(overlay) = self.keys_overlay.as_mut() {
            let screen = Rect::new(0, 0, self.size.0, self.size.1);
            overlay.wheel(event.kind, screen);
            return;
        }
        if self.input_open() {
            return;
        }
        let (column, row) = (event.column, event.row);
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => self.click(column, row),
            MouseEventKind::Drag(MouseButton::Left) => self.drag(event),
            MouseEventKind::Up(MouseButton::Left) => self.drag = None,
            MouseEventKind::ScrollDown => self.wheel(column, row, WHEEL_STEP),
            MouseEventKind::ScrollUp => self.wheel(column, row, -WHEEL_STEP),
            MouseEventKind::ScrollRight => self.wheel_sideways(column, row, WHEEL_STEP),
            MouseEventKind::ScrollLeft => self.wheel_sideways(column, row, -WHEEL_STEP),
            _ => {}
        }
    }

    /// The region at `column`, `row` of the screen.
    fn spot(&self, column: u16, row: u16) -> Spot {
        let layout = self.layout();
        let at = Position::new(column, row);
        if let Some(area) = layout.sidebar.filter(|area| area.contains(at)) {
            return Spot::Sidebar(area);
        }
        if let Some(navigator) = layout.navigator.filter(|area| area.contains(at)) {
            let (list, _) = panels(navigator);
            return if list.contains(at) {
                Spot::CommitList(list)
            } else {
                Spot::MessagePanel
            };
        }
        if layout.left.contains(at) {
            Spot::Pane(Side::Left, layout.left)
        } else if layout.right.contains(at) {
            Spot::Pane(Side::Right, layout.right)
        } else {
            Spot::Elsewhere
        }
    }

    /// A left click: it focuses the region it lands in, and on a commit's row selects it; a click
    /// on the gutter or the status line does nothing (D037, D063, D076).
    fn click(&mut self, column: u16, row: u16) {
        self.drag = None;
        match self.spot(column, row) {
            Spot::Sidebar(area) => self.click_sidebar(area, column, row),
            Spot::Pane(side, area) => self.click_pane(side, area, column, row),
            Spot::CommitList(area) => self.click_commit_list(area, row),
            Spot::MessagePanel => self.set_focus(Focus::MessagePanel),
            Spot::Elsewhere => {}
        }
    }

    /// A click in the sidebar drawn in `area`: on a row it opens that file, which keeps the focus
    /// in a docked sidebar and, as `enter` does, hides a floating one and focuses the right pane
    /// (D012, D037, D055, D063).
    fn click_sidebar(&mut self, area: Rect, column: u16, row: u16) {
        self.set_focus(Focus::Sidebar);
        if let Some(index) = sidebar::row_at(&self.model, area, self.sidebar_scroll, column, row)
            && self.model.select_row(index)
        {
            self.open_from_sidebar();
            if self.sidebar.placement() == Placement::Docked {
                self.set_focus(Focus::Sidebar);
            }
        }
    }

    /// A click in the pane on `side`, drawn in `area`: it focuses the pane; on its text it places
    /// the cursor there through edtui, and a drag may follow; on its line-number column it puts
    /// the cursor at the start of that line; on its title or border the cursor stays (D037, D063).
    fn click_pane(&mut self, side: Side, area: Rect, column: u16, row: u16) {
        self.set_focus(App::pane_focus(side));
        let meld = self.keymap == KeymapName::Meld;
        let Some(view) = self.open_file_mut() else {
            return;
        };
        let text = text_area(area, &view.diff);
        let at = Position::new(column, row);
        let numbers = number_area(area, &view.diff).contains(at);
        // Without a text column edtui has nowhere to put the cursor.
        if !(text.contains(at) || (numbers && !text.is_empty())) {
            return;
        }
        if meld {
            view.clear_selection(side);
        }
        // On the line-number column, the click is taken on the first text column of its row.
        let column = if numbers { text.x } else { column };
        let state = view.pane_mut(side);
        MouseEventHandler::on_event(press_at(column, row), state);
        if numbers {
            state.cursor.col = 0;
        } else {
            self.drag = Some(DragStart {
                side,
                at: state.cursor,
            });
        }
    }

    /// A drag after a press on a pane's text selects text in that pane through edtui; in the meld
    /// keymap the selection becomes the pane's own selection (D037, D054).
    fn drag(&mut self, event: MouseEvent) {
        let Some(DragStart { side, at: start }) = self.drag else {
            return;
        };
        let meld = self.keymap == KeymapName::Meld;
        let Some(view) = self.open_file_mut() else {
            return;
        };
        let state = view.pane_mut(side);
        if meld {
            // The pane is modeless: edtui extends the selection from the press as in visual mode.
            state.mode = EditorMode::Visual;
            state.selection = Some(Selection::new(start, start));
        }
        MouseEventHandler::on_event(event, state);
        if meld {
            view.adopt_drag_selection(side);
        }
    }

    /// A wheel step of `delta` lines over `column`, `row`: it scrolls the pane under the pointer,
    /// with the other one following, the sidebar's list, or the commit list or the message under
    /// it (D037, D061, D063, D076).
    fn wheel(&mut self, column: u16, row: u16, delta: isize) {
        match self.spot(column, row) {
            Spot::Sidebar(area) => self.wheel_sidebar(area, delta),
            Spot::Pane(side, _) => self.wheel_pane(side, delta),
            Spot::CommitList(area) => self.wheel_commit_list(area, delta),
            Spot::MessagePanel => self.wheel_message(delta),
            Spot::Elsewhere => {}
        }
    }

    /// A sideways wheel step of `delta` columns over `column`, `row`: over a pane, both panes
    /// scroll sideways together (D039, D063).
    fn wheel_sideways(&mut self, column: u16, row: u16, delta: isize) {
        if let Spot::Pane(side, _) = self.spot(column, row) {
            self.wheel_pane_sideways(side, delta);
        }
    }

    /// Scrolls the list of the sidebar drawn in `area` by `delta` rows, never past its end,
    /// leaving the selection where it is; the next keyboard move brings it back into view (D063).
    fn wheel_sidebar(&mut self, area: Rect, delta: isize) {
        let first = sidebar::first_row(&self.model, area, self.sidebar_scroll);
        let last = sidebar::first_row(&self.model, area, Some(usize::MAX));
        self.sidebar_scroll = Some(first.saturating_add_signed(delta).min(last));
    }
}

/// A press of the left button at `column`, `row`, as edtui takes it.
fn press_at(column: u16, row: u16) -> MouseEvent {
    MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }
}
