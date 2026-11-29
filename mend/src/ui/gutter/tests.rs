//! S040 tests: the gutter bands (D013, D035, D041, D053, D063).
//!
//! The expected pictures use one character per cell: `#` a whole cell, `^` the upper half, `v` the
//! lower half, `.` blank. Every picture was derived from the S029 rules (edges interpolated
//! linearly across the columns, in half rows rounded half down the screen) and checked against
//! `band_geometry`.

use mend_core::compare::{BandGeometry, CellFill, Change as DiffChange, ChangeKind, band_geometry};
use mend_core::config::GutterWidth;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;

use super::{Gutter, gutter_width};
use crate::ui::colors::{Background, Change, Depth, Styles};

const BLOCK: char = '\u{2588}';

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

/// Draws the gutter into a buffer pre-filled with `x`, so cells the gutter leaves untouched show.
fn draw(
    changes: &[DiffChange],
    offsets: (usize, usize),
    depth: Depth,
    width: u16,
    height: u16,
) -> Buffer {
    let styles = styles(depth);
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::filled(area, ratatui::buffer::Cell::new("x"));
    Gutter {
        changes,
        left_offset: offsets.0,
        right_offset: offsets.1,
        styles: &styles,
    }
    .render(area, &mut buf);
    buf
}

fn symbol(buf: &Buffer, x: u16, y: u16) -> String {
    buf[(x, y)].symbol().to_string()
}

/// The picture of a buffer: `full` is the glyph of a whole cell.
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

fn full_picture(
    changes: &[DiffChange],
    offsets: (usize, usize),
    width: u16,
    height: u16,
) -> Vec<String> {
    picture(
        &draw(changes, offsets, Depth::Truecolor, width, height),
        BLOCK,
    )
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
    // Rows are 0-based: left edge covers rows 2..5, right edge rows 2..7.
    let rows = full_picture(&replace(), (0, 0), 5, 8);
    assert_eq!(
        rows,
        art(&[
            ".....", ".....", "#####", "#####", "#####", ".^###", "...^#", "....."
        ])
    );
    let left: Vec<usize> = (0..8).filter(|&y| rows[y].starts_with('#')).collect();
    let right: Vec<usize> = (0..8).filter(|&y| rows[y].ends_with('#')).collect();
    assert_eq!((left, right), (vec![2, 3, 4], vec![2, 3, 4, 5, 6]));
}

#[test]
fn ac2_vertical_offsets_position_the_band_and_clip_it() {
    // Left offset 3, right offset 2, six rows: left rows 1..3, right rows 3..7 clipped at 6.
    let rows = full_picture(&[change(4..6, 5..9, ChangeKind::Changed)], (3, 2), 5, 6);
    assert_eq!(
        rows,
        art(&[".....", "#v...", "###v.", ".####", "..###", "...##"])
    );
}

#[test]
fn ac2_a_change_wholly_outside_the_view_draws_nothing() {
    let above = [change(1..3, 1..3, ChangeKind::Changed)];
    let below = [change(20..22, 20..22, ChangeKind::Changed)];
    let blank = art(&["...", "...", "...", "..."]);
    assert_eq!(full_picture(&above, (5, 5), 3, 4), blank);
    assert_eq!(full_picture(&below, (0, 0), 3, 4), blank);
}

#[test]
fn ac2_each_visible_change_gets_its_own_band() {
    let changes = [
        change(1..3, 1..3, ChangeKind::Changed),
        change(5..5, 5..7, ChangeKind::Added),
    ];
    assert_eq!(
        full_picture(&changes, (0, 0), 5, 8),
        art(&[
            ".....", "#####", "#####", ".....", ".....", "^####", "..^^#", "....."
        ])
    );
}

