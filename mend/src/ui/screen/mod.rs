//! The whole screen: the sidebar, the two panes with the gutter and the status line, and the
//! rule that decides where the sidebar goes (S044; D009, D012, D014, D035, D061, D063).

use mend_core::config::GutterWidth;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::{Clear, Widget};

use super::WIDE_TERMINAL;
use super::gutter::{Gutter, gutter_width as gutter_columns};
use super::pane::Pane;
use super::sidebar::Sidebar;
use super::status::StatusLine;

/// Where the sidebar is (D012).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// Not drawn; the panes take the full width.
    Hidden,
    /// Beside the comparison, which gets the rest of the width.
    Docked,
    /// Over the left part of the comparison, on a narrow terminal.
    Floating,
}

/// Whether the sidebar is shown, and the rule of D012 that changes it.
///
/// Invariant: `shown` implies `present`, so a review without a sidebar never shows one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidebarState {
    /// The sidebar is drawn, docked or floating as `wide` says.
    shown: bool,
    /// The terminal was at least [`WIDE_TERMINAL`] columns wide at start or at the last resize;
    /// a resize that changes it is a crossing of the threshold.
    wide: bool,
    /// The review has a sidebar at all (false with `--no-index`).
    present: bool,
}

impl SidebarState {
    /// The state at start on a terminal `width` columns wide; `present` is false when the review
    /// has no sidebar (`--no-index`), which then never takes space (D009, D012).
    pub fn new(width: u16, present: bool) -> Self {
        let wide = width >= WIDE_TERMINAL;
        SidebarState {
            shown: present && wide,
            wide,
            present,
        }
    }

    /// Applies a resize to `width` columns: crossing the threshold applies the start rule again,
    /// any other resize keeps the state (D012).
    pub fn resize(&mut self, width: u16) {
        if (width >= WIDE_TERMINAL) != self.wide {
            *self = SidebarState::new(width, self.present);
        }
    }

    /// The manual toggle: shows or hides the sidebar; on a narrow terminal it shows it floating.
    pub fn toggle(&mut self) {
        self.shown = self.present && !self.shown;
    }

    /// A file was selected in the sidebar: a floating sidebar hides, a docked one stays (D012).
    pub fn file_selected(&mut self) {
        if !self.wide {
            self.shown = false;
        }
    }

    /// Where the sidebar is now.
    pub fn placement(&self) -> Placement {
        match (self.shown, self.wide) {
            (false, _) => Placement::Hidden,
            (true, true) => Placement::Docked,
            (true, false) => Placement::Floating,
        }
    }
}

/// The areas of the screen (D009, D035, D063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenLayout {
    /// The sidebar's area, when it is shown.
    pub sidebar: Option<Rect>,
    /// The left pane, border included.
    pub left: Rect,
    /// The gutter between the panes.
    pub gutter: Rect,
    /// The right pane, border included.
    pub right: Rect,
    /// The status line: the bottom row, over the whole width.
    pub status: Rect,
    /// The commit navigator of history mode, below the panes and right of a docked sidebar;
    /// `None` when it is not shown (D076).
    pub navigator: Option<Rect>,
}

