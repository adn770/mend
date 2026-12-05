//! S085 tests: the navigator's size and the text of its panels (D012, D031, D057, D063, D067,
//! D076).

use std::time::{Duration, UNIX_EPOCH};

use jiff::tz::{self, TimeZone};
use mend_core::git::Commit;

use super::*;
use crate::ui::colors::{Background, Depth};
use crate::ui::text::text_width;

/// 2026-12-03 14:02:00 UTC.
const AT_1402: u64 = 1_796_306_520;
/// 2026-12-03 23:30:00 UTC.
const AT_2330: u64 = 1_796_340_600;

const ID: &str = "9a8b7c6d5e4f30211203948576a1b2c3d4e5f607";
const PARENT_A: &str = "dea5fdde545560e31a0ce3cc667bf8316a0d14f7";
const PARENT_B: &str = "2f030c546c46d2a0c1042c0f2ee1186670e81593";

/// A commit by Ada, made by her, at 14:02 UTC, with one parent and no names.
fn commit() -> Commit {
    Commit {
        id: ID.to_string(),
        short_id: ID[..7].to_string(),
        parents: vec![PARENT_A.to_string()],
        author_name: "Ada Author".to_string(),
        author_email: "ada@example.invalid".to_string(),
        author_date: UNIX_EPOCH + Duration::from_secs(AT_1402),
        committer_name: "Ada Author".to_string(),
        committer_email: "ada@example.invalid".to_string(),
        committer_date: UNIX_EPOCH + Duration::from_secs(AT_1402),
        subject: "describe the fixture".to_string(),
        message: "describe the fixture\n".to_string(),
        names: Vec::new(),
    }
}

/// The lines of the details subpanel of `commit`, dates shown in `zone`.
fn lines(commit: &Commit, zone: &TimeZone) -> Vec<String> {
    details_items(commit, zone)
        .into_iter()
        .map(|item| item.line)
        .collect()
}

// AC7: the navigator's rows

#[test]
fn ac7_the_navigator_takes_the_percentage_of_the_rows_rounded_down() {
    assert_eq!(navigator_rows(40, 33), 13); // 13.2
    assert_eq!(navigator_rows(24, 33), 7); // 7.92
    assert_eq!(navigator_rows(100, 33), 33);
    assert_eq!(navigator_rows(30, 25), 7); // 7.5
    assert_eq!(navigator_rows(40, 80), 32);
    assert_eq!(navigator_rows(40, 20), 8);
}

#[test]
fn ac7_the_navigator_takes_at_least_five_rows() {
    assert_eq!(navigator_rows(10, 20), 5); // 2
    assert_eq!(navigator_rows(20, 20), 5); // 4
    assert_eq!(navigator_rows(25, 20), 5); // exactly 5
    assert_eq!(navigator_rows(19, 33), 6); // 6.27, above the floor
    assert_eq!(navigator_rows(20, 33), 6); // 6.6
}

#[test]
fn ac7_the_navigator_starts_hidden_under_20_rows() {
    assert!(starts_hidden(19));
    assert!(starts_hidden(8));
    assert!(!starts_hidden(20));
    assert!(!starts_hidden(40));
}

#[test]
fn ac7_the_list_and_the_message_split_the_width_evenly() {
    assert_eq!(split_width(90), (45, 45));
    assert_eq!(split_width(120), (60, 60));
    for total in [31, 89, 91, 119] {
        let (list, message) = split_width(total);
        assert_eq!(list + message, total, "total {total}");
        assert!(
            list.abs_diff(message) <= 1,
            "total {total}: {list}, {message}"
        );
    }
}

// AC9: control characters of commit text

#[test]
fn ac9_c0_controls_are_shown_in_caret_notation() {
    assert_eq!(visible_text("a\x1bb"), "a^[b");
    assert_eq!(visible_text("\x07"), "^G");
    assert_eq!(visible_text("\x00"), "^@");
    assert_eq!(visible_text("\x1f"), "^_");
    assert_eq!(visible_text("x\x1b[31my"), "x^[[31my");
}

