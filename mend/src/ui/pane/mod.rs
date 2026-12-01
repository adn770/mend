//! One pane of the comparison: titled border, line numbers with change markers, syntax colours
//! with the diff colours layered on top, and the underline of an empty side (S039; D013, D014,
//! D020, D024, D033, D038, D043, D047, D052, D053, D057, D061, D063).

use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, LazyLock};

use edtui::syntect::highlighting::{Color as SyntectColor, ThemeSet};
use edtui::syntect::parsing::{SyntaxReference, SyntaxSet};
use edtui::{EditorState, EditorTheme, EditorView, Highlight, Index2, SyntaxHighlighter};
use mend_core::compare::{
    Change as DiffChange, ChangeKind, ConflictBlock, LineDiff, Side, WordMarks,
};
use mend_core::git::NO_COMMITS_TITLE;
use mend_core::review::{Indent, ModeChange};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Style};
use ratatui::widgets::{Block, Clear, Widget};

use super::colors::{Change, Depth, Rgb, Section, Styles, rgb_to_256};
use super::text::{shorten, text_width};

/// One pane: the buffer it shows and everything its drawing needs.
pub struct Pane<'a> {
    /// The buffer shown; its text is what is drawn. The highlights it holds are drawn over the
    /// changed words and kept.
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
    /// Whether the pane has focus: its border and title are drawn in the focus style (D063).
    pub focused: bool,
}

impl Widget for Pane<'_> {
    fn render(mut self, area: Rect, buf: &mut Buffer) {
        let block = super::bordered(self.title, self.focused, self.styles);
        let inner = block.inner(area);
        block.render(area, buf);

        let text = text_area(area, self.diff);
        let number_width = text.x - inner.x;
        let rows = Rows {
            diff: self.diff,
            words: self.words,
            side: self.side,
            styles: self.styles,
        };
        // The highlights the state holds, such as the matches of a search, are drawn over the
        // changed words and are given back after drawing (D059).
        let held = std::mem::take(&mut self.state.highlights);
        let mut highlights = rows.word_highlights();
        highlights.extend(held.iter().cloned());
        self.state.set_highlights(highlights);

        // The line colours and the underline are painted before the text, across the whole
        // row, so they reach past the end of each line; the text patches its own colours over
        // them. edtui settles its vertical offset while drawing: if it moved, the rows were
        // painted for the wrong lines, so they are painted and drawn again. The passes are
        // bounded so an offset that never settles cannot hang the screen; the last one stands.
        let mut offset = self.state.viewport_offset().1;
        for _ in 0..DRAW_PASSES {
            Clear.render(inner, buf);
            rows.paint(inner, number_width, offset, buf);
            self.view().render(text, buf);
            let settled = self.state.viewport_offset().1;
            if settled == offset {
                break;
            }
            offset = settled;
        }
        self.state.set_highlights(held);
    }
}

/// How many times a pane is drawn at most while edtui settles its vertical offset: once, and
/// once more after the offset moved, with one spare pass.
const DRAW_PASSES: usize = 3;

impl Pane<'_> {
    /// The editor view of the text: no wrapping, no line numbers or status line of its own, and
    /// no style of its own over what the pane paints.
    ///
    /// The horizontal offset is free: both panes share one offset (D039), which a pane keeps even
    /// when its cursor sits on a line shorter than the offset. The focused pane follows its cursor
    /// sideways through [`settle`] before it is drawn.
    fn view(&mut self) -> EditorView<'_, '_> {
        editor_view(self.state, self.tab_width)
            .free_hscroll(true)
            .syntax_highlighter(self.highlighter.clone())
    }
}

/// The editor view of a pane's text without syntax colours: no wrapping, no line numbers or
/// status line of its own, and no style of its own over what the pane paints.
fn editor_view(state: &mut EditorState, tab_width: usize) -> EditorView<'_, '_> {
    let theme = EditorTheme::default()
        .base(Style::default())
        .cursor_style(Style::default())
        .line_numbers_style(Style::default())
        .hide_status_line();
    EditorView::new(state)
        .theme(theme)
        .wrap(false)
        .tab_width(tab_width)
}

