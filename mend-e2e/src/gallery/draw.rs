//! Drawing a snapshot as a picture: cells, colours, glyphs, the cursor and outlines.

use ab_glyph::{Font, FontArc, GlyphId, PxScale, ScaleFont, point};

use super::{CELL_HEIGHT, CELL_WIDTH, Fonts};
use crate::screen::{Cell, Color, Cursor, CursorShape, Screen};
use crate::snapshot::Snapshot;

/// The cells a picture is drawn from: a snapshot, or a screen read as its snapshot would be.
trait Grid {
    /// Columns and rows.
    fn size(&self) -> (u16, u16);
    /// The cell at `col`, `row`; `None` outside the grid.
    fn cell(&self, col: u16, row: u16) -> Option<Cell>;
    /// The cursor.
    fn cursor(&self) -> Cursor;
}

impl Grid for Snapshot {
    fn size(&self) -> (u16, u16) {
        Snapshot::size(self)
    }
    fn cell(&self, col: u16, row: u16) -> Option<Cell> {
        Snapshot::cell(self, col, row)
    }
    fn cursor(&self) -> Cursor {
        Snapshot::cursor(self)
    }
}

impl Grid for Screen {
    fn size(&self) -> (u16, u16) {
        Screen::size(self)
    }
    /// The second cell of a wide character reads back from a snapshot with no letter, the
    /// default colours and no attribute; it is read so here too, so that both draw the same.
    fn cell(&self, col: u16, row: u16) -> Option<Cell> {
        Screen::cell(self, col, row).map(|cell| {
            if cell.wide_continuation {
                Cell::plain(' ', true)
            } else {
                cell
            }
        })
    }
    fn cursor(&self) -> Cursor {
        Screen::cursor(self)
    }
}

/// The default background of the dark profiles and of those that do not answer the colour
/// query, and the default foreground of every profile but `iterm2_light` (owner, Q277).
const DARK_BG: Rgb = [0x1e, 0x1e, 0x1e];
const DARK_FG: Rgb = [0xdc, 0xdc, 0xdc];
/// The default colours of `iterm2_light`.
const LIGHT_BG: Rgb = [0xff, 0xff, 0xff];
const LIGHT_FG: Rgb = [0x10, 0x10, 0x10];

/// The colours a profile gives to cells in the terminal's own colours: background, foreground.
fn defaults(profile: &str) -> (Rgb, Rgb) {
    if profile == "iterm2_light" {
        (LIGHT_BG, LIGHT_FG)
    } else {
        (DARK_BG, DARK_FG)
    }
}

/// The outline of a changed cell: a colour no screen of mend uses.
const OUTLINE: Rgb = [0xff, 0x00, 0xff];
/// The thickness of the bar and underline cursors.
const CURSOR_THICKNESS: u32 = 2;
/// Palette 0 to 15: the owner's iTerm2 colours (owner, Q277).
const BASIC: [Rgb; 16] = [
    [0x14, 0x19, 0x1e],
    [0xb4, 0x3c, 0x2a],
    [0x00, 0xc2, 0x00],
    [0xc7, 0xc4, 0x00],
    [0x27, 0x44, 0xc7],
    [0xc0, 0x40, 0xbe],
    [0x00, 0xc5, 0xc7],
    [0xc7, 0xc7, 0xc7],
    [0x68, 0x68, 0x68],
    [0xdd, 0x79, 0x75],
    [0x58, 0xe7, 0x90],
    [0xec, 0xe1, 0x00],
    [0xa7, 0xab, 0xf2],
    [0xe1, 0x7e, 0xe1],
    [0x60, 0xfd, 0xff],
    [0xff, 0xff, 0xff],
];

type Rgb = [u8; 3];

/// A drawn snapshot: `columns * CELL_WIDTH` by `rows * CELL_HEIGHT` pixels.
pub struct Picture {
    width: u32,
    height: u32,
    /// Row by row.
    pixels: Vec<Rgb>,
}

