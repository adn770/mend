//! S066 tests: the band styles `smooth` and `blocks` (D013, D035, D053, D063, D069).
//!
//! The expected cells come from an independent model of D069 written here: the shape of the
//! bands is an S curve, each cell is sampled at 8 x 12 points, and the character and colours that
//! fit the samples best are chosen from the style's set. The masks of the sextants follow from
//! their code points (the pattern of their name, in the order of the Unicode standard); those of
//! the smooth diagonal wedges U+1FB3C to U+1FB67 were computed from their Unicode names with the
//! sampling of `debug/gutter_styles.py` and are listed in `WEDGES`.
//!
//! Where the story leaves a tie open (two owners with equally many samples, or two characters
//! with equal error under different foregrounds), the model compares only cells on which both
//! readings of the rule agree, and the tests say so.

use mend_core::compare::{CellFill, Change as DiffChange, ChangeKind, band_geometry};
use mend_core::config::BandStyle;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;

use super::Gutter;
use crate::ui::colors::{Background, Change, Depth, Styles};

/// The gutter's background, which the area is painted with before the bands are drawn.
const GUTTER_BG: Color = Color::Rgb(38, 38, 38);

const SX: usize = 8;
const SY: usize = 12;
type Mask = u128;
const FULL: Mask = (1 << (SX * SY)) - 1;

/// The smooth diagonal wedges U+1FB3C to U+1FB67 as masks over the 8 x 12 samples of a cell,
/// bit `j * 8 + i` for the sample in column `i` and row `j`, row 0 on top.
const WEDGES: [(char, Mask); 44] = [
    ('\u{1FB3C}', 0x0F0301010000000000000000),
    ('\u{1FB3D}', 0x7F1F07010000000000000000),
    ('\u{1FB3E}', 0x0F0707030301010000000000),
    ('\u{1FB3F}', 0x7F3F1F0F0703010100000000),
    ('\u{1FB40}', 0x0F0707070303030101010000),
    ('\u{1FB41}', 0xFFFFFFFFFFFFFFFFFFFEF8F0),
    ('\u{1FB42}', 0xFFFFFFFFFFFFFFFFFEF8E080),
    ('\u{1FB43}', 0xFFFFFFFFFFFEFEFCFCF8F8F0),
    ('\u{1FB44}', 0xFFFFFFFFFFFCF8F0F0E08000),
    ('\u{1FB45}', 0xFFFEFEFEFCFCFCF8F8F8F0F0),
    ('\u{1FB46}', 0xFFFFFFFFFEF8E08000000000),
    ('\u{1FB47}', 0xF0C080800000000000000000),
    ('\u{1FB48}', 0xFEF8E0800000000000000000),
    ('\u{1FB49}', 0xF0E0E0C0C080800000000000),
    ('\u{1FB4A}', 0xFFFCF8F8F0C0808000000000),
    ('\u{1FB4B}', 0xF0E0E0E0C0C0C08080800000),
    ('\u{1FB4C}', 0xFFFFFFFFFFFFFFFFFF7F1F0F),
    ('\u{1FB4D}', 0xFFFFFFFFFFFFFFFF7F1F0701),
    ('\u{1FB4E}', 0xFFFFFFFFFF7F7F3F3F1F1F0F),
    ('\u{1FB4F}', 0xFFFFFFFF7F3F1F0F0F070100),
    ('\u{1FB50}', 0xFF7F7F7F3F3F3F1F1F1F0F0F),
    ('\u{1FB51}', 0xFFFFFFFF7F1F070100000000),
    ('\u{1FB52}', 0xF0F8FCFEFFFFFFFFFFFFFFFF),
    ('\u{1FB53}', 0x80E0F8FEFFFFFFFFFFFFFFFF),
    ('\u{1FB54}', 0xF0F8F8FCFCFEFEFFFFFFFFFF),
    ('\u{1FB55}', 0x8080E0E0F0FCFCFEFFFFFFFF),
    ('\u{1FB56}', 0xF0F0F8F8F8FCFCFCFEFEFEFF),
    ('\u{1FB57}', 0x000000000000000000010307),
    ('\u{1FB58}', 0x000000000000000001071F7F),
    ('\u{1FB59}', 0x00000000000101030307070F),
    ('\u{1FB5A}', 0x00000000000103070F1F3F7F),
    ('\u{1FB5B}', 0x00000101010303030707070F),
    ('\u{1FB5C}', 0x0000000001071F7FFFFFFFFF),
    ('\u{1FB5D}', 0x0F1F3F7FFFFFFFFFFFFFFFFF),
    ('\u{1FB5E}', 0x01071F7FFFFFFFFFFFFFFFFF),
    ('\u{1FB5F}', 0x0F1F1F3F3F7F7FFFFFFFFFFF),
    ('\u{1FB60}', 0x000103070F1F3F7FFFFFFFFF),
    ('\u{1FB61}', 0x0F0F1F1F1F3F3F3F7F7F7FFF),
    ('\u{1FB62}', 0x00000000000000000080C0E0),
    ('\u{1FB63}', 0x000000000000000080E0F8FE),
    ('\u{1FB64}', 0x00000000008080C0C0E0E0F0),
    ('\u{1FB65}', 0x000000000080C0E0F0F8FCFE),
    ('\u{1FB66}', 0x0000808080C0C0C0E0E0E0F0),
    ('\u{1FB67}', 0x0000000080E0F8FEFFFFFFFF),
];

fn change(
    left: std::ops::Range<usize>,
    right: std::ops::Range<usize>,
    kind: ChangeKind,
) -> DiffChange {
    DiffChange { left, right, kind }
}

fn styles(depth: Depth) -> Styles {
    Styles::new(depth, Background::Dark, true)
}

fn band_colour(depth: Depth, kind: ChangeKind) -> Color {
    styles(depth)
        .band(Change::from(kind))
        .expect("a band colour with colour on")
}

/// Draws the gutter into a buffer pre-filled with `x` over the gutter background, so cells the
/// gutter leaves untouched show.
fn draw(
    changes: &[DiffChange],
    offsets: (usize, usize),
    depth: Depth,
    style: BandStyle,
    width: u16,
    height: u16,
) -> Buffer {
    let styles = styles(depth);
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::filled(area, Cell::new("x"));
    buf.set_style(area, ratatui::style::Style::new().bg(GUTTER_BG));
    render_into(changes, offsets, &styles, style, area, &mut buf);
    buf
}

