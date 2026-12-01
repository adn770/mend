//! S040 tests: the gutter bands (D013, D035, D041, D053, D063).
//!
//! The colour-off pictures use one character per cell: `#` a whole cell, `^` the upper half, `v`
//! the lower half, `.` blank, derived from the S029 rules (edges interpolated linearly across the
//! columns, in half rows rounded half down the screen) and checked against `band_geometry`. With
//! colour on, S066 replaced those rules by the S curve and the two band styles (D069); the
//! colour-on tests here check what holds in both styles (whole cells are spaces over the band's
//! colour, ends and edges reach the rows they join), and `band_style_tests` holds the rest.

use mend_core::compare::{CellFill, Change as DiffChange, ChangeKind, band_geometry};
use mend_core::config::{BandStyle, GutterWidth};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;

use super::{Gutter, gutter_width};
use crate::ui::colors::{Background, Change, Depth, Styles};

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

/// The gutter's background, which the area is painted with before the bands are drawn.
const GUTTER_BG: Color = Color::Rgb(38, 38, 38);

const BOTH: [BandStyle; 2] = [BandStyle::Smooth, BandStyle::Blocks];

/// Draws the gutter into a buffer pre-filled with `x` over the gutter background, so cells the
/// gutter leaves untouched show.
fn draw_styled(
    changes: &[DiffChange],
    offsets: (usize, usize),
    depth: Depth,
    style: BandStyle,
    width: u16,
    height: u16,
) -> Buffer {
    let styles = styles(depth);
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::filled(area, ratatui::buffer::Cell::new("x"));
    buf.set_style(area, ratatui::style::Style::new().bg(GUTTER_BG));
    Gutter {
        changes,
        left_offset: offsets.0,
        right_offset: offsets.1,
        styles: &styles,
        style,
    }
    .render(area, &mut buf);
    buf
}

/// Draws the gutter in the default `smooth` style.
fn draw(
    changes: &[DiffChange],
    offsets: (usize, usize),
    depth: Depth,
    width: u16,
    height: u16,
) -> Buffer {
    draw_styled(changes, offsets, depth, BandStyle::Smooth, width, height)
}

fn symbol(buf: &Buffer, x: u16, y: u16) -> String {
    buf[(x, y)].symbol().to_string()
}

/// The colour a kind's band is drawn in with colour on.
fn colour_of(kind: ChangeKind) -> Color {
    styles(Depth::Truecolor)
        .band(Change::from(kind))
        .expect("a band colour")
}

/// The rows of column `x` that are whole cells of `colour`: a space over that background.
fn solid_rows(buf: &Buffer, x: u16, colour: Color) -> Vec<u16> {
    (0..buf.area.height)
        .filter(|&y| buf[(x, y)].symbol() == " " && buf[(x, y)].bg == colour)
        .collect()
}

/// The rows of column `x` where `colour` shows at all, as background or as a foreground.
fn rows_showing(buf: &Buffer, x: u16, colour: Color) -> Vec<u16> {
    (0..buf.area.height)
        .filter(|&y| {
            let cell = &buf[(x, y)];
            cell.bg == colour || (cell.symbol() != " " && cell.fg == colour)
        })
        .collect()
}

/// Whether every cell of `buf` is blank over the gutter's background.
fn all_blank(buf: &Buffer) -> bool {
    buf.content()
        .iter()
        .all(|cell| cell.symbol() == " " && cell.bg == GUTTER_BG)
}

/// The picture of a colour-off buffer: `full` is the glyph of a whole cell.
fn picture(buf: &Buffer, full: char) -> Vec<String> {
    (buf.area.y..buf.area.y + buf.area.height)
        .map(|y| {
            (buf.area.x..buf.area.x + buf.area.width)
                .map(|x| match symbol(buf, x, y).as_str() {
                    " " => '.',
                    "\u{2580}" => '^',
                    "\u{2584}" => 'v',
                    s if s.chars().eq([full]) => '#',
                    _ => '?',
                })
                .collect()
        })
        .collect()
}

fn art(rows: &[&str]) -> Vec<String> {
    rows.iter().map(|row| row.to_string()).collect()
}

/// Scenario: a change replacing left lines 3-5 by right lines 3-7 (0-based `2..5` and `2..7`).
fn replace() -> Vec<DiffChange> {
    vec![change(2..5, 2..7, ChangeKind::Changed)]
}

