//! S029: connector band geometry (D013, D035, D045, D063).
//!
//! Changes are built by hand with half-open line ranges, as in the S027 tests. Rows are screen
//! rows, 0-based, after each pane's offset. Half rows are numbered from the top of the view:
//! row `r` has the upper half `2r` and the lower half `2r + 1`.
//!
//! Expected pictures were computed by hand from AC11 (`t_left + (t_right - t_left) * x /
//! (w - 1)`, in half rows, rounded to the nearest half) and rechecked with a throwaway script
//! that rasterises the same formula; they are drawn with `▀`, `▄` and one fill character per
//! kind: `▓` changed, `▒` added, `░` removed. An edge exactly halfway between two half rows
//! rounds down the screen (AC14, D063, owner ruling Q178 a: 4.5 becomes 5); the `ac14_` tests
//! pin it, the other cases avoid ties.

use mend_core::compare::{BandCell, CellFill, Change, ChangeKind, band_geometry};

fn change(left: std::ops::Range<usize>, right: std::ops::Range<usize>) -> Change {
    let kind = if left.is_empty() {
        ChangeKind::Added
    } else if right.is_empty() {
        ChangeKind::Removed
    } else {
        ChangeKind::Changed
    };
    Change { left, right, kind }
}

fn glyph(cell: &BandCell) -> char {
    match cell.fill() {
        CellFill::Empty => ' ',
        CellFill::Upper => '▀',
        CellFill::Lower => '▄',
        CellFill::Full => match cell.upper {
            Some(ChangeKind::Changed) => '▓',
            Some(ChangeKind::Added) => '▒',
            Some(ChangeKind::Removed) => '░',
            None => '?',
        },
    }
}

fn picture(changes: &[Change], lo: usize, ro: usize, height: usize, width: usize) -> Vec<String> {
    let geo = band_geometry(changes, lo, ro, height, width);
    geo.rows
        .iter()
        .map(|r| r.iter().map(glyph).collect())
        .collect()
}

/// A picture of `height` rows where only the listed rows are not blank.
fn expect(width: usize, height: usize, rows: &[(usize, &str)]) -> Vec<String> {
    (0..height)
        .map(|r| {
            rows.iter()
                .find(|(i, _)| *i == r)
                .map_or_else(|| " ".repeat(width), |(_, s)| s.to_string())
        })
        .collect()
}

/// The rows where column `x` is a whole row, for columns that must be whole-row only.
fn full_rows(changes: &[Change], lo: usize, ro: usize, h: usize, w: usize, x: usize) -> Vec<usize> {
    let geo = band_geometry(changes, lo, ro, h, w);
    geo.rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r[x].fill() != CellFill::Empty)
        .inspect(|(_, r)| assert_eq!(r[x].fill(), CellFill::Full))
        .map(|(i, _)| i)
        .collect()
}

#[test]
fn ac1_output_has_one_row_of_width_cells_per_view_row() {
    let geo = band_geometry(&[change(2..4, 2..5)], 0, 0, 8, 4);
    assert_eq!(geo.rows.len(), 8);
    assert!(geo.rows.iter().all(|r| r.len() == 4));
}

#[test]
fn ac1_no_changes_gives_empty_cells_and_no_underlines() {
    let geo = band_geometry(&[], 0, 0, 5, 3);
    assert_eq!(geo.rows.len(), 5);
    assert!(
        geo.rows
            .iter()
            .flatten()
            .all(|c| c.fill() == CellFill::Empty)
    );
    assert!(geo.left_underlines.is_empty());
    assert!(geo.right_underlines.is_empty());
}

#[test]
fn ac1_offsets_of_both_panes_are_applied() {
    // Lines 4..6 on the left at offset 2 and 2..4 on the right at offset 0 are the same rows.
    let c = [change(4..6, 2..4)];
    let expected = expect(4, 8, &[(2, "▓▓▓▓"), (3, "▓▓▓▓")]);
    assert_eq!(picture(&c, 2, 0, 8, 4), expected);
}

#[test]
fn ac2_changed_band_first_column_left_rows_last_column_right_rows() {
    // Left rows 2 and 3, right rows 2, 3 and 4; the story scenario at width 3.
    let c = [change(2..4, 2..5)];
    assert_eq!(full_rows(&c, 0, 0, 6, 3, 0), vec![2, 3]);
    assert_eq!(full_rows(&c, 0, 0, 6, 3, 2), vec![2, 3, 4]);
    let expected = expect(3, 6, &[(2, "▓▓▓"), (3, "▓▓▓"), (4, " ▀▓")]);
    assert_eq!(picture(&c, 0, 0, 6, 3), expected);
}