impl Picture {
    fn new(width: u32, height: u32, background: Rgb) -> Picture {
        Picture {
            width,
            height,
            pixels: vec![background; width as usize * height as usize],
        }
    }
    /// The width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }
    /// The height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }
    /// The pixel at `x`, `y` as red, green, blue, alpha; the top left is 0, 0. Outside the
    /// picture, a transparent black.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        match self.at(x, y).and_then(|at| self.pixels.get(at)) {
            Some([r, g, b]) => [*r, *g, *b, 255],
            None => [0; 4],
        }
    }
    fn at(&self, x: u32, y: u32) -> Option<usize> {
        (x < self.width && y < self.height).then(|| y as usize * self.width as usize + x as usize)
    }
    /// Blends `colour` over the pixel at `x`, `y` by `coverage`, from 0 to 1.
    fn blend(&mut self, x: i64, y: i64, colour: Rgb, coverage: f32) {
        let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
            return;
        };
        let coverage = coverage.clamp(0.0, 1.0);
        if let Some(pixel) = self.at(x, y).and_then(|at| self.pixels.get_mut(at)) {
            for (channel, target) in pixel.iter_mut().zip(colour) {
                let mixed =
                    f32::from(*channel) + (f32::from(target) - f32::from(*channel)) * coverage;
                *channel = mixed.round() as u8;
            }
        }
    }
    /// Paints the rectangle of `width` × `height` pixels at `x`, `y`.
    fn fill(&mut self, x: u32, y: u32, width: u32, height: u32, colour: Rgb) {
        for py in y..y.saturating_add(height) {
            for px in x..x.saturating_add(width) {
                if let Some(pixel) = self.at(px, py).and_then(|at| self.pixels.get_mut(at)) {
                    *pixel = colour;
                }
            }
        }
    }
    /// Draws a one-pixel outline along the inner edges of the rectangle.
    fn outline(&mut self, x: u32, y: u32, width: u32, height: u32, colour: Rgb) {
        if width == 0 || height == 0 {
            return;
        }
        self.fill(x, y, width, 1, colour);
        self.fill(x, y + height - 1, width, 1, colour);
        self.fill(x, y, 1, height, colour);
        self.fill(x + width - 1, y, 1, height, colour);
    }
    /// The picture with `below` added under it; a part narrower than the other is padded on the
    /// right with `background`.
    pub(crate) fn above(self, below: &Picture, background: [u8; 3]) -> Picture {
        let width = self.width.max(below.width);
        let mut joined = Picture::new(width, self.height + below.height, background);
        let stride = width as usize;
        for (part, top) in [(&self, 0), (below, self.height)] {
            let part_width = part.width as usize;
            if part_width == 0 {
                continue;
            }
            for (y, row) in part.pixels.chunks_exact(part_width).enumerate() {
                let from = (top as usize + y) * stride;
                if let Some(target) = joined.pixels.get_mut(from..from + part_width) {
                    target.copy_from_slice(row);
                }
            }
        }
        joined
    }
    /// The picture as RGBA bytes, row by row.
    pub(crate) fn rgba(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|[r, g, b]| [*r, *g, *b, 255])
            .collect()
    }
}

/// The colour a cell colour stands for.
fn rgb(colour: Color, default: Rgb) -> Rgb {
    match colour {
        Color::Default => default,
        Color::Rgb(r, g, b) => [r, g, b],
        Color::Indexed(n) => indexed(n),
    }
}

/// The 256-colour palette: the owner's basic colours, the xterm 6×6×6 cube and the grey ramp.
fn indexed(n: u8) -> Rgb {
    match n {
        0..=15 => BASIC[usize::from(n)],
        16..=231 => {
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            let i = n - 16;
            [level(i / 36), level(i / 6 % 6), level(i % 6)]
        }
        _ => {
            let grey = 8 + (n - 232) * 10;
            [grey; 3]
        }
    }
}