/// The area of a pane's text in a pane drawn over `area`: inside its border, right of the
/// line-number column of `diff`'s two files (D061).
pub fn text_area(area: Rect, diff: &LineDiff) -> Rect {
    let inner = Block::bordered().inner(area);
    let numbers = number_area(area, diff);
    Rect {
        x: numbers.right(),
        width: inner.width - numbers.width,
        ..inner
    }
}

/// The area of a pane's line-number column in a pane drawn over `area`: inside its border, left
/// of [`text_area`], as wide as [`number_column_width`] of `diff` allows (D061, D063).
pub fn number_area(area: Rect, diff: &LineDiff) -> Rect {
    let inner = Block::bordered().inner(area);
    Rect {
        width: to_u16(number_column_width(diff)).min(inner.width),
        ..inner
    }
}

/// Lets edtui move the offsets of `state`, whose text is drawn in `text`, so that its cursor is
/// in view both ways, as it does on drawing a pane whose offset follows the cursor. Panes are
/// drawn with a free horizontal offset (D039), so the pane being scrolled settles here first,
/// drawn into a scratch buffer, before the other pane follows it (D033, D045).
pub fn settle(state: &mut EditorState, text: Rect, tab_width: usize) {
    let mut scratch = Buffer::empty(text);
    editor_view(state, tab_width).render(text, &mut scratch);
}

/// What each line of one side of the comparison is drawn with.
struct Rows<'a> {
    diff: &'a LineDiff,
    words: &'a [WordMarks],
    side: Side,
    styles: &'a Styles,
}

impl<'a> Rows<'a> {
    /// `left` or `right`, whichever belongs to this side.
    fn pick<T>(&self, left: T, right: T) -> T {
        match self.side {
            Side::Left => left,
            Side::Right => right,
        }
    }

    /// The lines of this side.
    fn line_count(&self) -> usize {
        self.pick(self.diff.left_lines, self.diff.right_lines)
    }

    /// The lines of `change` on this side.
    fn range<'c>(&self, change: &'c DiffChange) -> &'c Range<usize> {
        self.pick(&change.left, &change.right)
    }

    /// The change holding `line` on this side, if any.
    fn change_of(&self, line: usize) -> Option<&'a DiffChange> {
        // `change_at` also answers with the last change ending before `line`, hence the check.
        let index = self.diff.change_at(self.side, line)?;
        self.diff
            .changes
            .get(index)
            .filter(|change| self.range(change).contains(&line))
    }

    /// The style of `line`: its change's line colour, and the underline when the gap of a
    /// change with no lines on this side lies just below it (D013).
    fn line_style(&self, line: usize) -> Style {
        let mut style = Style::default();
        if let Some(change) = self.change_of(line) {
            style = style.patch(self.styles.line(Change::from(change.kind)));
        }
        if let Some(change) = self.gap_at(line + 1) {
            style = style.patch(self.styles.empty_side(Change::from(change.kind)));
        }
        style
    }

    /// The change with no lines on this side whose gap lies at `line`, if any.
    fn gap_at(&self, line: usize) -> Option<&'a DiffChange> {
        // Changes are ordered on each side, so the ones starting at `line` follow those
        // starting before it.
        let from = self
            .diff
            .changes
            .partition_point(|change| self.range(change).start < line);
        self.diff
            .changes
            .iter()
            .skip(from)
            .take_while(|change| self.range(change).start == line)
            .find(|change| self.range(change).is_empty())
    }

    /// The marker after the number of `line` (D053).
    fn marker(&self, line: usize) -> char {
        match self.change_of(line).map(|change| change.kind) {
            Some(ChangeKind::Changed) => '~',
            Some(ChangeKind::Added) => '+',
            Some(ChangeKind::Removed) => '-',
            None => ' ',
        }
    }

    /// The changed words of this side as edtui highlight ranges in the stronger shade, layered
    /// over the syntax colours (D033).
    fn word_highlights(&self) -> Vec<Highlight> {
        self.diff
            .changes
            .iter()
            .zip(self.words)
            .flat_map(|(change, marks)| {
                let marks = self.pick(&marks.left, &marks.right);
                let style = self.styles.word(Change::from(change.kind));
                marks.iter().filter_map(move |mark| {
                    // edtui's ranges include their end column.
                    let last = mark.columns.end.checked_sub(1)?;
                    (mark.columns.start <= last).then(|| {
                        Highlight::new(
                            Index2::new(mark.line, mark.columns.start),
                            Index2::new(mark.line, last),
                            style,
                        )
                    })
                })
            })
            .collect()
    }

    /// Paints every row of `inner` showing a line, from line `offset` down: the number, the
    /// marker, and the line's style across the row.
    fn paint(&self, inner: Rect, number_width: u16, offset: usize, buf: &mut Buffer) {
        let digits = usize::from(number_width.saturating_sub(1));
        for (y, line) in (inner.y..inner.bottom()).zip(offset..self.line_count()) {
            let row = Rect::new(inner.x, y, inner.width, 1);
            buf.set_style(row, self.line_style(line));
            let number = format!("{:>digits$}{}", line + 1, self.marker(line));
            buf.set_stringn(
                inner.x,
                y,
                number,
                usize::from(number_width),
                Style::default(),
            );
        }
    }
}