fn render_into(
    changes: &[DiffChange],
    offsets: (usize, usize),
    styles: &Styles,
    style: BandStyle,
    area: Rect,
    buf: &mut Buffer,
) {
    Gutter {
        changes,
        left_offset: offsets.0,
        right_offset: offsets.1,
        styles,
        style,
    }
    .render(area, buf);
}

const STYLES: [BandStyle; 2] = [BandStyle::Smooth, BandStyle::Blocks];

// ------------------------------------------------------------------------------ the model

/// The characters of a style, in the order of D069 (AC5), with their masks.
fn character_set(style: BandStyle) -> Vec<(char, Mask)> {
    let rows = |lo: usize, hi: usize| -> Mask {
        (lo..hi).fold(0, |m, j| (0..SX).fold(m, |m, i| m | 1 << (j * SX + i)))
    };
    let columns = |lo: usize, hi: usize| -> Mask {
        (0..SY).fold(0, |m, j| (lo..hi).fold(m, |m, i| m | 1 << (j * SX + i)))
    };
    match style {
        BandStyle::Blocks => vec![
            (' ', 0),
            ('\u{2588}', FULL),
            ('\u{2580}', rows(0, SY / 2)),
            ('\u{2584}', rows(SY / 2, SY)),
        ],
        BandStyle::Smooth => {
            let mut set = vec![
                (' ', 0),
                ('\u{2588}', FULL),
                ('\u{258C}', columns(0, SX / 2)),
                ('\u{2590}', columns(SX / 2, SX)),
            ];
            for code in 0x1FB00..=0x1FB3Bu32 {
                // The sextants are numbered by the pattern of their cells (1 2 / 3 4 / 5 6) read
                // as a binary number, skipping the left half (21), the right half (42) and the
                // empty and full patterns.
                let mut pattern = code - 0x1FB00 + 1;
                if pattern >= 21 {
                    pattern += 1;
                }
                if pattern >= 42 {
                    pattern += 1;
                }
                let mut mask = 0;
                for cell in 0..6usize {
                    if pattern >> cell & 1 == 1 {
                        let (column, row) = (cell % 2, cell / 2);
                        for j in row * 4..row * 4 + 4 {
                            for i in column * 4..column * 4 + 4 {
                                mask |= 1 << (j * SX + i);
                            }
                        }
                    }
                }
                set.push((char::from_u32(code).unwrap(), mask));
            }
            set.extend(WEDGES);
            set
        }
    }
}

/// The thickness of a band's end on an empty side, in rows (D069 AC7).
fn thin(style: BandStyle) -> f64 {
    match style {
        BandStyle::Smooth => 1.0 / 3.0,
        BandStyle::Blocks => 0.5,
    }
}

/// A band's edges at its two ends in rows of the view: `(left top, left bottom, right top,
/// right bottom)`. An end on a side without lines lies on the boundary below the row above the
/// gap, at the first row's top for a gap at the start of the file.
fn edges(change: &DiffChange, offsets: (usize, usize), thin: f64) -> (f64, f64, f64, f64) {
    let side = |lines: &std::ops::Range<usize>, offset: usize| {
        let top = lines.start as f64 - offset as f64;
        if lines.is_empty() {
            (top, top + thin)
        } else {
            (top, lines.end as f64 - offset as f64)
        }
    };
    let (left_top, left_bottom) = side(&change.left, offsets.0);
    let (right_top, right_bottom) = side(&change.right, offsets.1);
    (left_top, left_bottom, right_top, right_bottom)
}

/// The S curve of D069 AC3.
fn smooth_step(t: f64) -> f64 {
    3.0 * t * t - 2.0 * t * t * t
}

/// Who owns each sample of every cell: `owners[row][column][sample]`, `None` for the gutter's
/// background, `Some(k)` for the band of change `k`, later changes over earlier ones.
fn owners(
    changes: &[DiffChange],
    offsets: (usize, usize),
    style: BandStyle,
    width: usize,
    height: usize,
) -> Vec<Vec<Vec<Option<usize>>>> {
    let edges: Vec<_> = changes
        .iter()
        .map(|c| edges(c, offsets, thin(style)))
        .collect();
    (0..height)
        .map(|row| {
            (0..width)
                .map(|column| {
                    let mut cell = Vec::with_capacity(SX * SY);
                    for j in 0..SY {
                        let y = row as f64 + (j as f64 + 0.5) / SY as f64;
                        for i in 0..SX {
                            let x = column as f64 + (i as f64 + 0.5) / SX as f64;
                            let t = if width > 1 {
                                ((x - 0.5) / (width - 1) as f64).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let s = smooth_step(t);
                            let mut owner = None;
                            for (k, (lt, lb, rt, rb)) in edges.iter().enumerate() {
                                let top = lt + (rt - lt) * s;
                                let bottom = lb + (rb - lb) * s;
                                if top <= y && y < bottom {
                                    owner = Some(k);
                                }
                            }
                            cell.push(owner);
                        }
                    }
                    cell
                })
                .collect()
        })
        .collect()
}

/// What a cell shows: the symbol, and the colours it is drawn with. A whole or blank character is
/// a space over its owner's colour, so its foreground is not compared (`None`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Drawn {
    symbol: char,
    fg: Option<Color>,
    bg: Color,
}

/// The cell of D069 for the samples of `cell`, or `None` where the story's rule leaves the
/// result open: more than two owners with the second and third equally common, or the two
/// readings of a tie (the foreground order first, or the character order first) disagreeing.
fn model_cell(
    cell: &[Option<usize>],
    colours: &dyn Fn(Option<usize>) -> Color,
    set: &[(char, Mask)],
) -> Option<Drawn> {
    let (first, second) = model_readings(cell, colours, set)?;
    (first == second).then_some(first)
}

