//! The screen as tests read it (AC8): a grid of cells, the cursor and the terminal's modes.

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
    cursor: Cursor,
    modes: Modes,
}

impl Screen {
    /// A screen of `columns` × `rows` holding `cells` row by row.
    pub fn new(columns: u16, rows: u16, cells: Vec<Cell>, cursor: Cursor, modes: Modes) -> Screen {
        Screen {
            columns,
            rows,
            cells,
            cursor,
            modes,
        }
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
    /// Every cell, row by row.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }
    /// One row as text: wide characters once, trailing spaces removed.
    pub fn row_text(&self, row: u16) -> String {
        let text: String = (0..self.columns)
            .filter_map(|col| self.cell(col, row))
            .filter(|cell| !cell.wide_continuation)
            .map(|cell| cell.ch)
            .collect();
        text.trim_end_matches(' ').to_string()
    }
    /// All rows as text, joined with a newline.
    pub fn text(&self) -> String {
        (0..self.rows)
            .map(|row| self.row_text(row))
            .collect::<Vec<_>>()
            .join("\n")
    }
    /// The snapshot of the whole screen (S072 AC1).
    pub fn styled(&self) -> String {
        todo!("S072")
    }
    /// The snapshot of a rectangle of the screen (S072 AC5).
    pub fn region(&self, _col: u16, _row: u16, _width: u16, _height: u16) -> String {
        todo!("S072")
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