#[test]
fn ac9_del_and_c1_controls_are_shown_as_a_file_shows_them() {
    assert_eq!(visible_text("\x7f"), "^?");
    assert_eq!(visible_text("\u{80}"), "<80>");
    assert_eq!(visible_text("\u{9b}"), "<9b>");
    assert_eq!(visible_text("\u{9f}"), "<9f>");
}

#[test]
fn ac9_ordinary_text_tabs_and_line_ends_are_left_alone() {
    assert_eq!(visible_text("héllo ✓ 日本"), "héllo ✓ 日本");
    assert_eq!(visible_text("a\tb\nc"), "a\tb\nc");
}

#[test]
fn ac9_a_subject_row_shows_its_controls_in_caret_notation() {
    assert_eq!(subject_row("fix\x1b[2J it", 30, 4), "fix^[[2J it");
}

#[test]
fn ac9_a_message_row_shows_its_controls_in_caret_notation() {
    assert_eq!(message_rows("x\x1b[2Jy\x07", 30, 4), ["x^[[2Jy^G"]);
    assert_eq!(message_rows("a\r\nb", 30, 4), ["a^M", "b"]);
}

#[test]
fn ac9_nothing_drawn_for_a_commit_holds_a_control_character() {
    let mut commit = commit();
    commit.author_name = "Ev\x1b]52;c;x\x07il".to_string();
    commit.committer_name = "Bo\x1bb".to_string();
    commit.names = vec!["br\x1banch".to_string(), "t\x07ag".to_string()];
    for line in lines(&commit, &TimeZone::UTC) {
        assert!(!line.chars().any(char::is_control), "{line:?}");
    }
    let details = lines(&commit, &TimeZone::UTC).join("\n");
    assert!(details.contains("Ev^[]52;c;x^Gil"), "{details}");
    assert!(details.contains("br^[anch, t^Gag"), "{details}");
}

// AC3: the commit list's row and the message panel's rows

#[test]
fn ac3_a_subject_that_fits_is_shown_whole() {
    assert_eq!(subject_row("record change 7", 20, 4), "record change 7");
    assert_eq!(subject_row("abcdefghij", 10, 4), "abcdefghij");
}

#[test]
fn ac3_a_longer_subject_is_cut_to_the_width_with_an_ellipsis() {
    assert_eq!(subject_row("abcdefghijk", 10, 4), "abcdefghi…");
    assert_eq!(text_width(&subject_row("abcdefghijk", 10, 4)), 10);
}

#[test]
fn ac3_a_cut_counts_columns_not_characters() {
    let row = subject_row("日本語日本語", 10, 4);
    assert_eq!(row, "日本語日…");
    assert!(text_width(&row) <= 10);
}

#[test]
fn ac3_short_message_lines_keep_their_rows_and_blank_lines() {
    assert_eq!(message_rows("one\ntwo", 20, 4), ["one", "two"]);
    assert_eq!(message_rows("one\n\ntwo", 20, 4), ["one", "", "two"]);
}

/// What `rows` say, whatever the rule that broke them: the text without any white space.
fn squeezed(rows: &[String]) -> String {
    rows.concat().split_whitespace().collect()
}

#[test]
fn ac3_a_long_message_is_wrapped_to_the_width_without_losing_text() {
    let rows = message_rows("aaa bbb ccc ddd eee fff", 8, 4);
    assert!(rows.len() > 2, "{rows:?}");
    for row in &rows {
        assert!(text_width(row) <= 8, "{row:?} in {rows:?}");
    }
    assert_eq!(squeezed(&rows), "aaabbbcccdddeeefff");
}

#[test]
fn ac3_a_word_longer_than_the_width_is_still_wrapped() {
    let rows = message_rows(&"x".repeat(20), 8, 4);
    for row in &rows {
        assert!(text_width(row) <= 8, "{row:?} in {rows:?}");
    }
    assert_eq!(squeezed(&rows), "x".repeat(20));
}

#[test]
fn ac3_wide_characters_are_wrapped_by_columns() {
    let rows = message_rows("日本語日本語", 5, 4);
    for row in &rows {
        assert!(text_width(row) <= 5, "{row:?} in {rows:?}");
    }
    assert_eq!(squeezed(&rows), "日本語日本語");
}