/// Two lines added after left line 10: `10..10` against `10..12`.
fn insert_after_ten() -> Vec<DiffChange> {
    vec![change(10..10, 10..12, ChangeKind::Added)]
}

/// Two lines added at the very top of the file.
fn insert_at_top() -> Vec<DiffChange> {
    vec![change(0..0, 0..2, ChangeKind::Added)]
}

/// Lines 4 and 5 removed: `3..5` against `3..3`.
fn remove_middle() -> Vec<DiffChange> {
    vec![change(3..5, 3..3, ChangeKind::Removed)]
}

/// A deleted file of four lines (D041): the whole left side against an empty right side.
fn deleted_file() -> Vec<DiffChange> {
    vec![change(0..4, 0..0, ChangeKind::Removed)]
}

// AC1

#[test]
fn ac1_auto_is_three_columns_below_120_and_five_from_120() {
    assert_eq!(gutter_width(GutterWidth::Auto, 119), 3);
    assert_eq!(gutter_width(GutterWidth::Auto, 120), 5);
}

#[test]
fn ac1_auto_at_the_extremes() {
    assert_eq!(gutter_width(GutterWidth::Auto, 0), 3);
    assert_eq!(gutter_width(GutterWidth::Auto, 80), 3);
    assert_eq!(gutter_width(GutterWidth::Auto, 200), 5);
    assert_eq!(gutter_width(GutterWidth::Auto, u16::MAX), 5);
}

#[test]
fn ac1_a_number_fixes_the_width_at_any_terminal_size() {
    for columns in 3..=9u8 {
        for terminal in [60, 119, 120, 300] {
            assert_eq!(
                gutter_width(GutterWidth::Columns(columns), terminal),
                u16::from(columns),
                "columns {columns} on {terminal}"
            );
        }
    }
}

#[test]
fn ac1_the_width_follows_a_resize() {
    let widths: Vec<u16> = [130, 100, 120, 119]
        .iter()
        .map(|&terminal| gutter_width(GutterWidth::Auto, terminal))
        .collect();
    assert_eq!(widths, [5, 3, 5, 3]);
}

// AC2

#[test]
fn ac2_replacement_band_joins_left_rows_3_to_5_to_right_rows_3_to_7() {
    // Rows are 0-based: the left edge covers rows 2..5, the right edge rows 2..7.
    let band = colour_of(ChangeKind::Changed);
    for style in BOTH {
        let buf = draw_styled(&replace(), (0, 0), Depth::Truecolor, style, 5, 8);
        assert_eq!(solid_rows(&buf, 0, band), [2, 3, 4], "{style:?} left edge");
        assert_eq!(
            rows_showing(&buf, 0, band),
            [2, 3, 4],
            "{style:?} left edge"
        );
        assert_eq!(
            solid_rows(&buf, 4, band),
            [2, 3, 4, 5, 6],
            "{style:?} right edge"
        );
        assert_eq!(
            rows_showing(&buf, 4, band),
            [2, 3, 4, 5, 6],
            "{style:?} right edge"
        );
    }
}

#[test]
fn ac2_vertical_offsets_position_the_band_and_clip_it() {
    // Left offset 3, right offset 2, six rows: left rows 1..3, right rows 3..7 clipped at 6.
    let band = colour_of(ChangeKind::Changed);
    for style in BOTH {
        let buf = draw_styled(
            &[change(4..6, 5..9, ChangeKind::Changed)],
            (3, 2),
            Depth::Truecolor,
            style,
            5,
            6,
        );
        assert_eq!(solid_rows(&buf, 0, band), [1, 2], "{style:?} left edge");
        assert_eq!(solid_rows(&buf, 4, band), [3, 4, 5], "{style:?} right edge");
    }
}

#[test]
fn ac2_a_change_wholly_outside_the_view_draws_nothing() {
    let above = [change(1..3, 1..3, ChangeKind::Changed)];
    let below = [change(20..22, 20..22, ChangeKind::Changed)];
    for style in BOTH {
        assert!(all_blank(&draw_styled(
            &above,
            (5, 5),
            Depth::Truecolor,
            style,
            3,
            4
        )));
        assert!(all_blank(&draw_styled(
            &below,
            (0, 0),
            Depth::Truecolor,
            style,
            3,
            4
        )));
    }
}

