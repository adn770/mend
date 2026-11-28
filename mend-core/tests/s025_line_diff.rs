//! S025: the line diff and the change list (D026, D043, D046, D063).
//!
//! Texts are written as lines joined with `\n` by `t`, with a final newline; `ranges` reduces a
//! diff to `(left, right)` pairs so each test reads as the expected change list. Expected values
//! for the Histogram and post-processing cases were checked against imara-diff 0.2 itself.

use mend_core::compare::{Change, ChangeKind, LineDiff, Segment, Side, diff_lines};
use std::ops::Range;

/// The text of `lines`, each ended by `\n`.
fn t(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

fn diff(left: &[&str], right: &[&str]) -> LineDiff {
    diff_lines(&t(left), &t(right))
}

fn ranges(d: &LineDiff) -> Vec<(Range<usize>, Range<usize>)> {
    d.changes
        .iter()
        .map(|c| (c.left.clone(), c.right.clone()))
        .collect()
}

fn kinds(d: &LineDiff) -> Vec<ChangeKind> {
    d.changes.iter().map(|c| c.kind).collect()
}

// AC1

#[test]
fn ac1_one_changed_line_has_ranges_on_both_sides() {
    let d = diff(&["a", "b", "c"], &["a", "B", "c"]);
    assert_eq!(
        d.changes,
        vec![Change {
            left: 1..2,
            right: 1..2,
            kind: ChangeKind::Changed
        }]
    );
}

#[test]
fn ac1_changes_come_in_file_order_with_runs_of_lines() {
    let d = diff(
        &["a", "b", "c", "d", "e", "f", "g"],
        &["a", "X", "Y", "d", "e", "Z", "g"],
    );
    assert_eq!(ranges(&d), vec![(1..3, 1..3), (5..6, 5..6)]);
}

#[test]
fn ac1_changed_run_of_different_lengths_keeps_each_side_length() {
    let d = diff(&["a", "b", "c", "d"], &["a", "X", "d"]);
    assert_eq!(ranges(&d), vec![(1..3, 1..2)]);
}

// AC2

#[test]
fn ac2_identical_texts_have_no_changes() {
    let d = diff(&["a", "b", "c"], &["a", "b", "c"]);
    assert!(d.changes.is_empty());
}

#[test]
fn ac2_a_text_compared_with_itself_has_no_changes() {
    let text = t(&["fn main() {", "    run();", "}"]);
    assert!(diff_lines(&text, &text).changes.is_empty());
}

// AC3

#[test]
fn ac3_a_single_equal_line_separates_two_changes() {
    let d = diff(&["a", "b", "c", "d"], &["a", "X", "c", "Y"]);
    assert_eq!(ranges(&d), vec![(1..2, 1..2), (3..4, 3..4)]);
}

#[test]
fn ac3_adjacent_differing_lines_are_one_change() {
    let d = diff(&["a", "b", "c", "d"], &["a", "X", "Y", "d"]);
    assert_eq!(ranges(&d), vec![(1..3, 1..3)]);
}

#[test]
fn ac3_no_two_changes_touch_on_either_side() {
    let d = diff(
        &["a", "b", "c", "d", "e", "f", "g", "h"],
        &["a", "X", "c", "d", "Y", "Z", "g", "h", "W"],
    );
    assert!(d.changes.len() >= 2);
    for pair in d.changes.windows(2) {
        // At least one equal line lies between two changes, on both sides.
        assert!(pair[0].left.end < pair[1].left.start);
        assert!(pair[0].right.end < pair[1].right.start);
    }
}

// AC4

#[test]
fn ac4_changed_has_both_ranges_non_empty() {
    let d = diff(&["a", "b"], &["a", "B"]);
    assert_eq!(kinds(&d), vec![ChangeKind::Changed]);
    assert!(!d.changes[0].left.is_empty());
    assert!(!d.changes[0].right.is_empty());
}

#[test]
fn ac4_inserted_lines_are_added_with_an_empty_left_range() {
    let d = diff(&["a", "b"], &["a", "new", "b"]);
    assert_eq!(ranges(&d), vec![(1..1, 1..2)]);
    assert_eq!(kinds(&d), vec![ChangeKind::Added]);
}

#[test]
fn ac4_removed_lines_are_removed_with_an_empty_right_range() {
    let d = diff(&["a", "old", "b"], &["a", "b"]);
    assert_eq!(ranges(&d), vec![(1..2, 1..1)]);
    assert_eq!(kinds(&d), vec![ChangeKind::Removed]);
}

// AC5

#[test]
fn ac5_histogram_grouping_is_used() {
    // Myers groups this pair as [(0..2, 0..4), (5..8, 7..7)]; Histogram as below.
    let d = diff(
        &["b", "b", "b", "b", "a", "a", "b", "c"],
        &["c", "c", "c", "c", "b", "b", "a"],
    );
    assert_eq!(ranges(&d), vec![(0..7, 0..0), (8..8, 1..7)]);
}

// AC6

/// Walks the segments checking they are contiguous and end at the line counts.
fn assert_covers(d: &LineDiff) {
    let (mut l, mut r) = (0, 0);
    let mut last_was_equal = false;
    for seg in d.segments() {
        match seg {
            Segment::Equal { left, right } => {
                assert_eq!((left.start, right.start), (l, r));
                assert_eq!(left.len(), right.len());
                assert!(!left.is_empty());
                assert!(!last_was_equal, "two equal runs in a row");
                (l, r) = (left.end, right.end);
                last_was_equal = true;
            }
            Segment::Change(c) => {
                assert_eq!((c.left.start, c.right.start), (l, r));
                (l, r) = (c.left.end, c.right.end);
                last_was_equal = false;
            }
        }
    }
    assert_eq!((l, r), (d.left_lines, d.right_lines));
}

#[test]
fn ac6_segments_are_the_equal_runs_and_the_change() {
    let d = diff(&["a", "b", "c"], &["a", "B", "c"]);
    assert_eq!(
        d.segments(),
        vec![
            Segment::Equal {
                left: 0..1,
                right: 0..1
            },
            Segment::Change(Change {
                left: 1..2,
                right: 1..2,
                kind: ChangeKind::Changed
            }),
            Segment::Equal {
                left: 2..3,
                right: 2..3
            },
        ]
    );
}

#[test]
fn ac6_segments_cover_both_texts_exactly_once() {
    let cases: [(&[&str], &[&str]); 5] = [
        (&["a", "b", "c", "d"], &["a", "X", "c", "Y"]),
        (&["a", "b"], &["a", "new", "b"]),
        (&["x", "a", "b"], &["a", "b", "y", "z"]),
        (&["a", "b", "c"], &["a", "b", "c"]),
        (&[], &["a", "b"]),
    ];
    for (l, r) in cases {
        let d = diff(l, r);
        assert_eq!((d.left_lines, d.right_lines), (l.len(), r.len()));
        assert_covers(&d);
    }
}

#[test]
fn ac6_identical_texts_are_one_equal_run() {
    let d = diff(&["a", "b"], &["a", "b"]);
    assert_eq!(
        d.segments(),
        vec![Segment::Equal {
            left: 0..2,
            right: 0..2
        }]
    );
}

// AC7

#[test]
fn ac7_diffing_again_with_an_edited_right_text_follows_the_edit() {
    let left = t(&["a", "b", "c"]);
    let first = diff_lines(&left, &t(&["a", "B", "c"]));
    assert_eq!(ranges(&first), vec![(1..2, 1..2)]);
    let second = diff_lines(&left, &t(&["a", "b", "C"]));
    assert_eq!(ranges(&second), vec![(2..3, 2..3)]);
    let healed = diff_lines(&left, &left);
    assert!(healed.changes.is_empty());
}

#[test]
fn ac7_the_same_inputs_give_the_same_result() {
    let (l, r) = (t(&["a", "b", "c", "d"]), t(&["a", "X", "c", "Y"]));
    assert_eq!(diff_lines(&l, &r), diff_lines(&l, &r));
}

// AC8

/// Changes at lines 1 and 4 on both sides (`a X c d Y f` against `a b c d e f`).
fn two_changes() -> LineDiff {
    diff(
        &["a", "b", "c", "d", "e", "f"],
        &["a", "X", "c", "d", "Y", "f"],
    )
}

#[test]
fn ac8_a_line_inside_a_change_returns_that_change() {
    let d = two_changes();
    assert_eq!(ranges(&d), vec![(1..2, 1..2), (4..5, 4..5)]);
    assert_eq!(d.change_at(Side::Left, 1), Some(0));
    assert_eq!(d.change_at(Side::Right, 4), Some(1));
}

#[test]
fn ac8_a_line_in_the_equal_run_between_changes_returns_the_first() {
    let d = two_changes();
    assert_eq!(d.change_at(Side::Left, 2), Some(0));
    assert_eq!(d.change_at(Side::Left, 3), Some(0));
    assert_eq!(d.change_at(Side::Right, 3), Some(0));
}

#[test]
fn ac8_a_line_before_the_first_change_returns_none() {
    let d = two_changes();
    assert_eq!(d.change_at(Side::Left, 0), None);
    assert_eq!(d.change_at(Side::Right, 0), None);
}

#[test]
fn ac8_a_line_after_the_last_change_returns_the_last() {
    let d = two_changes();
    assert_eq!(d.change_at(Side::Left, 5), Some(1));
    assert_eq!(d.change_at(Side::Right, 5), Some(1));
}

#[test]
fn ac8_a_file_without_changes_returns_none() {
    let d = diff(&["a", "b"], &["a", "b"]);
    assert_eq!(d.change_at(Side::Left, 0), None);
    assert_eq!(d.change_at(Side::Right, 1), None);
}

#[test]
fn ac8_each_side_uses_its_own_line_numbers() {
    // The right side has two extra lines in the first change, shifting the second.
    let d = diff(
        &["a", "b", "c", "d", "e"],
        &["a", "X", "Y", "Z", "c", "d", "W"],
    );
    assert_eq!(ranges(&d), vec![(1..2, 1..4), (4..5, 6..7)]);
    // Left line 3 and right line 5 are both in the equal run after the first change.
    assert_eq!(d.change_at(Side::Left, 3), Some(0));
    assert_eq!(d.change_at(Side::Right, 5), Some(0));
    // Right line 4 is the first equal line after the first change; left line 4 starts the second.
    assert_eq!(d.change_at(Side::Right, 4), Some(0));
    assert_eq!(d.change_at(Side::Left, 4), Some(1));
    assert_eq!(d.change_at(Side::Right, 6), Some(1));
}

#[test]
fn ac8_a_line_past_the_end_returns_the_last_change() {
    let d = two_changes();
    assert_eq!(d.change_at(Side::Left, 99), Some(1));
    assert_eq!(d.change_at(Side::Right, 99), Some(1));
}

#[test]
fn ac8_an_empty_range_ends_before_the_line_at_its_position() {
    // An added change has the empty left range 1..1: it lies between left lines 0 and 1, so it
    // ends before left line 1 and left line 0 is before it.
    let d = diff(&["a", "b"], &["a", "new", "b"]);
    assert_eq!(ranges(&d), vec![(1..1, 1..2)]);
    assert_eq!(d.change_at(Side::Left, 0), None);
    assert_eq!(d.change_at(Side::Left, 1), Some(0));
    // A removed change has the empty right range 1..1, read the same way on the right.
    let d = diff(&["a", "old", "b"], &["a", "b"]);
    assert_eq!(ranges(&d), vec![(1..2, 1..1)]);
    assert_eq!(d.change_at(Side::Right, 0), None);
    assert_eq!(d.change_at(Side::Right, 1), Some(0));
}

#[test]
fn ac8_an_empty_range_at_the_start_ends_before_line_0() {
    // A gap at 0..0 lies before left line 0, so no line on that side is before the first change.
    let d = diff(&["a", "b"], &["new", "a", "b"]);
    assert_eq!(ranges(&d), vec![(0..0, 0..1)]);
    assert_eq!(d.change_at(Side::Left, 0), Some(0));
    assert_eq!(d.change_at(Side::Right, 0), Some(0));
}

// AC9

#[test]
fn ac9_insert_at_the_start() {
    let d = diff(&["a", "b", "c"], &["new", "a", "b", "c"]);
    assert_eq!(ranges(&d), vec![(0..0, 0..1)]);
}

#[test]
fn ac9_insert_in_the_middle() {
    let d = diff(&["a", "b", "c"], &["a", "b", "new", "c"]);
    assert_eq!(ranges(&d), vec![(2..2, 2..3)]);
}

#[test]
fn ac9_insert_at_the_end() {
    let d = diff(&["a", "b", "c"], &["a", "b", "c", "new"]);
    assert_eq!(ranges(&d), vec![(3..3, 3..4)]);
}

#[test]
fn ac9_delete_at_the_start() {
    let d = diff(&["old", "a", "b", "c"], &["a", "b", "c"]);
    assert_eq!(ranges(&d), vec![(0..1, 0..0)]);
}

#[test]
fn ac9_delete_in_the_middle() {
    let d = diff(&["a", "b", "old", "c"], &["a", "b", "c"]);
    assert_eq!(ranges(&d), vec![(2..3, 2..2)]);
}

#[test]
fn ac9_delete_at_the_end() {
    let d = diff(&["a", "b", "c", "old"], &["a", "b", "c"]);
    assert_eq!(ranges(&d), vec![(3..4, 3..3)]);
}

// AC10

#[test]
fn ac10_empty_left_makes_the_right_one_added_change() {
    let d = diff_lines("", &t(&["a", "b", "c"]));
    assert_eq!(
        d.changes,
        vec![Change {
            left: 0..0,
            right: 0..3,
            kind: ChangeKind::Added
        }]
    );
}

#[test]
fn ac10_empty_right_makes_the_left_one_removed_change() {
    let d = diff_lines(&t(&["a", "b", "c"]), "");
    assert_eq!(
        d.changes,
        vec![Change {
            left: 0..3,
            right: 0..0,
            kind: ChangeKind::Removed
        }]
    );
}

#[test]
fn ac10_two_empty_texts_have_no_change() {
    let d = diff_lines("", "");
    assert!(d.changes.is_empty());
    assert_eq!((d.left_lines, d.right_lines), (0, 0));
}

#[test]
fn ac10_a_single_blank_line_against_an_empty_text_is_one_removed_change() {
    let d = diff_lines("\n", "");
    assert_eq!((d.left_lines, d.right_lines), (1, 0));
    assert_eq!(ranges(&d), vec![(0..1, 0..0)]);
    assert_eq!(kinds(&d), vec![ChangeKind::Removed]);
}

// AC11

#[test]
fn ac11_a_final_newline_adds_no_last_line() {
    let d = diff_lines("a\nb\n", "a\nb\n");
    assert_eq!((d.left_lines, d.right_lines), (2, 2));
    let d = diff_lines("a\nb", "a\nb");
    assert_eq!((d.left_lines, d.right_lines), (2, 2));
}

#[test]
fn ac11_texts_differing_only_in_the_final_newline_have_no_changes() {
    assert!(diff_lines("a\nb\n", "a\nb").changes.is_empty());
    assert!(diff_lines("a\nb", "a\nb\n").changes.is_empty());
}

#[test]
fn ac11_a_blank_last_line_still_counts_as_a_line() {
    let d = diff_lines("a\n\n", "a\n");
    assert_eq!((d.left_lines, d.right_lines), (2, 1));
    assert_eq!(ranges(&d), vec![(1..2, 1..1)]);
    assert_eq!(kinds(&d), vec![ChangeKind::Removed]);
}

#[test]
fn ac11_a_change_in_the_last_line_is_found_without_final_newlines() {
    let d = diff_lines("a\nb", "a\nB");
    assert_eq!(ranges(&d), vec![(1..2, 1..2)]);
}

// AC12

#[test]
fn ac12_left_lacking_the_final_newline_is_reported() {
    let d = diff_lines("a\nb", "a\nb\n");
    assert_eq!(d.missing_final_newline, Some(Side::Left));
}

#[test]
fn ac12_right_lacking_the_final_newline_is_reported() {
    let d = diff_lines("a\nb\n", "a\nb");
    assert_eq!(d.missing_final_newline, Some(Side::Right));
}

#[test]
fn ac12_both_ending_with_a_newline_reports_nothing() {
    assert_eq!(diff_lines("a\n", "a\n").missing_final_newline, None);
}

#[test]
fn ac12_both_lacking_the_final_newline_reports_nothing() {
    assert_eq!(diff_lines("a", "a").missing_final_newline, None);
    assert_eq!(diff_lines("a", "b").missing_final_newline, None);
}

#[test]
fn ac12_the_note_does_not_depend_on_other_differences() {
    let d = diff_lines("a\nb", "a\nX\n");
    assert_eq!(d.missing_final_newline, Some(Side::Left));
    assert_eq!(ranges(&d), vec![(1..2, 1..2)]);
}

// AC13

#[test]
fn ac13_an_ambiguous_insertion_slides_to_the_indentation_boundary() {
    // Raw Histogram places the inserted block after the opening `{` of the second block
    // (5..5 against 5..9); post-processing moves it before that block (4..4 against 4..8).
    let d = diff(
        &["{", " a", "}", "", "{", " b", "}"],
        &["{", " a", "}", "", "{", " c", "}", "", "{", " b", "}"],
    );
    assert_eq!(ranges(&d), vec![(4..4, 4..8)]);
    assert_eq!(kinds(&d), vec![ChangeKind::Added]);
}

#[test]
fn ac13_hunks_joined_by_post_processing_are_one_change() {
    // Raw Histogram gives three hunks, (0..0, 0..3), (1..2, 4..4) and (3..6, 5..5);
    // post-processing slides the second against the first, which makes them one change.
    let d = diff(&["}", "}", "x", "x", "x", ""], &["{", "{", " a", "}", "x"]);
    assert_eq!(ranges(&d), vec![(0..1, 0..3), (3..6, 5..5)]);
    assert_eq!(kinds(&d), vec![ChangeKind::Changed, ChangeKind::Removed]);
}