#[test]
fn ac2_offsets_move_each_end_independently() {
    // Left lines 5..7 at offset 1 are rows 4 and 5; right lines 9..12 at offset 3 are rows 6,
    // 7 and 8.
    let c = [change(5..7, 9..12)];
    assert_eq!(full_rows(&c, 1, 3, 12, 4, 0), vec![4, 5]);
    assert_eq!(full_rows(&c, 1, 3, 12, 4, 3), vec![6, 7, 8]);
}

#[test]
fn ac3_equal_rows_at_both_ends_give_the_same_band_in_every_column() {
    let c = [change(2..4, 2..4)];
    let expected = expect(6, 6, &[(2, "▓▓▓▓▓▓"), (3, "▓▓▓▓▓▓")]);
    assert_eq!(picture(&c, 0, 0, 6, 6), expected);
}

#[test]
fn ac3_ends_at_different_rows_slant_with_half_blocks() {
    // Left rows 2..4, right rows 3..5, width 4. Top edge in half rows 4, 4.67, 5.33, 6 rounds
    // to 4, 5, 5, 6; bottom edge 8, 8.67, 9.33, 10 rounds to 8, 9, 9, 10.
    let c = [change(2..4, 3..5)];
    let expected = expect(4, 8, &[(2, "▓▄▄ "), (3, "▓▓▓▓"), (4, " ▀▀▓")]);
    assert_eq!(picture(&c, 0, 0, 8, 4), expected);
}

#[test]
fn ac3_steeper_slant_shifts_a_whole_row_per_column() {
    // Left rows 2..4, right rows 5..7 at width 4: both edges move 2 half rows per column.
    let c = [change(2..4, 5..7)];
    let expected = expect(
        4,
        10,
        &[
            (2, "▓   "),
            (3, "▓▓  "),
            (4, " ▓▓ "),
            (5, "  ▓▓"),
            (6, "   ▓"),
        ],
    );
    assert_eq!(picture(&c, 0, 0, 10, 4), expected);
}

#[test]
fn ac4_insertion_narrows_on_the_left_below_the_row_above_the_gap() {
    // Nothing on the left, gap at line 6 (row above: 5); right rows 6 and 7. The left end is
    // the upper half of row 6, the boundary just below row 5.
    let c = [change(6..6, 6..8)];
    let geo = band_geometry(&c, 0, 0, 10, 4);
    let expected = expect(4, 10, &[(6, "▀▒▒▒"), (7, "  ▀▒")]);
    let got: Vec<String> = geo
        .rows
        .iter()
        .map(|r| r.iter().map(glyph).collect())
        .collect();
    assert_eq!(got, expected);
    assert_eq!(geo.left_underlines, vec![5]);
    assert!(geo.right_underlines.is_empty());
}

#[test]
fn ac4_deletion_narrows_on_the_right_below_the_row_above_the_gap() {
    let c = [change(6..8, 6..6)];
    let geo = band_geometry(&c, 0, 0, 10, 4);
    let expected = expect(4, 10, &[(6, "░░░▀"), (7, "░▀  ")]);
    let got: Vec<String> = geo
        .rows
        .iter()
        .map(|r| r.iter().map(glyph).collect())
        .collect();
    assert_eq!(got, expected);
    assert_eq!(geo.right_underlines, vec![5]);
    assert!(geo.left_underlines.is_empty());
}

#[test]
fn ac5_gap_at_the_start_of_the_left_file_narrows_to_the_first_row() {
    let c = [change(0..0, 0..2)];
    let geo = band_geometry(&c, 0, 0, 6, 4);
    let expected = expect(4, 6, &[(0, "▀▒▒▒"), (1, "  ▀▒")]);
    let got: Vec<String> = geo
        .rows
        .iter()
        .map(|r| r.iter().map(glyph).collect())
        .collect();
    assert_eq!(got, expected);
    assert!(geo.left_underlines.is_empty());
    assert!(geo.right_underlines.is_empty());
}

#[test]
fn ac5_gap_at_the_start_of_the_right_file_narrows_to_the_first_row() {
    let c = [change(0..2, 0..0)];
    let geo = band_geometry(&c, 0, 0, 6, 4);
    let expected = expect(4, 6, &[(0, "░░░▀"), (1, "░▀  ")]);
    let got: Vec<String> = geo
        .rows
        .iter()
        .map(|r| r.iter().map(glyph).collect())
        .collect();
    assert_eq!(got, expected);
    assert!(geo.left_underlines.is_empty());
    assert!(geo.right_underlines.is_empty());
}

