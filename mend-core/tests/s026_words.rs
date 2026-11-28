//! S026: changed words (D026, D052, D063).
//!
//! Texts are lines ended by `\n`. `marks` runs the line diff and the word pass for one change.
//! Expected values were checked against imara-diff 0.2 (Histogram, no slider heuristic) with a
//! prototype tokenizer in `debug/experiments/diff-probe/examples/s026.rs`. Columns count
//! characters, not bytes, since a mark becomes a highlight range on its line (AC4) and the
//! editor's columns are characters. A mark of a line break has no width inside its line, so `texts` drops empty ranges and the
//! tests say nothing about how an implementation reports line breaks.

use mend_core::compare::{ChangeKind, WordMark, WordMarks, diff_lines, diff_words, diff_words_all};
use std::ops::Range;

fn t(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// The word marks of change `index` of the line diff of the two texts.
fn marks_of(left: &str, right: &str, index: usize) -> WordMarks {
    let d = diff_lines(left, right);
    diff_words(left, right, &d.changes[index])
}

fn marks(left: &[&str], right: &[&str]) -> WordMarks {
    marks_of(&t(left), &t(right), 0)
}

/// `(line, columns)` of the non-empty marks.
fn texts(marks: &[WordMark]) -> Vec<(usize, Range<usize>)> {
    marks
        .iter()
        .filter(|m| !m.columns.is_empty())
        .map(|m| (m.line, m.columns.clone()))
        .collect()
}

fn l(marks: &WordMarks) -> Vec<(usize, Range<usize>)> {
    texts(&marks.left)
}

fn r(marks: &WordMarks) -> Vec<(usize, Range<usize>)> {
    texts(&marks.right)
}

/// `n` distinct words `w0 w1 ...` joined by `sep`, the last one replaced by `last` if given.
fn many(n: usize, sep: &str, last: Option<&str>) -> String {
    (0..n)
        .map(|i| match last {
            Some(x) if i == n - 1 => x.to_string(),
            _ => format!("w{i}"),
        })
        .collect::<Vec<_>>()
        .join(sep)
}

// AC1

#[test]
fn ac1_changed_word_is_reported_on_both_sides() {
    let m = marks(&["let a = foo(x);"], &["let a = bar(x);"]);
    assert_eq!(l(&m), vec![(0, 8..11)]);
    assert_eq!(r(&m), vec![(0, 8..11)]);
}

#[test]
fn ac1_equal_words_are_not_reported() {
    let m = marks(&["one two three"], &["one 2 three"]);
    assert_eq!(l(&m), vec![(0, 4..7)]);
    assert_eq!(r(&m), vec![(0, 4..5)]);
}

// AC2

#[test]
fn ac2_added_lines_have_no_word_marks() {
    let d = diff_lines(&t(&["a", "b"]), &t(&["a", "x y", "z", "w", "b"]));
    assert_eq!(d.changes[0].kind, ChangeKind::Added);
    let m = diff_words(
        &t(&["a", "b"]),
        &t(&["a", "x y", "z", "w", "b"]),
        &d.changes[0],
    );
    assert!(m.left.is_empty() && m.right.is_empty());
}

#[test]
fn ac2_removed_lines_have_no_word_marks() {
    let left = t(&["a", "x y", "z", "b"]);
    let right = t(&["a", "b"]);
    let d = diff_lines(&left, &right);
    assert_eq!(d.changes[0].kind, ChangeKind::Removed);
    let m = diff_words(&left, &right, &d.changes[0]);
    assert!(m.left.is_empty() && m.right.is_empty());
}

// AC3

#[test]
fn ac3_inserted_type_annotation_is_marked_on_the_right_only() {
    let m = marks(
        &["let total = items.iter()"],
        &["let total: usize = items.iter()"],
    );
    assert_eq!(l(&m), vec![]);
    assert_eq!(r(&m), vec![(0, 9..16)]);
}

#[test]
fn ac3_scenario_with_sum_call() {
    let m = marks(
        &["let total = items.iter().sum();"],
        &["let total: usize = items.iter().sum();"],
    );
    assert_eq!(l(&m), vec![]);
    assert_eq!(r(&m), vec![(0, 9..16)]);
}

// AC4

#[test]
fn ac4_marks_name_their_line_and_columns_across_lines() {
    let m = marks(&["one two", "three four"], &["one 2", "three 4"]);
    assert_eq!(l(&m), vec![(0, 4..7), (1, 6..10)]);
    assert_eq!(r(&m), vec![(0, 4..5), (1, 6..7)]);
}

#[test]
fn ac4_lines_are_absolute_in_the_text() {
    let left = t(&["same", "same", "old word"]);
    let right = t(&["same", "same", "new word"]);
    let m = marks_of(&left, &right, 0);
    assert_eq!(l(&m), vec![(2, 0..3)]);
    assert_eq!(r(&m), vec![(2, 0..3)]);
}

#[test]
fn ac4_marks_are_ordered_disjoint_and_inside_their_lines() {
    let cases: [(&[&str], &[&str]); 4] = [
        (
            &["f(a, b) + g(c)", "  x = 1;"],
            &["f(a; b) - g(d)", "    x = 2;"],
        ),
        (&["alpha beta", "gamma"], &["gamma", "alpha  beta delta"]),
        (&["a b c d e", "f g h"], &["e d c b a", "h g f"]),
        (&["déjà vu, ça", "ñ"], &["déjà vú; ça", "ñ ü"]),
    ];
    for (left, right) in cases {
        let (lt, rt) = (t(left), t(right));
        let m = marks_of(&lt, &rt, 0);
        for (marks, lines) in [(&m.left, left), (&m.right, right)] {
            let mut previous: Option<&WordMark> = None;
            for mark in marks {
                assert!(mark.line < lines.len(), "{mark:?}");
                assert!(mark.columns.start < mark.columns.end, "empty: {mark:?}");
                assert!(
                    mark.columns.end <= lines[mark.line].chars().count(),
                    "{mark:?}"
                );
                if let Some(p) = previous {
                    assert!(
                        (p.line, p.columns.end) <= (mark.line, mark.columns.start),
                        "{p:?} then {mark:?}"
                    );
                }
                previous = Some(mark);
            }
        }
    }
}

#[test]
fn ac4_columns_count_characters_not_bytes() {
    // `é` and `ü` take two bytes each: byte columns would start the marks later.
    let m = marks(&["é ü = foo(x);"], &["é ü = bar(x);"]);
    assert_eq!(l(&m), vec![(0, 6..9)]);
    assert_eq!(r(&m), vec![(0, 6..9)]);
}

#[test]
fn ac4_last_line_without_final_newline() {
    let m = marks_of("same\nold word", "same\nnew word", 0);
    assert_eq!(l(&m), vec![(1, 0..3)]);
    assert_eq!(r(&m), vec![(1, 0..3)]);
}

// AC5

#[test]
fn ac5_two_thousand_words_per_side_are_processed() {
    let left = format!("{}\n", many(2000, " ", None));
    let right = format!("{}\n", many(2000, " ", Some("changed")));
    let m = marks_of(&left, &right, 0);
    assert_eq!(l(&m).len(), 1);
    assert_eq!(r(&m).len(), 1);
    assert_eq!(r(&m)[0].1.len(), "changed".len());
}

#[test]
fn ac5_more_than_two_thousand_words_on_the_right_are_skipped() {
    let left = format!("{}\n", many(2000, " ", None));
    let right = format!("{}\n", many(2001, " ", Some("changed")));
    let d = diff_lines(&left, &right);
    assert_eq!(d.changes.len(), 1);
    assert_eq!(d.changes[0].kind, ChangeKind::Changed);
    let m = diff_words(&left, &right, &d.changes[0]);
    assert!(m.left.is_empty() && m.right.is_empty());
}

#[test]
fn ac5_more_than_two_thousand_words_on_the_left_are_skipped() {
    let left = format!("{}\n", many(2001, " ", Some("changed")));
    let right = format!("{}\n", many(2000, " ", None));
    let d = diff_lines(&left, &right);
    assert_eq!(d.changes.len(), 1);
    let m = diff_words(&left, &right, &d.changes[0]);
    assert!(m.left.is_empty() && m.right.is_empty());
}

#[test]
fn ac5_words_over_many_lines_count_together() {
    // 1,001 words on each of two lines: 2,002 words on the side.
    let a = many(1001, " ", None);
    let b = many(1001, " ", Some("x"));
    let left = t(&[&a, &a]);
    let right = t(&[&b, &b]);
    let m = marks_of(&left, &right, 0);
    assert!(m.left.is_empty() && m.right.is_empty());
}

// AC6

#[test]
fn ac6_skip_applies_per_change() {
    let big_l = many(2001, " ", None);
    let big_r = many(2001, " ", Some("changed"));
    let left = t(&[&big_l, "equal", "foo bar"]);
    let right = t(&[&big_r, "equal", "foo baz"]);
    let d = diff_lines(&left, &right);
    assert_eq!(d.changes.len(), 2);
    let first = diff_words(&left, &right, &d.changes[0]);
    assert!(first.left.is_empty() && first.right.is_empty());
    let second = diff_words(&left, &right, &d.changes[1]);
    assert_eq!(l(&second), vec![(2, 4..7)]);
    assert_eq!(r(&second), vec![(2, 4..7)]);
}

// AC7

#[test]
fn ac7_marks_lie_within_the_change() {
    let left = t(&["same one", "old a", "old b", "same two"]);
    let right = t(&["same one", "new a", "new b", "same two"]);
    let d = diff_lines(&left, &right);
    let m = diff_words(&left, &right, &d.changes[0]);
    assert!(!m.left.is_empty() && !m.right.is_empty());
    assert!(m.left.iter().all(|x| d.changes[0].left.contains(&x.line)));
    assert!(m.right.iter().all(|x| d.changes[0].right.contains(&x.line)));
}

#[test]
fn ac7_result_does_not_depend_on_other_changes() {
    let left = t(&["a1 x", "eq", "b1 y", "eq", "c1 z"]);
    let right = t(&["a2 x", "eq", "b2 y", "eq", "c2 z"]);
    let other_left = t(&["p q", "eq", "b1 y", "eq", "r s"]);
    let other_right = t(&["u v w", "eq", "b2 y", "eq", "t"]);
    let first = marks_of(&left, &right, 1);
    let second = marks_of(&other_left, &other_right, 1);
    assert_eq!(l(&first), vec![(2, 0..2)]);
    assert_eq!(first, second);
}

// AC8

#[test]
fn ac8_whitespace_only_difference_is_reported() {
    let m = marks(&["a b"], &["a  b"]);
    assert_eq!(l(&m), vec![(0, 1..2)]);
    assert_eq!(r(&m), vec![(0, 1..3)]);
}

#[test]
fn ac8_punctuation_only_difference_is_reported() {
    let m = marks(&["f(x)"], &["f[x]"]);
    assert_eq!(l(&m), vec![(0, 1..2), (0, 3..4)]);
    assert_eq!(r(&m), vec![(0, 1..2), (0, 3..4)]);
}

#[test]
fn ac8_removed_punctuation_is_reported_on_the_left() {
    let m = marks(&["a, b"], &["a b"]);
    assert_eq!(l(&m), vec![(0, 1..2)]);
    assert_eq!(r(&m), vec![]);
}

// AC9

#[test]
fn ac9_letters_digits_and_underscore_make_one_token() {
    let m = marks(&["foo_1"], &["foo_2"]);
    assert_eq!(l(&m), vec![(0, 0..5)]);
    assert_eq!(r(&m), vec![(0, 0..5)]);
}

#[test]
fn ac9_punctuation_characters_are_single_tokens() {
    let m = marks(&["x ()"], &["x (]"]);
    assert_eq!(l(&m), vec![(0, 3..4)]);
    assert_eq!(r(&m), vec![(0, 3..4)]);
}

#[test]
fn ac9_a_run_of_whitespace_is_one_token() {
    let m = marks(&["a  b"], &["a b"]);
    assert_eq!(l(&m), vec![(0, 1..3)]);
    assert_eq!(r(&m), vec![(0, 1..2)]);
}

#[test]
fn ac9_hyphen_separates_words() {
    let m = marks(&["a-b"], &["a b"]);
    assert_eq!(l(&m), vec![(0, 1..2)]);
    assert_eq!(r(&m), vec![(0, 1..2)]);
}

#[test]
fn ac9_non_ascii_letters_belong_to_words() {
    // As one word, "é" differs from "éa" and both are marked from column 0; if é were
    // punctuation, only the "a" would be marked on the right and nothing on the left.
    let m = marks(&["é"], &["éa"]);
    assert_eq!(l(&m).len(), 1);
    assert_eq!(r(&m).len(), 1);
    assert_eq!(l(&m)[0].0, 0);
    assert_eq!(l(&m)[0].1.start, 0);
    assert_eq!(r(&m)[0].1.start, 0);
}

#[test]
fn ac9_non_ascii_word_after_non_ascii_text_has_character_columns() {
    let m = marks(&["ça va très bien"], &["ça va très mal"]);
    assert_eq!(l(&m), vec![(0, 11..15)]);
    assert_eq!(r(&m), vec![(0, 11..14)]);
}

// AC10

#[test]
fn ac10_punctuation_and_whitespace_do_not_count() {
    let left = format!("{}\n", many(2000, " , ", None));
    let right = format!("{}\n", many(2000, " , ", Some("changed")));
    let m = marks_of(&left, &right, 0);
    assert_eq!(l(&m).len(), 1);
    assert_eq!(r(&m).len(), 1);
}

#[test]
fn ac10_line_breaks_do_not_count() {
    // 2,000 lines of one word each: 2,000 words and 1,999 or 2,000 line breaks per side.
    let left: Vec<String> = (0..2000).map(|i| format!("w{i}")).collect();
    let right: Vec<String> = (0..2000).map(|i| format!("v{i}")).collect();
    let as_text = |v: &[String]| t(&v.iter().map(String::as_str).collect::<Vec<_>>());
    let m = marks_of(&as_text(&left), &as_text(&right), 0);
    assert_eq!(l(&m).len(), 2000);
    assert_eq!(r(&m).len(), 2000);
}

#[test]
fn ac10_underscore_and_digits_belong_to_one_counted_run() {
    // 2,000 tokens of the form `w_1` are 2,000 words, processed; 2,001 are skipped. Were `_`
    // not part of the run, each would be two words and 2,000 of them would be skipped.
    let underscored = |n: usize, last: &str| {
        let mut ws: Vec<String> = (0..n).map(|i| format!("w_{i}")).collect();
        ws[n - 1] = last.to_string();
        format!("{}\n", ws.join(" "))
    };
    // 1,000 `a-b` pairs are 2,000 words (hyphen is punctuation); one more word makes 2,001.
    let pairs = |n: usize, last: &str| {
        let mut ws: Vec<String> = (0..n).map(|i| format!("a{i}-b{i}")).collect();
        ws.push(last.to_string());
        format!("{}\n", ws.join(" "))
    };
    let m = marks_of(&underscored(2000, "x"), &underscored(2000, "y"), 0);
    assert_eq!(l(&m).len(), 1);
    let over = marks_of(&underscored(2001, "x"), &underscored(2001, "y"), 0);
    assert!(over.left.is_empty() && over.right.is_empty());
    let ok = marks_of(&pairs(999, "x"), &pairs(999, "y"), 0);
    assert_eq!(l(&ok).len(), 1);
    let skipped = marks_of(&pairs(1000, "x"), &pairs(1000, "y"), 0);
    assert!(skipped.left.is_empty() && skipped.right.is_empty());
}

// AC11

#[test]
fn ac11_joined_lines_mark_only_the_separator() {
    // The words pair across the line break; only the break and the space differ.
    let m = marks(&["aa bb", "cc dd"], &["aa bb cc dd"]);
    assert_eq!(l(&m), vec![]);
    assert_eq!(r(&m), vec![(0, 5..6)]);
}

#[test]
fn ac11_split_line_marks_only_the_separator() {
    let m = marks(&["aa bb cc dd"], &["aa bb", "cc dd"]);
    assert_eq!(l(&m), vec![(0, 5..6)]);
    assert_eq!(r(&m), vec![]);
}

#[test]
fn ac11_words_on_separate_lines_pair_with_words_on_one_line() {
    let m = marks(&["a", "b", "c"], &["a b c"]);
    assert_eq!(l(&m), vec![]);
    assert_eq!(r(&m), vec![(0, 1..2), (0, 3..4)]);
}

// AC12

#[test]
fn ac12_reindentation_is_marked() {
    let m = marks(&["  foo"], &["    foo"]);
    assert_eq!(l(&m), vec![(0, 0..2)]);
    assert_eq!(r(&m), vec![(0, 0..4)]);
}

#[test]
fn ac12_added_indentation_is_marked_on_the_right() {
    let m = marks(&["foo"], &["    foo"]);
    assert_eq!(l(&m), vec![]);
    assert_eq!(r(&m), vec![(0, 0..4)]);
}

// AC13

/// Checks that the batch pass gives, for each change of the line diff, what the single-change
/// pass gives, and returns the batch result.
fn batch_matches_single(left: &str, right: &str) -> Vec<WordMarks> {
    let d = diff_lines(left, right);
    let all = diff_words_all(left, right, &d.changes);
    let single: Vec<WordMarks> = d
        .changes
        .iter()
        .map(|c| diff_words(left, right, c))
        .collect();
    assert_eq!(all.len(), d.changes.len());
    assert_eq!(all, single);
    all
}

#[test]
fn ac13_batch_equals_single_on_many_changes() {
    let left = t(&[
        "a1 x", "eq", "b1 y", "old c", "eq", "c1 z", "eq", "tail one",
    ]);
    let right = t(&["a2 x", "eq", "b2 y", "eq", "c2 z", "more", "eq", "tail two"]);
    let all = batch_matches_single(&left, &right);
    assert!(all.len() >= 3);
    assert!(all.iter().any(|m| !m.left.is_empty()));
}

#[test]
fn ac13_batch_skips_a_change_over_the_limit_only() {
    let big_l = many(2001, " ", None);
    let big_r = many(2001, " ", Some("changed"));
    let left = t(&["foo bar", "equal", &big_l, "equal", "one two"]);
    let right = t(&["foo baz", "equal", &big_r, "equal", "one 2"]);
    let all = batch_matches_single(&left, &right);
    assert_eq!(all.len(), 3);
    assert_eq!(r(&all[0]), vec![(0, 4..7)]);
    assert!(all[1].left.is_empty() && all[1].right.is_empty());
    assert_eq!(r(&all[2]), vec![(4, 4..5)]);
}

#[test]
fn ac13_batch_handles_non_ascii_changes() {
    let left = t(&["ça va très bien", "eq", "déjà vu, ça", "eq", "ñ"]);
    let right = t(&["ça va très mal", "eq", "déjà vú; ça", "eq", "ñ ü"]);
    let all = batch_matches_single(&left, &right);
    assert_eq!(all.len(), 3);
    assert_eq!(r(&all[0]), vec![(0, 11..14)]);
}

#[test]
fn ac13_batch_handles_added_and_removed_lines() {
    let left = t(&["a", "gone one", "gone two", "b", "old c", "d", "e"]);
    let right = t(&["a", "b", "new c", "d", "added", "e"]);
    let d = diff_lines(&left, &right);
    let kinds: Vec<ChangeKind> = d.changes.iter().map(|c| c.kind).collect();
    assert!(kinds.contains(&ChangeKind::Added));
    assert!(kinds.contains(&ChangeKind::Removed));
    let all = batch_matches_single(&left, &right);
    let changed = d
        .changes
        .iter()
        .position(|c| c.kind == ChangeKind::Changed)
        .unwrap();
    assert_eq!(r(&all[changed]), vec![(2, 0..3)]);
}

#[test]
fn ac13_batch_handles_last_line_without_final_newline() {
    let all = batch_matches_single("old a\nsame\nold word", "new a\nsame\nnew word");
    assert_eq!(all.len(), 2);
    assert_eq!(l(&all[1]), vec![(2, 0..3)]);
}

#[test]
fn ac13_batch_of_no_changes_is_empty() {
    assert!(diff_words_all("a\n", "a\n", &[]).is_empty());
    assert!(diff_words_all("a\nb\n", "x\n", &[]).is_empty());
}

#[test]
fn ac13_batch_of_changes_out_of_order_matches_single() {
    let left = t(&["a1 x", "eq", "b1 y", "eq", "c1 z"]);
    let right = t(&["a2 x", "eq", "b2 y", "eq", "c2 z"]);
    let mut changes = diff_lines(&left, &right).changes;
    changes.reverse();
    let single: Vec<WordMarks> = changes
        .iter()
        .map(|c| diff_words(&left, &right, c))
        .collect();
    assert_eq!(diff_words_all(&left, &right, &changes), single);
}