/// The cell under the two readings of the story's tie rule: the foreground order first, then
/// the earlier character; or the earlier character first, then the foreground order. Only a band
/// is ever the foreground (D069). `None` where the owners themselves are ambiguous.
fn model_readings(
    cell: &[Option<usize>],
    colours: &dyn Fn(Option<usize>) -> Color,
    set: &[(char, Mask)],
) -> Option<(Drawn, Drawn)> {
    // Distinct owners in the order their first sample is met.
    let mut seen: Vec<(Option<usize>, usize)> = Vec::new();
    for owner in cell {
        match seen.iter_mut().find(|(o, _)| o == owner) {
            Some((_, count)) => *count += 1,
            None => seen.push((*owner, 1)),
        }
    }
    seen.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    if seen.len() == 1 {
        let only = Drawn {
            symbol: ' ',
            fg: None,
            bg: colours(seen[0].0),
        };
        return Some((only.clone(), only));
    }
    if seen.len() > 2 && seen[1].1 == seen[2].1 {
        return None;
    }
    let (a, b) = (seen[0].0, seen[1].0);
    let target = |owner: Option<usize>| -> Mask {
        cell.iter()
            .enumerate()
            .filter(|(_, o)| **o == owner)
            .fold(0, |m, (n, _)| m | 1 << n)
    };
    // (error, order, index in the set, foreground owner, background owner)
    let mut candidates = Vec::new();
    // The foreground is always a band (D069).
    let orders = [(a, b), (b, a)]
        .into_iter()
        .filter(|(front, _)| front.is_some());
    for (order, (front, back)) in orders.enumerate() {
        for (index, (_, mask)) in set.iter().enumerate() {
            candidates.push((
                (mask ^ target(front)).count_ones(),
                order,
                index,
                front,
                back,
            ));
        }
    }
    let least = candidates.iter().map(|c| c.0).min()?;
    let best: Vec<_> = candidates.iter().filter(|c| c.0 == least).collect();
    // Reading one: the first order, then the earlier character. Reading two: the earlier
    // character, then the first order.
    let one = best.iter().min_by_key(|c| (c.1, c.2))?;
    let two = best.iter().min_by_key(|c| (c.2, c.1))?;
    let render = |c: &(u32, usize, usize, Option<usize>, Option<usize>)| {
        let (character, _) = set[c.2];
        if character == ' ' {
            Drawn {
                symbol: ' ',
                fg: None,
                bg: colours(c.4),
            }
        } else if character == '\u{2588}' {
            Drawn {
                symbol: ' ',
                fg: None,
                bg: colours(c.3),
            }
        } else {
            Drawn {
                symbol: character,
                fg: Some(colours(c.3)),
                bg: colours(c.4),
            }
        }
    };
    Some((render(one), render(two)))
}

/// What the buffer shows at a cell.
fn shown(buf: &Buffer, x: u16, y: u16) -> Drawn {
    let cell = &buf[(x, y)];
    let symbol = cell.symbol().chars().next().unwrap_or('?');
    Drawn {
        symbol,
        fg: (symbol != ' ').then_some(cell.fg),
        bg: cell.bg,
    }
}

/// Compares a drawn gutter with the model over every cell where the model is sure; returns how
/// many cells were compared and how many of them were mixed (neither whole nor blank).
fn check_against_model(
    changes: &[DiffChange],
    offsets: (usize, usize),
    style: BandStyle,
    width: u16,
    height: u16,
    what: &str,
) -> (usize, usize) {
    let buf = draw(changes, offsets, Depth::Truecolor, style, width, height);
    let colours = |owner: Option<usize>| match owner {
        None => GUTTER_BG,
        Some(k) => band_colour(Depth::Truecolor, changes[k].kind),
    };
    let set = character_set(style);
    let owners = owners(
        changes,
        offsets,
        style,
        usize::from(width),
        usize::from(height),
    );
    let (mut compared, mut mixed) = (0, 0);
    for (row, cells) in owners.iter().enumerate() {
        for (column, cell) in cells.iter().enumerate() {
            let Some(want) = model_cell(cell, &colours, &set) else {
                continue;
            };
            let got = shown(&buf, column as u16, row as u16);
            assert_eq!(
                got, want,
                "{what}: {style:?} width {width}, cell ({column}, {row})"
            );
            compared += 1;
            mixed += usize::from(want.symbol != ' ');
        }
    }
    (compared, mixed)
}

// ------------------------------------------------------------------------------ scenarios

/// Line 3-5 replaced by 3-7 (0-based `2..5` and `2..7`), the scenario of the story.
fn replace() -> Vec<DiffChange> {
    vec![change(2..5, 2..7, ChangeKind::Changed)]
}

/// A mix of every kind of end, slant and overlap.
fn busy() -> Vec<DiffChange> {
    vec![
        change(1..3, 1..4, ChangeKind::Changed),
        change(5..5, 5..7, ChangeKind::Added),
        change(9..11, 9..9, ChangeKind::Removed),
        change(13..14, 12..15, ChangeKind::Changed),
        change(15..15, 15..16, ChangeKind::Added),
        change(18..21, 17..18, ChangeKind::Removed),
    ]
}

/// Two bands that meet in the cells of the middle columns (an added and a removed change).
fn meeting() -> Vec<DiffChange> {
    vec![
        change(0..2, 0..1, ChangeKind::Added),
        change(2..4, 1..3, ChangeKind::Removed),
    ]
}

/// Bands that overlap: a long change and, over it, a later one inside its span.
fn overlapping() -> Vec<DiffChange> {
    vec![
        change(1..9, 2..8, ChangeKind::Changed),
        change(3..5, 5..6, ChangeKind::Added),
        change(5..6, 3..5, ChangeKind::Removed),
    ]
}