/// The conflict colours of the right pane of an unmerged file, drawn over the pane once it has
/// been drawn: each line of a block's ours, ancestor or theirs section takes its section's
/// background where the row shows its line colour, so the syntax colours, the changed words,
/// search matches and the selection stay visible (D033, D042). Marker lines keep their colours.
///
/// It is a pass of its own rather than part of [`Pane`]'s row styling so that the pane, drawn
/// for every comparison, carries nothing of conflicts. The price is a coupling: it recognises
/// the cells to tint by the background [`Pane`] paints across each row from the same line
/// style, which edtui leaves on cells whose text sets no background of its own; and since it
/// runs after the whole screen is drawn, it must leave alone what is drawn over the pane, such
/// as a floating sidebar.
pub struct ConflictTint<'a> {
    /// The line diff the pane was drawn with.
    pub diff: &'a LineDiff,
    /// The changed words of each change of `diff`.
    pub words: &'a [WordMarks],
    /// The conflict blocks of the right text, in file order.
    pub blocks: &'a [ConflictBlock],
    /// The colours of the diff and of the conflict sections.
    pub styles: &'a Styles,
    /// The first line the pane shows.
    pub offset: usize,
    /// An area drawn over the pane, such as a floating sidebar, which is left alone.
    pub covered: Option<Rect>,
}

impl Widget for ConflictTint<'_> {
    /// Tints the pane drawn over `area`, border included.
    fn render(self, area: Rect, buf: &mut Buffer) {
        let inner = Block::bordered().inner(area);
        let rows = Rows {
            diff: self.diff,
            words: self.words,
            side: Side::Right,
            styles: self.styles,
        };
        for (y, line) in (inner.y..inner.bottom()).zip(self.offset..self.diff.right_lines) {
            let Some(tint) =
                section_of(self.blocks, line).and_then(|section| self.styles.conflict(section).bg)
            else {
                continue;
            };
            let base = rows.line_style(line).bg.unwrap_or(Color::Reset);
            for x in inner.x..inner.right() {
                let position = Position::new(x, y);
                if self
                    .covered
                    .is_some_and(|covered| covered.contains(position))
                {
                    continue;
                }
                if let Some(cell) = buf.cell_mut(position)
                    && cell.bg == base
                {
                    cell.set_bg(tint);
                }
            }
        }
    }
}

/// The section of a block holding `line`: `None` outside every block and on a marker line.
fn section_of(blocks: &[ConflictBlock], line: usize) -> Option<Section> {
    let index = blocks.partition_point(|block| block.range.end <= line);
    let block = blocks
        .get(index)
        .filter(|block| block.range.contains(&line))?;
    if block.ours.contains(&line) {
        Some(Section::Ours)
    } else if block.ancestor.as_ref().is_some_and(|a| a.contains(&line)) {
        Some(Section::Ancestor)
    } else if block.theirs.contains(&line) {
        Some(Section::Theirs)
    } else {
        None
    }
}

/// A width in cells, saturated at the largest a terminal can have.
fn to_u16(width: usize) -> u16 {
    u16::try_from(width).unwrap_or(u16::MAX)
}