#[test]
fn ac2_the_band_is_drawn_inside_the_area_it_renders_in() {
    let styles = styles(Depth::Truecolor);
    let area = Rect::new(7, 2, 3, 4);
    let mut buf = Buffer::filled(Rect::new(0, 0, 20, 8), ratatui::buffer::Cell::new("x"));
    let changes = [change(1..3, 1..3, ChangeKind::Changed)];
    Gutter {
        changes: &changes,
        left_offset: 0,
        right_offset: 0,
        styles: &styles,
    }
    .render(area, &mut buf);
    for y in 0..8u16 {
        for x in 0..20u16 {
            let inside = (7..10).contains(&x) && (2..6).contains(&y);
            let want = if !inside {
                "x"
            } else if y == 3 || y == 4 {
                "\u{2588}"
            } else {
                " "
            };
            assert_eq!(symbol(&buf, x, y), want, "cell ({x}, {y})");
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
    let mut buf = Buffer::filled(Rect::new(0, 0, 5, 4), ratatui::buffer::Cell::new("x"));
    let changes = [change(1..3, 1..3, ChangeKind::Changed)];
    Gutter {
        changes: &changes,
        left_offset: 0,
        right_offset: 0,
        styles: &styles,
    }
    .render(Rect::new(2, 0, 5, 8), &mut buf);
    // Cells left of the area keep their `x` (pictured `?`); the gutter is three columns wide.
    assert_eq!(
        picture(&buf, BLOCK),
        art(&["??...", "??###", "??###", "??..."])
    );
}

// AC3

#[test]
fn ac3_added_lines_narrow_the_left_end_to_half_a_row_below_row_10() {
    // Left rows 0..10 are lines 1 to 10; the end is the upper half of the next row (index 10).
    let rows = full_picture(&insert_after_ten(), (0, 0), 5, 14);
    assert_eq!(rows[10], "^####");
    assert_eq!(rows[11], "..^^#");
    assert!(
        rows[..10].iter().all(|row| row == "....."),
        "nothing above the end"
    );
    assert!(rows[12..].iter().all(|row| row == "....."));
}

#[test]
fn ac3_the_right_end_covers_the_two_new_lines() {
    let rows = full_picture(&insert_after_ten(), (0, 0), 5, 14);
    let covered: Vec<usize> = (0..14).filter(|&y| rows[y].ends_with('#')).collect();
    assert_eq!(covered, [10, 11]);
}

#[test]
fn ac3_the_left_end_at_the_top_of_the_file_is_the_first_row() {
    let rows = full_picture(&insert_at_top(), (0, 0), 5, 4);
    assert_eq!(rows, art(&["^####", "..^^#", ".....", "....."]));
}

#[test]
fn ac3_removed_lines_narrow_the_right_end_to_half_a_row_below_the_row_above() {
    // Lines 4 and 5 removed: the row above the gap is index 2, the end sits at the top of row 3.
    let rows = full_picture(&remove_middle(), (0, 0), 5, 8);
    assert_eq!(
        rows,
        art(&[
            ".....", ".....", ".....", "####^", "#^^..", ".....", ".....", "....."
        ])
    );
}

#[test]
fn ac3_narrowing_holds_at_width_three() {
    assert_eq!(
        full_picture(&insert_after_ten(), (0, 0), 3, 14)[10..12],
        art(&["^##", ".^#"])
    );
}

// AC4

fn coloured_cells(buf: &Buffer) -> Vec<(u16, u16)> {
    let mut cells = Vec::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            if symbol(buf, x, y) != " " {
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
        for (one, kind) in &kinds {
            let buf = draw(std::slice::from_ref(one), (0, 0), depth, 5, 14);
            let want = styles.line(Change::from(*kind)).bg;
            assert!(want.is_some(), "{depth:?} {kind:?} has a line colour");
            let cells = coloured_cells(&buf);
            assert!(!cells.is_empty(), "{depth:?} {kind:?} draws a band");
            for (x, y) in cells {
                assert_eq!(
                    buf[(x, y)].fg,
                    want.unwrap_or(Color::Reset),
                    "{depth:?} {kind:?} ({x}, {y})"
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
    let buf = draw(&changes, (0, 0), Depth::Truecolor, 5, 10);
    assert_eq!(buf[(0, 0)].fg, colours[0].unwrap_or(Color::Reset));
    assert_eq!(buf[(4, 4)].fg, colours[1].unwrap_or(Color::Reset));
    assert_eq!(buf[(0, 6)].fg, colours[2].unwrap_or(Color::Reset));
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
    let buf = draw(&replace(), (0, 0), Depth::Truecolor, 5, 8);
    for y in [0, 1, 7] {
        for x in 0..5 {
            assert_eq!(symbol(&buf, x, y), " ", "({x}, {y})");
        }
    }
}

#[test]
fn ac5_a_gutter_without_visible_changes_is_all_blank() {
    for depth in [Depth::Truecolor, Depth::None] {
        let buf = draw(&[], (0, 0), depth, 5, 6);
        assert!(
            buf.content().iter().all(|cell| cell.symbol() == " "),
            "{depth:?}"
        );
    }
}

#[test]
fn ac5_only_band_glyphs_are_drawn_no_numbers_or_markers() {
    let changes = [
        change(1..3, 1..3, ChangeKind::Changed),
        change(5..5, 5..7, ChangeKind::Added),
        change(9..11, 9..9, ChangeKind::Removed),
    ];
    for depth in [Depth::Truecolor, Depth::None] {
        for width in [3, 5, 9] {
            let buf = draw(&changes, (0, 0), depth, width, 14);
            let allowed: &[&str] = if depth == Depth::None {
                &[
                    " ", "\u{2580}", "\u{2584}", "\u{2593}", "\u{2592}", "\u{2591}",
                ]
            } else {
                &[" ", "\u{2580}", "\u{2584}", "\u{2588}"]
            };
            for cell in buf.content() {
                assert!(
                    allowed.contains(&cell.symbol()),
                    "{depth:?} {width}: {:?}",
                    cell.symbol()
                );
            }
        }
    }
}

// AC6

#[test]
fn ac6_a_deleted_file_is_one_band_from_the_whole_left_range_to_the_first_right_row() {
    let rows = full_picture(&deleted_file(), (0, 0), 5, 6);
    assert_eq!(
        rows,
        art(&["####^", "###^.", "##^..", "#....", ".....", "....."])
    );
    let left: Vec<usize> = (0..6).filter(|&y| rows[y].starts_with('#')).collect();
    assert_eq!(left, [0, 1, 2, 3], "the whole left range of four lines");
    assert!(
        rows[0].ends_with('^')
            && rows[1..]
                .iter()
                .all(|row| !row.ends_with('^') && !row.ends_with('#'))
    );
}

#[test]
fn ac6_a_deleted_file_at_width_three() {
    assert_eq!(
        full_picture(&deleted_file(), (0, 0), 3, 6),
        art(&["##^", "##.", "#^.", "#..", "...", "..."])
    );
}

#[test]
fn ac6_a_deleted_file_is_drawn_in_the_removed_colour() {
    let styles = styles(Depth::Truecolor);
    let buf = draw(&deleted_file(), (0, 0), Depth::Truecolor, 5, 6);
    assert_eq!(
        buf[(0, 0)].fg,
        styles.line(Change::Removed).bg.unwrap_or(Color::Reset)
    );
}

// AC7

#[test]
fn ac7_width_three() {
    assert_eq!(
        full_picture(&replace(), (0, 0), 3, 8),
        art(&["...", "...", "###", "###", "###", ".##", "..#", "..."])
    );
}

#[test]
fn ac7_width_five() {
    assert_eq!(
        full_picture(&replace(), (0, 0), 5, 8),
        art(&[
            ".....", ".....", "#####", "#####", "#####", ".^###", "...^#", "....."
        ])
    );
}

#[test]
fn ac7_width_nine() {
    assert_eq!(
        full_picture(&replace(), (0, 0), 9, 8),
        art(&[
            ".........",
            ".........",
            "#########",
            "#########",
            "#########",
            ".^^######",
            ".....^^##",
            "........."
        ])
    );
}

#[test]
fn ac7_every_width_reaches_both_edges_of_the_band() {
    for width in 3..=9u16 {
        let rows = full_picture(&replace(), (0, 0), width, 8);
        let first: Vec<usize> = (0..8).filter(|&y| rows[y].starts_with('#')).collect();
        let last: Vec<usize> = (0..8).filter(|&y| rows[y].ends_with('#')).collect();
        assert_eq!(first, [2, 3, 4], "first column at width {width}");
        assert_eq!(last, [2, 3, 4, 5, 6], "last column at width {width}");
    }
}

// AC8

fn oracle(geometry: &BandGeometry, row: usize, column: usize) -> &'static str {
    match geometry.rows[row][column].fill() {
        CellFill::Empty => " ",
        CellFill::Upper => "\u{2580}",
        CellFill::Lower => "\u{2584}",
        CellFill::Full => "\u{2588}",
    }
}

#[test]
fn ac8_whole_cells_are_blocks_and_edges_half_blocks_at_every_width() {
    let changes = [
        change(1..3, 1..4, ChangeKind::Changed),
        change(5..5, 5..7, ChangeKind::Added),
        change(9..11, 9..9, ChangeKind::Removed),
    ];
    for width in 3..=9u16 {
        let geometry = band_geometry(&changes, 0, 0, 14, usize::from(width));
        let buf = draw(&changes, (0, 0), Depth::Truecolor, width, 14);
        for row in 0..14usize {
            for column in 0..usize::from(width) {
                assert_eq!(
                    symbol(&buf, column as u16, row as u16),
                    oracle(&geometry, row, column),
                    "width {width} ({column}, {row})"
                );
            }
        }
    }
}

#[test]
fn ac8_edges_are_drawn_with_the_line_colour_as_foreground() {
    let styles = styles(Depth::Truecolor);
    let want = styles.line(Change::Added).bg.unwrap_or(Color::Reset);
    let buf = draw(&insert_after_ten(), (0, 0), Depth::Truecolor, 5, 14);
    assert_eq!(symbol(&buf, 0, 10), "\u{2580}");
    assert_eq!(buf[(0, 10)].fg, want);
    assert_eq!(symbol(&buf, 1, 10), "\u{2588}");
    assert_eq!(buf[(1, 10)].fg, want);
}

#[test]
fn ac8_lower_half_edges_are_lower_half_blocks() {
    // A slanted band whose top edge falls inside cells: those cells show their lower half.
    let changes = [change(4..6, 5..9, ChangeKind::Changed)];
    let slanted = draw(&changes, (3, 2), Depth::Truecolor, 5, 6);
    assert_eq!(symbol(&slanted, 1, 1), "\u{2584}");
    assert_eq!(symbol(&slanted, 3, 2), "\u{2584}");
}

/// Two bands meeting in cells (S029 AC12): in row 1, columns 2 and 3 hold the end of the added
/// band in their upper half and the start of the removed band, the later one, in their lower half.
fn meeting_bands() -> Vec<DiffChange> {
    vec![
        change(0..2, 0..1, ChangeKind::Added),
        change(2..4, 1..3, ChangeKind::Removed),
    ]
}

#[test]
fn ac8_a_cell_shared_by_two_bands_is_drawn_in_the_later_bands_colour() {
    let styles = styles(Depth::Truecolor);
    let added = styles.line(Change::Added).bg.unwrap_or(Color::Reset);
    let removed = styles.line(Change::Removed).bg.unwrap_or(Color::Reset);
    let buf = draw(&meeting_bands(), (0, 0), Depth::Truecolor, 5, 5);
    for x in [2, 3] {
        assert_eq!(symbol(&buf, x, 1), "\u{2588}", "({x}, 1)");
        assert_eq!(buf[(x, 1)].fg, removed, "({x}, 1)");
    }
    assert_eq!(
        buf[(1, 1)].fg,
        added,
        "the earlier band keeps its own cells"
    );
}

#[test]
fn ac8_bands_are_drawn_over_the_gutters_background() {
    let styles = styles(Depth::Truecolor);
    let area = Rect::new(0, 0, 5, 8);
    let background = Color::Rgb(1, 2, 3);
    let mut buf = Buffer::filled(area, ratatui::buffer::Cell::new("x"));
    buf.set_style(area, ratatui::style::Style::new().bg(background));
    Gutter {
        changes: &replace(),
        left_offset: 0,
        right_offset: 0,
        styles: &styles,
    }
    .render(area, &mut buf);
    let want = styles.line(Change::Changed).bg.unwrap_or(Color::Reset);
    assert_eq!(symbol(&buf, 0, 2), "\u{2588}");
    assert_eq!(buf[(0, 2)].fg, want);
    for cell in buf.content() {
        assert_eq!(cell.bg, background, "{:?}", cell.symbol());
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
    for width in [3, 9] {
        for (one, shade) in [
            (replace(), '\u{2593}'),
            (insert_after_ten(), '\u{2592}'),
            (remove_middle(), '\u{2591}'),
        ] {
            let none = draw(&one, (0, 0), Depth::None, width, 14);
            let coloured = draw(&one, (0, 0), Depth::Truecolor, width, 14);
            assert_eq!(
                picture(&none, shade),
                picture(&coloured, BLOCK),
                "width {width} {one:?}"
            );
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