impl ScreenLayout {
    /// The layout of a screen filling `area`, with the sidebar at `placement`, the gutter of the
    /// setting `gutter_width`, which D035 evaluates against the terminal's width, and the commit
    /// navigator of history mode `navigator_rows` high below the panes, over the width right of a
    /// docked sidebar, which keeps its full height (D076); no navigator for `0`.
    pub fn compute(
        area: Rect,
        placement: Placement,
        gutter_width: GutterWidth,
        navigator_rows: u16,
    ) -> ScreenLayout {
        let body_height = area.height.saturating_sub(1);
        let status = Rect::new(area.x, area.y + body_height, area.width, area.height.min(1));
        let navigator_rows = navigator_rows.min(body_height);
        let panes_height = body_height - navigator_rows;
        let column = |x: u16, width: u16| Rect::new(x, area.y, width, panes_height);
        let full_column = |x: u16, width: u16| Rect::new(x, area.y, width, body_height);
        let (sidebar, docked) = match placement {
            Placement::Hidden => (None, 0),
            Placement::Docked => {
                let width = docked_width(area.width);
                (Some(full_column(area.x, width)), width)
            }
            Placement::Floating => (Some(full_column(area.x, floating_width(area.width))), 0),
        };
        let rest = area.width.saturating_sub(docked);
        let gutter = gutter_columns(gutter_width, area.width).min(rest);
        let panes = rest - gutter;
        let left_width = panes / 2;
        let left = column(area.x + docked, left_width);
        let gutter = column(left.right(), gutter);
        let right = column(gutter.right(), panes - left_width);
        let navigator = (navigator_rows > 0)
            .then(|| Rect::new(area.x + docked, area.y + panes_height, rest, navigator_rows));
        ScreenLayout {
            sidebar,
            left,
            gutter,
            right,
            status,
            navigator,
        }
    }
}

/// The screen: every widget of the comparison, drawn into the area it renders in.
pub struct Screen<'a> {
    /// The sidebar; `None` reserves no space and draws none, whatever `placement` says (D009).
    pub sidebar: Option<Sidebar<'a>>,
    /// Where the sidebar is; consulted only when `sidebar` is `Some`, and `Hidden` then draws
    /// none.
    pub placement: Placement,
    /// The left pane.
    pub left: Pane<'a>,
    /// The gutter between the panes.
    pub gutter: Gutter<'a>,
    /// The right pane.
    pub right: Pane<'a>,
    /// The `gutter_width` setting.
    pub gutter_width: GutterWidth,
    /// The rows of history mode's commit navigator below the panes, left untouched for the caller
    /// to draw (D076); `0` outside history mode. A floating sidebar still covers them.
    pub navigator_rows: u16,
    /// The status line.
    pub status: StatusLine<'a>,
}

impl Widget for Screen<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let placement = match self.sidebar {
            Some(_) => self.placement,
            None => Placement::Hidden,
        };
        let layout = ScreenLayout::compute(area, placement, self.gutter_width, self.navigator_rows);
        self.left.render(layout.left, buf);
        // The rows beside the panes' borders hold no band: blank them, then draw the bands
        // beside the text rows.
        Clear.render(layout.gutter, buf);
        self.gutter.render(beside_text(layout.gutter), buf);
        self.right.render(layout.right, buf);
        self.status.render(layout.status, buf);
        if let (Some(sidebar), Some(sidebar_area)) = (self.sidebar, layout.sidebar) {
            // A floating sidebar is drawn last, over a cleared area, so the panes do not show
            // through (D063).
            Clear.render(sidebar_area, buf);
            sidebar.render(sidebar_area, buf);
        }
    }
}

/// The rows of the gutter's column beside the panes' text: without the rows of the panes' top
/// and bottom borders, so that the bands' rows are the rows of the lines they join.
fn beside_text(gutter: Rect) -> Rect {
    Rect {
        y: gutter.y.saturating_add(1).min(gutter.bottom()),
        height: gutter.height.saturating_sub(2),
        ..gutter
    }
}

/// The docked sidebar's width: a quarter of the terminal, from 20 to 32 columns (D063).
fn docked_width(terminal_width: u16) -> u16 {
    (terminal_width / 4).clamp(20, 32).min(terminal_width)
}

/// The floating sidebar's width: 60% of the terminal, from 20 to 40 columns (D063).
fn floating_width(terminal_width: u16) -> u16 {
    let width = u32::from(terminal_width) * 3 / 5;
    u16::try_from(width)
        .unwrap_or(u16::MAX)
        .clamp(20, 40)
        .min(terminal_width)
}

#[cfg(test)]
mod tests;