/// The width of the line-number column of both panes: the digits of the larger line count of the
/// two files, plus one column for the change marker.
pub fn number_column_width(diff: &LineDiff) -> usize {
    let lines = diff.left_lines.max(diff.right_lines).max(1);
    lines.to_string().len() + 1
}

/// The grammars of `two-face`, loaded once.
static SYNTAXES: LazyLock<Arc<SyntaxSet>> =
    LazyLock::new(|| Arc::new(two_face::syntax::extra_newlines()));

/// The themes of `two-face`, loaded once.
static THEMES: LazyLock<Arc<ThemeSet>> =
    LazyLock::new(|| Arc::new(ThemeSet::from(two_face::theme::extra())));

/// The grammar syntect picks for a file: by its whole name (`Makefile`), then its extension,
/// then its first line (`#!`), as syntect does for a file on disk (D024).
fn find_syntax<'s>(
    syntaxes: &'s SyntaxSet,
    file_name: &str,
    first_line: &str,
) -> Option<&'s SyntaxReference> {
    let path = Path::new(file_name);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    // syntect lists whole file names such as `Makefile` among a grammar's extensions, so the
    // extension lookup with the whole name is how it matches a file by name.
    syntaxes
        .find_syntax_by_extension(name)
        .or_else(|| syntaxes.find_syntax_by_extension(extension))
        .or_else(|| syntaxes.find_syntax_by_first_line(first_line))
}

/// The name of the grammar chosen from the right side's file name and first line, if any.
#[cfg(test)]
fn syntax_name(file_name: &str, first_line: &str) -> Option<String> {
    find_syntax(&SYNTAXES, file_name, first_line).map(|syntax| syntax.name.clone())
}

/// The highlighter of both panes: the grammar chosen from the right side's `file_name` and
/// `first_line` (D024) and the `two-face` theme named `theme`, its colours drawn at `depth` (D053,
/// D063): RGB in truecolor, the nearest of the palette entries 16 to 255 in 256 colours, and the
/// `ansi` theme's palette indices in 16 colours (another theme's RGB is drawn as the nearest of the 16
/// ANSI colours). A file no grammar recognises is plain text.
///
/// `None` without colour. `theme` is the syntax theme S037 resolved, whose name it has already
/// checked (an unknown name is a configuration error there), so an unknown name here also gives
/// `None` rather than an error. In 16 colours the `ansi` theme is decoded; another theme
/// forced with `theme` is mapped to the nearest ANSI colours, as [`ansi_colour`] says.
pub fn highlighter(
    theme: &str,
    depth: Depth,
    file_name: &str,
    first_line: &str,
) -> Option<SyntaxHighlighter> {
    if depth == Depth::None {
        return None;
    }
    let themes = Arc::clone(&THEMES);
    let found = themes.themes.get(theme)?.clone();
    let syntaxes = Arc::clone(&SYNTAXES);
    let syntax = find_syntax(&syntaxes, file_name, first_line)
        .unwrap_or_else(|| syntaxes.find_syntax_plain_text())
        .clone();
    let highlighter = SyntaxHighlighter::with_sets(found, themes, syntax, syntaxes);
    Some(match depth {
        Depth::Colors256 => highlighter.color_map(nearest_256),
        Depth::Colors16 => highlighter.color_map(ansi_colour),
        Depth::Truecolor | Depth::None => highlighter,
    })
}

/// A theme colour as the nearest of the palette entries 16 to 255 (S037).
fn nearest_256(colour: SyntectColor) -> Color {
    Color::Indexed(rgb_to_256(Rgb(colour.r, colour.g, colour.b)))
}

/// xterm's default values for the palette indices 0 to 15 (D063).
const XTERM_16: [(u8, u8, u8); 16] = [
    (0x00, 0x00, 0x00),
    (0xcd, 0x00, 0x00),
    (0x00, 0xcd, 0x00),
    (0xcd, 0xcd, 0x00),
    (0x00, 0x00, 0xee),
    (0xcd, 0x00, 0xcd),
    (0x00, 0xcd, 0xcd),
    (0xe5, 0xe5, 0xe5),
    (0x7f, 0x7f, 0x7f),
    (0xff, 0x00, 0x00),
    (0x00, 0xff, 0x00),
    (0xff, 0xff, 0x00),
    (0x5c, 0x5c, 0xff),
    (0xff, 0x00, 0xff),
    (0x00, 0xff, 0xff),
    (0xff, 0xff, 0xff),
];