#[test]
fn ac2_each_visible_change_gets_its_own_band() {
    let changes = [
        change(1..3, 1..3, ChangeKind::Changed),
        change(5..5, 5..7, ChangeKind::Added),
    ];
    let changed = colour_of(ChangeKind::Changed);
    let added = colour_of(ChangeKind::Added);
    for style in BOTH {
        let buf = draw_styled(&changes, (0, 0), Depth::Truecolor, style, 5, 8);
        assert_eq!(solid_rows(&buf, 0, changed), [1, 2], "{style:?}");
        assert_eq!(solid_rows(&buf, 4, changed), [1, 2], "{style:?}");
        assert_eq!(rows_showing(&buf, 0, added), [5], "{style:?}: a thin end");
        assert_eq!(
            rows_showing(&buf, 4, added),
            [5, 6],
            "{style:?}: two new lines"
        );
    }
}

#[test]
fn ac2_the_band_is_drawn_inside_the_area_it_renders_in() {
    let styles = styles(Depth::Truecolor);
    let band = colour_of(ChangeKind::Changed);
    let area = Rect::new(7, 2, 3, 4);
    let changes = [change(1..3, 1..3, ChangeKind::Changed)];
    for style in BOTH {
        let mut buf = Buffer::filled(Rect::new(0, 0, 20, 8), ratatui::buffer::Cell::new("x"));
        buf.set_style(buf.area, ratatui::style::Style::new().bg(GUTTER_BG));
        Gutter {
            changes: &changes,
            left_offset: 0,
            right_offset: 0,
            styles: &styles,
            style,
        }
        .render(area, &mut buf);
        for y in 0..8u16 {
            for x in 0..20u16 {
                let inside = (7..10).contains(&x) && (2..6).contains(&y);
                let cell = &buf[(x, y)];
                if !inside {
                    assert_eq!(cell.symbol(), "x", "{style:?} cell ({x}, {y})");
                    continue;
                }
                assert_eq!(cell.symbol(), " ", "{style:?} cell ({x}, {y})");
                let want = if y == 3 || y == 4 { band } else { GUTTER_BG };
                assert_eq!(cell.bg, want, "{style:?} cell ({x}, {y})");
            }
        }
    }
}

#[test]
fn ac2_an_empty_area_draws_nothing() {
    let styles = styles(Depth::Truecolor);
    let mut buf = Buffer::filled(Rect::new(0, 0, 6, 4), ratatui::buffer::Cell::new("x"));
    for area in [
        Rect::new(1, 1, 0, 3),
        Rect::new(1, 1, 5, 0),
        Rect::new(10, 10, 3, 3),
    ] {
        Gutter {
            changes: &replace(),
            left_offset: 0,
            right_offset: 0,
            styles: &styles,
            style: BandStyle::Smooth,
        }
        .render(area, &mut buf);
        assert!(
            buf.content().iter().all(|cell| cell.symbol() == "x"),
            "{area:?}"
        );
    }
}

#[test]
fn ac2_an_area_partly_outside_the_buffer_is_clipped_to_it() {
    let styles = styles(Depth::Truecolor);
    let band = colour_of(ChangeKind::Changed);
    let changes = [change(1..3, 1..3, ChangeKind::Changed)];
    for style in BOTH {
        let mut buf = Buffer::filled(Rect::new(0, 0, 5, 4), ratatui::buffer::Cell::new("x"));
        buf.set_style(buf.area, ratatui::style::Style::new().bg(GUTTER_BG));
        Gutter {
            changes: &changes,
            left_offset: 0,
            right_offset: 0,
            styles: &styles,
            style,
        }
        .render(Rect::new(2, 0, 5, 8), &mut buf);
        // Cells left of the area keep their `x`; the gutter is three columns wide.
        for y in 0..4u16 {
            for x in 0..5u16 {
                let cell = &buf[(x, y)];
                if x < 2 {
                    assert_eq!(cell.symbol(), "x", "{style:?} ({x}, {y})");
                } else {
                    let want = if y == 1 || y == 2 { band } else { GUTTER_BG };
                    assert_eq!(
                        (cell.symbol(), cell.bg),
                        (" ", want),
                        "{style:?} ({x}, {y})"
                    );
                }
            }
        }
    }
}

