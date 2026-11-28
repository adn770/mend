//! S030: conflict blocks (D042, D063). Lines are counted from 0; every expected range below was
//! counted by hand against the text above it.

use mend_core::compare::{
    ConflictBlock, ConflictNavigation, ConflictStay, LineRole, Refusal, Replacement, Section,
    conflict_counter, conflict_line_roles, conflicts_remain_message, find_conflicts, is_resolved,
    next_conflict, previous_conflict, take_both,
};

fn t(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

fn crlf(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("{l}\r\n")).collect()
}

fn lines_of(text: &str) -> Vec<&str> {
    text.lines().collect()
}

fn apply(lines: &[&str], r: &Replacement) -> Vec<String> {
    let mut out: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    out.splice(r.range.clone(), r.lines.clone());
    out
}

/// Plain top line, three five-line blocks separated by plain lines, plain last line:
/// blocks are lines 1..6, 7..12 and 13..18 of 19 lines.
fn three_blocks() -> String {
    t(&[
        "top",
        "<<<<<<< HEAD",
        "a1",
        "=======",
        "b1",
        ">>>>>>> x",
        "mid",
        "<<<<<<< HEAD",
        "a2",
        "=======",
        "b2",
        ">>>>>>> x",
        "mid",
        "<<<<<<< HEAD",
        "a3",
        "=======",
        "b3",
        ">>>>>>> x",
        "end",
    ])
}

/// `take_both` on a block found in `lines`, which is never out of date.
fn take(block: &ConflictBlock, lines: &[&str]) -> Replacement {
    take_both(block, lines).expect("block found in these lines")
}

fn single() -> ConflictBlock {
    find_conflicts(&t(&["<<<<<<<", "ours", "=======", "theirs", ">>>>>>>"]))
        .pop()
        .expect("one block")
}

// AC1

#[test]
fn ac1_a_block_has_ours_theirs_and_a_range_with_its_markers() {
    let text = t(&[
        "top", "<<<<<<<", "o1", "o2", "=======", "t1", ">>>>>>>", "end",
    ]);
    let blocks = find_conflicts(&text);
    assert_eq!(
        blocks,
        [ConflictBlock {
            range: 1..7,
            ours: 2..4,
            ancestor: None,
            theirs: 5..6,
        }]
    );
}

#[test]
fn ac1_an_empty_section_is_an_empty_range() {
    let text = t(&["<<<<<<<", "=======", "b", ">>>>>>>"]);
    let blocks = find_conflicts(&text);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].range, 0..4);
    assert_eq!(blocks[0].ours, 1..1);
    assert_eq!(blocks[0].theirs, 2..3);
}

// AC2

#[test]
fn ac2_diff3_block_has_an_ancestor_section() {
    let text = t(&[
        "top",
        "<<<<<<< HEAD",
        "ours",
        "||||||| base",
        "anc",
        "=======",
        "theirs",
        ">>>>>>> x",
        "end",
    ]);
    let blocks = find_conflicts(&text);
    assert_eq!(
        blocks,
        [ConflictBlock {
            range: 1..8,
            ours: 2..3,
            ancestor: Some(4..5),
            theirs: 6..7,
        }]
    );
}

// AC3

#[test]
fn ac3_labels_do_not_change_the_block() {
    let plain = find_conflicts(&t(&["<<<<<<<", "a", "=======", "b", ">>>>>>>"]));
    let labelled = find_conflicts(&t(&[
        "<<<<<<< HEAD",
        "a",
        "=======",
        "b",
        ">>>>>>> feature/some branch",
    ]));
    assert_eq!(plain.len(), 1);
    assert_eq!(plain, labelled);
}

// AC4

#[test]
fn ac4_blocks_come_in_file_order() {
    let blocks = find_conflicts(&three_blocks());
    let ranges: Vec<_> = blocks.iter().map(|b| b.range.clone()).collect();
    assert_eq!(ranges, [1..6, 7..12, 13..18]);
}