/// A named scene: its changes, the panes' offsets and the gutter's height.
type Scene = (&'static str, Vec<DiffChange>, (usize, usize), u16);

fn scenarios() -> Vec<Scene> {
    vec![
        ("replace", replace(), (0, 0), 10),
        ("busy", busy(), (0, 0), 24),
        ("busy scrolled", busy(), (3, 1), 16),
        ("meeting", meeting(), (0, 0), 6),
        ("overlapping", overlapping(), (0, 0), 12),
        (
            "insert at the top",
            vec![change(0..0, 0..2, ChangeKind::Added)],
            (0, 0),
            5,
        ),
        (
            "deleted file",
            vec![change(0..4, 0..0, ChangeKind::Removed)],
            (0, 0),
            7,
        ),
        (
            "view crossed",
            vec![change(0..30, 0..40, ChangeKind::Changed)],
            (4, 6),
            10,
        ),
    ]
}

fn assert_whole_picture_matches(style: BandStyle, widths: &[u16]) {
    let (mut compared, mut mixed) = (0, 0);
    for (name, changes, offsets, height) in scenarios() {
        for &width in widths {
            let (c, m) = check_against_model(&changes, offsets, style, width, height, name);
            compared += c;
            mixed += m;
        }
    }
    let columns = widths.len();
    assert!(
        compared > 50 * columns,
        "{style:?}: only {compared} cells compared"
    );
    assert!(
        mixed > 4 * columns,
        "{style:?}: only {mixed} mixed cells compared"
    );
}

// AC3: the S curve

#[test]
fn ac3_the_shape_follows_the_s_curve_in_both_styles() {
    for style in STYLES {
        assert_whole_picture_matches(style, &[3, 4, 5, 6, 7, 9]);
    }
}

#[test]
fn ac3_the_first_column_matches_the_left_rows_and_the_last_the_right_rows() {
    for style in STYLES {
        let buf = draw(&replace(), (0, 0), Depth::Truecolor, style, 5, 9);
        let band = band_colour(Depth::Truecolor, ChangeKind::Changed);
        let solid = |x: u16, y: u16| buf[(x, y)].symbol() == " " && buf[(x, y)].bg == band;
        let left: Vec<u16> = (0..9).filter(|&y| solid(0, y)).collect();
        let right: Vec<u16> = (0..9).filter(|&y| solid(4, y)).collect();
        assert_eq!(left, [2, 3, 4], "{style:?} left column");
        assert_eq!(
            right,
            [2, 3, 4, 5, 6],
            "{style:?} right column, rows 3-7 whole"
        );
        // The right end reaches row 7 of the file and stops there.
        let shows_band = |x: u16, y: u16| {
            buf[(x, y)].bg == band || (buf[(x, y)].symbol() != " " && buf[(x, y)].fg == band)
        };
        assert!(shows_band(4, 6), "{style:?}: the right end reaches row 7");
        assert!(!shows_band(4, 7), "{style:?}: and stops there");
        assert!(!shows_band(0, 5), "{style:?}: the left end stops at row 5");
    }
}

#[test]
fn ac3_the_bottom_edge_in_the_middle_column_lies_halfway() {
    // The bottom edge runs from row 5 to row 7: halfway, at 6, in the middle column's centre.
    let band = band_colour(Depth::Truecolor, ChangeKind::Changed);
    let shows = |buf: &Buffer, x: u16, y: u16| touches(buf, x, y, band);
    for style in STYLES {
        let buf = draw(&replace(), (0, 0), Depth::Truecolor, style, 5, 9);
        let solid = |y: u16| buf[(2, y)].symbol() == " " && buf[(2, y)].bg == band;
        assert!(solid(2) && solid(3) && solid(4), "{style:?}: rows above");
        assert!(shows(&buf, 2, 5), "{style:?}: the row above the edge");
        assert!(!shows(&buf, 2, 7), "{style:?}: nothing below");
        // The edge slants: the cell left of the middle holds less of row 5 than the right.
        assert_ne!(shown(&buf, 1, 5), shown(&buf, 3, 5), "{style:?}");
        assert!(shows(&buf, 1, 5) && shows(&buf, 3, 5), "{style:?}");
    }
    // Blocks: the centre of the edge lies on the boundary, so row 6 holds none of the band there.
    let blocks = draw(
        &replace(),
        (0, 0),
        Depth::Truecolor,
        BandStyle::Blocks,
        5,
        9,
    );
    assert!(!shows(&blocks, 2, 6));
}

#[test]
fn ac3_at_a_gutter_width_of_one_t_is_zero_and_the_band_is_the_left_end() {
    for style in STYLES {
        let buf = draw(&replace(), (0, 0), Depth::Truecolor, style, 1, 9);
        let band = band_colour(Depth::Truecolor, ChangeKind::Changed);
        for y in 0..9u16 {
            let want = if (2..5).contains(&y) { band } else { GUTTER_BG };
            let cell = &buf[(0, y)];
            assert_eq!(cell.symbol(), " ", "{style:?} row {y}");
            assert_eq!(cell.bg, want, "{style:?} row {y}");
        }
    }
}

#[test]
fn ac3_at_a_width_of_two_t_runs_from_the_first_centre_to_the_second() {
    for style in STYLES {
        assert_whole_picture_matches(style, &[2]);
    }
}

#[test]
fn ac3_later_changes_are_drawn_over_earlier_ones() {
    for style in STYLES {
        let changes = overlapping();
        let buf = draw(&changes, (0, 0), Depth::Truecolor, style, 5, 12);
        // Row 4 of the first column lies inside the changed band (rows 2-9 on the left) and the
        // later added band (left rows 4-5, so row index 4): the later band is shown.
        let added = band_colour(Depth::Truecolor, ChangeKind::Added);
        let cell = &buf[(0, 4)];
        assert_eq!(cell.symbol(), " ", "{style:?}");
        assert_eq!(cell.bg, added, "{style:?}: the later change wins the cell");
        check_against_model(&changes, (0, 0), style, 5, 12, "overlapping");
    }
}

// AC4: choosing the character and the colours

#[test]
fn ac4_each_cell_draws_the_best_fitting_character() {
    for style in STYLES {
        assert_whole_picture_matches(style, &[3, 5, 9]);
    }
}

#[test]
fn ac4_a_cell_with_one_owner_draws_that_owner() {
    for style in STYLES {
        let changes = replace();
        let buf = draw(&changes, (0, 0), Depth::Truecolor, style, 5, 9);
        let band = band_colour(Depth::Truecolor, ChangeKind::Changed);
        for (x, y, owner) in [
            (0, 3, band),
            (3, 3, band),
            (2, 0, GUTTER_BG),
            (4, 8, GUTTER_BG),
        ] {
            let cell = &buf[(x, y)];
            assert_eq!(cell.symbol(), " ", "{style:?} ({x}, {y})");
            assert_eq!(cell.bg, owner, "{style:?} ({x}, {y})");
        }
    }
}

#[test]
fn ac4_a_cell_with_two_owners_draws_both_colours() {
    for style in STYLES {
        let buf = draw(&replace(), (0, 0), Depth::Truecolor, style, 5, 9);
        let band = band_colour(Depth::Truecolor, ChangeKind::Changed);
        // The cell where the bottom edge crosses: band and gutter share it.
        let cell = &buf[(1, 5)];
        let colours = [cell.fg, cell.bg];
        assert_ne!(cell.symbol(), " ", "{style:?}: a partly filled cell");
        assert!(
            colours.contains(&band) && colours.contains(&GUTTER_BG),
            "{style:?}: {cell:?}"
        );
    }
}

#[test]
fn ac4_the_gutter_background_is_never_the_foreground() {
    // The foreground is always a band (D069): the gutter's background may be the terminal's
    // default, which as a foreground is the default text colour.
    for (name, changes, offsets, height) in scenarios() {
        for style in STYLES {
            let buf = draw(&changes, offsets, Depth::Truecolor, style, 5, height);
            for (n, cell) in buf.content().iter().enumerate() {
                assert!(
                    cell.symbol() == " " || cell.fg != GUTTER_BG,
                    "{name}: {style:?} cell {n}: {cell:?}"
                );
            }
        }
    }
}

#[test]
fn ac4_over_the_terminals_default_background_every_character_is_in_a_band_colour() {
    for (name, changes, offsets, height) in scenarios() {
        for style in STYLES {
            let styles = styles(Depth::Truecolor);
            let area = Rect::new(0, 0, 5, height);
            let mut buf = Buffer::filled(area, Cell::new("x"));
            render_into(&changes, offsets, &styles, style, area, &mut buf);
            for (n, cell) in buf.content().iter().enumerate() {
                assert!(
                    cell.symbol() == " " || cell.fg != Color::Reset,
                    "{name}: {style:?} cell {n}: {cell:?}"
                );
            }
        }
    }
}

/// The story's scenario drawn at width 5, written out cell by cell so that a misreading of D069
/// shared by the model and the code shows: `B` is the band's colour, `g` the gutter's, a space
/// stands for a cell in one colour (its background), any other character is drawn with the first
/// colour over the second.
fn literal_picture(style: BandStyle) -> [[(char, char, char); 5]; 9] {
    let (blank, band) = ((' ', 'g', 'g'), (' ', 'B', 'B'));
    let empty = [blank; 5];
    let whole = [band; 5];
    match style {
        // The bottom edge runs from row 5 down to row 7 along the S curve: across column 1 it
        // falls from 0.09 to 0.63 of row 5, across column 2 from 0.63 of row 5 to 0.37 of row 6,
        // across column 3 from 0.37 to 0.91 of row 6.
        BandStyle::Smooth => [
            empty,
            empty,
            whole,
            whole,
            whole,
            [
                blank,
                ('\u{1FB65}', 'B', 'g'),
                ('\u{1FB52}', 'B', 'g'),
                band,
                band,
            ],
            [
                blank,
                blank,
                ('\u{1FB62}', 'B', 'g'),
                ('\u{1FB55}', 'B', 'g'),
                band,
            ],
            empty,
            empty,
        ],
        BandStyle::Blocks => [
            empty,
            empty,
            whole,
            whole,
            whole,
            [blank, ('\u{2580}', 'B', 'g'), band, band, band],
            [blank, blank, blank, ('\u{2580}', 'B', 'g'), band],
            empty,
            empty,
        ],
    }
}

#[test]
fn ac4_the_story_scenario_draws_these_cells_in_both_styles() {
    let band = band_colour(Depth::Truecolor, ChangeKind::Changed);
    let colour = |name: char| if name == 'B' { band } else { GUTTER_BG };
    for style in STYLES {
        let buf = draw(&replace(), (0, 0), Depth::Truecolor, style, 5, 9);
        for (y, cells) in literal_picture(style).iter().enumerate() {
            for (x, &(symbol, fg, bg)) in cells.iter().enumerate() {
                let want = Drawn {
                    symbol,
                    fg: (symbol != ' ').then(|| colour(fg)),
                    bg: colour(bg),
                };
                assert_eq!(
                    shown(&buf, x as u16, y as u16),
                    want,
                    "{style:?} ({x}, {y})"
                );
            }
        }
    }
}

// AC5: the character sets

fn smooth_allowed(symbol: &str) -> bool {
    let mut chars = symbol.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => {
            matches!(c, ' ' | '\u{258C}' | '\u{2590}' | '\u{1FB00}'..='\u{1FB67}')
        }
        _ => false,
    }
}