// AC3

#[test]
fn ac3_added_lines_narrow_the_left_end_to_a_thin_end_below_row_10() {
    // Left rows 0..10 are lines 1 to 10; the end lies in the next row (index 10).
    let added = colour_of(ChangeKind::Added);
    for style in BOTH {
        let buf = draw_styled(&insert_after_ten(), (0, 0), Depth::Truecolor, style, 5, 14);
        assert_eq!(rows_showing(&buf, 0, added), [10], "{style:?}");
        for x in 1..4 {
            let rows = rows_showing(&buf, x, added);
            assert!(
                rows.iter().all(|y| (10..12).contains(y)),
                "{style:?} {x}: {rows:?}"
            );
        }
    }
}

#[test]
fn ac3_the_right_end_covers_the_two_new_lines() {
    let added = colour_of(ChangeKind::Added);
    for style in BOTH {
        let buf = draw_styled(&insert_after_ten(), (0, 0), Depth::Truecolor, style, 5, 14);
        assert_eq!(rows_showing(&buf, 4, added), [10, 11], "{style:?}");
        assert_eq!(solid_rows(&buf, 4, added), [10, 11], "{style:?}");
    }
}

#[test]
fn ac3_the_left_end_at_the_top_of_the_file_is_the_first_row() {
    let added = colour_of(ChangeKind::Added);
    for style in BOTH {
        let buf = draw_styled(&insert_at_top(), (0, 0), Depth::Truecolor, style, 5, 4);
        assert_eq!(rows_showing(&buf, 0, added), [0], "{style:?}");
    }
}

#[test]
fn ac3_removed_lines_narrow_the_right_end_to_a_thin_end_below_the_row_above() {
    // Lines 4 and 5 removed: the row above the gap is index 2, the end lies in row 3.
    let removed = colour_of(ChangeKind::Removed);
    for style in BOTH {
        let buf = draw_styled(&remove_middle(), (0, 0), Depth::Truecolor, style, 5, 8);
        assert_eq!(rows_showing(&buf, 4, removed), [3], "{style:?}");
        assert_eq!(rows_showing(&buf, 0, removed), [3, 4], "{style:?}");
    }
}

#[test]
fn ac3_narrowing_holds_at_width_three() {
    let added = colour_of(ChangeKind::Added);
    for style in BOTH {
        let buf = draw_styled(&insert_after_ten(), (0, 0), Depth::Truecolor, style, 3, 14);
        assert_eq!(rows_showing(&buf, 0, added), [10], "{style:?}");
        assert_eq!(rows_showing(&buf, 2, added), [10, 11], "{style:?}");
    }
}

// AC4

/// The cells of `buf` that are not a blank space over the gutter's background.
fn coloured_cells(buf: &Buffer) -> Vec<(u16, u16)> {
    let mut cells = Vec::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            if symbol(buf, x, y) != " " || buf[(x, y)].bg != GUTTER_BG {
                cells.push((x, y));
            }
        }
    }
    cells
}

#[test]
fn ac4_each_kind_is_drawn_in_its_line_colour_at_every_depth() {
    let kinds = [
        (change(2..5, 2..7, ChangeKind::Changed), ChangeKind::Changed),
        (change(10..10, 10..12, ChangeKind::Added), ChangeKind::Added),
        (change(3..5, 3..3, ChangeKind::Removed), ChangeKind::Removed),
    ];
    for depth in [Depth::Truecolor, Depth::Colors256, Depth::Colors16] {
        let styles = styles(depth);
        for style in BOTH {
            for (one, kind) in &kinds {
                let buf = draw_styled(std::slice::from_ref(one), (0, 0), depth, style, 5, 14);
                let want = styles.line(Change::from(*kind)).bg;
                assert!(want.is_some(), "{depth:?} {kind:?} has a line colour");
                let want = want.unwrap_or(Color::Reset);
                let cells = coloured_cells(&buf);
                assert!(!cells.is_empty(), "{depth:?} {kind:?} draws a band");
                for (x, y) in cells {
                    let cell = &buf[(x, y)];
                    // Only the band's colour and the gutter's background are used.
                    assert!(
                        cell.bg == want || cell.bg == GUTTER_BG,
                        "{depth:?} {style:?} {kind:?} ({x}, {y}): bg {:?}",
                        cell.bg
                    );
                    if cell.symbol() != " " {
                        assert!(
                            cell.fg == want || cell.fg == GUTTER_BG,
                            "{depth:?} {style:?} {kind:?} ({x}, {y}): fg {:?}",
                            cell.fg
                        );
                    }
                }
                assert!(
                    buf.content().iter().any(|cell| cell.bg == want),
                    "{depth:?} {style:?} {kind:?}: the band's colour shows"
                );
            }
        }
    }
}

