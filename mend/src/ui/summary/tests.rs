//! S042 tests: summaries and short messages (D021, D034, D038, D042, D051, D052, D061, D063).
//!
//! Text lengths were recounted by script: `binary file · 12,480 → 13,102 bytes` is 35 columns,
//! `binary file · 13,102 bytes` 26, `submodule · 51e12a6 → 9f3c2d1 (modified content)` 48,
//! `too large to compare · 25.3 MB → 25.4 MB` 40, `terminal too small` 18, `no changes` 10; every
//! character in them is one column wide. Where the free space is odd the story does not say which
//! side gets the extra column or row, so centring is checked as margins differing by at most one.

use mend_core::git::SubmoduleSummary;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use super::{
    MIN_COLUMNS, MIN_ROWS, Notice, NoticeView, Summary, SummaryView, is_too_small, megabytes,
    thousands,
};

/// One line of drawn text: its row, its first column and its text.
type Line = (u16, u16, String);

/// Draws `widget` into a blank buffer of `area` and returns the buffer.
fn draw(widget: impl Widget, area: Rect) -> Buffer {
    let mut buf = Buffer::empty(area);
    widget.render(area, &mut buf);
    buf
}

/// The rows of `area` with something other than blanks on them, as runs of text from the first to
/// the last non-blank cell of the row.
fn lines(buf: &Buffer, area: Rect) -> Vec<Line> {
    let mut out = Vec::new();
    for y in area.y..area.y + area.height {
        let row: Vec<&str> = (area.x..area.x + area.width)
            .map(|x| buf[(x, y)].symbol())
            .collect();
        let Some(first) = row.iter().position(|s| *s != " ") else {
            continue;
        };
        let last = row.iter().rposition(|s| *s != " ").unwrap();
        out.push((y, area.x + first as u16, row[first..=last].concat()));
    }
    out
}

/// Asserts `buf` shows exactly one line, `text`, centred in `area` both ways.
fn assert_centred(buf: &Buffer, area: Rect, text: &str) {
    let lines = lines(buf, area);
    assert_eq!(lines.len(), 1, "exactly one line expected, got {lines:?}");
    let (y, x, shown) = &lines[0];
    assert_eq!(shown, text);
    let width = text.chars().count() as i32;
    let left = i32::from(*x - area.x);
    let right = i32::from(area.width) - left - width;
    assert!(
        (left - right).abs() <= 1,
        "horizontal margins {left} and {right} in {area:?}"
    );
    let above = i32::from(*y - area.y);
    let below = i32::from(area.height) - above - 1;
    assert!(
        (above - below).abs() <= 1,
        "vertical margins {above} and {below} in {area:?}"
    );
}

fn binary(old: Option<u64>, new: Option<u64>) -> Summary {
    Summary::Binary { old, new }
}

fn submodule(dirty: bool) -> Summary {
    Summary::Submodule(SubmoduleSummary {
        old: Some("51e12a6".to_string()),
        new: Some("9f3c2d1".to_string()),
        dirty,
    })
}

fn too_large() -> Summary {
    Summary::TooLarge {
        old: Some(25_300_000),
        new: Some(25_400_000),
    }
}

fn screen() -> Rect {
    Rect::new(0, 0, 80, 24)
}

// AC1

#[test]
fn ac1_binary_summary_text_has_both_sizes() {
    assert_eq!(
        binary(Some(12_480), Some(13_102)).text(),
        "binary file · 12,480 → 13,102 bytes"
    );
}

#[test]
fn ac1_added_binary_shows_the_one_size() {
    assert_eq!(
        binary(None, Some(13_102)).text(),
        "binary file · 13,102 bytes"
    );
}

#[test]
fn ac1_deleted_binary_shows_the_one_size() {
    assert_eq!(
        binary(Some(13_102), None).text(),
        "binary file · 13,102 bytes"
    );
}

#[test]
fn ac1_thousands_separator_is_a_comma() {
    assert_eq!(thousands(0), "0");
    assert_eq!(thousands(999), "999");
    assert_eq!(thousands(1_000), "1,000");
    assert_eq!(thousands(12_480), "12,480");
    assert_eq!(thousands(100_000), "100,000");
    assert_eq!(thousands(1_234_567), "1,234,567");
    assert_eq!(thousands(1_000_000_000), "1,000,000,000");
}

