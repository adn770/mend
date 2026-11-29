//! The whole screen: the sidebar, the two panes with the gutter and the status line, and the
//! rule that decides where the sidebar goes (S044; D009, D012, D014, D035, D061, D063).

use mend_core::config::GutterWidth;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::gutter::Gutter;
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidebarState {
    shown: bool,
}

impl SidebarState {
    /// The state at start on a terminal `width` columns wide; `present` is false when the review
    /// has no sidebar (`--no-index`), which then never takes space (D009, D012).
    pub fn new(_width: u16, _present: bool) -> Self {
        todo!("S044")
    }

    /// Applies a resize to `width` columns: crossing the threshold applies the start rule again.
    pub fn resize(&mut self, _width: u16) {
        todo!("S044")
    }

    /// The manual toggle: shows or hides the sidebar.
    pub fn toggle(&mut self) {
        todo!("S044")
    }

    /// A file was selected in the sidebar: a floating sidebar hides, a docked one stays (D012).
    pub fn file_selected(&mut self) {
        todo!("S044")
    }

    /// Where the sidebar is now.
    pub fn placement(&self) -> Placement {
        todo!("S044")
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
}

impl ScreenLayout {
    /// The layout of a screen filling `area`, with the sidebar at `placement` and the gutter of
    /// the setting `gutter_width`, which D035 evaluates against the terminal's width.
    pub fn compute(_area: Rect, _placement: Placement, _gutter_width: GutterWidth) -> ScreenLayout {
        todo!("S044")
    }
}

/// The screen: every widget of the comparison, drawn into the area it renders in.
pub struct Screen<'a> {
    /// The sidebar; `None` reserves no space and draws none, whatever `placement` says (D009).
    pub sidebar: Option<Sidebar<'a>>,
    /// Where the sidebar is; consulted only when `sidebar` is `Some`.
    pub placement: Placement,
    /// The left pane.
    pub left: Pane<'a>,
    /// The gutter between the panes.
    pub gutter: Gutter<'a>,
    /// The right pane.
    pub right: Pane<'a>,
    /// The `gutter_width` setting.
    pub gutter_width: GutterWidth,
    /// The status line.
    pub status: StatusLine<'a>,
}

impl Widget for Screen<'_> {
    fn render(self, _area: Rect, _buf: &mut Buffer) {
        todo!("S044")
    }
}

#[cfg(test)]
mod tests;
