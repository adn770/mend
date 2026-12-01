//! The file-list sidebar (S038; D009, D010, D011, D017, D042, D044, D058, D059, D061, D063).

use std::path::PathBuf;

use mend_core::review::{EntryStatus, ReviewEntry, ReviewModel};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Widget};

use super::colors::Styles;
use super::text::{ELLIPSIS, tail_within, text_width};

/// The sidebar: a bordered list with one row per file of the review model.
pub struct Sidebar<'a> {
    model: &'a ReviewModel,
    unsaved: &'a [PathBuf],
    styles: &'a Styles,
    focused: bool,
    /// The first row the wheel scrolled the list to, if it did (D063).
    scroll: Option<usize>,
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
        Sidebar {
            model,
            unsaved,
            styles,
            focused,
            scroll: None,
        }
    }

    /// The sidebar with its list scrolled to `scroll`, the first row the wheel scrolled it to;
    /// `None` keeps the selection in view (D063).
    pub fn scrolled(self, scroll: Option<usize>) -> Self {
        Sidebar { scroll, ..self }
    }
}

/// The width of the status column: the letter and one space (D011).
const STATUS_COLUMN: u16 = 2;
/// The mark of a file with unsaved edits (D017).
const UNSAVED: &str = "●";
/// The note of a file that left the list while it has unsaved edits (D058).
const NO_LONGER_CHANGED: &str = " (no longer changed)";
/// What joins the two paths of a rename (D011).
const ARROW: &str = " → ";
/// The rows of context kept above and below the selection (D063).
const CONTEXT: usize = 2;

impl Widget for Sidebar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let title = title(self.model.filter());
        let block = super::bordered(&title, self.focused, self.styles);
        let inner = block.inner(area);
        block.render(area, buf);

        let rows = self.model.rows();
        let selected = selected_index(self.model, &rows);
        let first = first_drawn(rows.len(), usize::from(inner.height), selected, self.scroll);
        let shown = rows.iter().enumerate().skip(first);
        for (y, (index, entry)) in (inner.y..inner.bottom()).zip(shown) {
            let row = Rect::new(inner.x, y, inner.width, 1);
            self.draw_row(entry, row, buf);
            if selected == Some(index) {
                buf.set_style(row, self.highlight());
            }
        }
    }
}

impl Sidebar<'_> {
    /// One row: the coloured status letter, a space, the path with its note, and `●` at the
    /// right end when the file has unsaved edits (D011, D017, D058).
    fn draw_row(&self, entry: &ReviewEntry, row: Rect, buf: &mut Buffer) {
        let width = usize::from(row.width);
        let code = entry.status.code();
        buf.set_stringn(
            row.x,
            row.y,
            code.to_string(),
            width,
            self.styles.status(code),
        );

        let unsaved = self.unsaved.contains(&entry.path);
        let note = if entry.no_longer_changed {
            NO_LONGER_CHANGED
        } else {
            ""
        };
        let text_room = width.saturating_sub(usize::from(STATUS_COLUMN));
        // The dot needs a column past the status column, and keeps a blank column between it
        // and the text; with no such column it is left out rather than covering the letter.
        let draw_dot = unsaved && text_room > 0;
        let dot = if draw_dot { text_width(UNSAVED) + 1 } else { 0 };
        let text_room = text_room.saturating_sub(dot);
        let path_room = text_room.saturating_sub(text_width(note));
        buf.set_stringn(
            row.x.saturating_add(STATUS_COLUMN),
            row.y,
            format!("{}{note}", row_path(entry, path_room)),
            text_room,
            Style::new(),
        );
        if draw_dot {
            buf.set_string(row.right() - 1, row.y, UNSAVED, Style::new());
        }
    }

    /// The selected row: reversed while the sidebar has focus, bold otherwise (D009, D063).
    fn highlight(&self) -> Style {
        let modifier = if self.focused {
            Modifier::REVERSED
        } else {
            Modifier::BOLD
        };
        Style::new().add_modifier(modifier)
    }
}

