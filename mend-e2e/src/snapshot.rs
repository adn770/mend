//! The text form of a screen snapshot and its parsing back into a grid (S072, D072); the gallery
//! draws from the parsed grid.
//!
//! The format, part by part:
//!
//! ```text
//! ── 3x2 · cursor 0,0 block visible · modes none ──
//! abc
//! def
//! ── styles ──
//! aba
//! aac
//! ── legend ──
//! a  fg default  bg default
//! b  fg p2  bg default
//! c  fg default  bg #1e1e1e  bold
//! ```
//!
//! A header with the size, the cursor and the modes; one text row per screen row, wide
//! characters once and trailing spaces removed; the styles grid, one letter per cell and `~`
//! for the second cell of a wide character; the `legend`, one line per letter.

use std::fmt;

use crate::screen::{Attrs, Cell, Color, Cursor, CursorShape, Modes};

/// The style letters, in the order they are given (AC2); their count is the most styles a
/// snapshot can hold.
const LETTERS: &[u8; 62] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
/// The mark of the second cell of a wide character in the styles grid (AC4).
const CONTINUATION: char = '~';
/// The line that opens the styles grid.
const STYLES: &str = "── styles ──";
/// The line that opens the legend.
const LEGEND: &str = "── legend ──";

/// What a style letter stands for: the colours and attributes of a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Style {
    fg: Color,
    bg: Color,
    attrs: Attrs,
}

impl Style {
    fn of(cell: &Cell) -> Style {
        Style {
            fg: cell.fg,
            bg: cell.bg,
            attrs: cell.attrs,
        }
    }
}

/// A snapshot: a grid of cells with the cursor and the modes, read back from its text.
///
/// A snapshot exists only through [`Snapshot::parse`], which accepts only the text writing it
/// gives back, so writing it again (its `Display`) never fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    columns: u16,
    rows: u16,
    /// Row by row.
    cells: Vec<Cell>,
    cursor: Cursor,
    modes: Modes,
}

/// Why a text is not a snapshot, or why cells cannot be written as one; its `Display` says
/// which.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotError(String);

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SnapshotError {}

fn error<T>(message: impl Into<String>) -> Result<T, SnapshotError> {
    Err(SnapshotError(message.into()))
}

impl Snapshot {
    /// Reads the text `Screen::styled` or `Screen::region` wrote. The second cell of a wide
    /// character has no letter, so it reads back with the default colours and no attribute.
    /// Only the text writing the grid gives back is accepted (AC7), the final newline aside:
    /// legend letters in order of first appearance, each used and each with its own style,
    /// and text rows without trailing spaces.
    pub fn parse(text: &str) -> Result<Snapshot, SnapshotError> {
        let mut lines = text.lines();
        let Some(header) = lines.next() else {
            return error("an empty text is not a snapshot");
        };
        let (columns, rows, cursor, modes) = parse_header(header)?;
        let height = usize::from(rows);
        let texts: Vec<&str> = lines.by_ref().take(height).collect();
        if texts.len() != height {
            return error(format!("the text has fewer than {rows} rows"));
        }
        expect_line(lines.next(), STYLES)?;
        let grid: Vec<&str> = lines.by_ref().take(height).collect();
        if grid.len() != height {
            return error(format!("the styles grid has fewer than {rows} rows"));
        }
        expect_line(lines.next(), LEGEND)?;
        let legend = lines
            .map(parse_legend_line)
            .collect::<Result<Vec<_>, _>>()?;
        let mut cells = Vec::with_capacity(usize::from(columns) * height);
        for (row, (text, letters)) in texts.iter().zip(&grid).enumerate() {
            cells.extend(parse_row(row, text, letters, columns, &legend)?);
        }
        let snapshot = Snapshot {
            columns,
            rows,
            cells,
            cursor,
            modes,
        };
        check_canonical(text, &snapshot.write()?)?;
        Ok(snapshot)
    }

    /// Columns and rows of the grid.
    pub fn size(&self) -> (u16, u16) {
        (self.columns, self.rows)
    }
    /// The cell at `col`, `row`, both from 0; `None` outside the grid.
    pub fn cell(&self, col: u16, row: u16) -> Option<Cell> {
        if col >= self.columns || row >= self.rows {
            return None;
        }
        let at = usize::from(row) * usize::from(self.columns) + usize::from(col);
        self.cells.get(at).copied()
    }

    /// The cursor the header gives.
    pub(crate) fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// The snapshot's text.
    fn write(&self) -> Result<String, SnapshotError> {
        write(
            self.columns,
            self.rows,
            &self.cells,
            self.cursor,
            self.modes,
        )
    }
}

impl fmt::Display for Snapshot {
    /// Writes the snapshot's text again, as `Screen::styled` wrote it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // `parse` accepted only a text that writes back, so this never fails.
        f.write_str(&self.write().map_err(|_| fmt::Error)?)
    }
}

