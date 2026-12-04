//! The screen as tests read it (AC8): a grid of cells, the cursor and the terminal's modes.

use crate::snapshot;

/// A colour of a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    /// The terminal's own colour.
    Default,
    /// One of the 256 palette entries.
    Indexed(u8),
    /// A truecolor value.
    Rgb(u8, u8, u8),
}

/// The attributes of a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Attrs {
    /// Bold.
    pub bold: bool,
    /// Dim.
    pub dim: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined, in any style.
    pub underline: bool,
    /// Foreground and background swapped.
    pub reverse: bool,
    /// Struck through.
    pub strikethrough: bool,
}

/// One cell of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The character; a space for an empty cell and for the continuation of a wide character.
    pub ch: char,
    /// The second cell of a wide character.
    pub wide_continuation: bool,
    /// The foreground.
    pub fg: Color,
    /// The background.
    pub bg: Color,
    /// The attributes.
    pub attrs: Attrs,
}

impl Cell {
    /// A cell holding `ch` in the terminal's own colours, with no attribute; `wide_continuation`
    /// marks the second cell of a wide character.
    pub(crate) fn plain(ch: char, wide_continuation: bool) -> Cell {
        Cell {
            ch,
            wide_continuation,
            fg: Color::Default,
            bg: Color::Default,
            attrs: Attrs::default(),
        }
    }
}

/// The shape of the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    /// A filled block.
    Block,
    /// An underline.
    Underline,
    /// A vertical bar.
    Bar,
}

/// The cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// The column, from 0.
    pub col: u16,
    /// The row, from 0.
    pub row: u16,
    /// Its shape.
    pub shape: CursorShape,
    /// Whether it is shown.
    pub visible: bool,
}

/// The terminal's modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    /// The alternate screen is active.
    pub alt_screen: bool,
    /// The kitty keyboard flags at the top of the stack; 0 when none are pushed.
    pub kitty_flags: u8,
    /// Any mouse reporting mode is on.
    pub mouse_reporting: bool,
    /// Bracketed paste is on.
    pub bracketed_paste: bool,
}

/// A copy of the screen at one moment.
#[derive(Clone, Debug)]
pub struct Screen {
    columns: u16,
    rows: u16,
    /// Row by row.
    cells: Vec<Cell>,
    /// The underline colour of each cell (SGR 58), row by row; empty when none was read.
    underline_colors: Vec<Option<Color>>,
    cursor: Cursor,
    modes: Modes,
}

impl Screen {
    /// Test support: a screen of `columns` × `rows` holding `cells` row by row, so that tests can
    /// build the screens the snapshot format is checked on. Panics with a message when `cells` does
    /// not hold exactly `columns` × `rows` cells.
    pub fn new(columns: u16, rows: u16, cells: Vec<Cell>, cursor: Cursor, modes: Modes) -> Screen {
        let wanted = usize::from(columns) * usize::from(rows);
        assert!(
            cells.len() == wanted,
            "a {columns}x{rows} screen needs {wanted} cells, not {}",
            cells.len()
        );
        Screen {
            columns,
            rows,
            cells,
            underline_colors: Vec::new(),
            cursor,
            modes,
        }
    }
    /// The same screen with the underline colour of each cell, row by row. Kept apart from
    /// [`Cell`] so that cells and snapshots stay as they were.
    pub(crate) fn with_underline_colors(mut self, colors: Vec<Option<Color>>) -> Screen {
        self.underline_colors = colors;
        self
    }
    /// Columns and rows.
    pub fn size(&self) -> (u16, u16) {
        (self.columns, self.rows)
    }
    /// The cell at `col`, `row`, both from 0; `None` outside the screen.
    pub fn cell(&self, col: u16, row: u16) -> Option<Cell> {
        if col >= self.columns || row >= self.rows {
            return None;
        }
        let at = usize::from(row) * usize::from(self.columns) + usize::from(col);
        self.cells.get(at).copied()
    }
    /// The colour of the underline of the cell at `col`, `row` (SGR 58); `None` when the cell
    /// has no underline colour of its own, or lies outside the screen. Only a screen read from
    /// the terminal ([`Mend::screen`](crate::Mend::screen)) knows underline colours: one built
    /// with [`Screen::new`] or parsed from a snapshot answers `None` for every cell.
    pub fn underline_color(&self, col: u16, row: u16) -> Option<Color> {
        if col >= self.columns || row >= self.rows {
            return None;
        }
        let at = usize::from(row) * usize::from(self.columns) + usize::from(col);
        self.underline_colors.get(at).copied().flatten()
    }
    /// Every cell, row by row.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }
    /// One row as text: wide characters once, trailing spaces removed.
    pub fn row_text(&self, row: u16) -> String {
        let cells: Vec<Cell> = (0..self.columns)
            .filter_map(|col| self.cell(col, row))
            .collect();
        snapshot::row_text(&cells)
    }
    /// All rows as text, joined with a newline.
    pub fn text(&self) -> String {
        (0..self.rows)
            .map(|row| self.row_text(row))
            .collect::<Vec<_>>()
            .join("\n")
    }
    /// The snapshot of the whole screen (S072 AC1): a header line, the text, a styles section
    /// and a legend section. Panics with a message when the screen needs more style letters
    /// than a snapshot has (AC2).
    pub fn styled(&self) -> String {
        self.region(0, 0, self.columns, self.rows)
    }
    /// The snapshot, in the same format, of the rectangle of `width` × `height` cells whose top
    /// left cell is `col`, `row` (S072 AC5), with the rectangle's own letters. The header gives
    /// the screen's cursor as it is. A rectangle cutting a wide character keeps the half it
    /// holds: a second cell is `~` in the styles with nothing in the text, a first cell keeps
    /// the character. Panics with a message when the rectangle is empty or leaves the screen,
    /// or when it needs more style letters than a snapshot has (AC2).
    pub fn region(&self, col: u16, row: u16, width: u16, height: u16) -> String {
        let fits = |start: u16, length: u16, size: u16| {
            length > 0 && start.checked_add(length).is_some_and(|end| end <= size)
        };
        if !fits(col, width, self.columns) || !fits(row, height, self.rows) {
            panic!(
                "the region {width}x{height} at {col},{row} is empty or leaves the {}x{} screen",
                self.columns, self.rows
            );
        }
        let cells: Vec<Cell> = (row..row + height)
            .flat_map(|r| (col..col + width).map(move |c| (c, r)))
            .filter_map(|(c, r)| self.cell(c, r))
            .collect();
        snapshot::write(width, height, &cells, self.cursor, self.modes)
            .unwrap_or_else(|e| panic!("cannot take the snapshot: {e}"))
    }
    /// The cursor.
    pub fn cursor(&self) -> Cursor {
        self.cursor
    }
    /// The terminal's modes.
    pub fn modes(&self) -> Modes {
        self.modes
    }
}
