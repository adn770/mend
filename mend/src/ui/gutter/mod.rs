//! The gutter between the panes: the connector bands of the changes (S040, S066; D013, D035, D041,
//! D053, D063, D069).

use mend_core::compare::{
    BandCell, BandOwner, CellFill, Change as DiffChange, ChangeKind, band_geometry, band_shape,
};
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
    /// How the bands are drawn with colour on (D069); colour off draws as D053 says.
    pub style: BandStyle,
}

impl Widget for Gutter<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if self.styles.coloured() {
            self.render_shape(area, buf);
        } else {
            self.render_shaded(area, buf);
        }
    }
}

impl Gutter<'_> {
    /// With colour on, the sampled shape of D069: each cell's character in its two owners'
    /// colours, the gutter's own background standing for the gutter.
    fn render_shape(&self, area: Rect, buf: &mut Buffer) {
        let shape = band_shape(
            self.changes,
            self.left_offset,
            self.right_offset,
            usize::from(area.height),
            usize::from(area.width),
            self.style,
        );
        for (y, row) in (area.y..).zip(&shape) {
            for (x, cell) in (area.x..).zip(row) {
                let target = &mut buf[(x, y)];
                // Bands are drawn over the gutter's background (D063): keep the one the area has.
                let gutter = target.bg;
                let colour = |owner: BandOwner| {
                    owner
                        .and_then(|k| self.changes.get(k))
                        .and_then(|change| self.styles.band(Change::from(change.kind)))
                        .unwrap_or(gutter)
                };
                let fg = if cell.symbol == ' ' {
                    Color::Reset
                } else {
                    colour(cell.front)
                };
                let bg = colour(cell.back);
                target.reset();
                let mut symbol = [0; 4];
                target
                    .set_symbol(cell.symbol.encode_utf8(&mut symbol))
                    .set_style(Style::new().fg(fg).bg(bg));
            }
        }
    }

    /// With colour off, the straight half-row edges and shaded cells of D053.
    fn render_shaded(&self, area: Rect, buf: &mut Buffer) {
        let geometry = band_geometry(
            self.changes,
            self.left_offset,
            self.right_offset,
            usize::from(area.height),
            usize::from(area.width),
        );
        for (y, row) in (area.y..).zip(&geometry.rows) {
            for (x, cell) in (area.x..).zip(row) {
                let target = &mut buf[(x, y)];
                // Bands are drawn over the gutter's background (D063): keep the one the area has.
                let bg = target.bg;
                target.reset();
                target
                    .set_symbol(Self::glyph(cell))
                    .set_style(Style::new().fg(Color::Reset).bg(bg));
            }
        }
    }

    /// The symbol of one gutter cell with colour off (D053, D063): the shade of its kind for a
    /// whole cell, and `▀` or `▄` for an edge. Where two bands share a whole cell, the lower
    /// half's band, the one drawn over the other, gives the kind.
    fn glyph(cell: &BandCell) -> &'static str {
        match cell.fill() {
            CellFill::Empty => " ",
            CellFill::Upper => "\u{2580}",
            CellFill::Lower => "\u{2584}",
            CellFill::Full => shade(cell.lower),
        }
    }
}

/// The shade of a whole cell of a band of `kind` with colour off (D053): `▓`, `▒` or `░`. A whole
/// cell always has a kind; `█` is only a fallback should one come without.
fn shade(kind: Option<ChangeKind>) -> &'static str {
    match kind {
        Some(ChangeKind::Changed) => "\u{2593}",
        Some(ChangeKind::Added) => "\u{2592}",
        Some(ChangeKind::Removed) => "\u{2591}",
        None => "\u{2588}",
    }
}

#[cfg(test)]
mod band_style_tests;
#[cfg(test)]
mod tests;