#[test]
fn ac4_the_three_kinds_have_three_different_colours() {
    let styles = styles(Depth::Truecolor);
    let colours: Vec<Option<Color>> = [Change::Changed, Change::Added, Change::Removed]
        .iter()
        .map(|&kind| styles.line(kind).bg)
        .collect();
    assert!(colours[0] != colours[1] && colours[1] != colours[2] && colours[0] != colours[2]);
    let changes = [
        change(0..2, 0..2, ChangeKind::Changed),
        change(3..3, 3..5, ChangeKind::Added),
        change(6..8, 6..6, ChangeKind::Removed),
    ];
    for style in BOTH {
        let buf = draw_styled(&changes, (0, 0), Depth::Truecolor, style, 5, 10);
        assert_eq!(buf[(0, 0)].bg, colours[0].unwrap_or(Color::Reset));
        assert_eq!(buf[(4, 3)].bg, colours[1].unwrap_or(Color::Reset));
        assert_eq!(buf[(0, 6)].bg, colours[2].unwrap_or(Color::Reset));
    }
}

#[test]
fn ac4_with_colour_off_bands_are_still_drawn() {
    for one in [replace(), insert_after_ten(), remove_middle()] {
        let buf = draw(&one, (0, 0), Depth::None, 5, 14);
        assert!(!coloured_cells(&buf).is_empty(), "{one:?}");
        assert!(
            coloured_cells(&buf)
                .iter()
                .all(|&(x, y)| buf[(x, y)].fg == Color::Reset),
            "no colour is used"
        );
    }
}

// AC5

#[test]
fn ac5_rows_without_a_band_are_blank() {
    for style in BOTH {
        let buf = draw_styled(&replace(), (0, 0), Depth::Truecolor, style, 5, 8);
        for y in [0, 1, 7] {
            for x in 0..5 {
                assert_eq!(symbol(&buf, x, y), " ", "{style:?} ({x}, {y})");
                assert_eq!(buf[(x, y)].bg, GUTTER_BG, "{style:?} ({x}, {y})");
            }
        }
    }
}

#[test]
fn ac5_a_gutter_without_visible_changes_is_all_blank() {
    for depth in [Depth::Truecolor, Depth::None] {
        for style in BOTH {
            let buf = draw_styled(&[], (0, 0), depth, style, 5, 6);
            assert!(all_blank(&buf), "{depth:?} {style:?}");
        }
    }
}

#[test]
fn ac5_only_band_glyphs_are_drawn_no_numbers_or_markers() {
    let changes = [
        change(1..3, 1..3, ChangeKind::Changed),
        change(5..5, 5..7, ChangeKind::Added),
        change(9..11, 9..9, ChangeKind::Removed),
    ];
    let smooth = |symbol: &str| {
        let mut chars = symbol.chars();
        matches!(
            (chars.next(), chars.next()),
            (
                Some(' ' | '\u{258C}' | '\u{2590}' | '\u{1FB00}'..='\u{1FB67}'),
                None
            )
        )
    };
    let blocks = |symbol: &str| matches!(symbol, " " | "\u{2580}" | "\u{2584}");
    let shades = |symbol: &str| {
        matches!(
            symbol,
            " " | "\u{2580}" | "\u{2584}" | "\u{2593}" | "\u{2592}" | "\u{2591}"
        )
    };
    for width in [3, 5, 9] {
        for (depth, style, allowed) in [
            (
                Depth::Truecolor,
                BandStyle::Smooth,
                &smooth as &dyn Fn(&str) -> bool,
            ),
            (Depth::Truecolor, BandStyle::Blocks, &blocks),
            (Depth::None, BandStyle::Smooth, &shades),
            (Depth::None, BandStyle::Blocks, &shades),
        ] {
            let buf = draw_styled(&changes, (0, 0), depth, style, width, 14);
            for cell in buf.content() {
                assert!(
                    allowed(cell.symbol()),
                    "{depth:?} {style:?} {width}: {:?}",
                    cell.symbol()
                );
            }
        }
    }
}

