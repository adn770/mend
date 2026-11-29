//! One pane of the comparison: titled border, line numbers with change markers, syntax colours
//! with the diff colours layered on top, and the underline of an empty side (S039; D013, D014,
//! D020, D024, D033, D038, D043, D047, D052, D053, D057, D061, D063).

use edtui::syntect::highlighting::Color as SyntectColor;
use edtui::{EditorState, SyntaxHighlighter};
use mend_core::compare::{LineDiff, Side, WordMarks};
use mend_core::review::{Indent, ModeChange};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;

use super::colors::{Depth, Styles};

/// One pane: the buffer it shows and everything its drawing needs.
pub struct Pane<'a> {
    /// The buffer shown; its text is what is drawn.
    pub state: &'a mut EditorState,
    /// Which pane this is: the left one shows removed lines, the right one added lines.
    pub side: Side,
    /// The line diff of the two files, for the markers, the line colours and the underline.
    pub diff: &'a LineDiff,
    /// The changed words of each change of `diff`, in the order of `diff.changes`.
    pub words: &'a [WordMarks],
    /// The colours and modifiers of the diff.
    pub styles: &'a Styles,
    /// The text of the top border, as [`PaneTitle::text`] gives it.
    pub title: &'a str,
    /// The syntax highlighter; `None` draws no syntax colours.
    pub highlighter: Option<SyntaxHighlighter>,
    /// The columns a tab character advances to the next multiple of.
    pub tab_width: usize,
}

impl Widget for Pane<'_> {
    fn render(self, _area: Rect, _buf: &mut Buffer) {
        todo!("S039")
    }
}

/// The width of the line-number column of both panes: the digits of the larger line count of the
/// two files, plus one column for the change marker.
pub fn number_column_width(_diff: &LineDiff) -> usize {
    todo!("S039")
}

/// The name of the grammar chosen from the right side's file name and first line, if any.
#[cfg(test)]
fn syntax_name(_file_name: &str, _first_line: &str) -> Option<String> {
    todo!("S039")
}

/// The highlighter of both panes, its colours drawn at `depth`; `None` without colour.
pub fn highlighter(
    _theme: &str,
    _depth: Depth,
    _file_name: &str,
    _first_line: &str,
) -> Option<SyntaxHighlighter> {
    todo!("S039")
}

/// A theme colour as the nearest of the palette entries 16 to 255 (S037).
fn nearest_256(_colour: SyntectColor) -> Color {
    todo!("S039")
}

/// A colour in 16-colour mode (D053, D063).
fn ansi_colour(_colour: SyntectColor) -> Color {
    todo!("S039")
}

/// The notes a pane title can carry after the side, in the order they are shown.
#[derive(Debug, Clone, Copy, Default)]
pub struct TitleNotes<'a> {
    /// Why the file is read-only: `not UTF-8`, `mixed line endings`, `temporary copy`,
    /// `broken link`, `link to a directory` or `link to a special file`.
    pub read_only: Option<&'a str>,
    /// The entry is a symlink.
    pub symlink: bool,
    /// A line exceeds the long-line limit, so there is no syntax highlighting.
    pub long_lines: bool,
    /// The file changed on disk while it has unsaved edits.
    pub changed_on_disk: bool,
    /// The side lacks a final newline.
    pub no_final_newline: bool,
    /// A change of file permissions.
    pub mode_change: Option<ModeChange>,
    /// The indentation style in use.
    pub indent: Option<Indent>,
}

/// What a pane title starts with, before its notes; each pane has its own.
#[derive(Debug, Clone, Copy)]
pub enum TitleHead<'a> {
    /// The left pane: the text of the revision, as the resolved base gives it (`HEAD`,
    /// `main (a1b2c3d)`, `(no commits)`), and the path, the old one of a rename or copy.
    Left {
        /// The revision text.
        revision: &'a str,
        /// The path on the left side.
        path: &'a str,
    },
    /// The right pane: `working tree` or `index`, and the new path of a renamed or copied file.
    Right {
        /// `working tree` or `index`.
        side_name: &'a str,
        /// The new path of a renamed or copied file; `None` for other files.
        new_path: Option<&'a str>,
    },
}

/// What the top border of a pane says.
#[derive(Debug, Clone, Copy)]
pub struct PaneTitle<'a> {
    /// The pane's own part of the title.
    pub head: TitleHead<'a>,
    /// The notes after the title.
    pub notes: TitleNotes<'a>,
    /// The right pane has unsaved edits.
    pub unsaved: bool,
}

impl PaneTitle<'_> {
    /// The title text, without the border.
    pub fn text(&self) -> String {
        todo!("S039")
    }
}

#[cfg(test)]
mod tests;
