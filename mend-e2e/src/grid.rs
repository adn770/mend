//! Reading the emulator's state into the harness's own [`Screen`] (D072).

use alacritty_terminal::Term as Emulator;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::{Cell as EmulatorCell, Flags};
use alacritty_terminal::vte::ansi::{self, NamedColor};

use crate::screen::{Attrs, Cell, Color, Cursor, CursorShape, Modes, Screen};

/// A copy of what `term` shows now.
pub(crate) fn snapshot<T>(term: &Emulator<T>) -> Screen {
    let grid = term.grid();
    let columns = grid.columns();
    let rows = grid.screen_lines();
    let mut cells = Vec::with_capacity(columns * rows);
    let mut underline_colors = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        let line = &grid[Line(row as i32)];
        for col in 0..columns {
            let cell = &line[Column(col)];
            cells.push(cell_of(cell));
            underline_colors.push(cell.underline_color().map(color_of));
        }
    }
    let point = grid.cursor.point;
    let mode = *term.mode();
    let style = term.cursor_style();
    let cursor = Cursor {
        col: point.column.0 as u16,
        row: point.line.0.max(0) as u16,
        shape: shape_of(style.shape),
        visible: mode.contains(TermMode::SHOW_CURSOR) && style.shape != ansi::CursorShape::Hidden,
    };
    Screen::new(columns as u16, rows as u16, cells, cursor, modes_of(mode))
        .with_underline_colors(underline_colors)
}

fn cell_of(cell: &EmulatorCell) -> Cell {
    let flags = cell.flags;
    let continuation = flags.contains(Flags::WIDE_CHAR_SPACER);
    let blank = continuation || flags.contains(Flags::LEADING_WIDE_CHAR_SPACER);
    Cell {
        ch: if blank { ' ' } else { cell.c },
        wide_continuation: continuation,
        fg: color_of(cell.fg),
        bg: color_of(cell.bg),
        attrs: Attrs {
            bold: flags.contains(Flags::BOLD),
            dim: flags.contains(Flags::DIM),
            italic: flags.contains(Flags::ITALIC),
            underline: flags.intersects(Flags::ALL_UNDERLINES),
            reverse: flags.contains(Flags::INVERSE),
            strikethrough: flags.contains(Flags::STRIKEOUT),
        },
    }
}

/// The emulator keeps the sixteen named colours apart from the palette; both are palette
/// entries to the program that wrote them.
fn color_of(color: ansi::Color) -> Color {
    match color {
        ansi::Color::Spec(rgb) => Color::Rgb(rgb.r, rgb.g, rgb.b),
        ansi::Color::Indexed(index) => Color::Indexed(index),
        ansi::Color::Named(named) if (named as usize) <= NamedColor::BrightWhite as usize => {
            Color::Indexed(named as u8)
        }
        ansi::Color::Named(_) => Color::Default,
    }
}

fn shape_of(shape: ansi::CursorShape) -> CursorShape {
    match shape {
        ansi::CursorShape::Underline => CursorShape::Underline,
        ansi::CursorShape::Beam => CursorShape::Bar,
        _ => CursorShape::Block,
    }
}

/// The kitty flags sit in five consecutive mode bits, from disambiguate upwards.
fn modes_of(mode: TermMode) -> Modes {
    let kitty = mode.intersection(TermMode::KITTY_KEYBOARD_PROTOCOL).bits()
        >> TermMode::DISAMBIGUATE_ESC_CODES.bits().trailing_zeros();
    Modes {
        alt_screen: mode.contains(TermMode::ALT_SCREEN),
        kitty_flags: kitty as u8,
        mouse_reporting: mode.intersects(TermMode::MOUSE_MODE),
        bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
    }
}