#[test]
fn ac1_binary_summary_is_centred_in_the_area() {
    let area = screen();
    let buf = draw(SummaryView(&binary(Some(12_480), Some(13_102))), area);
    assert_centred(&buf, area, "binary file · 12,480 → 13,102 bytes");
}

// AC2, AC9

#[test]
fn ac2_submodule_summary_shows_both_commits() {
    assert_eq!(submodule(false).text(), "submodule · 51e12a6 → 9f3c2d1");
}

#[test]
fn ac2_ac9_modified_content_follows_on_the_same_line() {
    assert_eq!(
        submodule(true).text(),
        "submodule · 51e12a6 → 9f3c2d1 (modified content)"
    );
}

#[test]
fn ac9_dirty_submodule_is_drawn_as_one_line() {
    let area = screen();
    let buf = draw(SummaryView(&submodule(true)), area);
    assert_centred(
        &buf,
        area,
        "submodule · 51e12a6 → 9f3c2d1 (modified content)",
    );
}

#[test]
fn ac9_clean_submodule_has_no_modified_note() {
    let area = screen();
    let buf = draw(SummaryView(&submodule(false)), area);
    assert_centred(&buf, area, "submodule · 51e12a6 → 9f3c2d1");
}

// AC12

fn submodule_ids(old: Option<&str>, new: Option<&str>, dirty: bool) -> Summary {
    Summary::Submodule(SubmoduleSummary {
        old: old.map(str::to_string),
        new: new.map(str::to_string),
        dirty,
    })
}

const FULL_OLD: &str = "51e12a6000000000000000000000000000000000";
const FULL_NEW: &str = "9f3c2d1abcdef0123456789abcdef0123456789a";

#[test]
fn ac12_full_ids_are_cut_to_seven_characters() {
    assert_eq!(
        submodule_ids(Some(FULL_OLD), Some(FULL_NEW), false).text(),
        "submodule · 51e12a6 → 9f3c2d1"
    );
}

#[test]
fn ac12_full_ids_with_modified_content() {
    assert_eq!(
        submodule_ids(Some(FULL_OLD), Some(FULL_NEW), true).text(),
        "submodule · 51e12a6 → 9f3c2d1 (modified content)"
    );
}

#[test]
fn ac12_one_sided_full_id_is_cut() {
    assert_eq!(
        submodule_ids(None, Some(FULL_NEW), false).text(),
        "submodule · 9f3c2d1"
    );
    assert_eq!(
        submodule_ids(Some(FULL_OLD), None, false).text(),
        "submodule · 51e12a6"
    );
}

#[test]
fn ac12_ids_of_other_lengths_are_cut_to_seven() {
    assert_eq!(
        submodule_ids(Some("51e12a6f"), Some("9f3c2d1abcdef"), false).text(),
        "submodule · 51e12a6 → 9f3c2d1"
    );
}

#[test]
fn ac12_ids_shorter_than_seven_are_shown_whole() {
    assert_eq!(
        submodule_ids(Some("51e1"), Some("9f3"), false).text(),
        "submodule · 51e1 → 9f3"
    );
    assert_eq!(
        submodule_ids(Some(""), Some("9f3c2d1"), false).text(),
        "submodule ·  → 9f3c2d1"
    );
}

#[test]
fn ac12_non_ascii_ids_do_not_panic() {
    assert_eq!(
        submodule_ids(Some("ééééééééé"), Some("日本語日本語日本語"), false).text(),
        "submodule · ééééééé → 日本語日本語日"
    );
}

// AC13

#[test]
fn ac13_one_sided_too_large_shows_the_one_size() {
    let added = Summary::TooLarge {
        old: None,
        new: Some(25_400_000),
    };
    let deleted = Summary::TooLarge {
        old: Some(25_400_000),
        new: None,
    };
    assert_eq!(added.text(), "too large to compare · 25.4 MB");
    assert_eq!(deleted.text(), "too large to compare · 25.4 MB");
}

#[test]
fn ac13_added_or_removed_submodule_shows_the_one_id() {
    assert_eq!(
        submodule_ids(None, Some("9f3c2d1"), false).text(),
        "submodule · 9f3c2d1"
    );
    assert_eq!(
        submodule_ids(Some("9f3c2d1"), None, false).text(),
        "submodule · 9f3c2d1"
    );
}

#[test]
fn ac13_a_summary_with_no_value_shows_its_label_alone() {
    assert_eq!(binary(None, None).text(), "binary file");
    assert_eq!(
        Summary::TooLarge {
            old: None,
            new: None
        }
        .text(),
        "too large to compare"
    );
    assert_eq!(submodule_ids(None, None, false).text(), "submodule");
}