fn blocks_allowed(symbol: &str) -> bool {
    matches!(symbol, " " | "\u{2580}" | "\u{2584}")
}

#[test]
fn ac5_smooth_draws_only_blank_halves_sextants_and_wedges() {
    let mut beyond_halves = std::collections::BTreeSet::new();
    for (name, changes, offsets, height) in scenarios() {
        for width in [3, 5, 9] {
            let buf = draw(
                &changes,
                offsets,
                Depth::Truecolor,
                BandStyle::Smooth,
                width,
                height,
            );
            for cell in buf.content() {
                assert!(
                    smooth_allowed(cell.symbol()),
                    "{name} width {width}: {:?}",
                    cell.symbol()
                );
                beyond_halves.insert(cell.symbol().to_string());
            }
        }
    }
    assert!(
        beyond_halves
            .iter()
            .any(|s| ('\u{1FB00}'..='\u{1FB3B}').contains(&s.chars().next().unwrap())),
        "sextants are drawn: {beyond_halves:?}"
    );
    assert!(
        beyond_halves
            .iter()
            .any(|s| ('\u{1FB3C}'..='\u{1FB67}').contains(&s.chars().next().unwrap())),
        "wedges are drawn: {beyond_halves:?}"
    );
}

#[test]
fn ac5_blocks_draws_only_blank_upper_and_lower_half_blocks() {
    let mut seen = std::collections::BTreeSet::new();
    for (name, changes, offsets, height) in scenarios() {
        for width in [3, 5, 9] {
            let buf = draw(
                &changes,
                offsets,
                Depth::Truecolor,
                BandStyle::Blocks,
                width,
                height,
            );
            for cell in buf.content() {
                assert!(
                    blocks_allowed(cell.symbol()),
                    "{name} width {width}: {:?}",
                    cell.symbol()
                );
                seen.insert(cell.symbol().to_string());
            }
        }
    }
    assert!(
        seen.contains("\u{2580}") && seen.contains("\u{2584}"),
        "{seen:?}"
    );
}