#[test]
fn ac6_underline_rows_are_reported_per_pane_for_each_empty_side_change() {
    // An insertion at left gap 6 (right rows 6..8), then a deletion of left 9..11 at right gap
    // 11; the equal runs between have 3 lines on both sides.
    let c = [change(6..6, 6..8), change(9..11, 11..11)];
    let geo = band_geometry(&c, 0, 0, 14, 4);
    assert_eq!(geo.left_underlines, vec![5]);
    assert_eq!(geo.right_underlines, vec![10]);
}

#[test]
fn ac6_underline_is_reported_only_when_the_row_above_the_gap_is_visible() {
    let c = [change(6..6, 6..8)];
    // Row 5 is outside a view of 5 rows.
    let geo = band_geometry(&c, 0, 0, 5, 4);
    assert!(geo.left_underlines.is_empty());
    // With offset 3 the row above the gap is screen row 2, visible in a view of 4 rows.
    let geo = band_geometry(&c, 3, 3, 4, 4);
    assert_eq!(geo.left_underlines, vec![2]);
    // With offset 6 the row above the gap is above the view, though the band is visible.
    let geo = band_geometry(&c, 6, 6, 4, 4);
    assert!(geo.left_underlines.is_empty());
    assert!(
        geo.rows
            .iter()
            .flatten()
            .any(|c| c.fill() != CellFill::Empty)
    );
}

#[test]
fn ac6_underline_rows_follow_the_panes_own_offset() {
    // Gap at left line 6 with left offset 2 gives row 3, whatever the right offset.
    let c = [change(6..6, 9..11)];
    let geo = band_geometry(&c, 2, 5, 10, 4);
    assert_eq!(geo.left_underlines, vec![3]);
    let c = [change(9..11, 6..6)];
    let geo = band_geometry(&c, 5, 2, 10, 4);
    assert_eq!(geo.right_underlines, vec![3]);
}

#[test]
fn ac6_underline_is_reported_even_when_the_band_is_clipped_out_of_the_view() {
    // Gap at left line 6: the row above, 5, is the last row of a 6-row view, but the band
    // (left end on row 6, right rows 6 and 7) lies wholly below it.
    let c = [change(6..6, 6..8)];
    let geo = band_geometry(&c, 0, 0, 6, 4);
    assert!(
        geo.rows
            .iter()
            .flatten()
            .all(|c| c.fill() == CellFill::Empty)
    );
    assert_eq!(geo.left_underlines, vec![5]);
    assert!(geo.right_underlines.is_empty());
}

#[test]
fn ac7_every_width_from_3_to_9_has_width_cells_and_reaches_both_columns() {
    for w in 3..=9 {
        let c = [change(2..4, 2..5)];
        let geo = band_geometry(&c, 0, 0, 8, w);
        assert_eq!(geo.rows.len(), 8, "width {w}");
        assert!(geo.rows.iter().all(|r| r.len() == w), "width {w}");
        assert_eq!(full_rows(&c, 0, 0, 8, w, 0), vec![2, 3], "width {w}");
        assert_eq!(full_rows(&c, 0, 0, 8, w, w - 1), vec![2, 3, 4], "width {w}");
    }
}

#[test]
fn ac7_empty_side_band_reaches_both_columns_at_every_width() {
    for w in 3..=9 {
        let c = [change(6..6, 6..8)];
        let geo = band_geometry(&c, 0, 0, 10, w);
        assert!(geo.rows.iter().all(|r| r.len() == w), "width {w}");
        // Left end: the upper half of row 6 only.
        assert_eq!(geo.rows[6][0].fill(), CellFill::Upper, "width {w}");
        assert!(
            geo.rows
                .iter()
                .enumerate()
                .all(|(i, r)| i == 6 || r[0].fill() == CellFill::Empty)
        );
        // Right end: rows 6 and 7 whole.
        assert_eq!(geo.rows[6][w - 1].fill(), CellFill::Full, "width {w}");
        assert_eq!(geo.rows[7][w - 1].fill(), CellFill::Full, "width {w}");
    }
}

