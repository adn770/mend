//! The gutter between the panes: the connector bands of the changes (S040; D013, D035, D041,
//! D053, D063).

use mend_core::compare::{BandCell, CellFill, Change as DiffChange, ChangeKind, band_geometry};
use mend_core::config::{BandStyle, GutterWidth};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

use super::WIDE_TERMINAL;
use super::colors::{Change, Styles};

/// The gutter's width in columns for a terminal `terminal_width` columns wide (D035): 5 from 120
/// columns and 3 below for `auto`, or the fixed number of columns.
pub fn gutter_width(setting: GutterWidth, terminal_width: u16) -> u16 {
    match setting {
        GutterWidth::Auto if terminal_width >= WIDE_TERMINAL => 5,
        GutterWidth::Auto => 3,
        GutterWidth::Columns(columns) => u16::from(columns),
    }
}

/// The gutter: one connector band per visible change, drawn into the area it renders in.
pub struct Gutter<'a> {
    /// The changes of the comparison, in file order.
    pub changes: &'a [DiffChange],
    /// The left pane's vertical offset, in lines.
    pub left_offset: usize,
    /// The right pane's vertical offset, in lines.
    pub right_offset: usize,
    /// The colours the bands are drawn with; without colour, bands are shaded (D053).
    pub styles: &'a Styles,
    /// How the bands are drawn with colour on (D069).
    pub style: BandStyle,
}

impl Widget for Gutter<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        let geometry = band_geometry(
            self.changes,
            self.left_offset,
            self.right_offset,
            usize::from(area.height),
            usize::from(area.width),
        );
        for (y, row) in (area.y..).zip(&geometry.rows) {
            for (x, cell) in (area.x..).zip(row) {
                let (symbol, kind) = self.glyph(cell);
                let fg = kind
                    .and_then(|kind| self.styles.band(Change::from(kind)))
                    .unwrap_or(Color::Reset);
                let target = &mut buf[(x, y)];
                // Bands are drawn over the gutter's background (D063): keep the one the area has.
                let bg = target.bg;
                target.reset();
                target
                    .set_symbol(symbol)
                    .set_style(Style::new().fg(fg).bg(bg));
            }
        }
    }
}

impl Gutter<'_> {
    /// The symbol of one gutter cell and the kind of change it is drawn for (D063): `█` for a
    /// whole cell, or with colour off the shade of its kind, and `▀` or `▄` for an edge. Where two
    /// bands share a cell, the lower half's band, the one drawn over the other, gives the kind.
    fn glyph(&self, cell: &BandCell) -> (&'static str, Option<ChangeKind>) {
        match cell.fill() {
            CellFill::Empty => (" ", None),
            CellFill::Upper => ("\u{2580}", cell.upper),
            CellFill::Lower => ("\u{2584}", cell.lower),
            CellFill::Full => (self.whole(cell.lower), cell.lower),
        }
    }

    /// The symbol of a whole cell of a band of `kind` (D053, D063).
    fn whole(&self, kind: Option<ChangeKind>) -> &'static str {
        match (self.styles.coloured(), kind) {
            (false, Some(ChangeKind::Changed)) => "\u{2593}",
            (false, Some(ChangeKind::Added)) => "\u{2592}",
            (false, Some(ChangeKind::Removed)) => "\u{2591}",
            _ => "\u{2588}",
        }
    }
}

#[cfg(test)]
mod band_style_tests;
#[cfg(test)]
mod tests;
