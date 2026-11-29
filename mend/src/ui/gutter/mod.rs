//! The gutter between the panes: the connector bands of the changes (S040; D013, D035, D041,
//! D053, D063).

use mend_core::compare::Change as DiffChange;
use mend_core::config::GutterWidth;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::colors::Styles;

/// The gutter's width in columns for a terminal `terminal_width` columns wide (D035): 5 from 120
/// columns and 3 below for `auto`, or the fixed number of columns.
pub fn gutter_width(_setting: GutterWidth, _terminal_width: u16) -> u16 {
    todo!("S040")
}

/// The gutter: one connector band per visible change, drawn into the area it renders in.
pub struct Gutter<'a> {
    /// The changes of the comparison, in file order.
    pub changes: &'a [DiffChange],
    /// The left pane's vertical offset, in lines.
    pub left_offset: usize,
    /// The right pane's vertical offset, in lines.
    pub right_offset: usize,
    /// The colours the bands are drawn with; without colour, bands are shaded (D053).
    pub styles: &'a Styles,
}

impl Widget for Gutter<'_> {
    fn render(self, _area: Rect, _buf: &mut Buffer) {
        todo!("S040")
    }
}

#[cfg(test)]
mod tests;