#[test]
fn ac7_widths_3_and_5_reach_the_same_ends_of_the_scenario_change() {
    let c = [change(2..4, 2..5)];
    // Width 3: the middle column is half way (exact), width 5 adds columns in between.
    assert_eq!(
        picture(&c, 0, 0, 6, 3),
        expect(3, 6, &[(2, "▓▓▓"), (3, "▓▓▓"), (4, " ▀▓")])
    );
    let w5 = picture(&c, 0, 0, 6, 5);
    assert!(w5[2].starts_with('▓') && w5[2].ends_with('▓'));
    assert!(w5[4].starts_with(' ') && w5[4].ends_with('▓'));
}

#[test]
fn ac8_change_entirely_below_the_view_produces_no_band() {
    let c = [change(20..22, 20..23)];
    let geo = band_geometry(&c, 0, 0, 10, 4);
    assert!(
        geo.rows
            .iter()
            .flatten()
            .all(|c| c.fill() == CellFill::Empty)
    );
    assert!(geo.left_underlines.is_empty() && geo.right_underlines.is_empty());
    // The first row below a view of 8 rows is already outside.
    let geo = band_geometry(&[change(8..9, 8..9)], 0, 0, 8, 4);
    assert!(
        geo.rows
            .iter()
            .flatten()
            .all(|c| c.fill() == CellFill::Empty)
    );
}

#[test]
fn ac8_change_entirely_above_the_view_produces_no_band() {
    let c = [change(2..4, 2..5)];
    let geo = band_geometry(&c, 30, 30, 10, 4);
    assert!(
        geo.rows
            .iter()
            .flatten()
            .all(|c| c.fill() == CellFill::Empty)
    );
    assert!(geo.left_underlines.is_empty() && geo.right_underlines.is_empty());
}

#[test]
fn ac8_right_end_below_the_view_clips_the_band_with_the_left_end_correct() {
    // Left rows 2..4, right rows 14..16, view of 10 rows, width 4: the edges move 8 half rows
    // per column, so column 1 is at rows 6 and 7 and columns 2 and 3 are below the view.
    let c = [change(2..4, 14..16)];
    let expected = expect(4, 10, &[(2, "▓   "), (3, "▓   "), (6, " ▓  "), (7, " ▓  ")]);
    assert_eq!(picture(&c, 0, 0, 10, 4), expected);
}

#[test]
fn ac8_left_end_above_the_view_clips_the_band_with_the_right_end_correct() {
    // Left lines 2..4 at offset 5 are rows -3..-1, right rows 4..6, width 4. Top edge in half
    // rows -6, -1.33, 3.33, 8 rounds to -6, -1, 3, 8; bottom -2, 2.67, 7.33, 12 rounds to
    // -2, 3, 7, 12.
    let c = [change(2..4, 4..6)];
    let expected = expect(
        4,
        8,
        &[
            (0, " ▓  "),
            (1, " ▀▄ "),
            (2, "  ▓ "),
            (3, "  ▀ "),
            (4, "   ▓"),
            (5, "   ▓"),
        ],
    );
    assert_eq!(picture(&c, 5, 0, 8, 4), expected);
}

#[test]
fn ac9_cells_record_the_kind_of_their_change() {
    for (c, kind) in [
        (change(2..4, 2..5), ChangeKind::Changed),
        (change(6..6, 6..8), ChangeKind::Added),
        (change(6..8, 6..6), ChangeKind::Removed),
    ] {
        let geo = band_geometry(&[c], 0, 0, 10, 4);
        let mut seen = 0;
        for cell in geo.rows.iter().flatten() {
            for half in [cell.upper, cell.lower].into_iter().flatten() {
                assert_eq!(half, kind);
                seen += 1;
            }
        }
        assert!(seen > 0, "{kind:?} drew nothing");
    }
}

#[test]
fn ac9_cell_fill_is_empty_upper_lower_or_full() {
    let k = Some(ChangeKind::Added);
    assert_eq!(
        BandCell {
            upper: None,
            lower: None
        }
        .fill(),
        CellFill::Empty
    );
    assert_eq!(
        BandCell {
            upper: k,
            lower: None
        }
        .fill(),
        CellFill::Upper
    );
    assert_eq!(
        BandCell {
            upper: None,
            lower: k
        }
        .fill(),
        CellFill::Lower
    );
    assert_eq!(BandCell { upper: k, lower: k }.fill(), CellFill::Full);
}

#[test]
fn ac10_same_inputs_give_the_same_output() {
    let c = [change(2..4, 3..5), change(6..6, 7..9)];
    let a = band_geometry(&c, 1, 0, 12, 5);
    let b = band_geometry(&c, 1, 0, 12, 5);
    assert_eq!(a, b);
}