/// The text of `columns` × `rows` cells, row by row, with the cursor and the modes; an error
/// when the cells need more style letters than a snapshot has (AC2).
pub(crate) fn write(
    columns: u16,
    rows: u16,
    cells: &[Cell],
    cursor: Cursor,
    modes: Modes,
) -> Result<String, SnapshotError> {
    let width = usize::from(columns).max(1);
    let mut styles: Vec<Style> = Vec::new();
    let mut text = header(columns, rows, cursor, modes);
    text.push('\n');
    let mut grid = String::new();
    for row in cells.chunks(width) {
        text.push_str(&row_text(row));
        text.push('\n');
        for cell in row {
            grid.push(letter_of(cell, &mut styles)?);
        }
        grid.push('\n');
    }
    text.push_str(STYLES);
    text.push('\n');
    text.push_str(&grid);
    text.push_str(LEGEND);
    text.push('\n');
    for (letter, style) in LETTERS.iter().zip(&styles) {
        text.push_str(&legend_line(char::from(*letter), style));
        text.push('\n');
    }
    Ok(text)
}

/// Accepts `text` only when it is `written`, the final newline aside, naming the first line
/// that differs otherwise.
fn check_canonical(text: &str, written: &str) -> Result<(), SnapshotError> {
    if text.trim_end_matches('\n') == written.trim_end_matches('\n') {
        return Ok(());
    }
    let mut given = text.lines();
    for (at, wanted) in written.lines().enumerate() {
        let found = given.next();
        if found != Some(wanted) {
            return error(format!(
                "line {} is not as a snapshot writes it: found {found:?}, expected {wanted:?}",
                at + 1
            ));
        }
    }
    error(format!(
        "the snapshot has extra lines from line {}",
        written.lines().count() + 1
    ))
}

/// Cells as text: wide characters once, trailing spaces removed.
pub(crate) fn row_text(cells: &[Cell]) -> String {
    let text: String = cells
        .iter()
        .filter(|cell| !cell.wide_continuation)
        .map(|cell| cell.ch)
        .collect();
    text.trim_end_matches(' ').to_string()
}

/// The letter of `cell`, giving its style the next letter when it is new.
fn letter_of(cell: &Cell, styles: &mut Vec<Style>) -> Result<char, SnapshotError> {
    if cell.wide_continuation {
        return Ok(CONTINUATION);
    }
    let style = Style::of(cell);
    let at = match styles.iter().position(|s| *s == style) {
        Some(at) => at,
        None => {
            styles.push(style);
            styles.len() - 1
        }
    };
    match LETTERS.get(at) {
        Some(letter) => Ok(char::from(*letter)),
        None => error(format!(
            "the cells need more than the {} style letters a snapshot has",
            LETTERS.len()
        )),
    }
}

fn header(columns: u16, rows: u16, cursor: Cursor, modes: Modes) -> String {
    let shape = match cursor.shape {
        CursorShape::Block => "block",
        CursorShape::Underline => "underline",
        CursorShape::Bar => "bar",
    };
    let visible = if cursor.visible { "visible" } else { "hidden" };
    let mut active = Vec::new();
    if modes.alt_screen {
        active.push("alt-screen".to_string());
    }
    if modes.kitty_flags != 0 {
        active.push(format!("kitty={}", modes.kitty_flags));
    }
    if modes.mouse_reporting {
        active.push("mouse".to_string());
    }
    if modes.bracketed_paste {
        active.push("paste".to_string());
    }
    let modes = if active.is_empty() {
        "none".to_string()
    } else {
        active.join(" ")
    };
    format!(
        "── {columns}x{rows} · cursor {},{} {shape} {visible} · modes {modes} ──",
        cursor.col, cursor.row
    )
}

fn parse_header(line: &str) -> Result<(u16, u16, Cursor, Modes), SnapshotError> {
    let bad = || SnapshotError(format!("not a snapshot header: {line:?}"));
    let words: Vec<&str> = line.split(' ').collect();
    let [
        "──",
        size,
        "·",
        "cursor",
        position,
        shape,
        visible,
        "·",
        "modes",
        modes @ ..,
        "──",
    ] = words.as_slice()
    else {
        return Err(bad());
    };
    let (columns, rows) = parse_pair(size, 'x').ok_or_else(bad)?;
    let (col, row) = parse_pair(position, ',').ok_or_else(bad)?;
    let shape = match *shape {
        "block" => CursorShape::Block,
        "underline" => CursorShape::Underline,
        "bar" => CursorShape::Bar,
        _ => return Err(bad()),
    };
    let visible = match *visible {
        "visible" => true,
        "hidden" => false,
        _ => return Err(bad()),
    };
    let cursor = Cursor {
        col,
        row,
        shape,
        visible,
    };
    let modes = parse_modes(modes).ok_or_else(bad)?;
    let parsed = (columns, rows, cursor, modes);
    // Only the spelling `header` writes is a header, so that the text round-trips.
    if header(columns, rows, cursor, modes) != line {
        return Err(bad());
    }
    Ok(parsed)
}