#[test]
fn ac5_ties_go_to_the_earlier_character_of_the_set() {
    // Literal cells whose best characters tie, worked out from the S curve and the masks; the
    // earlier character of the set is drawn. `busy()` change 4 adds a line after left line 15.
    let added = band_colour(Depth::Truecolor, ChangeKind::Added);
    let cases = [
        // In the middle column the band runs from left row 15 (a third of a row) to right row
        // 15 (a whole row): its top two thirds, slanting. 🬎 (U+1FB0E) over the band and 🬭
        // (U+1FB2D) over the gutter each miss 6 samples; the sextant U+1FB0E comes first.
        (
            busy(),
            (0, 0),
            BandStyle::Smooth,
            24,
            (2, 15),
            Drawn {
                symbol: '\u{1FB0E}',
                fg: Some(added),
                bg: GUTTER_BG,
            },
        ),
        // A deleted file's band narrows from 4 rows to half a row: in the middle column of row
        // 2 it holds 30 samples in its upper left. Blank, full, `▀` and `▄` all miss 30 samples
        // in one order or the other: blank comes first, so the cell is the gutter's background.
        (
            vec![change(0..4, 0..0, ChangeKind::Removed)],
            (0, 0),
            BandStyle::Blocks,
            7,
            (2, 2),
            Drawn {
                symbol: ' ',
                fg: None,
                bg: GUTTER_BG,
            },
        ),
    ];
    for (changes, offsets, style, height, (x, y), want) in cases {
        let buf = draw(&changes, offsets, Depth::Truecolor, style, 5, height);
        assert_eq!(shown(&buf, x, y), want, "{style:?} ({x}, {y})");
    }
}

#[test]
fn ac5_the_scenes_hold_ties_between_characters() {
    // The model compares only cells where both readings of a tie agree, so this guards that it
    // did compare ties: some cell in the scenes has two characters of equal error.
    let mut ties = 0;
    for style in STYLES {
        let set = character_set(style);
        for (_, changes, offsets, height) in scenarios() {
            for cells in owners(&changes, offsets, style, 5, usize::from(height)) {
                for cell in cells {
                    let mut counts: Vec<(Option<usize>, usize)> = Vec::new();
                    for owner in &cell {
                        match counts.iter_mut().find(|(o, _)| o == owner) {
                            Some((_, n)) => *n += 1,
                            None => counts.push((*owner, 1)),
                        }
                    }
                    counts.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
                    let front = counts[0].0;
                    let target = cell
                        .iter()
                        .enumerate()
                        .filter(|(_, o)| **o == front)
                        .fold(0, |m: Mask, (n, _)| m | 1 << n);
                    let errors: Vec<u32> =
                        set.iter().map(|(_, m)| (m ^ target).count_ones()).collect();
                    let least = *errors.iter().min().unwrap();
                    ties += usize::from(errors.iter().filter(|&&e| e == least).count() > 1);
                }
            }
        }
    }
    assert!(ties > 0, "the scenes hold no tie between characters");
}

// AC6: whole cells are spaces, never `█`

#[test]
fn ac6_no_cell_is_drawn_as_a_full_block_in_either_style() {
    for style in STYLES {
        for (name, changes, offsets, height) in scenarios() {
            for width in [3, 5, 9] {
                let buf = draw(&changes, offsets, Depth::Truecolor, style, width, height);
                for cell in buf.content() {
                    assert_ne!(cell.symbol(), "\u{2588}", "{style:?} {name} width {width}");
                }
            }
        }
    }
}

#[test]
fn ac6_a_whole_cell_is_a_space_over_its_owners_colour() {
    for style in STYLES {
        let buf = draw(&replace(), (0, 0), Depth::Truecolor, style, 5, 9);
        let band = band_colour(Depth::Truecolor, ChangeKind::Changed);
        for (x, y) in [
            (0, 2),
            (0, 3),
            (0, 4),
            (1, 3),
            (2, 3),
            (3, 3),
            (4, 3),
            (4, 5),
        ] {
            assert_eq!(buf[(x, y)].symbol(), " ", "{style:?} ({x}, {y})");
            assert_eq!(buf[(x, y)].bg, band, "{style:?} ({x}, {y})");
        }
        for (x, y) in [(0, 0), (4, 8), (0, 7)] {
            assert_eq!(buf[(x, y)].symbol(), " ", "{style:?} ({x}, {y})");
            assert_eq!(buf[(x, y)].bg, GUTTER_BG, "{style:?} ({x}, {y})");
        }
    }
}

#[test]
fn ac6_where_two_bands_meet_one_colour_is_the_foreground_and_the_other_the_background() {
    let added = band_colour(Depth::Truecolor, ChangeKind::Added);
    let removed = band_colour(Depth::Truecolor, ChangeKind::Removed);
    assert_ne!(added, removed);
    for style in STYLES {
        let buf = draw(&meeting(), (0, 0), Depth::Truecolor, style, 5, 6);
        // In the middle column the added band ends at row 1.5 and the removed one starts there.
        let cell = &buf[(2, 1)];
        assert_ne!(cell.symbol(), " ", "{style:?}: a cell of two colours");
        let mut colours = [cell.fg, cell.bg];
        colours.sort_by_key(|c| format!("{c:?}"));
        let mut want = [added, removed];
        want.sort_by_key(|c| format!("{c:?}"));
        assert_eq!(colours, want, "{style:?}: both bands' colours: {cell:?}");
    }
}

#[test]
fn ac6_an_added_and_a_changed_change_meeting_in_one_cell_show_both_colours() {
    let added = band_colour(Depth::Truecolor, ChangeKind::Added);
    let changed = band_colour(Depth::Truecolor, ChangeKind::Changed);
    let changes = vec![
        change(0..2, 0..1, ChangeKind::Added),
        change(2..4, 1..3, ChangeKind::Changed),
    ];
    for style in STYLES {
        let buf = draw(&changes, (0, 0), Depth::Truecolor, style, 5, 6);
        let cell = &buf[(2, 1)];
        let colours = [cell.fg, cell.bg];
        assert!(
            colours.contains(&added) && colours.contains(&changed),
            "{style:?}: {cell:?}"
        );
    }
}