#[test]
fn ac4_every_line_reports_its_block_and_section() {
    // line:  0     1               2       3              4       5          6        7      8
    let text = t(&[
        "top",
        "<<<<<<< HEAD",
        "ours",
        "||||||| base",
        "anc",
        "=======",
        "theirs",
        ">>>>>>> x",
        "mid",
    ]);
    let text = text + &t(&["<<<<<<<", "a", "=======", "b", ">>>>>>>"]);
    let roles = conflict_line_roles(&text);
    let r = |block, section| Some(LineRole { block, section });
    assert_eq!(
        roles,
        [
            None,
            r(0, Section::Marker),
            r(0, Section::Ours),
            r(0, Section::Marker),
            r(0, Section::Ancestor),
            r(0, Section::Marker),
            r(0, Section::Theirs),
            r(0, Section::Marker),
            None,
            r(1, Section::Marker),
            r(1, Section::Ours),
            r(1, Section::Marker),
            r(1, Section::Theirs),
            r(1, Section::Marker),
        ]
    );
}

// AC5

#[test]
fn ac5_blocks_at_the_first_and_last_line_are_found() {
    let text = t(&["<<<<<<<", "a", "=======", "b", ">>>>>>>"]);
    let blocks = find_conflicts(&text);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].range, 0..5);
}

#[test]
fn ac5_a_closing_marker_without_a_final_newline_is_found() {
    let text = "x\n<<<<<<< a\none\n=======\ntwo\n>>>>>>> b";
    let blocks = find_conflicts(text);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].range, 1..6);
    assert_eq!(blocks[0].theirs, 4..5);
}

#[test]
fn ac5_crlf_gives_the_same_blocks_as_lf() {
    let lines = [
        "top",
        "<<<<<<< HEAD",
        "o",
        "||||||| base",
        "b",
        "=======",
        "t",
        ">>>>>>> x",
        "end",
    ];
    let lf = find_conflicts(&t(&lines));
    assert_eq!(lf.len(), 1);
    assert_eq!(find_conflicts(&crlf(&lines)), lf);
    assert_eq!(
        conflict_line_roles(&crlf(&lines)),
        conflict_line_roles(&t(&lines))
    );
}

// AC6

#[test]
fn ac6_a_text_without_blocks_gives_an_empty_list() {
    assert!(find_conflicts("").is_empty());
    assert!(find_conflicts(&t(&["a", "b", "c"])).is_empty());
}

#[test]
fn ac6_resolving_one_of_three_blocks_leaves_two() {
    let text = three_blocks();
    assert_eq!(find_conflicts(&text).len(), 3);
    let lines = lines_of(&text);
    let block = find_conflicts(&text)[1].clone();
    let r = take(&block, &lines);
    let edited: Vec<String> = apply(&lines, &r);
    let edited = edited.iter().map(|l| format!("{l}\n")).collect::<String>();
    assert_eq!(find_conflicts(&edited).len(), 2);
}

#[test]
fn ac6_deleting_the_marker_lines_by_hand_drops_the_block() {
    let text = t(&["<<<<<<<", "a", "=======", "b", ">>>>>>>", "x"]);
    assert_eq!(find_conflicts(&text).len(), 1);
    let edited = t(&["a", "b", "x"]);
    assert!(find_conflicts(&edited).is_empty());
}

// AC7

#[test]
fn ac7_counter_in_the_second_of_three_reads_conflict_2_of_3() {
    let blocks = find_conflicts(&three_blocks());
    assert_eq!(conflict_counter(&blocks, 9).to_string(), "conflict 2/3");
}

// AC8

#[test]
fn ac8_next_conflict_goes_to_the_first_line_of_the_next_block() {
    let blocks = find_conflicts(&three_blocks());
    let moved = |line, block| ConflictNavigation::Moved { line, block };
    assert_eq!(next_conflict(&blocks, 0), moved(1, 0));
    assert_eq!(next_conflict(&blocks, 1), moved(7, 1));
    assert_eq!(next_conflict(&blocks, 3), moved(7, 1));
    assert_eq!(next_conflict(&blocks, 6), moved(7, 1));
    assert_eq!(next_conflict(&blocks, 12), moved(13, 2));
}