#[test]
fn ac11_edges_interpolate_linearly_and_round_to_the_nearest_half_row() {
    // Width 6 (fifths): left rows 2..4 -> right rows 3..5. Top 4 + 2x/5 half rows: 4, 4.4,
    // 4.8, 5.2, 5.6, 6 rounds to 4, 4, 5, 5, 6, 6; bottom is 4 more: 8, 8, 9, 9, 10, 10.
    let c = [change(2..4, 3..5)];
    let expected = expect(6, 8, &[(2, "▓▓▄▄  "), (3, "▓▓▓▓▓▓"), (4, "  ▀▀▓▓")]);
    assert_eq!(picture(&c, 0, 0, 8, 6), expected);
}

#[test]
fn ac11_edges_interpolate_over_an_empty_side_end_too() {
    // Width 8 (sevenths), insertion: left end [12, 13) half rows, right end [12, 16). The
    // bottom edge is 13 + 3x/7: 13, 13.43, 13.86, 14.29, 14.71, 15.14, 15.57, 16, rounding to
    // 13, 13, 14, 14, 15, 15, 16, 16 half rows.
    let c = [change(6..6, 6..8)];
    let expected = expect(8, 10, &[(6, "▀▀▒▒▒▒▒▒"), (7, "    ▀▀▒▒")]);
    assert_eq!(picture(&c, 0, 0, 10, 8), expected);
}

#[test]
fn ac12_the_later_change_is_drawn_over_the_earlier_one() {
    // Hand-built overlapping ranges: rows 4 meet in the same cells; the later change wins.
    let earlier = change(2..5, 2..5);
    let later = change(4..6, 4..6);
    let later = Change {
        kind: ChangeKind::Removed,
        ..later
    };
    let expected = expect(4, 8, &[(2, "▓▓▓▓"), (3, "▓▓▓▓"), (4, "░░░░"), (5, "░░░░")]);
    assert_eq!(picture(&[earlier, later], 0, 0, 8, 4), expected);
}

#[test]
fn ac13_empty_side_end_is_half_a_row_thick_just_below_the_row_above_the_gap() {
    // Gap at line 3 on the left with the left pane scrolled by 1: the row above the gap is
    // row 1, so the end is the upper half of row 2 and nothing else in column 0.
    let c = [change(3..3, 3..5)];
    let geo = band_geometry(&c, 1, 0, 8, 4);
    for (r, row) in geo.rows.iter().enumerate() {
        let want = if r == 2 {
            CellFill::Upper
        } else {
            CellFill::Empty
        };
        assert_eq!(row[0].fill(), want, "row {r}");
    }
    assert_eq!(geo.left_underlines, vec![1]);
}

#[test]
fn ac14_edge_exactly_halfway_rounds_down_the_screen() {
    // Width 3, insertion: left end [12, 13) half rows, right end [12, 16). The middle column's
    // bottom edge is (13 + 16) / 2 = 14.5, which rounds to 15: the upper half of row 7.
    let c = [change(6..6, 6..8)];
    let expected = expect(3, 10, &[(6, "▀▒▒"), (7, " ▀▒")]);
    assert_eq!(picture(&c, 0, 0, 10, 3), expected);
}

#[test]
fn ac14_ties_on_both_edges_round_down_the_screen() {
    // Width 5 (quarters): left rows 2..4, right rows 3..5. Top 4, 4.5, 5, 5.5, 6 rounds to
    // 4, 5, 5, 6, 6; bottom 8, 8.5, 9, 9.5, 10 rounds to 8, 9, 9, 10, 10.
    let c = [change(2..4, 3..5)];
    let expected = expect(5, 8, &[(2, "▓▄▄  "), (3, "▓▓▓▓▓"), (4, " ▀▀▓▓")]);
    assert_eq!(picture(&c, 0, 0, 8, 5), expected);
}

#[test]
fn ac14_change_spanning_the_whole_view_is_clipped_across_the_gutter() {
    // Left lines 0..20 and right lines 2..30 at offset 5 both run from above a 6-row view to
    // below it: every cell of every column is a whole row of the change.
    let c = [change(0..20, 2..30)];
    for w in [3, 5] {
        let geo = band_geometry(&c, 5, 5, 6, w);
        assert_eq!(geo.rows.len(), 6);
        for cell in geo.rows.iter().flatten() {
            assert_eq!(cell.fill(), CellFill::Full, "width {w}");
            assert_eq!(cell.upper, Some(ChangeKind::Changed));
            assert_eq!(cell.lower, Some(ChangeKind::Changed));
        }
    }
}