// AC3, AC10

#[test]
fn ac3_too_large_summary_shows_megabytes_with_one_decimal() {
    assert_eq!(
        too_large().text(),
        "too large to compare · 25.3 MB → 25.4 MB"
    );
}

#[test]
fn ac10_a_megabyte_is_a_million_bytes() {
    assert_eq!(megabytes(1_000_000), "1.0 MB");
    assert_eq!(megabytes(25_300_000), "25.3 MB");
    assert_eq!(megabytes(25_400_000), "25.4 MB");
    assert_eq!(megabytes(20_000_001), "20.0 MB");
    assert_eq!(megabytes(104_857_600), "104.9 MB");
}

#[test]
fn ac10_binary_sizes_are_plain_bytes_not_binary_units() {
    // 1 MiB is 1,048,576 bytes: shown as bytes with separators, never scaled.
    assert_eq!(
        binary(Some(1_048_576), Some(2_097_152)).text(),
        "binary file · 1,048,576 → 2,097,152 bytes"
    );
}

#[test]
fn ac3_too_large_summary_is_centred() {
    let area = screen();
    let buf = draw(SummaryView(&too_large()), area);
    assert_centred(&buf, area, "too large to compare · 25.3 MB → 25.4 MB");
}

// AC4

#[test]
fn ac4_unmerged_under_staged_says_to_resolve_in_the_working_tree() {
    assert_eq!(
        Summary::Unmerged.text(),
        "unmerged: resolve in the working tree"
    );
    let area = screen();
    let buf = draw(SummaryView(&Summary::Unmerged), area);
    assert_centred(&buf, area, "unmerged: resolve in the working tree");
}

// AC5

#[test]
fn ac5_loading_message() {
    assert_eq!(Notice::Loading.text(), "loading…");
    let area = Rect::new(0, 0, 40, 10);
    assert_centred(&draw(NoticeView(Notice::Loading), area), area, "loading…");
}

#[test]
fn ac5_git_timed_out_message() {
    assert_eq!(Notice::GitTimedOut.text(), "git timed out");
    let area = Rect::new(0, 0, 41, 11);
    let buf = draw(NoticeView(Notice::GitTimedOut), area);
    assert_centred(&buf, area, "git timed out");
}

// AC6

#[test]
fn ac6_no_changes_message() {
    assert_eq!(Notice::NoChanges.text(), "no changes");
    let area = screen();
    assert_centred(
        &draw(NoticeView(Notice::NoChanges), area),
        area,
        "no changes",
    );
}

// AC7

#[test]
fn ac7_below_40_columns_is_too_small() {
    assert!(is_too_small(39, 8));
    assert!(is_too_small(39, 24));
    assert!(is_too_small(0, 0));
}

#[test]
fn ac7_below_8_rows_is_too_small() {
    assert!(is_too_small(40, 7));
    assert!(is_too_small(200, 7));
}

#[test]
fn ac7_exactly_40_by_8_is_large_enough() {
    assert_eq!((MIN_COLUMNS, MIN_ROWS), (40, 8));
    assert!(!is_too_small(40, 8));
    assert!(!is_too_small(80, 24));
}

#[test]
fn ac7_too_small_screen_shows_only_the_message() {
    for area in [Rect::new(0, 0, 39, 8), Rect::new(0, 0, 40, 7)] {
        let buf = draw(NoticeView(Notice::TerminalTooSmall), area);
        assert_centred(&buf, area, "terminal too small");
    }
    assert_eq!(Notice::TerminalTooSmall.text(), "terminal too small");
}

// AC8

#[test]
fn ac8_summary_draws_no_pane_gutter_or_border() {
    let area = screen();
    for summary in [
        binary(Some(12_480), Some(13_102)),
        submodule(true),
        too_large(),
        Summary::Unmerged,
    ] {
        let buf = draw(SummaryView(&summary), area);
        let drawn = lines(&buf, area);
        // Only the text line exists: no border, line numbers, markers or bands elsewhere.
        assert_eq!(drawn.len(), 1, "{summary:?}: {drawn:?}");
        assert_eq!(drawn[0].2, summary.text());
    }
}

// AC11