#[test]
fn ac8_previous_conflict_goes_to_the_first_line_of_the_previous_block() {
    let blocks = find_conflicts(&three_blocks());
    let moved = |line, block| ConflictNavigation::Moved { line, block };
    assert_eq!(previous_conflict(&blocks, 18), moved(13, 2));
    assert_eq!(previous_conflict(&blocks, 13), moved(7, 1));
    assert_eq!(previous_conflict(&blocks, 7), moved(1, 0));
    assert_eq!(previous_conflict(&blocks, 6), moved(1, 0));
}

#[test]
fn ac8_previous_conflict_inside_a_block_goes_to_its_first_line() {
    // D063: conflict navigation mirrors changes, and previous-change inside a change goes to
    // that change's first line (S028).
    let blocks = find_conflicts(&three_blocks());
    let moved = |line, block| ConflictNavigation::Moved { line, block };
    assert_eq!(previous_conflict(&blocks, 9), moved(7, 1));
    assert_eq!(previous_conflict(&blocks, 11), moved(7, 1));
    assert_eq!(previous_conflict(&blocks, 3), moved(1, 0));
    assert_eq!(previous_conflict(&blocks, 5), moved(1, 0));
}

// AC9

#[test]
fn ac9_take_both_is_ours_then_theirs_over_the_whole_block() {
    let text = t(&[
        "x",
        "<<<<<<< HEAD",
        "a",
        "=======",
        "b",
        ">>>>>>> topic",
        "y",
    ]);
    let lines = lines_of(&text);
    let block = find_conflicts(&text).remove(0);
    let r = take(&block, &lines);
    assert_eq!(r.range, 1..6);
    assert_eq!(r.lines, ["a", "b"]);
    assert_eq!(apply(&lines, &r), ["x", "a", "b", "y"]);
    assert_eq!(r.cursor, 1);
}

#[test]
fn ac9_take_both_of_an_empty_block_puts_the_cursor_on_the_row_above() {
    let text = t(&["x", "y", "<<<<<<<", "=======", ">>>>>>>", "z"]);
    let lines = lines_of(&text);
    let block = find_conflicts(&text).remove(0);
    let r = take(&block, &lines);
    assert_eq!(r.range, 2..5);
    assert!(r.lines.is_empty());
    assert_eq!(r.cursor, 1);
}

#[test]
fn ac9_take_both_of_an_empty_block_at_the_top_leaves_the_cursor_on_row_0() {
    let text = t(&["<<<<<<<", "=======", ">>>>>>>", "z"]);
    let lines = lines_of(&text);
    let block = find_conflicts(&text).remove(0);
    let r = take(&block, &lines);
    assert_eq!(r.range, 0..3);
    assert!(r.lines.is_empty());
    assert_eq!(r.cursor, 0);
}

#[test]
fn ac9_take_both_of_a_block_beyond_the_lines_is_out_of_date() {
    let block = single();
    let lines = ["ours", "=======", "theirs"];
    assert_eq!(take_both(&block, &lines), Err(Refusal::OutOfDate));
    assert_eq!(take_both(&block, &[]), Err(Refusal::OutOfDate));
}

#[test]
fn ac9_take_both_drops_the_marker_lines_and_the_ancestor() {
    let text = t(&[
        "x",
        "<<<<<<<",
        "o1",
        "o2",
        "||||||| base",
        "anc",
        "=======",
        "t1",
        "t2",
        ">>>>>>>",
        "y",
    ]);
    let lines = lines_of(&text);
    let block = find_conflicts(&text).remove(0);
    let r = take(&block, &lines);
    assert_eq!(r.range, 1..10);
    assert_eq!(apply(&lines, &r), ["x", "o1", "o2", "t1", "t2", "y"]);
}

#[test]
fn ac9_take_both_of_an_empty_ours_is_theirs() {
    let text = t(&["<<<<<<<", "=======", "b", ">>>>>>>"]);
    let lines = lines_of(&text);
    let block = find_conflicts(&text).remove(0);
    let r = take(&block, &lines);
    assert_eq!(r.lines, ["b"]);
    assert_eq!(r.cursor, 0);
}

// AC10

#[test]
fn ac10_resolved_exactly_when_the_list_is_empty() {
    assert!(is_resolved(&[]));
    assert!(!is_resolved(&[single()]));
    assert!(is_resolved(&find_conflicts(&t(&["a", "b"]))));
    assert!(!is_resolved(&find_conflicts(&three_blocks())));
}

