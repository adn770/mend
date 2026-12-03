//! The sampled band shape of the gutter with colour on (S066, D069): bands along an S curve, and
//! for each cell the character and the two owners that best match the shape inside it.

use std::ops::Range;
use std::sync::LazyLock;

use super::Change;
use crate::config::BandStyle;

/// Samples per cell across (D069).
const SAMPLES_X: usize = 8;
/// Samples per cell down (D069).
const SAMPLES_Y: usize = 12;

/// The samples of one cell, bit `j * SAMPLES_X + i` for the sample in column `i` and row `j`, row
/// 0 on top.
type Mask = u128;

/// Every sample of a cell.
const FULL: Mask = (1 << (SAMPLES_X * SAMPLES_Y)) - 1;

/// What covers a sample of the gutter: the gutter's background, or the band of a change.
pub type BandOwner = Option<usize>;

/// One gutter cell of the sampled shape (D069).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapedCell {
    /// The character to draw: a space where the cell is drawn in one colour only.
    pub symbol: char,
    /// The owner whose colour the character's filled part is drawn in; for a space, the same as
    /// `back`.
    pub front: BandOwner,
    /// The owner whose colour the rest of the cell is drawn in. `None` is the gutter's
    /// background and `Some(k)` the band of change `k` of the list.
    pub back: BandOwner,
}

/// The gutter's cells for the visible changes, `height` rows of `width` cells indexed
/// `[row][column]`, with the panes' vertical offsets applied (D013, D035, D069).
///
/// Each band's top and bottom edges run from its left end to its right end along the S curve
/// `a + (b − a)·(3t² − 2t³)`, `t` going from 0 at the centre of the first column to 1 at the
/// centre of the last (0 throughout at a width of 1). An end on a side without lines is a third of
/// a row thick in `smooth` and half a row in `blocks`, just below the row above the gap. Later
/// changes are drawn over earlier ones.
pub fn band_shape(
    changes: &[Change],
    left_offset: usize,
    right_offset: usize,
    height: usize,
    width: usize,
    style: BandStyle,
) -> Vec<Vec<ShapedCell>> {
    let thin = match style {
        BandStyle::Smooth => 1.0 / 3.0,
        BandStyle::Blocks => 0.5,
    };
    // Only bands that reach into the view are sampled; their indices stay those of `changes`.
    let bands: Vec<(usize, Edges)> = changes
        .iter()
        .enumerate()
        .map(|(k, change)| (k, Edges::of(change, left_offset, right_offset, thin)))
        .filter(|(_, edges)| edges.reaches(height))
        .collect();
    let set = character_set(style);
    (0..height)
        .map(|row| {
            (0..width)
                .map(|column| best_cell(&owners(&bands, row, column, width), set))
                .collect()
        })
        .collect()
}

/// A band's edges at its two ends, in rows of the view.
#[derive(Clone, Copy)]
struct Edges {
    left_top: f64,
    left_bottom: f64,
    right_top: f64,
    right_bottom: f64,
}

impl Edges {
    fn of(change: &Change, left_offset: usize, right_offset: usize, thin: f64) -> Self {
        let (left_top, left_bottom) = end(&change.left, left_offset, thin);
        let (right_top, right_bottom) = end(&change.right, right_offset, thin);
        Edges {
            left_top,
            left_bottom,
            right_top,
            right_bottom,
        }
    }

    /// Whether any part of the band lies in a view `height` rows high: the S curve stays between
    /// its two ends.
    fn reaches(&self, height: usize) -> bool {
        let top = self.left_top.min(self.right_top);
        let bottom = self.left_bottom.max(self.right_bottom);
        top < height as f64 && bottom > 0.0
    }

    /// Whether the band covers the point `y` rows down at the S curve's value `s`.
    fn covers(&self, y: f64, s: f64) -> bool {
        let top = self.left_top + (self.right_top - self.left_top) * s;
        let bottom = self.left_bottom + (self.right_bottom - self.left_bottom) * s;
        top <= y && y < bottom
    }
}

/// The rows `[top, bottom)` of one end of a band relative to the view: the side's lines, or for a
/// side without lines `thin` rows just below the row above the gap (D013, D069).
fn end(lines: &Range<usize>, offset: usize, thin: f64) -> (f64, f64) {
    let top = lines.start as f64 - offset as f64;
    if lines.is_empty() {
        (top, top + thin)
    } else {
        (top, lines.end as f64 - offset as f64)
    }
}