/// The colours a cell is drawn in: foreground and background, after dim and reverse.
fn colours(cell: &Cell, background: Color, (default_bg, default_fg): (Rgb, Rgb)) -> (Rgb, Rgb) {
    let bg = rgb(background, default_bg);
    let mut fg = rgb(cell.fg, default_fg);
    if cell.attrs.dim {
        fg = std::array::from_fn(|i| ((u16::from(fg[i]) + u16::from(bg[i])) / 2) as u8);
    }
    if cell.attrs.reverse {
        (bg, fg)
    } else {
        (fg, bg)
    }
}

/// How glyphs sit in a cell: the font size and the baseline, from the Regular font's metrics,
/// so that a glyph's advance is the cell's width and its line height fits the cell.
struct Layout {
    scale: PxScale,
    baseline: f32,
}

impl Layout {
    fn of(font: &FontArc) -> Layout {
        let height = font.height_unscaled().max(1.0);
        let advance = font.h_advance_unscaled(font.glyph_id('M')).max(1.0);
        let by_width = CELL_WIDTH as f32 * height / advance;
        let size = by_width.min(CELL_HEIGHT as f32);
        let scaled = font.as_scaled(PxScale::from(size));
        Layout {
            scale: PxScale::from(size),
            baseline: (CELL_HEIGHT as f32 - size) / 2.0 + scaled.ascent(),
        }
    }
}

/// A cell as it is drawn: where it is and its colours, after dim, reverse and a block cursor.
struct Placed {
    cell: Cell,
    x: u32,
    y: u32,
    fg: Rgb,
    bg: Rgb,
    /// The cursor's shape, when the cursor is on this cell.
    cursor: Option<CursorShape>,
    /// How many cells the character covers: 2 for a wide character, 0 for its second cell.
    span: u32,
}

/// Every cell of `snapshot`, row by row, as it is drawn.
fn place(snapshot: &impl Grid, defaults: (Rgb, Rgb)) -> Vec<Placed> {
    let (columns, rows) = snapshot.size();
    let cursor = Some(snapshot.cursor()).filter(|c| c.visible);
    let mut placed = Vec::with_capacity(usize::from(columns) * usize::from(rows));
    for row in 0..rows {
        // The second cell of a wide character reads back with default colours; it takes those
        // of the character it continues.
        let mut background = Color::Default;
        for col in 0..columns {
            let Some(cell) = snapshot.cell(col, row) else {
                continue;
            };
            if !cell.wide_continuation {
                background = cell.bg;
            }
            let (mut fg, mut bg) = colours(&cell, background, defaults);
            let here = cursor
                .filter(|c| (c.col, c.row) == (col, row))
                .map(|c| c.shape);
            if here == Some(CursorShape::Block) {
                (fg, bg) = (bg, fg);
            }
            let span = if cell.wide_continuation {
                0
            } else if snapshot
                .cell(col + 1, row)
                .is_some_and(|next| next.wide_continuation)
            {
                2
            } else {
                1
            };
            placed.push(Placed {
                cell,
                x: u32::from(col) * CELL_WIDTH,
                y: u32::from(row) * CELL_HEIGHT,
                fg,
                bg,
                cursor: here,
                span,
            });
        }
    }
    placed
}

/// Draws `snapshot` in `fonts` for `profile`, which gives the default colours, with the cells
/// in `outlined` (column, row) outlined.
pub fn draw(snapshot: &Snapshot, fonts: &Fonts, profile: &str, outlined: &[(u16, u16)]) -> Picture {
    draw_grid(snapshot, fonts, profile, outlined)
}

/// Draws `screen` as [`draw`] draws its snapshot, for screens of any number of styles, which a
/// snapshot cannot hold.
pub(crate) fn draw_screen(screen: &Screen, fonts: &Fonts, profile: &str) -> Picture {
    draw_grid(screen, fonts, profile, &[])
}

