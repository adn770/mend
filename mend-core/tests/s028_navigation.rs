//! S028: change navigation, counter and take/put replacement (D046, D042, D013, D063).
//!
//! Diffs are built by hand where a test needs exact ranges and with `diff_lines` where it gives
//! texts; the ranges `diff_lines` yields for each text below were checked by running it.

use std::ops::Range;

use mend_core::compare::{
    Change, ChangeKind, LineDiff, Navigation, Refusal, Replacement, RightSide, Side, Stay,
    change_counter, diff_lines, next_change, previous_change, take_change, take_conflict_block,
};

fn change(left: Range<usize>, right: Range<usize>) -> Change {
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

fn diff_of(left: &[&str], right: &[&str]) -> LineDiff {
    diff_lines(&t(left), &t(right))
}

/// Applies a replacement to the right lines, as the editor would.
fn apply(right: &[&str], r: &Replacement) -> Vec<String> {
    let mut out: Vec<String> = right.iter().map(|s| s.to_string()).collect();
    out.splice(r.range.clone(), r.lines.clone());
    out
}

/// The cursor goes to `line` and `change` becomes the current change.
fn moved(line: usize, change: usize) -> Navigation {
    Navigation::Moved { line, change }
}

fn as_strs(lines: &[String]) -> Vec<&str> {
    lines.iter().map(String::as_str).collect()
}

/// Ten lines with changes at lines 2 and 8 (one line each) on both sides.
fn two_changes() -> LineDiff {
    diff(vec![change(2..3, 2..3), change(8..9, 8..9)], 10, 10)
}

/// Ten lines with a two-line change at 2..4 and a one-line change at 8..9 on both sides.
fn multi_line_changes() -> LineDiff {
    diff(vec![change(2..4, 2..4), change(8..9, 8..9)], 10, 10)
}

// AC1

#[test]
fn ac1_next_change_from_equal_line_goes_to_next_change() {
    let d = two_changes();
    assert_eq!(next_change(&d, Side::Left, 5, None), moved(8, 1));
    assert_eq!(next_change(&d, Side::Right, 5, None), moved(8, 1));
    assert_eq!(next_change(&d, Side::Left, 0, None), moved(2, 0));
    assert_eq!(next_change(&d, Side::Left, 1, None), moved(2, 0));
}

#[test]
fn ac1_next_change_from_a_change_goes_to_the_one_after_it() {
    let d = multi_line_changes();
    assert_eq!(next_change(&d, Side::Left, 2, None), moved(8, 1));
    assert_eq!(next_change(&d, Side::Left, 3, None), moved(8, 1));
}

#[test]
fn ac1_previous_change_from_equal_line_goes_to_last_change_before_it() {
    let d = two_changes();
    assert_eq!(previous_change(&d, Side::Left, 5, None), moved(2, 0));
    assert_eq!(previous_change(&d, Side::Left, 9, None), moved(8, 1));
    assert_eq!(previous_change(&d, Side::Right, 6, None), moved(2, 0));
}

#[test]
fn ac1_targets_are_on_the_focused_side() {
    // Left has two lines where right has one: the starts differ after the first change.
    let d = diff(vec![change(1..3, 1..2), change(6..7, 5..6)], 8, 7);
    assert_eq!(next_change(&d, Side::Left, 3, None), moved(6, 1));
    assert_eq!(next_change(&d, Side::Right, 3, None), moved(5, 1));
}

#[test]
fn ac1_navigation_from_beyond_the_last_line() {
    let d = two_changes();
    assert_eq!(previous_change(&d, Side::Left, 50, None), moved(8, 1));
    assert_eq!(
        next_change(&d, Side::Left, 50, None),
        Navigation::Stayed(Stay::LastChange)
    );
}

// AC2

#[test]
fn ac2_change_without_focused_lines_targets_the_row_above_the_gap() {
    // left a..f, right a,d,e,f: b and c are missing on the right; gap at right line 1.
    let d = diff_of(&["a", "b", "c", "d", "e", "f"], &["a", "d", "e", "f"]);
    assert_eq!(d.changes, vec![change(1..3, 1..1)]);
    assert_eq!(previous_change(&d, Side::Right, 3, None), moved(0, 0));
    // The same change on the left side has lines: its first line.
    assert_eq!(previous_change(&d, Side::Left, 4, None), moved(1, 0));
}

#[test]
fn ac2_next_change_targets_the_row_above_a_later_gap() {
    // Gap at right line 3: the row above is 2.
    let d = diff_of(&["a", "b", "c", "d", "e"], &["a", "b", "c", "e"]);
    assert_eq!(d.changes, vec![change(3..4, 3..3)]);
    assert_eq!(next_change(&d, Side::Right, 0, None), moved(2, 0));
}

#[test]
fn ac2_gap_at_the_start_of_the_file_targets_row_0() {
    let d = diff_of(&["x", "a", "b"], &["a", "b"]);
    assert_eq!(d.changes, vec![change(0..1, 0..0)]);
    assert_eq!(previous_change(&d, Side::Right, 1, None), moved(0, 0));
}

// AC3

#[test]
fn ac3_next_change_at_the_last_change_stays_with_message() {
    let d = two_changes();
    assert_eq!(
        next_change(&d, Side::Left, 8, None),
        Navigation::Stayed(Stay::LastChange)
    );
    // After the last change, on an equal line, there is no next change either.
    assert_eq!(
        next_change(&d, Side::Left, 9, None),
        Navigation::Stayed(Stay::LastChange)
    );
}

#[test]
fn ac3_previous_change_at_the_first_change_stays_with_message() {
    let d = two_changes();
    assert_eq!(
        previous_change(&d, Side::Left, 2, None),
        Navigation::Stayed(Stay::FirstChange)
    );
    // Before the first change, on an equal line, there is no previous change either.
    assert_eq!(
        previous_change(&d, Side::Left, 1, None),
        Navigation::Stayed(Stay::FirstChange)
    );
}

// AC4

#[test]
fn ac4_no_changes_gives_no_changes_message() {
    let d = diff(vec![], 5, 5);
    assert_eq!(
        next_change(&d, Side::Left, 2, None),
        Navigation::Stayed(Stay::NoChanges)
    );
    assert_eq!(
        previous_change(&d, Side::Left, 2, None),
        Navigation::Stayed(Stay::NoChanges)
    );
    assert_eq!(
        next_change(&d, Side::Right, 0, None),
        Navigation::Stayed(Stay::NoChanges)
    );
    assert_eq!(
        previous_change(&d, Side::Right, 4, None),
        Navigation::Stayed(Stay::NoChanges)
    );
}

// AC5

fn five_changes() -> LineDiff {
    diff(
        vec![
            change(2..3, 2..3),
            change(5..7, 5..7),
            change(9..10, 9..10),
            change(12..13, 12..13),
            change(15..16, 15..16),
        ],
        18,
        18,
    )
}

#[test]
fn ac5_counter_counts_the_change_under_the_cursor() {
    let d = five_changes();
    let c = change_counter(&d, Side::Left, 9, None);
    assert_eq!((c.current, c.total), (Some(3), 5));
    assert_eq!(c.to_string(), "change 3/5");
    // Inside a multi-line change.
    assert_eq!(change_counter(&d, Side::Left, 6, None).current, Some(2));
}

#[test]
fn ac5_counter_on_an_equal_line_is_the_last_change_before_it() {
    let d = five_changes();
    assert_eq!(change_counter(&d, Side::Left, 8, None).current, Some(2));
    assert_eq!(change_counter(&d, Side::Left, 17, None).current, Some(5));
}

#[test]
fn ac5_counter_before_the_first_change_is_a_dash() {
    let d = five_changes();
    let c = change_counter(&d, Side::Left, 0, None);
    assert_eq!((c.current, c.total), (None, 5));
    assert_eq!(c.to_string(), "change \u{2013}/5");
}

#[test]
fn ac5_counter_in_a_file_without_changes() {
    let d = diff(vec![], 5, 5);
    let c = change_counter(&d, Side::Left, 2, None);
    assert_eq!((c.current, c.total), (None, 0));
}

// AC6

#[test]
fn ac6_take_replaces_the_right_lines_with_the_left_lines() {
    let left = ["a", "b", "c"];
    let right = ["a", "X", "c"];
    let d = diff_of(&left, &right);
    let r = take_change(&d, Side::Right, 1, None, &left, RightSide::Editable).unwrap();
    assert_eq!(
        r,
        Replacement {
            range: 1..2,
            lines: vec!["b".to_string()],
            cursor: 1
        }
    );
    assert_eq!(apply(&right, &r), ["a", "b", "c"]);
}

#[test]
fn ac6_take_with_different_line_counts_changes_only_that_range() {
    // Two left lines replace one right line.
    let left = ["a", "b1", "b2", "c"];
    let right = ["a", "X", "c"];
    let d = diff_of(&left, &right);
    let r = take_change(&d, Side::Right, 1, None, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..2);
    assert_eq!(r.lines, ["b1", "b2"]);
    assert_eq!(apply(&right, &r), ["a", "b1", "b2", "c"]);

    // One left line replaces three right lines.
    let left = ["a", "b", "c"];
    let right = ["a", "X", "Y", "Z", "c"];
    let d = diff_of(&left, &right);
    let r = take_change(&d, Side::Right, 2, None, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..4);
    assert_eq!(r.lines, ["b"]);
    assert_eq!(apply(&right, &r), ["a", "b", "c"]);
}

#[test]
fn ac6_put_change_from_the_left_pane_makes_the_same_replacement() {
    let left = ["a", "b", "c"];
    let right = ["a", "X", "c"];
    let d = diff_of(&left, &right);
    let put = take_change(&d, Side::Left, 1, None, &left, RightSide::Editable).unwrap();
    let take = take_change(&d, Side::Right, 1, None, &left, RightSide::Editable).unwrap();
    assert_eq!(put, take);
}

#[test]
fn ac6_only_the_change_under_the_cursor_is_replaced() {
    let left = ["a", "b", "c", "d", "e"];
    let right = ["a", "X", "c", "Y", "e"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes.len(), 2);
    let r = take_change(&d, Side::Right, 3, None, &left, RightSide::Editable).unwrap();
    assert_eq!(apply(&right, &r), ["a", "X", "c", "d", "e"]);
}

// AC7

#[test]
fn ac7_taking_an_added_change_deletes_the_right_lines() {
    let left = ["a", "c"];
    let right = ["a", "X", "c"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes, vec![change(1..1, 1..2)]);
    let r = take_change(&d, Side::Right, 1, None, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..2);
    assert!(r.lines.is_empty());
    let after = apply(&right, &r);
    assert_eq!(after, ["a", "c"]);
    assert!(diff_of(&left, &as_strs(&after)).changes.is_empty());
}

#[test]
fn ac7_taking_a_removed_change_inserts_the_left_lines_at_the_gap() {
    let left = ["a", "b", "c"];
    let right = ["a", "c"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes, vec![change(1..2, 1..1)]);
    // The cursor is on the row above the gap (AC12).
    let r = take_change(&d, Side::Right, 0, None, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..1);
    assert_eq!(r.lines, ["b"]);
    let after = apply(&right, &r);
    assert_eq!(after, ["a", "b", "c"]);
    assert!(diff_of(&left, &as_strs(&after)).changes.is_empty());
}

// AC8

#[test]
fn ac8_replacement_is_one_edit_with_the_cursor_on_the_first_replaced_line() {
    let left = ["a", "b1", "b2", "c"];
    let right = ["a", "X", "Y", "Z", "c"];
    let d = diff_of(&left, &right);
    let r = take_change(&d, Side::Right, 2, None, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..4);
    assert_eq!(r.cursor, 1);
}

#[test]
fn ac8_cursor_is_the_first_inserted_line_when_the_right_side_was_empty() {
    let left = ["a", "b", "c"];
    let right = ["a", "c"];
    let d = diff_of(&left, &right);
    let r = take_change(&d, Side::Right, 0, None, &left, RightSide::Editable).unwrap();
    assert_eq!(r.cursor, 1);
}

#[test]
fn ac8_cursor_is_the_row_above_when_the_change_becomes_empty_on_the_right() {
    // Taking an added change: left has none of X, Y.
    let left = ["a", "c"];
    let right = ["a", "X", "Y", "c"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes, vec![change(1..1, 1..3)]);
    let r = take_change(&d, Side::Right, 2, None, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..3);
    assert!(r.lines.is_empty());
    assert_eq!(r.cursor, 0);
}

// AC9

#[test]
fn ac9_cursor_on_an_equal_line_gives_no_replacement() {
    let left = ["a", "b", "c"];
    let right = ["a", "X", "c"];
    let d = diff_of(&left, &right);
    assert_eq!(
        take_change(&d, Side::Right, 0, None, &left, RightSide::Editable),
        Err(Refusal::NotOnChange)
    );
    assert_eq!(
        take_change(&d, Side::Right, 2, None, &left, RightSide::Editable),
        Err(Refusal::NotOnChange)
    );
    assert_eq!(
        take_change(&d, Side::Left, 2, None, &left, RightSide::Editable),
        Err(Refusal::NotOnChange)
    );
}

// AC10

#[test]
fn ac10_read_only_right_side_gives_no_replacement() {
    let left = ["a", "b", "c"];
    let right = ["a", "X", "c"];
    let d = diff_of(&left, &right);
    assert_eq!(
        take_change(&d, Side::Right, 1, None, &left, RightSide::ReadOnly),
        Err(Refusal::ReadOnly)
    );
    assert_eq!(
        take_change(&d, Side::Left, 1, None, &left, RightSide::ReadOnly),
        Err(Refusal::ReadOnly)
    );
}

#[test]
fn ac10_read_only_is_reported_for_a_cursor_outside_every_change() {
    let left = ["a", "b", "c"];
    let right = ["a", "X", "c"];
    let d = diff_of(&left, &right);
    assert_eq!(
        take_change(&d, Side::Right, 0, None, &left, RightSide::ReadOnly),
        Err(Refusal::ReadOnly)
    );
}

// AC11

#[test]
fn ac11_previous_change_inside_a_change_goes_to_its_first_line() {
    let d = multi_line_changes();
    // Line 3 is the second line of the change 2..4.
    assert_eq!(previous_change(&d, Side::Left, 3, None), moved(2, 0));
    // Inside the second change of a three-line change.
    let d = diff(vec![change(1..2, 1..2), change(5..8, 5..8)], 10, 10);
    assert_eq!(previous_change(&d, Side::Left, 7, None), moved(5, 1));
    assert_eq!(previous_change(&d, Side::Left, 6, None), moved(5, 1));
}

#[test]
fn ac11_previous_change_from_the_first_line_goes_to_the_previous_change() {
    let d = multi_line_changes();
    assert_eq!(previous_change(&d, Side::Left, 8, None), moved(2, 0));
    let d = diff(vec![change(1..2, 1..2), change(5..8, 5..8)], 10, 10);
    assert_eq!(previous_change(&d, Side::Left, 5, None), moved(1, 0));
}

// AC12

#[test]
fn ac12_row_above_a_gap_counts_as_on_the_change_for_the_counter() {
    // Gap on the right at line 3 (left d removed); a second change later.
    let d = diff(vec![change(3..4, 3..3), change(7..8, 6..7)], 9, 8);
    // Right row 2 is above the gap: on change 1. Right row 1 is before it.
    assert_eq!(change_counter(&d, Side::Right, 2, None).current, Some(1));
    assert_eq!(change_counter(&d, Side::Right, 1, None).current, None);
    // Right row 3 is the equal line below the gap, after change 1.
    assert_eq!(change_counter(&d, Side::Right, 3, None).current, Some(1));
    // Right row 5 is above no gap: still change 1; row 6 is change 2.
    assert_eq!(change_counter(&d, Side::Right, 5, None).current, Some(1));
    assert_eq!(change_counter(&d, Side::Right, 6, None).current, Some(2));
}

#[test]
fn ac12_next_change_from_the_row_above_a_gap_skips_that_change() {
    let d = diff(vec![change(3..4, 3..3), change(7..8, 6..7)], 9, 8);
    assert_eq!(next_change(&d, Side::Right, 2, None), moved(6, 1));
    assert_eq!(
        previous_change(&d, Side::Right, 2, None),
        Navigation::Stayed(Stay::FirstChange)
    );
}

#[test]
fn ac12_take_on_the_row_above_a_gap_acts_on_that_change() {
    let left = ["a", "b", "c", "d"];
    let right = ["a", "c", "d"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes, vec![change(1..2, 1..1)]);
    let r = take_change(&d, Side::Right, 0, None, &left, RightSide::Editable).unwrap();
    assert_eq!((r.range, r.lines), (1..1, vec!["b".to_string()]));
    // The equal line below the gap is not on the change.
    assert_eq!(
        take_change(&d, Side::Right, 1, None, &left, RightSide::Editable),
        Err(Refusal::NotOnChange)
    );
}

#[test]
fn ac12_put_on_the_left_row_above_a_left_gap_acts_on_that_change() {
    // The right side has an extra line X; the left side has a gap above left line 1.
    let left = ["a", "c"];
    let right = ["a", "X", "c"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes, vec![change(1..1, 1..2)]);
    let r = take_change(&d, Side::Left, 0, None, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..2);
    assert!(r.lines.is_empty());
    assert_eq!(change_counter(&d, Side::Left, 0, None).current, Some(1));
    assert_eq!(
        take_change(&d, Side::Left, 1, None, &left, RightSide::Editable),
        Err(Refusal::NotOnChange)
    );
}

// AC13

#[test]
fn ac13_reasons_read_as_the_story_says() {
    assert_eq!(Refusal::NotOnChange.message(), "not on a change");
    assert_eq!(Refusal::ReadOnly.message(), "right side is read-only");
}

#[test]
fn ac3_ac4_messages_read_as_the_story_says() {
    assert_eq!(Stay::LastChange.message(), "last change");
    assert_eq!(Stay::FirstChange.message(), "first change");
    assert_eq!(Stay::NoChanges.message(), "no changes");
}

#[test]
fn ac13_not_on_a_change_in_a_file_without_changes() {
    let d = diff(vec![], 3, 3);
    let left = ["a", "b", "c"];
    assert_eq!(
        take_change(&d, Side::Right, 1, None, &left, RightSide::Editable),
        Err(Refusal::NotOnChange)
    );
}

// AC14

#[test]
fn ac14_take_in_a_conflict_block_uses_the_left_lines_of_its_region() {
    // The block is right lines 1..6 (markers included); ours (left) has one line in it.
    let left = ["a", "ours", "z"];
    let right = ["a", "<<<<<<<", "ours", "=======", "theirs", ">>>>>>>", "z"];
    let d = diff_of(&left, &right);
    let r = take_conflict_block(&d, 1..6, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..6);
    assert_eq!(r.lines, ["ours"]);
    assert_eq!(r.cursor, 1);
    assert_eq!(apply(&right, &r), ["a", "ours", "z"]);
}

#[test]
fn ac14_region_runs_from_after_the_last_equal_line_before_to_before_the_first_after() {
    // Left line `same` equals right line 2, inside the block, so the left region still spans
    // from after `a` to before `z`: `same` and `THEIRS`.
    let left = ["a", "same", "THEIRS", "z"];
    let right = [
        "a", "<<<<<<<", "same", "ours", "=======", "THEIRS", "theirs", ">>>>>>>", "z",
    ];
    let d = diff_of(&left, &right);
    let r = take_conflict_block(&d, 1..8, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..8);
    assert_eq!(r.lines, ["same", "THEIRS"]);
    assert_eq!(apply(&right, &r), ["a", "same", "THEIRS", "z"]);
}

#[test]
fn ac14_a_conflict_block_with_an_empty_left_region_is_deleted() {
    let left = ["a", "z"];
    let right = ["a", "<<<<<<<", "ours", "=======", "theirs", ">>>>>>>", "z"];
    let d = diff_of(&left, &right);
    let r = take_conflict_block(&d, 1..6, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..6);
    assert!(r.lines.is_empty());
    assert_eq!(r.cursor, 0);
}

#[test]
fn ac14_conflict_take_refuses_a_read_only_right_side() {
    let left = ["a", "ours", "z"];
    let right = ["a", "<<<<<<<", "ours", "=======", "theirs", ">>>>>>>", "z"];
    let d = diff_of(&left, &right);
    assert_eq!(
        take_conflict_block(&d, 1..6, &left, RightSide::ReadOnly),
        Err(Refusal::ReadOnly)
    );
}

#[test]
fn ac14_a_conflict_block_at_the_start_of_the_file() {
    let left = ["ours", "z"];
    let right = ["<<<<<<<", "ours", "=======", "theirs", ">>>>>>>", "z"];
    let d = diff_of(&left, &right);
    let r = take_conflict_block(&d, 0..5, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 0..5);
    assert_eq!(r.lines, ["ours"]);
    assert_eq!(r.cursor, 0);
    assert_eq!(apply(&right, &r), ["ours", "z"]);
}

#[test]
fn ac14_a_conflict_block_at_the_end_of_the_file() {
    let left = ["a", "ours"];
    let right = ["a", "<<<<<<<", "ours", "=======", "theirs", ">>>>>>>"];
    let d = diff_of(&left, &right);
    let r = take_conflict_block(&d, 1..6, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..6);
    assert_eq!(r.lines, ["ours"]);
    assert_eq!(apply(&right, &r), ["a", "ours"]);
}

#[test]
fn ac14_a_conflict_block_without_equal_lines_around_it_takes_the_whole_left() {
    let left = ["o1", "o2"];
    let right = ["<<<<<<<", "mine", "=======", "theirs", ">>>>>>>"];
    let d = diff_of(&left, &right);
    let r = take_conflict_block(&d, 0..5, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 0..5);
    assert_eq!(r.lines, ["o1", "o2"]);
    assert_eq!(apply(&right, &r), ["o1", "o2"]);
}

#[test]
fn ac14_a_block_beyond_the_right_side_is_clamped_to_it() {
    let left = ["a", "ours"];
    let right = ["a", "<<<<<<<", "ours", "=======", "theirs", ">>>>>>>"];
    let d = diff_of(&left, &right);
    let r = take_conflict_block(&d, 1..40, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 1..6);
    assert_eq!(apply(&right, &r), ["a", "ours"]);
    // An inverted block is an empty range at its start.
    let r =
        take_conflict_block(&d, Range { start: 4, end: 2 }, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 4..4);
    // A block wholly past the end is an empty range at the end.
    let r = take_conflict_block(&d, 30..40, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 6..6);
}

// AC15

#[test]
fn ac15_emptied_change_at_the_start_of_the_file_puts_the_cursor_on_row_0() {
    let left = ["a"];
    let right = ["X", "a"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes, vec![change(0..0, 0..1)]);
    let r = take_change(&d, Side::Right, 0, None, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 0..1);
    assert!(r.lines.is_empty());
    assert_eq!(r.cursor, 0);
}

#[test]
fn ac15_a_gap_at_the_start_of_the_file_counts_row_0_as_on_the_change() {
    // Left has `x` first; the right side has a gap above its line 0 (AC2, AC12).
    let left = ["x", "a", "b"];
    let right = ["a", "b"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes, vec![change(0..1, 0..0)]);
    let r = take_change(&d, Side::Right, 0, None, &left, RightSide::Editable).unwrap();
    assert_eq!(r.range, 0..0);
    assert_eq!(r.lines, ["x"]);
    assert_eq!(r.cursor, 0);
}

// AC16

/// Left `x, a, y` against right `a`: two gaps on the right, one at the start of the file and
/// one after its first line, both anchored on right row 0.
fn shared_row() -> (LineDiff, [&'static str; 3], [&'static str; 1]) {
    let left = ["x", "a", "y"];
    let right = ["a"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes, vec![change(0..1, 0..0), change(2..3, 1..1)]);
    (d, left, right)
}

#[test]
fn ac16_next_change_moves_from_the_first_to_the_second_on_the_same_row() {
    let (d, _, _) = shared_row();
    assert_eq!(next_change(&d, Side::Right, 0, Some(0)), moved(0, 1));
    assert_eq!(
        next_change(&d, Side::Right, 0, Some(1)),
        Navigation::Stayed(Stay::LastChange)
    );
}

#[test]
fn ac16_previous_change_moves_from_the_second_to_the_first_on_the_same_row() {
    let (d, _, _) = shared_row();
    assert_eq!(previous_change(&d, Side::Right, 0, Some(1)), moved(0, 0));
    assert_eq!(
        previous_change(&d, Side::Right, 0, Some(0)),
        Navigation::Stayed(Stay::FirstChange)
    );
}

#[test]
fn ac16_counter_shows_the_current_change_on_the_row() {
    let (d, _, _) = shared_row();
    assert_eq!(
        change_counter(&d, Side::Right, 0, Some(0)).to_string(),
        "change 1/2"
    );
    assert_eq!(
        change_counter(&d, Side::Right, 0, Some(1)).to_string(),
        "change 2/2"
    );
}

#[test]
fn ac16_take_acts_on_the_current_change() {
    let (d, left, right) = shared_row();
    let r = take_change(&d, Side::Right, 0, Some(0), &left, RightSide::Editable).unwrap();
    assert_eq!(
        r,
        Replacement {
            range: 0..0,
            lines: vec!["x".to_string()],
            cursor: 0
        }
    );
    assert_eq!(apply(&right, &r), ["x", "a"]);
    let r = take_change(&d, Side::Right, 0, Some(1), &left, RightSide::Editable).unwrap();
    assert_eq!(
        r,
        Replacement {
            range: 1..1,
            lines: vec!["y".to_string()],
            cursor: 1
        }
    );
    assert_eq!(apply(&right, &r), ["a", "y"]);
}

#[test]
fn ac16_put_from_the_left_pane_acts_on_the_current_change() {
    // Left `a` against right `x, a, y`: two gaps on the left, both anchored on left row 0.
    let left = ["a"];
    let right = ["x", "a", "y"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes, vec![change(0..0, 0..1), change(1..1, 2..3)]);
    let r = take_change(&d, Side::Left, 0, Some(0), &left, RightSide::Editable).unwrap();
    assert_eq!(
        r,
        Replacement {
            range: 0..1,
            lines: vec![],
            cursor: 0
        }
    );
    assert_eq!(apply(&right, &r), ["a", "y"]);
    let r = take_change(&d, Side::Left, 0, Some(1), &left, RightSide::Editable).unwrap();
    assert_eq!(
        r,
        Replacement {
            range: 2..3,
            lines: vec![],
            cursor: 1
        }
    );
    assert_eq!(apply(&right, &r), ["x", "a"]);
}

#[test]
fn ac16_current_multi_line_change_with_the_cursor_below_its_first_line() {
    // Line 3 is the second line of the change 2..4, the current change; no other change shares
    // the row, so navigation is that of the cursor row.
    let d = multi_line_changes();
    for side in [Side::Left, Side::Right] {
        assert_eq!(previous_change(&d, side, 3, Some(0)), moved(2, 0));
        assert_eq!(next_change(&d, side, 3, Some(0)), moved(8, 1));
        assert_eq!(change_counter(&d, side, 3, Some(0)).current, Some(1));
    }
}

#[test]
fn ac16_a_gap_anchored_inside_the_current_change_shares_its_row() {
    // Hand-built: a left gap right after the change 1..3, so the row above the gap, left line 2,
    // is also the last line of that change. Both changes are on left row 2.
    let d = diff(vec![change(1..3, 1..3), change(3..3, 3..4)], 5, 6);
    // From the first, next-change moves to the second without moving the cursor.
    assert_eq!(next_change(&d, Side::Left, 2, Some(0)), moved(2, 1));
    assert_eq!(change_counter(&d, Side::Left, 2, Some(0)).current, Some(1));
    // From the second, previous-change goes to the first line of the first.
    assert_eq!(previous_change(&d, Side::Left, 2, Some(1)), moved(1, 0));
    assert_eq!(change_counter(&d, Side::Left, 2, Some(1)).current, Some(2));
    assert_eq!(
        next_change(&d, Side::Left, 2, Some(1)),
        Navigation::Stayed(Stay::LastChange)
    );
}

#[test]
fn ac16_without_a_current_change_on_the_row_the_cursor_row_decides() {
    let (d, left, _) = shared_row();
    // No current change, one out of range: the behaviour of the cursor row alone.
    for current in [None, Some(7)] {
        assert_eq!(
            next_change(&d, Side::Right, 0, current),
            Navigation::Stayed(Stay::LastChange)
        );
        assert_eq!(
            previous_change(&d, Side::Right, 0, current),
            Navigation::Stayed(Stay::FirstChange)
        );
        assert_eq!(change_counter(&d, Side::Right, 0, current).current, Some(2));
        let r = take_change(&d, Side::Right, 0, current, &left, RightSide::Editable).unwrap();
        assert_eq!((r.range, r.lines), (1..1, vec!["y".to_string()]));
    }
}

#[test]
fn ac16_walking_through_changes_that_share_a_row() {
    // Right `a, b`: gaps at the start, after `a` (both on row 0) and after `b` (row 1).
    let left = ["x", "a", "y", "b", "z"];
    let d = diff_of(&left, &["a", "b"]);
    assert_eq!(
        d.changes,
        vec![change(0..1, 0..0), change(2..3, 1..1), change(4..5, 2..2)]
    );
    // From the last change, previous-change reaches the second and then the first on row 0.
    assert_eq!(previous_change(&d, Side::Right, 1, Some(2)), moved(0, 1));
    assert_eq!(previous_change(&d, Side::Right, 0, Some(1)), moved(0, 0));
    // And next-change walks back through them.
    assert_eq!(next_change(&d, Side::Right, 0, Some(0)), moved(0, 1));
    assert_eq!(next_change(&d, Side::Right, 0, Some(1)), moved(1, 2));
    // The left side has distinct anchors: the current change does not hold the cursor.
    assert_eq!(next_change(&d, Side::Left, 0, Some(0)), moved(2, 1));
}

#[test]
fn ac16_distinct_anchors_are_unchanged_by_the_current_change() {
    let left = ["a", "b", "c", "d", "e"];
    let right = ["a", "X", "c", "Y", "e"];
    let d = diff_of(&left, &right);
    assert_eq!(d.changes, vec![change(1..2, 1..2), change(3..4, 3..4)]);
    for current in [None, Some(0), Some(1)] {
        for line in 0..5 {
            for side in [Side::Left, Side::Right] {
                let expected_next = match line {
                    0 => moved(1, 0),
                    1 | 2 => moved(3, 1),
                    _ => Navigation::Stayed(Stay::LastChange),
                };
                let expected_previous = match line {
                    0 | 1 => Navigation::Stayed(Stay::FirstChange),
                    2 | 3 => moved(1, 0),
                    _ => moved(3, 1),
                };
                let expected_counter = match line {
                    0 => None,
                    1 | 2 => Some(1),
                    _ => Some(2),
                };
                let case = format!("current {current:?}, line {line}, side {side:?}");
                assert_eq!(
                    next_change(&d, side, line, current),
                    expected_next,
                    "next-change, {case}"
                );
                assert_eq!(
                    previous_change(&d, side, line, current),
                    expected_previous,
                    "previous-change, {case}"
                );
                assert_eq!(
                    change_counter(&d, side, line, current).current,
                    expected_counter,
                    "counter, {case}"
                );
                let taken = take_change(&d, side, line, current, &left, RightSide::Editable)
                    .map(|r| r.range);
                let expected_take = match line {
                    1 => Ok(1..2),
                    3 => Ok(3..4),
                    _ => Err(Refusal::NotOnChange),
                };
                assert_eq!(taken, expected_take, "take, {case}");
            }
        }
    }
}

// AC17

#[test]
fn ac17_out_of_date_message_reads_as_the_story_says() {
    assert_eq!(Refusal::OutOfDate.message(), "comparison out of date");
}

#[test]
fn ac17_take_change_with_an_out_of_date_left_text_is_refused() {
    let d = diff_of(&["a", "b", "c"], &["a", "X", "c"]);
    // Fewer and more lines than the comparison's left side.
    for left in [&["a"][..], &["a", "b", "c", "d"][..]] {
        for side in [Side::Left, Side::Right] {
            assert_eq!(
                take_change(&d, side, 1, None, left, RightSide::Editable),
                Err(Refusal::OutOfDate)
            );
        }
    }
}

#[test]
fn ac17_take_conflict_block_with_an_out_of_date_left_text_is_refused() {
    let d = diff_of(
        &["a", "ours", "z"],
        &["a", "<<<<<<<", "ours", "=======", "theirs", ">>>>>>>", "z"],
    );
    for left in [&["a"][..], &["a", "ours", "z", "extra"][..]] {
        assert_eq!(
            take_conflict_block(&d, 1..6, left, RightSide::Editable),
            Err(Refusal::OutOfDate)
        );
    }
}

#[test]
fn ac17_read_only_comes_before_out_of_date_and_out_of_date_before_not_on_a_change() {
    let d = diff_of(&["a", "b", "c"], &["a", "X", "c"]);
    let stale = ["a"];
    assert_eq!(
        take_change(&d, Side::Right, 1, None, &stale, RightSide::ReadOnly),
        Err(Refusal::ReadOnly)
    );
    assert_eq!(
        take_conflict_block(&d, 0..3, &stale, RightSide::ReadOnly),
        Err(Refusal::ReadOnly)
    );
    // A cursor on an equal line of an out-of-date comparison: the comparison is the problem.
    assert_eq!(
        take_change(&d, Side::Right, 0, None, &stale, RightSide::Editable),
        Err(Refusal::OutOfDate)
    );
}