// AC7: the end of a band on an empty side

fn touches(buf: &Buffer, x: u16, y: u16, colour: Color) -> bool {
    let cell = &buf[(x, y)];
    cell.bg == colour || (cell.symbol() != " " && cell.fg == colour)
}

/// The top third of a cell in `colour` over the gutter: the sextant U+1FB02 with the band as
/// foreground (D069: the gutter's background is never the foreground).
fn is_top_third(drawn: &Drawn, colour: Color) -> bool {
    *drawn
        == Drawn {
            symbol: '\u{1FB02}',
            fg: Some(colour),
            bg: GUTTER_BG,
        }
}

fn rows_touching(buf: &Buffer, x: u16, colour: Color) -> Vec<u16> {
    (0..buf.area.height)
        .filter(|&y| touches(buf, x, y, colour))
        .collect()
}

#[test]
fn ac7_blocks_end_is_half_a_row_below_the_row_above_the_gap() {
    let added = band_colour(Depth::Truecolor, ChangeKind::Added);
    // Two lines added after left line 10: the end lies in the upper half of row index 10.
    let changes = [change(10..10, 10..12, ChangeKind::Added)];
    let buf = draw(&changes, (0, 0), Depth::Truecolor, BandStyle::Blocks, 5, 14);
    assert_eq!(rows_touching(&buf, 0, added), [10]);
    assert_eq!(
        shown(&buf, 0, 10),
        Drawn {
            symbol: '\u{2580}',
            fg: Some(added),
            bg: GUTTER_BG
        },
        "the upper half of the row"
    );
    assert_eq!(rows_touching(&buf, 4, added), [10, 11], "the right end");
}

#[test]
fn ac7_smooth_end_is_a_third_of_a_row_thick_in_the_row_below_the_boundary() {
    let added = band_colour(Depth::Truecolor, ChangeKind::Added);
    let changes = [change(10..10, 10..12, ChangeKind::Added)];
    let buf = draw(&changes, (0, 0), Depth::Truecolor, BandStyle::Smooth, 5, 14);
    assert_eq!(rows_touching(&buf, 0, added), [10]);
    // The top third of the row: the sextant of the upper row of two cells (U+1FB02, SEXTANT-12),
    // with at most the one sample of the S curve's slope beyond it.
    assert!(
        is_top_third(&shown(&buf, 0, 10), added),
        "{:?}",
        shown(&buf, 0, 10)
    );
    assert_eq!(rows_touching(&buf, 4, added), [10, 11], "the right end");
}

#[test]
fn ac7_a_gap_at_the_very_start_of_the_file_is_at_the_top_of_the_first_row() {
    let added = band_colour(Depth::Truecolor, ChangeKind::Added);
    let changes = [change(0..0, 0..2, ChangeKind::Added)];
    for style in STYLES {
        let buf = draw(&changes, (0, 0), Depth::Truecolor, style, 5, 4);
        assert_eq!(rows_touching(&buf, 0, added), [0], "{style:?}");
    }
    let blocks = draw(&changes, (0, 0), Depth::Truecolor, BandStyle::Blocks, 5, 4);
    assert_eq!(shown(&blocks, 0, 0).symbol, '\u{2580}');
    let smooth = draw(&changes, (0, 0), Depth::Truecolor, BandStyle::Smooth, 5, 4);
    assert!(
        is_top_third(&shown(&smooth, 0, 0), added),
        "{:?}",
        shown(&smooth, 0, 0)
    );
}

#[test]
fn ac7_the_right_end_of_a_removed_change_is_as_thick() {
    let removed = band_colour(Depth::Truecolor, ChangeKind::Removed);
    // Lines 4 and 5 removed: the row above the gap is index 2, the end lies in row index 3.
    let changes = [change(3..5, 3..3, ChangeKind::Removed)];
    for style in STYLES {
        let buf = draw(&changes, (0, 0), Depth::Truecolor, style, 5, 8);
        assert_eq!(rows_touching(&buf, 4, removed), [3], "{style:?}");
        assert_eq!(rows_touching(&buf, 0, removed), [3, 4], "{style:?}");
    }
    let blocks = draw(&changes, (0, 0), Depth::Truecolor, BandStyle::Blocks, 5, 8);
    assert_eq!(shown(&blocks, 4, 3).symbol, '\u{2580}');
    let smooth = draw(&changes, (0, 0), Depth::Truecolor, BandStyle::Smooth, 5, 8);
    assert!(
        is_top_third(&shown(&smooth, 4, 3), removed),
        "{:?}",
        shown(&smooth, 4, 3)
    );
}

#[test]
fn ac7_the_end_follows_the_panes_offset() {
    let added = band_colour(Depth::Truecolor, ChangeKind::Added);
    // The gap after left line 10, with the left pane scrolled by 4 lines: row index 6.
    let changes = [change(10..10, 10..12, ChangeKind::Added)];
    for style in STYLES {
        let buf = draw(&changes, (4, 4), Depth::Truecolor, style, 5, 10);
        assert_eq!(rows_touching(&buf, 0, added), [6], "{style:?}");
    }
}

#[test]
fn ac7_the_ends_are_part_of_the_model_in_both_styles() {
    for style in STYLES {
        let (compared, _) = check_against_model(
            &[
                change(10..10, 10..12, ChangeKind::Added),
                change(0..0, 0..2, ChangeKind::Removed),
            ],
            (0, 0),
            style,
            5,
            14,
            "ends",
        );
        assert!(compared > 50);
    }
}

// AC8: colour off draws as S040 AC8 and AC9 describe, in both styles

fn shade(kind: Option<ChangeKind>) -> &'static str {
    match kind {
        Some(ChangeKind::Changed) => "\u{2593}",
        Some(ChangeKind::Added) => "\u{2592}",
        Some(ChangeKind::Removed) => "\u{2591}",
        None => " ",
    }
}

fn straight(
    changes: &[DiffChange],
    offsets: (usize, usize),
    width: u16,
    height: u16,
) -> Vec<String> {
    let geometry = band_geometry(
        changes,
        offsets.0,
        offsets.1,
        usize::from(height),
        usize::from(width),
    );
    geometry
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| match cell.fill() {
                    CellFill::Empty => " ",
                    CellFill::Upper => "\u{2580}",
                    CellFill::Lower => "\u{2584}",
                    CellFill::Full => shade(cell.lower),
                })
                .collect()
        })
        .collect()
}

