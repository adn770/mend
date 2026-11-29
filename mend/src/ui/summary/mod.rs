//! The centred, read-only summaries and short messages that replace the two panes, and the
//! `terminal too small` screen (S042; D021, D034, D038, D042, D051, D052, D061, D063).

use mend_core::git::SubmoduleSummary;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// The smallest terminal width mend draws its screen in (D051).
pub const MIN_COLUMNS: u16 = 40;

/// The smallest terminal height mend draws its screen in (D051).
pub const MIN_ROWS: u16 = 8;

/// A read-only summary shown instead of the panes (D021, D038, D042, D052).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Summary {
    /// A binary file; the sizes are in bytes, one side missing for an added or deleted file.
    Binary {
        /// The left size.
        old: Option<u64>,
        /// The right size.
        new: Option<u64>,
    },
    /// A submodule.
    Submodule(SubmoduleSummary),
    /// A file larger than 20 MB on either side; the sizes are in bytes.
    TooLarge {
        /// The left size.
        old: Option<u64>,
        /// The right size.
        new: Option<u64>,
    },
    /// An unmerged file under `--staged`.
    Unmerged,
}

/// A short message of the comparison area or the whole screen (D034, D051).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// `loading…`.
    Loading,
    /// `git timed out`.
    GitTimedOut,
    /// `no changes`.
    NoChanges,
    /// `terminal too small`.
    TerminalTooSmall,
}

/// A number with a comma as thousands separator: `12,480` (D021, D063).
fn thousands(_n: u64) -> String {
    todo!("S042")
}

/// A size in megabytes of 1,000,000 bytes to one decimal: `25.3 MB` (D052, D063).
fn megabytes(_bytes: u64) -> String {
    todo!("S042")
}

impl Summary {
    /// The text of the summary, one line (D021, D038, D042, D052, D063).
    pub fn text(&self) -> String {
        todo!("S042")
    }
}

impl Notice {
    /// The text of the message.
    pub fn text(self) -> &'static str {
        todo!("S042")
    }
}

/// Whether a terminal of `width` by `height` is too small to draw the screen in (D051, D063).
pub fn is_too_small(_width: u16, _height: u16) -> bool {
    todo!("S042")
}

/// Draws a summary centred in the area it renders in, with no panes, gutter or border.
pub struct SummaryView<'a>(pub &'a Summary);

impl Widget for SummaryView<'_> {
    fn render(self, _area: Rect, _buf: &mut Buffer) {
        todo!("S042")
    }
}

/// Draws a short message centred in the area it renders in.
pub struct NoticeView(pub Notice);

impl Widget for NoticeView {
    fn render(self, _area: Rect, _buf: &mut Buffer) {
        todo!("S042")
    }
}

#[cfg(test)]
mod tests;