// AC11

#[test]
fn ac11_longer_runs_and_trailing_text_are_not_markers() {
    for (open, mid, close) in [
        ("<<<<<<<<", "=======", ">>>>>>>"),
        ("<<<<<<<", "========", ">>>>>>>"),
        ("<<<<<<<", "=======", ">>>>>>>>"),
        ("<<<<<<<x", "=======", ">>>>>>>"),
        ("<<<<<<<", "=======", ">>>>>>>x"),
        ("<<<<<<<", "======= ", ">>>>>>>"),
        ("<<<<<<", "=======", ">>>>>>>"),
    ] {
        let text = t(&[open, "a", mid, "b", close]);
        assert!(
            find_conflicts(&text).is_empty(),
            "{open:?} {mid:?} {close:?}"
        );
    }
}

#[test]
fn ac11_a_marker_must_start_the_line() {
    for text in [
        t(&[" <<<<<<<", "a", "=======", "b", ">>>>>>>"]),
        t(&["<<<<<<<", "a", " =======", "b", ">>>>>>>"]),
        t(&["<<<<<<<", "a", "=======", "b", "\t>>>>>>>"]),
        t(&["# <<<<<<<", "a", "=======", "b", ">>>>>>>"]),
    ] {
        assert!(find_conflicts(&text).is_empty(), "{text:?}");
    }
}

#[test]
fn ac11_a_marker_followed_by_a_space_or_the_line_end_is_one() {
    let blocks = find_conflicts(&t(&["<<<<<<< ", "a", "=======", "b", ">>>>>>> "]));
    assert_eq!(blocks.len(), 1);
    let blocks = find_conflicts(&t(&[
        "<<<<<<<", "a", "|||||||", "z", "=======", "b", ">>>>>>>",
    ]));
    assert_eq!(blocks[0].ancestor, Some(3..4));
}

#[test]
fn ac11_a_longer_run_or_trailing_text_is_not_an_ancestor_marker() {
    for mid in ["||||||||", "|||||||x", " |||||||", "||||||"] {
        let text = t(&["<<<<<<<", "a", mid, "z", "=======", "b", ">>>>>>>"]);
        let blocks = find_conflicts(&text);
        assert_eq!(
            blocks,
            [ConflictBlock {
                range: 0..7,
                ours: 1..4,
                ancestor: None,
                theirs: 5..6,
            }],
            "{mid:?}"
        );
    }
}

// AC12

#[test]
fn ac12_a_second_opener_discards_the_earlier_one() {
    // lines: 0 <<<<<<< A, 1 x, 2 <<<<<<< B, 3 y, 4 =======, 5 z, 6 >>>>>>>
    let text = t(&[
        "<<<<<<< A",
        "x",
        "<<<<<<< B",
        "y",
        "=======",
        "z",
        ">>>>>>>",
    ]);
    let blocks = find_conflicts(&text);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].range, 2..7);
    assert_eq!(blocks[0].ours, 3..4);
    assert_eq!(blocks[0].theirs, 5..6);
}

#[test]
fn ac12_a_second_opener_after_the_separator_also_restarts() {
    // 0 <<<<<<< A, 1 a, 2 =======, 3 b, 4 <<<<<<< B, 5 c, 6 =======, 7 d, 8 >>>>>>>
    let text = t(&[
        "<<<<<<< A",
        "a",
        "=======",
        "b",
        "<<<<<<< B",
        "c",
        "=======",
        "d",
        ">>>>>>>",
    ]);
    let blocks = find_conflicts(&text);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].range, 4..9);
}

#[test]
fn ac12_an_unterminated_block_is_not_a_block() {
    assert!(find_conflicts(&t(&["<<<<<<<", "a", "=======", "b"])).is_empty());
    assert!(find_conflicts(&t(&["<<<<<<<", "a"])).is_empty());
    let text = t(&[
        "<<<<<<<", "a", "=======", "b", ">>>>>>>", "<<<<<<<", "c", "=======", "d",
    ]);
    assert_eq!(find_conflicts(&text).len(), 1);
}