fn draw_grid(
    snapshot: &impl Grid,
    fonts: &Fonts,
    profile: &str,
    outlined: &[(u16, u16)],
) -> Picture {
    let defaults = defaults(profile);
    let (columns, rows) = snapshot.size();
    let mut picture = Picture::new(
        u32::from(columns) * CELL_WIDTH,
        u32::from(rows) * CELL_HEIGHT,
        defaults.0,
    );
    let layout = Layout::of(&fonts.regular);
    let placed = place(snapshot, defaults);
    // Every background first, so that a character covering two cells is not painted over.
    for p in &placed {
        picture.fill(p.x, p.y, CELL_WIDTH, CELL_HEIGHT, p.bg);
    }
    for p in &placed {
        if p.span > 0 {
            draw_glyph(
                &mut picture,
                fonts,
                &layout,
                &p.cell,
                (p.x, p.y, p.span),
                p.fg,
            );
        }
        if p.cell.attrs.underline {
            let line = (layout.baseline as u32 + 2).min(CELL_HEIGHT - 1);
            picture.fill(p.x, p.y + line, CELL_WIDTH, 1, p.fg);
        }
        if p.cell.attrs.strikethrough {
            picture.fill(p.x, p.y + CELL_HEIGHT / 2, CELL_WIDTH, 1, p.fg);
        }
        match p.cursor {
            Some(CursorShape::Bar) => picture.fill(p.x, p.y, CURSOR_THICKNESS, CELL_HEIGHT, p.fg),
            Some(CursorShape::Underline) => picture.fill(
                p.x,
                p.y + CELL_HEIGHT - CURSOR_THICKNESS,
                CELL_WIDTH,
                CURSOR_THICKNESS,
                p.fg,
            ),
            _ => {}
        }
    }
    for (col, row) in outlined {
        picture.outline(
            u32::from(*col) * CELL_WIDTH,
            u32::from(*row) * CELL_HEIGHT,
            CELL_WIDTH,
            CELL_HEIGHT,
            OUTLINE,
        );
    }
    picture
}

/// Draws a cell's character over `span` cells from `x`, `y`: its glyph, or an outlined box
/// filling the cells when the fonts lack it.
fn draw_glyph(
    picture: &mut Picture,
    fonts: &Fonts,
    layout: &Layout,
    cell: &Cell,
    (x, y, span): (u32, u32, u32),
    fg: Rgb,
) {
    if cell.ch == ' ' {
        return;
    }
    let font = if cell.attrs.bold {
        &fonts.bold
    } else {
        &fonts.regular
    };
    let id = font.glyph_id(cell.ch);
    if id == GlyphId(0) {
        picture.outline(x, y, span * CELL_WIDTH, CELL_HEIGHT, fg);
        return;
    }
    let glyph =
        id.with_scale_and_position(layout.scale, point(x as f32, y as f32 + layout.baseline));
    if let Some(outlined) = font.outline_glyph(glyph) {
        let bounds = outlined.px_bounds();
        let (left, top) = (bounds.min.x as i64, bounds.min.y as i64);
        outlined.draw(|gx, gy, coverage| {
            picture.blend(left + i64::from(gx), top + i64::from(gy), fg, coverage);
        });
    }
}

/// The cells (column, row) whose character, colours or attributes differ between `old` and
/// `new`, row by row; when the sizes differ, every cell only one of them has.
pub fn changed_cells(old: &Snapshot, new: &Snapshot) -> Vec<(u16, u16)> {
    let (old_columns, old_rows) = old.size();
    let (new_columns, new_rows) = new.size();
    let (columns, rows) = (old_columns.max(new_columns), old_rows.max(new_rows));
    (0..rows)
        .flat_map(|row| (0..columns).map(move |col| (col, row)))
        .filter(|(col, row)| old.cell(*col, *row) != new.cell(*col, *row))
        .collect()
}