/// The S curve of D069.
fn smooth_step(t: f64) -> f64 {
    3.0 * t * t - 2.0 * t * t * t
}

/// The owners of a cell's samples, in the order of the mask's bits.
type Samples = [BandOwner; SAMPLES_X * SAMPLES_Y];

/// Who covers each sample of the cell at `row` and `column`, in the order of the mask's bits.
fn owners(bands: &[(usize, Edges)], row: usize, column: usize, width: usize) -> Samples {
    let mut samples: Samples = [None; SAMPLES_X * SAMPLES_Y];
    let (lines, _) = samples.as_chunks_mut::<SAMPLES_X>();
    for (j, line) in lines.iter_mut().enumerate() {
        let y = row as f64 + (j as f64 + 0.5) / SAMPLES_Y as f64;
        for (i, sample) in line.iter_mut().enumerate() {
            let x = column as f64 + (i as f64 + 0.5) / SAMPLES_X as f64;
            let t = if width > 1 {
                ((x - 0.5) / (width - 1) as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let s = smooth_step(t);
            // Later changes are drawn over earlier ones: the last band covering the sample owns it.
            *sample = bands
                .iter()
                .rev()
                .find(|(_, edges)| edges.covers(y, s))
                .map(|(k, _)| *k);
        }
    }
    samples
}

/// The character and owners that best match a cell's samples (D069): the two owners covering
/// the most samples are tried as foreground and background in both orders, though only a band is
/// ever the foreground, and the character whose filled part differs from the foreground's samples
/// at the fewest points wins, ties going to the earlier character of the set, then to the leading
/// owner as the foreground.
fn best_cell(samples: &[BandOwner], set: &[(char, Mask)]) -> ShapedCell {
    // Distinct owners with their counts, in the order they are first met.
    let mut counts: Vec<(BandOwner, u32)> = Vec::new();
    for owner in samples {
        match counts.iter_mut().find(|(o, _)| o == owner) {
            Some((_, count)) => *count += 1,
            None => counts.push((*owner, 1)),
        }
    }
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let solid = |owner: BandOwner| ShapedCell {
        symbol: ' ',
        front: owner,
        back: owner,
    };
    let (first, second) = match counts.as_slice() {
        [] => return solid(None),
        [(only, _)] => return solid(*only),
        [(a, _), (b, _), ..] => (*a, *b),
    };
    let mask_of = |owner: BandOwner| -> Mask {
        samples
            .iter()
            .enumerate()
            .filter(|(_, o)| **o == owner)
            .fold(0, |mask, (n, _)| mask | 1 << n)
    };
    // The foreground is always a band (D069): the gutter's background may be the terminal's
    // default, which as a foreground would be the default text colour.
    let orders: Vec<(BandOwner, BandOwner, Mask)> = [(first, second), (second, first)]
        .into_iter()
        .filter(|(front, _)| front.is_some())
        .map(|(front, back)| (front, back, mask_of(front)))
        .collect();
    // (error, index in the set, order): the least wins, so ties go to the earlier character.
    let best = set
        .iter()
        .enumerate()
        .flat_map(|(index, (_, mask))| {
            orders
                .iter()
                .enumerate()
                .map(move |(order, (_, _, target))| ((mask ^ target).count_ones(), index, order))
        })
        .min();
    let Some((_, index, order)) = best else {
        return solid(first);
    };
    let (front, back, _) = orders[order];
    match set.get(index) {
        // A whole cell is a space over its owner's colour, so cells never show seams (D069).
        Some((_, FULL)) => solid(front),
        Some((_, 0)) | None => solid(back),
        Some((symbol, _)) => ShapedCell {
            symbol: *symbol,
            front,
            back,
        },
    }
}

/// The characters of a style with their masks, in the order of D069.
fn character_set(style: BandStyle) -> &'static [(char, Mask)] {
    static SMOOTH: LazyLock<Vec<(char, Mask)>> = LazyLock::new(smooth_set);
    static BLOCKS: LazyLock<Vec<(char, Mask)>> = LazyLock::new(|| {
        vec![
            (' ', 0),
            ('\u{2588}', FULL),
            ('\u{2580}', grid(1, 2, &[(0, 0)])),
            ('\u{2584}', grid(1, 2, &[(0, 1)])),
        ]
    });
    match style {
        BandStyle::Smooth => &SMOOTH,
        BandStyle::Blocks => &BLOCKS,
    }
}

/// Blank, full, `▌`, `▐`, the sextants U+1FB00 to U+1FB3B and the smooth diagonal wedges U+1FB3C
/// to U+1FB67, in that order.
fn smooth_set() -> Vec<(char, Mask)> {
    let mut set = vec![
        (' ', 0),
        ('\u{2588}', FULL),
        ('\u{258C}', grid(2, 1, &[(0, 0)])),
        ('\u{2590}', grid(2, 1, &[(1, 0)])),
    ];
    // The sextants follow the binary number of their filled cells (1 2 / 3 4 / 5 6, cell 1 the
    // lowest bit), skipping the patterns that already have characters: empty, the left half (21),
    // the right half (42) and full.
    let patterns = (1..63u32).filter(|pattern| *pattern != 21 && *pattern != 42);
    for (code, pattern) in (0x1FB00..=0x1FB3Bu32).zip(patterns) {
        let cells: Vec<(usize, usize)> = (0..6)
            .filter(|cell| pattern >> cell & 1 == 1)
            .map(|cell| (cell % 2, cell / 2))
            .collect();
        if let Some(symbol) = char::from_u32(code) {
            set.push((symbol, grid(2, 3, &cells)));
        }
    }
    for (code, (corner, from, to)) in (0x1FB3Cu32..).zip(WEDGES) {
        if let Some(symbol) = char::from_u32(code) {
            set.push((symbol, half_plane(from, to, corner)));
        }
    }
    set
}

/// The mask of the cells `(column, row)` of a `columns` × `rows` grid over the cell.
fn grid(columns: usize, rows: usize, cells: &[(usize, usize)]) -> Mask {
    let mut mask = 0;
    for j in 0..SAMPLES_Y {
        for i in 0..SAMPLES_X {
            // The grid cell holding the sample's centre.
            let cell = (
                (2 * i + 1) * columns / (2 * SAMPLES_X),
                (2 * j + 1) * rows / (2 * SAMPLES_Y),
            );
            if cells.contains(&cell) {
                mask |= 1 << (j * SAMPLES_X + i);
            }
        }
    }
    mask
}

/// A point of a wedge's name: across in halves of the cell (left 0, centre 1, right 2) and down
/// in thirds (upper 0, upper middle 1, lower middle 2, lower 3).
type Point = (u8, u8);

const UPPER_LEFT: Point = (0, 0);
const UPPER_RIGHT: Point = (2, 0);
const LOWER_LEFT: Point = (0, 3);
const LOWER_RIGHT: Point = (2, 3);
const UPPER_CENTRE: Point = (1, 0);
const LOWER_CENTRE: Point = (1, 3);
const UPPER_MIDDLE_LEFT: Point = (0, 1);
const LOWER_MIDDLE_LEFT: Point = (0, 2);
const UPPER_MIDDLE_RIGHT: Point = (2, 1);
const LOWER_MIDDLE_RIGHT: Point = (2, 2);

/// The smooth diagonal wedges U+1FB3C to U+1FB67 as their Unicode names give them: the corner of
/// the filled part, and the diagonal from one point to the other.
const WEDGES: [(Point, Point, Point); 44] = [
    (LOWER_LEFT, LOWER_MIDDLE_LEFT, LOWER_CENTRE),
    (LOWER_LEFT, LOWER_MIDDLE_LEFT, LOWER_RIGHT),
    (LOWER_LEFT, UPPER_MIDDLE_LEFT, LOWER_CENTRE),
    (LOWER_LEFT, UPPER_MIDDLE_LEFT, LOWER_RIGHT),
    (LOWER_LEFT, UPPER_LEFT, LOWER_CENTRE),
    (LOWER_RIGHT, UPPER_MIDDLE_LEFT, UPPER_CENTRE),
    (LOWER_RIGHT, UPPER_MIDDLE_LEFT, UPPER_RIGHT),
    (LOWER_RIGHT, LOWER_MIDDLE_LEFT, UPPER_CENTRE),
    (LOWER_RIGHT, LOWER_MIDDLE_LEFT, UPPER_RIGHT),
    (LOWER_RIGHT, LOWER_LEFT, UPPER_CENTRE),
    (LOWER_RIGHT, LOWER_MIDDLE_LEFT, UPPER_MIDDLE_RIGHT),
    (LOWER_RIGHT, LOWER_CENTRE, LOWER_MIDDLE_RIGHT),
    (LOWER_RIGHT, LOWER_LEFT, LOWER_MIDDLE_RIGHT),
    (LOWER_RIGHT, LOWER_CENTRE, UPPER_MIDDLE_RIGHT),
    (LOWER_RIGHT, LOWER_LEFT, UPPER_MIDDLE_RIGHT),
    (LOWER_RIGHT, LOWER_CENTRE, UPPER_RIGHT),
    (LOWER_LEFT, UPPER_CENTRE, UPPER_MIDDLE_RIGHT),
    (LOWER_LEFT, UPPER_LEFT, UPPER_MIDDLE_RIGHT),
    (LOWER_LEFT, UPPER_CENTRE, LOWER_MIDDLE_RIGHT),
    (LOWER_LEFT, UPPER_LEFT, LOWER_MIDDLE_RIGHT),
    (LOWER_LEFT, UPPER_CENTRE, LOWER_RIGHT),
    (LOWER_LEFT, UPPER_MIDDLE_LEFT, LOWER_MIDDLE_RIGHT),
    (UPPER_RIGHT, LOWER_MIDDLE_LEFT, LOWER_CENTRE),
    (UPPER_RIGHT, LOWER_MIDDLE_LEFT, LOWER_RIGHT),
    (UPPER_RIGHT, UPPER_MIDDLE_LEFT, LOWER_CENTRE),
    (UPPER_RIGHT, UPPER_MIDDLE_LEFT, LOWER_RIGHT),
    (UPPER_RIGHT, UPPER_LEFT, LOWER_CENTRE),
    (UPPER_LEFT, UPPER_MIDDLE_LEFT, UPPER_CENTRE),
    (UPPER_LEFT, UPPER_MIDDLE_LEFT, UPPER_RIGHT),
    (UPPER_LEFT, LOWER_MIDDLE_LEFT, UPPER_CENTRE),
    (UPPER_LEFT, LOWER_MIDDLE_LEFT, UPPER_RIGHT),
    (UPPER_LEFT, LOWER_LEFT, UPPER_CENTRE),
    (UPPER_LEFT, LOWER_MIDDLE_LEFT, UPPER_MIDDLE_RIGHT),
    (UPPER_LEFT, LOWER_CENTRE, LOWER_MIDDLE_RIGHT),
    (UPPER_LEFT, LOWER_LEFT, LOWER_MIDDLE_RIGHT),
    (UPPER_LEFT, LOWER_CENTRE, UPPER_MIDDLE_RIGHT),
    (UPPER_LEFT, LOWER_LEFT, UPPER_MIDDLE_RIGHT),
    (UPPER_LEFT, LOWER_CENTRE, UPPER_RIGHT),
    (UPPER_RIGHT, UPPER_CENTRE, UPPER_MIDDLE_RIGHT),
    (UPPER_RIGHT, UPPER_LEFT, UPPER_MIDDLE_RIGHT),
    (UPPER_RIGHT, UPPER_CENTRE, LOWER_MIDDLE_RIGHT),
    (UPPER_RIGHT, UPPER_LEFT, LOWER_MIDDLE_RIGHT),
    (UPPER_RIGHT, UPPER_CENTRE, LOWER_RIGHT),
    (UPPER_RIGHT, UPPER_MIDDLE_LEFT, LOWER_MIDDLE_RIGHT),
];

/// The samples strictly on the side of the line `from`–`to` that holds `corner`.
///
/// The test runs in floating point at the sample centres, as the sampling of
/// `debug/gutter_styles.py` that the owner compared does, so that samples lying on the line fall
/// on the same side as there.
fn half_plane(from: Point, to: Point, corner: Point) -> Mask {
    let at = |(x, y): Point| (f64::from(x) / 2.0, f64::from(y) / 3.0);
    let (from, to, corner) = (at(from), at(to), at(corner));
    let side = |(x, y): (f64, f64)| (to.0 - from.0) * (y - from.1) - (to.1 - from.1) * (x - from.0);
    let wanted = side(corner);
    let mut mask = 0;
    for j in 0..SAMPLES_Y {
        for i in 0..SAMPLES_X {
            let sample = (
                (i as f64 + 0.5) / SAMPLES_X as f64,
                (j as f64 + 0.5) / SAMPLES_Y as f64,
            );
            if side(sample) * wanted > 0.0 {
                mask |= 1 << (j * SAMPLES_X + i);
            }
        }
    }
    mask
}