#[test]
fn ac12_a_stray_separator_or_closer_is_plain_text() {
    assert!(find_conflicts(&t(&["a", "=======", "b"])).is_empty());
    assert!(find_conflicts(&t(&["a", ">>>>>>> x", "b"])).is_empty());
    assert!(find_conflicts(&t(&["<<<<<<<", "a", ">>>>>>>"])).is_empty());
    let roles = conflict_line_roles(&t(&["a", "=======", "b"]));
    assert_eq!(roles, [None, None, None]);
}

#[test]
fn ac12_a_stray_closer_after_a_block_is_plain_text() {
    // nested-looking: the inner opener restarts, the final closer is stray.
    let text = t(&[
        "<<<<<<< a",
        "p",
        "<<<<<<< b",
        "q",
        "=======",
        "r",
        ">>>>>>> b",
        "s",
        ">>>>>>> a",
    ]);
    let blocks = find_conflicts(&text);
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].range, 2..7);
}

#[test]
fn ac12_an_ancestor_marker_outside_a_block_is_plain_text() {
    let text = t(&["a", "||||||| base", "b"]);
    assert!(find_conflicts(&text).is_empty());
    assert_eq!(conflict_line_roles(&text), [None, None, None]);
    let after = t(&["<<<<<<<", "a", "=======", "b", ">>>>>>>", "|||||||", "c"]);
    assert_eq!(find_conflicts(&after).len(), 1);
    assert_eq!(conflict_line_roles(&after)[5], None);
}

#[test]
fn ac12_a_closer_right_after_the_ancestor_marker_is_not_a_block() {
    let text = t(&["<<<<<<<", "a", "||||||| base", "z", ">>>>>>>", "y"]);
    assert!(find_conflicts(&text).is_empty());
}

// AC13

#[test]
fn ac13_the_message_counts_blocks() {
    assert_eq!(conflicts_remain_message(1), "1 conflict remains");
    assert_eq!(conflicts_remain_message(2), "2 conflicts remain");
    assert_eq!(conflicts_remain_message(3), "3 conflicts remain");
}

#[test]
fn ac13_the_count_is_blocks_not_marker_lines() {
    let blocks = find_conflicts(&three_blocks());
    assert_eq!(conflicts_remain_message(blocks.len()), "3 conflicts remain");
    let one = find_conflicts(&t(&[
        "<<<<<<<", "a", "|||||||", "z", "=======", "b", ">>>>>>>",
    ]));
    assert_eq!(conflicts_remain_message(one.len()), "1 conflict remains");
}

// AC14

#[test]
fn ac14_counter_is_the_block_under_the_cursor_or_the_last_before_it() {
    let blocks = find_conflicts(&three_blocks());
    let s = |line| conflict_counter(&blocks, line).to_string();
    assert_eq!(s(1), "conflict 1/3");
    assert_eq!(s(5), "conflict 1/3");
    assert_eq!(s(6), "conflict 1/3");
    assert_eq!(s(7), "conflict 2/3");
    assert_eq!(s(12), "conflict 2/3");
    assert_eq!(s(13), "conflict 3/3");
    assert_eq!(s(18), "conflict 3/3");
}

#[test]
fn ac14_counter_without_blocks_is_an_en_dash_of_zero() {
    assert_eq!(conflict_counter(&[], 0).to_string(), "conflict \u{2013}/0");
    assert_eq!(conflict_counter(&[], 7).to_string(), "conflict \u{2013}/0");
}

#[test]
fn ac14_counter_before_the_first_block_is_an_en_dash() {
    let blocks = find_conflicts(&three_blocks());
    assert_eq!(
        conflict_counter(&blocks, 0).to_string(),
        "conflict \u{2013}/3"
    );
}

#[test]
fn ac14_next_on_the_last_block_stays_and_reports_last_conflict() {
    let blocks = find_conflicts(&three_blocks());
    for line in [13, 15, 17, 18] {
        let nav = next_conflict(&blocks, line);
        assert_eq!(nav, ConflictNavigation::Stayed(ConflictStay::LastConflict));
    }
    assert_eq!(ConflictStay::LastConflict.message(), "last conflict");
}

