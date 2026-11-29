//! The file-list sidebar (S038; D009, D010, D011, D017, D042, D044, D058, D059, D061, D063).

use std::path::PathBuf;

use mend_core::review::ReviewModel;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::colors::Styles;

/// The sidebar: a bordered list with one row per file of the review model.
pub struct Sidebar<'a> {
    model: &'a ReviewModel,
    unsaved: &'a [PathBuf],
    styles: &'a Styles,
    focused: bool,
}

impl<'a> Sidebar<'a> {
    /// A sidebar for `model`, drawn with `styles`: `unsaved` lists the paths whose buffers have
    /// unsaved edits (`●`), and `focused` tells whether the sidebar has focus.
    pub fn new(
        model: &'a ReviewModel,
        unsaved: &'a [PathBuf],
        styles: &'a Styles,
        focused: bool,
    ) -> Self {
        let _ = (model, unsaved, styles, focused);
        todo!("S038")
    }
}

impl Widget for Sidebar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let _ = (&self.model, &self.unsaved, &self.styles, self.focused);
        let _ = (area, buf);
        todo!("S038")
    }
}

#[cfg(test)]
mod tests;