#[test]
fn ac8_with_colour_off_both_styles_draw_straight_edges_in_half_rows() {
    for style in STYLES {
        for (name, changes, offsets, height) in scenarios() {
            for width in [3, 5, 9] {
                let buf = draw(&changes, offsets, Depth::None, style, width, height);
                let got: Vec<String> = (0..height)
                    .map(|y| {
                        (0..width)
                            .map(|x| buf[(x, y)].symbol().to_string())
                            .collect()
                    })
                    .collect();
                assert_eq!(
                    got,
                    straight(&changes, offsets, width, height),
                    "{style:?} {name} width {width}"
                );
            }
        }
    }
}

#[test]
fn ac8_with_colour_off_the_style_makes_no_difference() {
    for (name, changes, offsets, height) in scenarios() {
        for width in [3, 5, 9] {
            let smooth = draw(
                &changes,
                offsets,
                Depth::None,
                BandStyle::Smooth,
                width,
                height,
            );
            let blocks = draw(
                &changes,
                offsets,
                Depth::None,
                BandStyle::Blocks,
                width,
                height,
            );
            assert_eq!(smooth, blocks, "{name} width {width}");
        }
    }
}

#[test]
fn ac8_with_colour_off_whole_cells_are_shades_by_kind_and_edges_half_blocks() {
    for style in STYLES {
        for (kind, changes) in [
            (ChangeKind::Changed, replace()),
            (
                ChangeKind::Added,
                vec![change(10..10, 10..12, ChangeKind::Added)],
            ),
            (
                ChangeKind::Removed,
                vec![change(3..5, 3..3, ChangeKind::Removed)],
            ),
        ] {
            let buf = draw(&changes, (0, 0), Depth::None, style, 5, 14);
            let symbols: std::collections::BTreeSet<&str> =
                buf.content().iter().map(|cell| cell.symbol()).collect();
            let want: std::collections::BTreeSet<&str> =
                [" ", "\u{2580}", "\u{2584}", shade(Some(kind))]
                    .into_iter()
                    .collect();
            assert!(symbols.is_subset(&want), "{style:?} {kind:?}: {symbols:?}");
            assert!(symbols.contains(shade(Some(kind))), "{style:?} {kind:?}");
            assert!(buf.content().iter().all(|cell| cell.fg == Color::Reset));
        }
    }
}

#[test]
fn ac8_colour_off_with_the_smooth_style_equals_todays_colourless_gutter() {
    // Today's colourless gutter, as S040 AC9 and S029 describe it (half rows, straight edges).
    let buf = draw(&replace(), (0, 0), Depth::None, BandStyle::Smooth, 5, 8);
    let rows: Vec<String> = (0..8)
        .map(|y| (0..5).map(|x| buf[(x, y)].symbol().to_string()).collect())
        .collect();
    assert_eq!(
        rows,
        [
            "     ",
            "     ",
            "\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}",
            "\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}",
            "\u{2593}\u{2593}\u{2593}\u{2593}\u{2593}",
            " \u{2580}\u{2593}\u{2593}\u{2593}",
            "   \u{2580}\u{2593}",
            "     ",
        ]
    );
}

// AC9: widths 3, 5 and 9 and a resize

#[test]
fn ac9_bands_are_drawn_in_both_styles_at_widths_3_5_and_9() {
    for style in STYLES {
        for width in [3, 5, 9] {
            let (compared, mixed) = check_against_model(&busy(), (0, 0), style, width, 24, "busy");
            assert!(compared > 20 && mixed > 3, "{style:?} {width}");
            let buf = draw(&busy(), (0, 0), Depth::Truecolor, style, width, 24);
            let changed = band_colour(Depth::Truecolor, ChangeKind::Changed);
            assert!(
                (0..width).all(|x| rows_touching(&buf, x, changed).contains(&1)),
                "{style:?} {width}: the first change reaches row 2 across the gutter"
            );
        }
    }
}

#[test]
fn ac9_bands_follow_a_resize() {
    // Each frame after a resize draws into the area of the new width.
    let band = band_colour(Depth::Truecolor, ChangeKind::Changed);
    for style in STYLES {
        for width in [9u16, 3, 5, 4, 7] {
            check_against_model(&busy(), (0, 0), style, width, 24, "resized");
            let buf = draw(&busy(), (0, 0), Depth::Truecolor, style, width, 24);
            assert_eq!(buf.area.width, width);
            assert_eq!(
                &solid_rows_of(&buf, 0, band)[..2],
                [1, 2],
                "{style:?} {width}: the first change on the left edge"
            );
            assert!(
                solid_rows_of(&buf, width - 1, band).starts_with(&[1, 2, 3]),
                "{style:?} {width}: and its three rows on the right edge"
            );
        }
    }
}

fn solid_rows_of(buf: &Buffer, x: u16, colour: Color) -> Vec<u16> {
    (0..buf.area.height)
        .filter(|&y| buf[(x, y)].symbol() == " " && buf[(x, y)].bg == colour)
        .collect()
}

#[test]
fn ac9_the_gutter_only_draws_inside_its_area() {
    for style in STYLES {
        let styles = styles(Depth::Truecolor);
        let area = Rect::new(3, 2, 5, 12);
        let mut buf = Buffer::filled(Rect::new(0, 0, 14, 16), Cell::new("x"));
        render_into(&replace(), (0, 0), &styles, style, area, &mut buf);
        for y in 0..16u16 {
            for x in 0..14u16 {
                let inside = (3..8).contains(&x) && (2..14).contains(&y);
                assert_eq!(buf[(x, y)].symbol() == "x", !inside, "{style:?} ({x}, {y})");
            }
        }
    }
}

#[test]
fn ac9_the_background_of_the_area_is_kept_where_no_band_is() {
    for style in STYLES {
        let buf = draw(&replace(), (0, 0), Depth::Truecolor, style, 5, 9);
        for (x, y) in [(0, 0), (1, 8), (4, 8), (3, 0)] {
            assert_eq!(buf[(x, y)].bg, GUTTER_BG, "{style:?} ({x}, {y})");
        }
    }
}