#[test]
fn ac14_previous_on_the_first_block_stays_and_reports_first_conflict() {
    let blocks = find_conflicts(&three_blocks());
    for line in [0, 1] {
        let nav = previous_conflict(&blocks, line);
        assert_eq!(nav, ConflictNavigation::Stayed(ConflictStay::FirstConflict));
    }
    assert_eq!(ConflictStay::FirstConflict.message(), "first conflict");
}

#[test]
fn ac14_both_report_no_conflicts_when_there_is_none() {
    let none: Vec<ConflictBlock> = Vec::new();
    for nav in [next_conflict(&none, 0), previous_conflict(&none, 3)] {
        assert_eq!(nav, ConflictNavigation::Stayed(ConflictStay::NoConflicts));
    }
    assert_eq!(ConflictStay::NoConflicts.message(), "no conflicts");
}

// AC15 (Q179 a)

fn roles(text: &str, block: usize, sections: &[Section]) -> Vec<Option<LineRole>> {
    let _ = text;
    sections
        .iter()
        .map(|&section| Some(LineRole { block, section }))
        .collect()
}

#[test]
fn ac15_an_ancestor_marker_after_the_separator_is_text_in_theirs() {
    let text = t(&[
        "<<<<<<< HEAD",
        "ours",
        "=======",
        "||||||| base",
        "theirs",
        ">>>>>>> x",
    ]);
    assert_eq!(
        find_conflicts(&text),
        [ConflictBlock {
            range: 0..6,
            ours: 1..2,
            ancestor: None,
            theirs: 3..5,
        }]
    );
    use Section::{Marker, Ours, Theirs};
    assert_eq!(
        conflict_line_roles(&text),
        roles(&text, 0, &[Marker, Ours, Marker, Theirs, Theirs, Marker])
    );
}

#[test]
fn ac15_a_second_separator_in_theirs_is_text_in_theirs() {
    let text = t(&[
        "<<<<<<<", "ours", "=======", "t1", "=======", "t2", ">>>>>>>",
    ]);
    assert_eq!(
        find_conflicts(&text),
        [ConflictBlock {
            range: 0..7,
            ours: 1..2,
            ancestor: None,
            theirs: 3..6,
        }]
    );
    use Section::{Marker, Ours, Theirs};
    assert_eq!(
        conflict_line_roles(&text),
        roles(
            &text,
            0,
            &[Marker, Ours, Marker, Theirs, Theirs, Theirs, Marker]
        )
    );
}

#[test]
fn ac15_a_second_ancestor_marker_in_the_ancestor_is_text_in_the_ancestor() {
    let text = t(&[
        "<<<<<<<",
        "ours",
        "||||||| base",
        "a1",
        "||||||| again",
        "a2",
        "=======",
        "theirs",
        ">>>>>>>",
    ]);
    assert_eq!(
        find_conflicts(&text),
        [ConflictBlock {
            range: 0..9,
            ours: 1..2,
            ancestor: Some(3..6),
            theirs: 7..8,
        }]
    );
    use Section::{Ancestor, Marker, Ours, Theirs};
    assert_eq!(
        conflict_line_roles(&text),
        roles(
            &text,
            0,
            &[
                Marker, Ours, Marker, Ancestor, Ancestor, Ancestor, Marker, Theirs, Marker
            ]
        )
    );
}

#[test]
fn ac15_a_closer_after_the_ancestor_marker_is_text_and_the_block_closes_later() {
    let text = t(&[
        "<<<<<<<",
        "ours",
        "||||||| base",
        "a",
        ">>>>>>> early",
        "b",
        "=======",
        "theirs",
        ">>>>>>> late",
    ]);
    assert_eq!(
        find_conflicts(&text),
        [ConflictBlock {
            range: 0..9,
            ours: 1..2,
            ancestor: Some(3..6),
            theirs: 7..8,
        }]
    );
    use Section::{Ancestor, Marker, Ours, Theirs};
    assert_eq!(
        conflict_line_roles(&text),
        roles(
            &text,
            0,
            &[
                Marker, Ours, Marker, Ancestor, Ancestor, Ancestor, Marker, Theirs, Marker
            ]
        )
    );
}