// AC6

#[test]
fn ac6_a_deleted_file_is_one_band_from_the_whole_left_range_to_the_first_right_row() {
    let removed = colour_of(ChangeKind::Removed);
    for style in BOTH {
        for width in [3u16, 5] {
            let buf = draw_styled(&deleted_file(), (0, 0), Depth::Truecolor, style, width, 6);
            assert_eq!(
                rows_showing(&buf, 0, removed),
                [0, 1, 2, 3],
                "{style:?} {width}: the whole left range of four lines"
            );
            assert!(
                solid_rows(&buf, 0, removed).starts_with(&[0, 1, 2]),
                "{style:?} {width}"
            );
            assert_eq!(
                rows_showing(&buf, width - 1, removed),
                [0],
                "{style:?} {width}: a single row at the start of the empty right pane"
            );
        }
    }
}

#[test]
fn ac6_a_deleted_file_is_drawn_in_the_removed_colour() {
    let styles = styles(Depth::Truecolor);
    for style in BOTH {
        let buf = draw_styled(&deleted_file(), (0, 0), Depth::Truecolor, style, 5, 6);
        assert_eq!(
            buf[(0, 0)].bg,
            styles.line(Change::Removed).bg.unwrap_or(Color::Reset)
        );
    }
}

// AC7

#[test]
fn ac7_every_width_reaches_both_edges_of_the_band() {
    let band = colour_of(ChangeKind::Changed);
    for style in BOTH {
        for width in 3..=9u16 {
            let buf = draw_styled(&replace(), (0, 0), Depth::Truecolor, style, width, 8);
            assert_eq!(
                solid_rows(&buf, 0, band),
                [2, 3, 4],
                "{style:?} first column at width {width}"
            );
            let last = solid_rows(&buf, width - 1, band);
            assert!(
                last.starts_with(&[2, 3, 4, 5]) && last.len() <= 5,
                "{style:?} last column at width {width}: {last:?}"
            );
            assert_eq!(
                rows_showing(&buf, width - 1, band),
                [2, 3, 4, 5, 6],
                "{style:?} last column at width {width}"
            );
        }
    }
}

// AC8: the S040 glyph rule is replaced by S066 AC4 to AC6 with colour on; what is left here is
// the foreground, background and area of the colours.

#[test]
fn ac8_blocks_edges_are_half_blocks_in_the_line_colour_over_the_gutters_background() {
    let added = colour_of(ChangeKind::Added);
    let buf = draw_styled(
        &insert_after_ten(),
        (0, 0),
        Depth::Truecolor,
        BandStyle::Blocks,
        5,
        14,
    );
    assert_eq!(symbol(&buf, 0, 10), "\u{2580}");
    assert_eq!(buf[(0, 10)].fg, added);
    assert_eq!(buf[(0, 10)].bg, GUTTER_BG);
    assert_eq!(symbol(&buf, 1, 10), " ", "a whole cell is a space");
    assert_eq!(buf[(1, 10)].bg, added);
}

/// Two bands meeting in cells (S029 AC12): in row 1, columns 2 and 3 hold the end of the added
/// band in their upper half and the start of the removed band in their lower half.
fn meeting_bands() -> Vec<DiffChange> {
    vec![
        change(0..2, 0..1, ChangeKind::Added),
        change(2..4, 1..3, ChangeKind::Removed),
    ]
}

#[test]
fn ac8_a_cell_shared_by_two_bands_shows_both_colours_with_colour_on() {
    let added = colour_of(ChangeKind::Added);
    let removed = colour_of(ChangeKind::Removed);
    for style in BOTH {
        let buf = draw_styled(&meeting_bands(), (0, 0), Depth::Truecolor, style, 5, 5);
        let cell = &buf[(2, 1)];
        assert!(
            [cell.fg, cell.bg].contains(&added) && [cell.fg, cell.bg].contains(&removed),
            "{style:?}: {cell:?}"
        );
        assert_eq!(
            buf[(0, 1)].bg,
            added,
            "{style:?}: the earlier band keeps its cell"
        );
    }
}