// AC9: tabs in the message

#[test]
fn ac9_a_tab_advances_to_the_next_multiple_of_the_tab_width() {
    assert_eq!(message_rows("ab\tc", 30, 4), ["ab  c"]);
    assert_eq!(message_rows("\tx", 30, 4), ["    x"]);
    assert_eq!(message_rows("abcd\tx", 30, 4), ["abcd    x"]);
    assert_eq!(message_rows("abc\td", 30, 8), ["abc     d"]);
}

#[test]
fn ac9_a_notation_is_never_split_across_rows() {
    let rows = message_rows("abcd\x1bef", 5, 4);
    for row in &rows {
        assert!(text_width(row) <= 5, "{row:?} in {rows:?}");
        assert!(!row.ends_with('^'), "{row:?} splits a notation in {rows:?}");
    }
    assert_eq!(squeezed(&rows), "abcd^[ef");
}

// AC4: the details subpanel

#[test]
fn ac4_the_details_of_a_plain_commit() {
    assert_eq!(
        lines(&commit(), &TimeZone::UTC),
        [
            format!("commit {ID}"),
            "author Ada Author 2026-12-03 14:02".to_string(),
            "parent dea5fdd".to_string(),
        ]
    );
}

#[test]
fn ac4_dates_are_shown_in_the_zone_given() {
    let plus_two = TimeZone::fixed(tz::offset(2));
    assert_eq!(
        lines(&commit(), &plus_two)[1],
        "author Ada Author 2026-12-03 16:02"
    );
    let mut late = commit();
    late.author_date = UNIX_EPOCH + Duration::from_secs(AT_2330);
    late.committer_date = late.author_date;
    // The date, not only the time, follows the zone.
    assert_eq!(
        lines(&late, &plus_two)[1],
        "author Ada Author 2026-12-04 01:30"
    );
}

#[test]
fn ac4_the_committer_is_shown_when_the_name_differs() {
    let mut commit = commit();
    commit.committer_name = "Bo Builder".to_string();
    assert_eq!(
        lines(&commit, &TimeZone::UTC)[2],
        "committer Bo Builder 2026-12-03 14:02"
    );
}

#[test]
fn ac4_the_committer_is_shown_when_only_the_email_differs() {
    let mut commit = commit();
    commit.committer_email = "ada@work.invalid".to_string();
    assert_eq!(
        lines(&commit, &TimeZone::UTC)[2],
        "committer Ada Author 2026-12-03 14:02"
    );
}

#[test]
fn ac4_the_committer_is_shown_when_only_the_date_differs() {
    let mut commit = commit();
    commit.committer_date = UNIX_EPOCH + Duration::from_secs(AT_1402 + 30 * 60);
    assert_eq!(
        lines(&commit, &TimeZone::UTC)[2],
        "committer Ada Author 2026-12-03 14:32"
    );
}

#[test]
fn ac4_a_merge_lists_its_parents_in_order() {
    let mut commit = commit();
    commit.parents = vec![PARENT_A.to_string(), PARENT_B.to_string()];
    assert_eq!(
        lines(&commit, &TimeZone::UTC).last().map(String::as_str),
        Some("parents dea5fdd 2f030c5")
    );
}

#[test]
fn ac4_a_root_commit_has_no_parents_line() {
    let mut commit = commit();
    commit.parents = Vec::new();
    assert_eq!(
        lines(&commit, &TimeZone::UTC),
        [
            format!("commit {ID}"),
            "author Ada Author 2026-12-03 14:02".to_string(),
        ]
    );
}

#[test]
fn ac4_branch_and_tag_names_close_the_details_comma_separated() {
    let mut commit = commit();
    commit.names = vec!["main".to_string(), "v1.0".to_string()];
    let details = lines(&commit, &TimeZone::UTC);
    assert_eq!(details.last().map(String::as_str), Some("main, v1.0"));
    assert_eq!(details.len(), 4, "{details:?}");
}