/// A colour in 16-colour mode (D053, D063). The `ansi` theme stores a palette index in `r` with
/// alpha 0, and the terminal's default colour as alpha 1; both are decoded. A colour of any other
/// alpha is an RGB colour of a theme other than `ansi` forced with `theme`: it is drawn as the
/// nearest of the 16 standard ANSI colours, by Euclidean distance against xterm's default values.
fn ansi_colour(colour: SyntectColor) -> Color {
    match colour.a {
        0 => Color::Indexed(colour.r),
        1 => Color::Reset,
        _ => Color::Indexed(nearest_16(colour.r, colour.g, colour.b)),
    }
}

/// The index 0 to 15 whose xterm default value lies nearest to the colour; the lowest on a tie.
fn nearest_16(r: u8, g: u8, b: u8) -> u8 {
    let distance = |&(pr, pg, pb): &(u8, u8, u8)| {
        let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
        d(r, pr) + d(g, pg) + d(b, pb)
    };
    XTERM_16
        .iter()
        .enumerate()
        .min_by_key(|(_, entry)| distance(entry))
        .map_or(0, |(index, _)| index as u8)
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

impl TitleNotes<'_> {
    /// The notes that are set, as text, in the order of D063.
    fn list(&self) -> Vec<String> {
        let flag = |set: bool, text: &str| set.then(|| text.to_string());
        [
            self.read_only.map(str::to_string),
            flag(self.symlink, "symlink"),
            flag(self.long_lines, "long lines: no highlighting"),
            flag(self.changed_on_disk, "changed on disk"),
            flag(self.no_final_newline, "no final newline"),
            self.mode_change.map(|mode| mode.note()),
            self.indent.map(|indent| indent.label()),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// What separates the notes of a title (D063).
const NOTE_SEPARATOR: &str = " · ";
/// The mark of unsaved edits (D017).
const UNSAVED: &str = "●";

/// What a pane title starts with, before its notes; each pane has its own.
#[derive(Debug, Clone, Copy)]
pub enum TitleHead<'a> {
    /// The left pane: the text of the revision, as the resolved base gives it (`HEAD`,
    /// `main (a1b2c3d)`, `(no commits)`), and the path, the old one of a rename or copy.
    /// `(no commits)` is shown alone, without the path: the resolved base says "no commits"
    /// only through that title.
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
    /// Either pane of a `--no-index` review: the side's path as given on the command line, or
    /// the directory as given joined with the file's relative path (D048, D063).
    Path(&'a str),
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
        let mut text = match self.head {
            TitleHead::Left { revision, .. } if revision == NO_COMMITS_TITLE => {
                revision.to_string()
            }
            TitleHead::Left { revision, path } => format!("{revision}:{path}"),
            TitleHead::Right {
                side_name,
                new_path: Some(path),
            } => format!("{side_name}: {path}"),
            TitleHead::Right {
                side_name,
                new_path: None,
            } => side_name.to_string(),
            TitleHead::Path(path) => path.to_string(),
        };
        text.push_str(&self.tail());
        text
    }

    /// What follows the head: the notes, then the unsaved marker.
    fn tail(&self) -> String {
        let mut tail = String::new();
        for note in self.notes.list() {
            tail.push_str(NOTE_SEPARATOR);
            tail.push_str(&note);
        }
        if self.unsaved {
            tail.push(' ');
            tail.push_str(UNSAVED);
        }
        tail
    }

    /// The title text within `room` columns: a [`TitleHead::Path`] longer than the room its
    /// notes leave is shortened in the middle, as sidebar paths are (D010, D063); other titles
    /// are as [`PaneTitle::text`] gives them.
    pub fn text_within(&self, room: usize) -> String {
        let TitleHead::Path(path) = self.head else {
            return self.text();
        };
        let tail = self.tail();
        let mut text = shorten(path, room.saturating_sub(text_width(&tail)));
        text.push_str(&tail);
        text
    }
}

#[cfg(test)]
mod tests;