#[test]
fn ac11_centring_holds_in_an_area_that_does_not_start_at_the_origin() {
    let area = Rect::new(20, 3, 61, 19);
    let buf = draw(SummaryView(&binary(Some(12_480), Some(13_102))), area);
    assert_centred(&buf, area, "binary file · 12,480 → 13,102 bytes");
    let buf = draw(NoticeView(Notice::NoChanges), area);
    assert_centred(&buf, area, "no changes");
}

#[test]
fn ac11_exact_centre_where_the_free_space_is_even() {
    // 80 - 10 = 70 columns free: 35 on each side; 25 - 1 = 24 rows free: 12 on each side.
    let area = Rect::new(0, 0, 80, 25);
    let buf = draw(NoticeView(Notice::NoChanges), area);
    assert_eq!(lines(&buf, area), vec![(12, 35, "no changes".to_string())]);
    // 81 - 35 = 46 columns free: 23 on each side.
    let area = Rect::new(0, 0, 81, 25);
    let buf = draw(SummaryView(&binary(Some(12_480), Some(13_102))), area);
    assert_eq!(
        lines(&buf, area),
        vec![(12, 23, "binary file · 12,480 → 13,102 bytes".to_string())]
    );
}

#[test]
fn ac11_every_short_message_is_centred() {
    let area = Rect::new(0, 0, 60, 15);
    for notice in [
        Notice::Loading,
        Notice::GitTimedOut,
        Notice::NoChanges,
        Notice::TerminalTooSmall,
    ] {
        let buf = draw(NoticeView(notice), area);
        assert_centred(&buf, area, notice.text());
    }
}

#[test]
fn ac11_text_wider_than_the_area_is_cut_at_its_right_edge() {
    let area = Rect::new(2, 1, 20, 3);
    let buf = draw(SummaryView(&binary(Some(12_480), Some(13_102))), area);
    assert_eq!(
        lines(&buf, area),
        vec![(2, 2, "binary file · 12,480".to_string())]
    );
}

#[test]
fn ac11_an_empty_area_draws_nothing() {
    let buf = draw(NoticeView(Notice::NoChanges), Rect::new(0, 0, 0, 5));
    assert!(buf.content.is_empty());
    let mut buf = Buffer::empty(Rect::new(0, 0, 10, 3));
    NoticeView(Notice::NoChanges).render(Rect::new(0, 0, 10, 0), &mut buf);
    assert_eq!(buf, Buffer::empty(Rect::new(0, 0, 10, 3)));
}

#[test]
fn ac3_ac10_megabytes_round_to_the_nearest_tenth() {
    assert_eq!(megabytes(25_349_999), "25.3 MB");
    assert_eq!(megabytes(25_350_000), "25.4 MB");
    assert_eq!(megabytes(25_949_999), "25.9 MB");
    assert_eq!(megabytes(25_950_000), "26.0 MB");
}

// Snapshots at the story's sizes (Notes, D032).

/// Expected: an 80x24 screen blank but for `binary file · 12,480 → 13,102 bytes` on row 11
/// (23 rows free, 11 above), starting at column 22 (45 columns free, 22 to the left), in the
/// default style; no border, gutter, line numbers or cursor marks.
#[test]
fn ac1_ac8_ac11_binary_summary_snapshot_80x24() {
    let buf = draw(
        SummaryView(&binary(Some(12_480), Some(13_102))),
        Rect::new(0, 0, 80, 24),
    );
    insta::assert_snapshot!(format!("{buf:?}"));
}

/// Expected: at exactly 40x8 the summary is drawn normally: `binary file · 12,480 → 13,102 bytes`
/// on row 3 (7 rows free, 3 above), starting at column 2 (5 columns free, 2 to the left).
#[test]
fn ac7_ac11_binary_summary_snapshot_40x8() {
    let buf = draw(
        SummaryView(&binary(Some(12_480), Some(13_102))),
        Rect::new(0, 0, 40, 8),
    );
    insta::assert_snapshot!(format!("{buf:?}"));
}

/// Expected: a 39x8 screen holds only `terminal too small`, on row 3 (7 rows free, 3 above),
/// starting at column 10 (21 columns free, 10 to the left); every other cell blank.
#[test]
fn ac7_ac11_terminal_too_small_snapshot_39x8() {
    assert!(is_too_small(39, 8));
    let buf = draw(NoticeView(Notice::TerminalTooSmall), Rect::new(0, 0, 39, 8));
    insta::assert_snapshot!(format!("{buf:?}"));
}