fn parse_pair(text: &str, separator: char) -> Option<(u16, u16)> {
    let (a, b) = text.split_once(separator)?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn parse_modes(words: &[&str]) -> Option<Modes> {
    let mut modes = Modes {
        alt_screen: false,
        kitty_flags: 0,
        mouse_reporting: false,
        bracketed_paste: false,
    };
    if words == ["none"] {
        return Some(modes);
    }
    for word in words {
        match *word {
            "alt-screen" => modes.alt_screen = true,
            "mouse" => modes.mouse_reporting = true,
            "paste" => modes.bracketed_paste = true,
            _ => modes.kitty_flags = word.strip_prefix("kitty=")?.parse().ok()?,
        }
    }
    Some(modes)
}

fn expect_line(line: Option<&str>, wanted: &str) -> Result<(), SnapshotError> {
    match line {
        Some(line) if line == wanted => Ok(()),
        Some(line) => error(format!("expected the line {wanted:?}, found {line:?}")),
        None => error(format!("the snapshot ends before the line {wanted:?}")),
    }
}

fn legend_line(letter: char, style: &Style) -> String {
    let mut line = format!(
        "{letter}  fg {}  bg {}",
        color_text(style.fg),
        color_text(style.bg)
    );
    let mut first = true;
    for (on, word) in attr_words(style.attrs) {
        if on {
            line.push_str(if first { "  " } else { " " });
            line.push_str(word);
            first = false;
        }
    }
    line
}

/// The attributes with their words, in the order the legend writes them (AC3).
fn attr_words(attrs: Attrs) -> [(bool, &'static str); 6] {
    [
        (attrs.bold, "bold"),
        (attrs.dim, "dim"),
        (attrs.italic, "italic"),
        (attrs.underline, "underline"),
        (attrs.reverse, "reverse"),
        (attrs.strikethrough, "strike"),
    ]
}

fn color_text(color: Color) -> String {
    match color {
        Color::Default => "default".to_string(),
        Color::Indexed(index) => format!("p{index}"),
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
    }
}

fn parse_legend_line(line: &str) -> Result<(char, Style), SnapshotError> {
    let bad = || SnapshotError(format!("not a legend line: {line:?}"));
    let mut parts = line.split("  ");
    let letter = parts
        .next()
        .and_then(|word| {
            let mut chars = word.chars();
            match (chars.next(), chars.next()) {
                (Some(letter), None) => Some(letter),
                _ => None,
            }
        })
        .ok_or_else(bad)?;
    let mut color = |prefix: &str| {
        parts
            .next()
            .and_then(|part| part.strip_prefix(prefix))
            .and_then(parse_color)
    };
    let fg = color("fg ").ok_or_else(bad)?;
    let bg = color("bg ").ok_or_else(bad)?;
    let mut attrs = Attrs::default();
    for word in parts.flat_map(|part| part.split(' ')) {
        let flag = match word {
            "bold" => &mut attrs.bold,
            "dim" => &mut attrs.dim,
            "italic" => &mut attrs.italic,
            "underline" => &mut attrs.underline,
            "reverse" => &mut attrs.reverse,
            "strike" => &mut attrs.strikethrough,
            _ => return Err(bad()),
        };
        *flag = true;
    }
    let style = Style { fg, bg, attrs };
    // Only the spelling the legend writes is accepted, so that the text round-trips.
    if !letter.is_ascii_alphanumeric() || legend_line(letter, &style) != line {
        return Err(bad());
    }
    Ok((letter, style))
}

fn parse_color(text: &str) -> Option<Color> {
    if text == "default" {
        return Some(Color::Default);
    }
    if let Some(index) = text.strip_prefix('p') {
        return index.parse().ok().map(Color::Indexed);
    }
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some(Color::Rgb(channel(0)?, channel(2)?, channel(4)?))
}

/// The cells of row `row` from its text and its letters: each letter takes the next character
/// of the text, a space once the text is used up (its trailing spaces were removed).
fn parse_row(
    row: usize,
    text: &str,
    letters: &str,
    columns: u16,
    legend: &[(char, Style)],
) -> Result<Vec<Cell>, SnapshotError> {
    if letters.chars().count() != usize::from(columns) {
        return error(format!(
            "row {row} of the styles grid is not {columns} cells wide: {letters:?}"
        ));
    }
    let mut chars = text.chars();
    let mut cells = Vec::with_capacity(usize::from(columns));
    for letter in letters.chars() {
        if letter == CONTINUATION {
            cells.push(Cell {
                ch: ' ',
                wide_continuation: true,
                fg: Color::Default,
                bg: Color::Default,
                attrs: Attrs::default(),
            });
            continue;
        }
        let Some((_, style)) = legend.iter().find(|(l, _)| *l == letter) else {
            return error(format!(
                "row {row} of the styles grid uses {letter:?}, which the legend lacks"
            ));
        };
        cells.push(Cell {
            ch: chars.next().unwrap_or(' '),
            wide_continuation: false,
            fg: style.fg,
            bg: style.bg,
            attrs: style.attrs,
        });
    }
    if chars.next().is_some() {
        return error(format!(
            "text row {row} is longer than its styles: {text:?}"
        ));
    }
    Ok(cells)
}