#[test]
fn ac8_bands_are_drawn_over_the_gutters_background() {
    let styles = styles(Depth::Truecolor);
    let area = Rect::new(0, 0, 5, 8);
    let background = Color::Rgb(1, 2, 3);
    let want = styles.line(Change::Changed).bg.unwrap_or(Color::Reset);
    for style in BOTH {
        let mut buf = Buffer::filled(area, ratatui::buffer::Cell::new("x"));
        buf.set_style(area, ratatui::style::Style::new().bg(background));
        Gutter {
            changes: &replace(),
            left_offset: 0,
            right_offset: 0,
            styles: &styles,
            style,
        }
        .render(area, &mut buf);
        // Cells without a band keep the area's background; whole cells of a band are its colour.
        assert_eq!(
            (symbol(&buf, 0, 2), buf[(0, 2)].bg),
            (" ".to_string(), want)
        );
        for (x, y) in [(0, 0), (4, 7), (0, 7)] {
            assert_eq!(
                (symbol(&buf, x, y), buf[(x, y)].bg),
                (" ".to_string(), background)
            );
        }
        // A mixed cell takes its other colour from the area's background too.
        let mixed = &buf[(1, 5)];
        assert!(
            [mixed.fg, mixed.bg].contains(&background),
            "{style:?}: {mixed:?}"
        );
    }
}

// AC9

#[test]
fn ac9_changed_whole_cells_are_dark_shade_and_edges_half_blocks() {
    let buf = draw(&replace(), (0, 0), Depth::None, 5, 8);
    assert_eq!(
        picture(&buf, '\u{2593}'),
        art(&[
            ".....", ".....", "#####", "#####", "#####", ".^###", "...^#", "....."
        ])
    );
}

#[test]
fn ac9_added_whole_cells_are_medium_shade() {
    let buf = draw(&insert_after_ten(), (0, 0), Depth::None, 5, 14);
    let rows = picture(&buf, '\u{2592}');
    assert_eq!(rows[10], "^####");
    assert_eq!(rows[11], "..^^#");
}

#[test]
fn ac9_removed_whole_cells_are_light_shade() {
    let buf = draw(&remove_middle(), (0, 0), Depth::None, 5, 8);
    let rows = picture(&buf, '\u{2591}');
    assert_eq!(rows[3], "####^");
    assert_eq!(rows[4], "#^^..");
}

#[test]
fn ac9_shades_hold_at_width_three_and_nine() {
    // With colour off the edges are straight, in half rows (S029), whatever the style.
    for width in [3u16, 9] {
        for (one, shade) in [
            (replace(), '\u{2593}'),
            (insert_after_ten(), '\u{2592}'),
            (remove_middle(), '\u{2591}'),
        ] {
            let geometry = band_geometry(&one, 0, 0, 14, usize::from(width));
            for style in BOTH {
                let none = draw_styled(&one, (0, 0), Depth::None, style, width, 14);
                for (y, row) in geometry.rows.iter().enumerate() {
                    for (x, cell) in row.iter().enumerate() {
                        let want = match cell.fill() {
                            CellFill::Empty => " ".to_string(),
                            CellFill::Upper => "\u{2580}".to_string(),
                            CellFill::Lower => "\u{2584}".to_string(),
                            CellFill::Full => shade.to_string(),
                        };
                        assert_eq!(
                            symbol(&none, x as u16, y as u16),
                            want,
                            "{style:?} width {width} ({x}, {y}) {one:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn ac9_a_cell_shared_by_two_bands_takes_the_later_bands_shade() {
    let buf = draw(&meeting_bands(), (0, 0), Depth::None, 5, 5);
    assert_eq!(symbol(&buf, 1, 1), "\u{2592}", "the added band's own cell");
    for x in [2, 3] {
        assert_eq!(symbol(&buf, x, 1), "\u{2591}", "({x}, 1)");
    }
}

#[test]
fn ac9_with_colour_on_no_shade_is_used() {
    for depth in [Depth::Truecolor, Depth::Colors256, Depth::Colors16] {
        let buf = draw(&replace(), (0, 0), depth, 5, 8);
        assert!(
            buf.content()
                .iter()
                .all(|cell| !["\u{2593}", "\u{2592}", "\u{2591}"].contains(&cell.symbol())),
            "{depth:?}"
        );
    }
}