#[test]
fn ac4_every_item_in_order_on_a_merge_with_names_and_a_committer() {
    let mut commit = commit();
    commit.parents = vec![PARENT_A.to_string(), PARENT_B.to_string()];
    commit.committer_name = "Bo Builder".to_string();
    commit.committer_date = UNIX_EPOCH + Duration::from_secs(AT_1402 + 60);
    commit.names = vec!["main".to_string(), "v1.0".to_string()];
    assert_eq!(
        lines(&commit, &TimeZone::UTC),
        [
            format!("commit {ID}"),
            "author Ada Author 2026-12-03 14:02".to_string(),
            "committer Bo Builder 2026-12-03 14:03".to_string(),
            "parents dea5fdd 2f030c5".to_string(),
            "main, v1.0".to_string(),
        ]
    );
}

// AC5: the pane titles

#[test]
fn ac5_the_titles_name_the_parent_and_the_commit() {
    assert_eq!(
        pane_titles(Some("9a8b7c6"), "3f2c1a9", "src/a.rs", "src/a.rs"),
        (
            "9a8b7c6:src/a.rs".to_string(),
            "3f2c1a9:src/a.rs".to_string()
        )
    );
}

#[test]
fn ac5_the_left_title_of_a_root_commit_is_empty() {
    assert_eq!(
        pane_titles(None, "3f2c1a9", "src/a.rs", "src/a.rs"),
        ("empty".to_string(), "3f2c1a9:src/a.rs".to_string())
    );
}

// AC4 (Q297): a details item wider than the message panel wraps, never cut

/// The message panel's inner rows when `commit` alone is drawn in a navigator `width` columns
/// wide and 12 rows high, trailing spaces removed.
fn drawn_message_rows(commit: Commit, width: u16) -> Vec<String> {
    let styles = Styles::new(Depth::None, Background::Dark, false);
    let area = Rect::new(0, 0, width, 12);
    let mut buf = Buffer::empty(area);
    let commits = [commit];
    Navigator {
        commits: &commits,
        selected: 0,
        zone: &TimeZone::UTC,
        tab_width: 4,
        styles: &styles,
    }
    .render(area, &mut buf);
    let (list, message) = split_width(width);
    (1..area.height - 1)
        .map(|y| {
            (list + 1..list + message - 1)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}

#[test]
fn ac4_a_long_names_item_wraps_onto_the_next_rows_and_stays_whole() {
    let mut commit = commit();
    commit.names = vec![
        "feature/a-rather-long-branch-name".to_string(),
        "release-candidate-tag".to_string(),
    ];
    let rows = drawn_message_rows(commit, 50);
    let item = "feature/a-rather-long-branch-name, release-candidate-tag";
    let tail: Vec<String> = rows
        .iter()
        .skip_while(|row| !row.starts_with("feature/"))
        .cloned()
        .collect();
    assert!(tail.len() > 1, "the names wrap: {rows:?}");
    assert!(!rows.concat().contains(ELLIPSIS), "{rows:?}");
    assert_eq!(squeezed(&tail), squeezed(&[item.to_string()]), "{rows:?}");
}

#[test]
fn ac4_a_long_author_item_wraps_onto_the_next_rows_and_stays_whole() {
    let mut commit = commit();
    commit.author_name = "Augusta Ada King Countess of Lovelace".to_string();
    commit.committer_name = commit.author_name.clone();
    let rows = drawn_message_rows(commit, 50);
    let item = "author Augusta Ada King Countess of Lovelace 2026-12-03 14:02";
    let start = rows
        .iter()
        .position(|row| row.starts_with("author "))
        .unwrap_or_else(|| panic!("the author item is drawn: {rows:?}"));
    let end = rows
        .iter()
        .position(|row| row.starts_with("parent "))
        .unwrap_or_else(|| panic!("the parent item is drawn: {rows:?}"));
    assert!(end - start > 1, "the author item wraps: {rows:?}");
    assert!(!rows.concat().contains(ELLIPSIS), "{rows:?}");
    assert_eq!(
        squeezed(&rows[start..end]),
        squeezed(&[item.to_string()]),
        "{rows:?}"
    );
}
