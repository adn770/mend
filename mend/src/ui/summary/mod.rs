//! The centred, read-only summaries and short messages that replace the two panes, and the
//! `terminal too small` screen (S042; D021, D034, D038, D042, D051, D052, D061, D063).

use mend_core::git::SubmoduleSummary;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use crate::ui::text::text_width;

/// The smallest terminal width mend draws its screen in (D051).
pub const MIN_COLUMNS: u16 = 40;

/// The smallest terminal height mend draws its screen in (D051).
pub const MIN_ROWS: u16 = 8;

/// How many characters of a commit id a submodule summary shows (D038, D063).
const COMMIT_ID_LEN: usize = 7;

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
    /// `no commits`: history mode's walk holds none (D076).
    NoCommits,
    /// `terminal too small`.
    TerminalTooSmall,
}

/// A number with a comma as thousands separator: `12,480` (D021, D063).
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A size in megabytes of 1,000,000 bytes to one decimal: `25.3 MB` (D052, D063).
fn megabytes(bytes: u64) -> String {
    // Integer tenths of a megabyte, rounded half up, so no float error creeps into the digit.
    let tenths = bytes / 100_000 + u64::from(bytes % 100_000 >= 50_000);
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

/// `old → new` when both sides exist, otherwise the one that does (D021: an added or deleted file
/// shows one size).
fn change(old: Option<String>, new: Option<String>) -> Option<String> {
    match (old, new) {
        (Some(old), Some(new)) => Some(format!("{old} → {new}")),
        (one, None) | (None, one) => one,
    }
}

/// The first [`COMMIT_ID_LEN`] characters of a commit id; a shorter id is shown whole.
fn short_id(id: &str) -> String {
    id.chars().take(COMMIT_ID_LEN).collect()
}

/// `label · detail`, or the label alone when there is no detail.
fn labelled(label: &str, detail: Option<String>) -> String {
    match detail {
        Some(detail) => format!("{label} · {detail}"),
        None => label.to_string(),
    }
}

impl Summary {
    /// The text of the summary, one line (D021, D038, D042, D052, D063).
    pub fn text(&self) -> String {
        match self {
            Self::Binary { old, new } => {
                let sizes = change(old.map(thousands), new.map(thousands));
                labelled("binary file", sizes.map(|sizes| format!("{sizes} bytes")))
            }
            Self::Submodule(summary) => {
                let text = labelled(
                    "submodule",
                    change(
                        summary.old.as_deref().map(short_id),
                        summary.new.as_deref().map(short_id),
                    ),
                );
                if summary.dirty {
                    format!("{text} (modified content)")
                } else {
                    text
                }
            }
            Self::TooLarge { old, new } => labelled(
                "too large to compare",
                change(old.map(megabytes), new.map(megabytes)),
            ),
            Self::Unmerged => "unmerged: resolve in the working tree".to_string(),
        }
    }
}

impl Notice {
    /// The text of the message.
    pub fn text(self) -> &'static str {
        match self {
            Self::Loading => "loading…",
            Self::GitTimedOut => "git timed out",
            Self::NoChanges => "no changes",
            Self::NoCommits => "no commits",
            Self::TerminalTooSmall => "terminal too small",
        }
    }
}

/// Whether a terminal of `width` by `height` is too small to draw the screen in (D051, D063).
pub fn is_too_small(width: u16, height: u16) -> bool {
    width < MIN_COLUMNS || height < MIN_ROWS
}

/// Draws `text` on one line centred both ways in `area`; where the free space is odd, the extra
/// column goes to the right and the extra row below. A text wider than `area` is cut at its right
/// edge.
pub(crate) fn render_centred(text: &str, area: Rect, buf: &mut Buffer) {
    if area.is_empty() {
        return;
    }
    let width = u16::try_from(text_width(text)).unwrap_or(u16::MAX);
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + (area.height - 1) / 2;
    buf.set_stringn(x, y, text, usize::from(area.right() - x), Style::default());
}

/// Draws a summary centred in the area it renders in, with no panes, gutter or border.
pub struct SummaryView<'a>(pub &'a Summary);

impl Widget for SummaryView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        render_centred(&self.0.text(), area, buf);
    }
}

/// Draws a short message centred in the area it renders in.
pub struct NoticeView(pub Notice);

impl Widget for NoticeView {
    fn render(self, area: Rect, buf: &mut Buffer) {
        render_centred(self.0.text(), area, buf);
    }
}

#[cfg(test)]
mod tests;