/// The index among the model's rows of the file drawn at `column`, `row` of the screen, for a
/// sidebar drawn in `area` with its list scrolled to `scroll` (see [`Sidebar::scrolled`]); `None`
/// on the border or below the last file.
pub fn row_at(
    model: &ReviewModel,
    area: Rect,
    scroll: Option<usize>,
    column: u16,
    row: u16,
) -> Option<usize> {
    let inner = Block::bordered().inner(area);
    if !inner.contains(Position::new(column, row)) {
        return None;
    }
    let index = first_row(model, area, scroll) + usize::from(row - inner.y);
    (index < model.rows().len()).then_some(index)
}

/// The index of the first row drawn in a sidebar drawn in `area` with its list scrolled to
/// `scroll` (see [`Sidebar::scrolled`]).
pub fn first_row(model: &ReviewModel, area: Rect, scroll: Option<usize>) -> usize {
    let height = usize::from(Block::bordered().inner(area).height);
    let rows = model.rows();
    first_drawn(rows.len(), height, selected_index(model, &rows), scroll)
}

/// The index of the first of `len` rows drawn `height` high: `scroll` when the wheel set it,
/// else the one that keeps the selection in view; never past the list's end (D063).
fn first_drawn(len: usize, height: usize, selected: Option<usize>, scroll: Option<usize>) -> usize {
    match scroll {
        Some(scroll) => scroll.min(len.saturating_sub(height)),
        None => first_shown(len, height, selected),
    }
}

/// The index of the selected row among `rows`, the model's rows.
fn selected_index(model: &ReviewModel, rows: &[&ReviewEntry]) -> Option<usize> {
    // The model gives the selected entry, not its index; `selected()` borrows the same entry
    // that `rows()` lists, so identity finds its row even when two rows share a path.
    model
        .selected()
        .and_then(|s| rows.iter().position(|e| std::ptr::eq(*e, s)))
}

/// The border title: `files`, or `files /<filter>` while a filter is active (D059, D063).
fn title(filter: &str) -> String {
    if filter.is_empty() {
        "files".to_string()
    } else {
        format!("files /{filter}")
    }
}

/// The index of the first row drawn: the list scrolls just enough to show the selection with
/// `CONTEXT` rows below it, which also leaves rows above it, and never past its end (D063).
fn first_shown(len: usize, height: usize, selected: Option<usize>) -> usize {
    let Some(selected) = selected else {
        return 0;
    };
    let context = CONTEXT.min(height.saturating_sub(1) / 2);
    (selected + context + 1)
        .saturating_sub(height)
        .min(len.saturating_sub(height))
}

/// The path part of a row within `room` columns: `old → new` for a rename or a copy, each side
/// shortened when the whole does not fit (D010, D011, D063).
fn row_path(entry: &ReviewEntry, room: usize) -> String {
    let new = entry.path.to_string_lossy();
    let old = match (&entry.old_path, entry.status) {
        (Some(old), EntryStatus::Renamed | EntryStatus::Copied) => old.to_string_lossy(),
        _ => return shorten(&new, room),
    };
    let whole = format!("{old}{ARROW}{new}");
    if text_width(&whole) <= room {
        return whole;
    }
    // Room is shared evenly, a side that needs less than its half leaving the rest to the other.
    let paths = room.saturating_sub(text_width(ARROW));
    let half = paths / 2;
    let (old_room, new_room) = if text_width(&old) <= half {
        (half, paths - text_width(&old))
    } else if text_width(&new) <= paths - half {
        (paths - text_width(&new), text_width(&new))
    } else {
        (half, paths - half)
    };
    format!(
        "{}{ARROW}{}",
        shorten(&old, old_room),
        shorten(&new, new_room)
    )
}

/// `path` within `room` columns: whole if it fits; else its first component, `…` and its file
/// name; else `…` and the end of the file name that fits (D010, D063).
fn shorten(path: &str, room: usize) -> String {
    if text_width(path) <= room {
        return path.to_string();
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    if let Some((first, rest)) = path.split_once('/')
        && rest.contains('/')
    {
        let middle = format!("{first}/{ELLIPSIS}/{name}");
        if text_width(&middle) <= room {
            return middle;
        }
    }
    if room == 0 {
        return String::new();
    }
    let tail = tail_within(name, room.saturating_sub(text_width(ELLIPSIS)));
    format!("{ELLIPSIS}{tail}")
}

#[cfg(test)]
mod tests;
