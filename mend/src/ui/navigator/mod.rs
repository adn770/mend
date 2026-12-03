//! The commit navigator of history mode: the commit list, the message panel and the details
//! subpanel below the panes (S085; D076).
#![allow(dead_code)] // the S085 stubs are wired by the green commit

use jiff::tz::TimeZone;
use mend_core::git::Commit;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::colors::Styles;
#[cfg(test)]
use super::text::ELLIPSIS;

#[cfg(test)]
mod tests;

/// The fewest rows the navigator takes (D076).
pub const MIN_ROWS: u16 = 5;

/// The rows of the navigator on a screen of `screen_rows` rows: `percent` of them, rounded down,
/// and at least [`MIN_ROWS`] (D076).
pub fn navigator_rows(screen_rows: u16, percent: u8) -> u16 {
    let _ = (screen_rows, percent);
    todo!("S085")
}

/// Whether the navigator starts hidden on a screen of `screen_rows` rows: under 20 (D076).
pub fn starts_hidden(screen_rows: u16) -> bool {
    let _ = screen_rows;
    todo!("S085")
}

/// The widths of the commit list and of the message panel when `total` columns are right of the
/// sidebar (or the whole width, the sidebar being hidden): the list first (D076).
pub fn split_width(total: u16) -> (u16, u16) {
    let _ = total;
    todo!("S085")
}

/// `text` as the terminal may be sent it (D057, D063 S008): control characters in caret
/// notation, a tab and a line end left as they are.
pub fn visible_text(text: &str) -> String {
    let _ = text;
    todo!("S085")
}

/// The row of the commit list for `subject`: its control characters in caret notation, cut to
/// `width` columns with `…` at the end when it does not fit (D076).
pub fn subject_row(subject: &str, width: u16, tab_width: u8) -> String {
    let _ = (subject, width, tab_width);
    todo!("S085")
}

/// The rows of the message panel for `message`, wrapped to `width` columns: control characters in
/// caret notation, each tab advancing to the next multiple of `tab_width` columns (D063 S008,
/// D076).
pub fn message_rows(message: &str, width: u16, tab_width: u8) -> Vec<String> {
    let _ = (message, width, tab_width);
    todo!("S085")
}

/// The lines of the details subpanel of `commit`, dates shown in `zone` (D067, D076).
pub fn details_lines(commit: &Commit, zone: &TimeZone) -> Vec<String> {
    let _ = (commit, zone);
    todo!("S085")
}

/// The first `len` characters of the full id `id`: a parent's short id as long as its commit's
/// own (D076).
pub fn short_id(id: &str, len: usize) -> &str {
    let _ = len;
    todo!("S085: {id}")
}

/// The titles of the left and the right pane of a commit's file: `<short parent>:<left path>`
/// and `<short commit>:<right path>`; `empty` on the left when the commit has no parent (D076).
pub fn pane_titles(
    parent: Option<&str>,
    commit: &str,
    left_path: &str,
    right_path: &str,
) -> (String, String) {
    let _ = (parent, commit, left_path, right_path);
    todo!("S085")
}

/// The commit navigator: the commit list on the left, the message panel with the details
/// subpanel at its bottom on the right (D076).
pub struct Navigator<'a> {
    /// The commits loaded, in the walk's order.
    pub commits: &'a [Commit],
    /// The index of the selected commit.
    pub selected: usize,
    /// The zone the details' dates are shown in (D067).
    pub zone: &'a TimeZone,
    /// The columns a tab advances to (D057).
    pub tab_width: u8,
    /// The colours, for the borders.
    pub styles: &'a Styles,
}

impl Widget for Navigator<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let _ = (area, buf, self.commits, self.selected, self.zone);
        let _ = (self.tab_width, self.styles);
        todo!("S085")
    }
}
