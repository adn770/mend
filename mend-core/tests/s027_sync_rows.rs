//! S027: sync-row mapping (D045, D063).
//!
//! The mapping takes the line diff of S025; tests build it by hand where the story gives
//! explicit ranges and with `diff_lines` where it gives texts. Expected values were computed
//! from the formula `c + (l - a) * (d - c) / (b - a)` and the equal-run shift, and the
//! `diff_lines` ranges were checked by running the real function (see the scenario tests).

use mend_core::compare::{
    Change, ChangeKind, LineDiff, Side, diff_lines, sync_line, sync_offset, sync_row,
};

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

fn diff(changes: Vec<Change>, left_lines: usize, right_lines: usize) -> LineDiff {
    LineDiff {
        changes,
        left_lines,
        right_lines,
        missing_final_newline: None,
    }
}

fn t(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

#[test]
fn ac1_sync_row_is_half_the_height_rounded_down() {
    assert_eq!(sync_row(20), 10);
    assert_eq!(sync_row(21), 10);
    assert_eq!(sync_row(1), 0);
    assert_eq!(sync_row(2), 1);
    assert_eq!(sync_row(3), 1);
}

#[test]
fn ac2_equal_run_shifts_by_the_difference_of_starts() {
    let d = diff_lines(
        &t(&["a", "b", "c", "d"]),
        &t(&["a", "b", "X", "Y", "Z", "c", "d"]),
    );
    assert_eq!(sync_line(&d, Side::Left, 3), 6);
    assert_eq!(sync_line(&d, Side::Left, 2), 5);
    assert_eq!(sync_line(&d, Side::Left, 0), 0);
    assert_eq!(sync_line(&d, Side::Left, 1), 1);
}

#[test]
fn ac2_unchanged_file_maps_every_line_to_itself() {
    let d = diff(vec![], 30, 30);
    for line in 0..30 {
        assert_eq!(sync_line(&d, Side::Left, line), line);
        assert_eq!(sync_line(&d, Side::Right, line), line);
    }
}

#[test]
fn ac2_equal_run_after_a_shrinking_change_shifts_negatively() {
    // left 10 lines, right 7: left [5, 8) removed, then equal left [8, 10) = right [5, 7).
    let d = diff(vec![change(5..8, 5..5)], 10, 7);
    assert_eq!(sync_line(&d, Side::Left, 8), 5);
    assert_eq!(sync_line(&d, Side::Left, 9), 6);
    assert_eq!(sync_line(&d, Side::Left, 4), 4);
}

#[test]
fn ac3_change_interpolates_proportionally_rounding_down() {
    let d = diff(vec![change(2..4, 2..7)], 10, 13);
    assert_eq!(sync_line(&d, Side::Left, 2), 2);
    assert_eq!(sync_line(&d, Side::Left, 3), 4);
}

#[test]
fn ac3_change_with_offset_start_and_larger_driving_range() {
    // left [3, 8) against right [10, 12): 10 + (l - 3) * 2 / 5.
    let d = diff(vec![change(3..8, 10..12)], 20, 29);
    let got: Vec<usize> = (3..8).map(|l| sync_line(&d, Side::Left, l)).collect();
    assert_eq!(got, vec![10, 10, 10, 11, 11]);
}

#[test]
fn ac4_deletion_maps_every_line_to_the_line_after_the_gap() {
    let d = diff(vec![change(5..8, 5..5)], 10, 7);
    assert_eq!(sync_line(&d, Side::Left, 5), 5);
    assert_eq!(sync_line(&d, Side::Left, 6), 5);
    assert_eq!(sync_line(&d, Side::Left, 7), 5);
}

#[test]
fn ac4_gap_after_the_first_lines_maps_to_c() {
    // left [2, 4) against nothing at right line 6.
    let d = diff(vec![change(2..4, 6..6)], 8, 8);
    assert_eq!(sync_line(&d, Side::Left, 2), 6);
    assert_eq!(sync_line(&d, Side::Left, 3), 6);
}

#[test]
fn ac5_offset_is_the_mapped_line_minus_the_sync_row() {
    // unchanged 100 lines, view of 20: line 50 maps to 50, offset 40.
    let d = diff(vec![], 100, 100);
    assert_eq!(sync_offset(&d, Side::Left, 50, 20), 40);
    // view of 21: sync row still 10.
    assert_eq!(sync_offset(&d, Side::Left, 50, 21), 40);
    // view of 1: sync row 0, offset equals the mapped line.
    assert_eq!(sync_offset(&d, Side::Left, 50, 1), 50);
}

#[test]
fn ac5_offset_uses_the_mapped_line_inside_a_change() {
    // left [20, 24) against right [20, 40): line 22 maps to 20 + 2 * 20 / 4 = 30.
    let d = diff(vec![change(20..24, 20..40)], 60, 76);
    assert_eq!(sync_line(&d, Side::Left, 22), 30);
    assert_eq!(sync_offset(&d, Side::Left, 22, 20), 20);
}

#[test]
fn ac6_offset_is_zero_near_the_top() {
    let d = diff(vec![change(2..4, 2..7)], 10, 13);
    // scenario: left line 3 on the sync row of a 20-row view maps to 4, offset clamped at 0.
    assert_eq!(sync_line(&d, Side::Left, 3), 4);
    assert_eq!(sync_offset(&d, Side::Left, 3, 20), 0);
    assert_eq!(sync_offset(&d, Side::Left, 0, 20), 0);
}

#[test]
fn ac6_offset_stops_at_lines_minus_height_near_the_end() {
    // left 100 lines, right 105: five lines added at the end of the right file.
    let d = diff(vec![change(100..100, 100..105)], 100, 105);
    assert_eq!(sync_offset(&d, Side::Left, 99, 20), 85);
    assert_eq!(sync_offset(&d, Side::Left, 95, 20), 85);
    // just short of the clamp: line 94 maps to 94, offset 84.
    assert_eq!(sync_offset(&d, Side::Left, 94, 20), 84);
}

#[test]
fn ac6_file_shorter_than_the_view_gets_zero() {
    let d = diff(vec![], 50, 8);
    assert_eq!(sync_offset(&d, Side::Left, 30, 20), 0);
    let d = diff(vec![], 20, 20);
    assert_eq!(sync_offset(&d, Side::Left, 19, 20), 0);
}

#[test]
fn ac7_right_pane_drives_with_sides_exchanged() {
    let d = diff_lines(
        &t(&["a", "b", "c", "d"]),
        &t(&["a", "b", "X", "Y", "Z", "c", "d"]),
    );
    assert_eq!(sync_line(&d, Side::Right, 6), 3);
    assert_eq!(sync_line(&d, Side::Right, 5), 2);
    // right lines of the added change all map to the left line just after the gap.
    for line in 2..5 {
        assert_eq!(sync_line(&d, Side::Right, line), 2);
    }
}

#[test]
fn ac7_right_driving_interpolates_in_a_change() {
    // right [2, 7) against left [2, 4): 2 + (l - 2) * 2 / 5.
    let d = diff(vec![change(2..4, 2..7)], 10, 13);
    let got: Vec<usize> = (2..7).map(|l| sync_line(&d, Side::Right, l)).collect();
    assert_eq!(got, vec![2, 2, 2, 3, 3]);
}

#[test]
fn ac7_right_driving_offset_clamps_on_the_left_file() {
    let d = diff(vec![change(100..100, 100..105)], 100, 105);
    // right line 104 maps to the left gap line 100, past the last line 99: clamped to 99,
    // offset 89, then clamped to 100 - 20 = 80.
    assert_eq!(sync_offset(&d, Side::Right, 104, 20), 80);
    assert_eq!(sync_offset(&d, Side::Right, 50, 20), 40);
}

#[test]
fn ac8_result_depends_only_on_the_listed_inputs() {
    // left 20 lines, right 21: left [2, 4) against right [2, 7), left [8, 11) against right
    // [11, 12); the equal runs are left [4, 8) = right [7, 11) and left [11, 20) = right [12, 21).
    let d = diff(vec![change(2..4, 2..7), change(8..11, 11..12)], 20, 21);
    let lines: Vec<usize> = (0..20).map(|l| sync_line(&d, Side::Left, l)).collect();
    let offsets: Vec<usize> = (0..20).map(|l| sync_offset(&d, Side::Left, l, 6)).collect();
    assert_eq!(
        lines,
        vec![
            0, 1, 2, 4, 7, 8, 9, 10, 11, 11, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20
        ]
    );
    assert_eq!(
        offsets,
        vec![
            0, 0, 0, 1, 4, 5, 6, 7, 8, 8, 8, 9, 10, 11, 12, 13, 14, 15, 15, 15
        ]
    );
    // neither the missing-final-newline marker nor the driving file's line count is read.
    let mut marked = d.clone();
    marked.missing_final_newline = Some(Side::Right);
    marked.left_lines = 500;
    for line in 0..20 {
        assert_eq!(sync_line(&marked, Side::Left, line), lines[line]);
        assert_eq!(sync_offset(&marked, Side::Left, line, 6), offsets[line]);
    }
}

#[test]
fn ac9_mapping_returns_a_whole_line_rounded_down() {
    // 2 + 1 * 5 / 2 = 4.5 -> 4 (a whole line, never rounded up).
    let d = diff(vec![change(2..4, 2..7)], 10, 13);
    assert_eq!(sync_line(&d, Side::Left, 3), 4);
    // 0 + 1 * 3 / 4 = 0.75 -> 0.
    let d = diff(vec![change(0..4, 0..3)], 8, 7);
    assert_eq!(sync_line(&d, Side::Left, 1), 0);
    assert_eq!(sync_line(&d, Side::Left, 3), 2);
}

#[test]
fn ac10_mapped_line_beyond_the_last_line_is_clamped() {
    // left a b c, right a: left [1, 3) removed at the end; the gap line 1 is past right's end.
    let d = diff_lines(&t(&["a", "b", "c"]), &t(&["a"]));
    assert_eq!(sync_line(&d, Side::Left, 1), 0);
    assert_eq!(sync_line(&d, Side::Left, 2), 0);
    assert_eq!(sync_offset(&d, Side::Left, 2, 20), 0);
}

#[test]
fn ac10_mapped_line_past_the_end_is_clamped_with_a_one_row_view() {
    // the mapped line is clamped to the last line (99); the offset clamp then agrees (99).
    let d = diff(vec![change(100..105, 100..100)], 105, 100);
    assert_eq!(sync_line(&d, Side::Left, 102), 99);
    assert_eq!(sync_offset(&d, Side::Left, 102, 1), 99);
}

#[test]
fn ac10_empty_other_text_gets_offset_zero() {
    let d = diff_lines(&t(&["a", "b", "c"]), "");
    assert_eq!(sync_line(&d, Side::Left, 1), 0);
    assert_eq!(sync_offset(&d, Side::Left, 1, 20), 0);
    assert_eq!(sync_offset(&d, Side::Left, 1, 1), 0);
    let d = diff_lines("", &t(&["a", "b", "c"]));
    assert_eq!(sync_line(&d, Side::Right, 2), 0);
    assert_eq!(sync_offset(&d, Side::Right, 2, 20), 0);
}

#[test]
fn ac2_equal_runs_between_and_after_two_changes_carry_both_shifts() {
    // left 20 lines, right 21: left [2, 4) against right [2, 7), left [8, 11) against right
    // [11, 12).
    let d = diff(vec![change(2..4, 2..7), change(8..11, 11..12)], 20, 21);
    // the equal run between the changes: left [4, 8) = right [7, 11).
    assert_eq!(sync_line(&d, Side::Left, 4), 7);
    assert_eq!(sync_line(&d, Side::Left, 7), 10);
    // inside the second change: 11 + (l - 8) * 1 / 3.
    assert_eq!(sync_line(&d, Side::Left, 8), 11);
    assert_eq!(sync_line(&d, Side::Left, 10), 11);
    // the equal run after the last change: left [11, 20) = right [12, 21).
    assert_eq!(sync_line(&d, Side::Left, 11), 12);
    assert_eq!(sync_line(&d, Side::Left, 19), 20);
}

#[test]
fn ac7_right_driving_across_two_changes() {
    let d = diff(vec![change(2..4, 2..7), change(8..11, 11..12)], 20, 21);
    // right [2, 7) against left [2, 4): 2 + (l - 2) * 2 / 5.
    assert_eq!(sync_line(&d, Side::Right, 6), 3);
    // the equal run between the changes: right [7, 11) = left [4, 8).
    assert_eq!(sync_line(&d, Side::Right, 7), 4);
    assert_eq!(sync_line(&d, Side::Right, 10), 7);
    // right [11, 12) against left [8, 11): its only line maps to 8.
    assert_eq!(sync_line(&d, Side::Right, 11), 8);
    // the equal run after the last change: right [12, 21) = left [11, 20).
    assert_eq!(sync_line(&d, Side::Right, 12), 11);
    assert_eq!(sync_line(&d, Side::Right, 20), 19);
}

#[test]
fn ac10_driving_line_at_or_past_the_driving_file_end_is_clamped() {
    // left 10 lines, right 13: the equal run after the change shifts by 3, so left lines 10
    // and beyond map past right's last line 12 and are clamped to it.
    let d = diff(vec![change(2..4, 2..7)], 10, 13);
    assert_eq!(sync_line(&d, Side::Left, 9), 12);
    assert_eq!(sync_line(&d, Side::Left, 10), 12);
    assert_eq!(sync_line(&d, Side::Left, 40), 12);
    assert_eq!(sync_offset(&d, Side::Left, 40, 4), 9);
    let d = diff(vec![], 10, 10);
    assert_eq!(sync_line(&d, Side::Right, 10), 9);
    assert_eq!(sync_offset(&d, Side::Right, 10, 4), 6);
}

#[test]
fn ac10_line_clamp_applies_before_the_offset_clamp_with_height_zero() {
    // a view of height 0 has sync row 0 and offset limit lines - 0: only clamping the mapped
    // line first to the last line (99) keeps the offset off 100.
    let d = diff(vec![change(100..105, 100..100)], 105, 100);
    assert_eq!(sync_row(0), 0);
    assert_eq!(sync_line(&d, Side::Left, 102), 99);
    assert_eq!(sync_offset(&d, Side::Left, 102, 0), 99);
    assert_eq!(sync_offset(&d, Side::Left, 50, 0), 50);
    let d = diff_lines(&t(&["a", "b", "c"]), "");
    assert_eq!(sync_offset(&d, Side::Left, 1, 0), 0);
}
