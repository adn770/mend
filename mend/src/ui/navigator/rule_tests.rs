//! S098 tests: the rule above the commit details and the bold keys (D053, D063, D076).

use std::time::{Duration, UNIX_EPOCH};

use jiff::tz::TimeZone;
use mend_core::git::Commit;
use ratatui::style::{Color, Modifier};

use super::*;
use crate::ui::colors::{Background, Depth};

/// 2026-12-03 14:02:00 UTC.
const AT_1402: u64 = 1_796_306_520;
/// 2026-12-03 23:30:00 UTC.
const AT_2330: u64 = 1_796_340_600;

const ID: &str = "9a8b7c6d5e4f30211203948576a1b2c3d4e5f607";
const PARENT_A: &str = "dea5fdde545560e31a0ce3cc667bf8316a0d14f7";
const PARENT_B: &str = "2f030c546c46d2a0c1042c0f2ee1186670e81593";

/// A commit by Ada, made by her, with one parent and no names: its details are three lines
/// (`commit`, `author`, `parent`).
fn commit(message: &str) -> Commit {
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
        subject: message.lines().next().unwrap_or("").to_string(),
        message: format!("{message}\n"),
        names: Vec::new(),
    }
}

/// A merge by Ada committed by Grace later, on two branches: its details are `commit`, `author`,
/// `committer`, `parents` and the names line, five lines.
fn merge() -> Commit {
    let mut commit = commit("merge the topic");
    commit.parents = vec![PARENT_A.to_string(), PARENT_B.to_string()];
    commit.committer_name = "Grace Committer".to_string();
    commit.committer_date = UNIX_EPOCH + Duration::from_secs(AT_2330);
    commit.names = vec!["main".to_string(), "v1.0".to_string()];
    commit
}

/// A navigator drawn in a buffer, its message panel's inside addressed by row and column.
struct Drawn {
    buf: Buffer,
    /// The first column of the message panel's inside.
    x: u16,
    /// The columns of the message panel's inside.
    width: u16,
    /// The rows of the message panel's inside.
    height: u16,
    /// The message panel's top border cell, whose style is the panel's border style.
    border: ratatui::buffer::Cell,
}

/// How a navigator is drawn in the tests.
#[derive(Clone, Copy)]
struct Setup {
    depth: Depth,
    /// The message panel has the focus.
    focused: bool,
    /// The details are shown.
    details: bool,
    /// The rows of the message panel's inside.
    inner_rows: u16,
    /// The columns of the whole navigator: the message panel's inside is `columns / 2 - 2`.
    columns: u16,
    /// The rows the message is scrolled by.
    scroll: usize,
}

impl Setup {
    fn new() -> Setup {
        Setup {
            depth: Depth::Colors16,
            focused: false,
            details: true,
            inner_rows: 10,
            columns: 120,
            scroll: 0,
        }
    }
    fn depth(self, depth: Depth) -> Setup {
        Setup { depth, ..self }
    }
    fn focused(self) -> Setup {
        Setup {
            focused: true,
            ..self
        }
    }
    fn hidden(self) -> Setup {
        Setup {
            details: false,
            ..self
        }
    }
    fn rows(self, inner_rows: u16) -> Setup {
        Setup { inner_rows, ..self }
    }
    fn columns(self, columns: u16) -> Setup {
        Setup { columns, ..self }
    }
    fn scrolled(self, scroll: usize) -> Setup {
        Setup { scroll, ..self }
    }

    fn draw(self, commit: Commit) -> Drawn {
        let styles = Styles::new(self.depth, Background::Dark, false);
        let area = Rect::new(0, 0, self.columns, self.inner_rows + 2);
        let mut buf = Buffer::empty(area);
        let commits = [commit];
        let navigator = Navigator {
            commits: &commits,
            selected: 0,
            zone: &TimeZone::UTC,
            tab_width: 4,
            styles: &styles,
        };
        let view = NavigatorView {
            list_top: 0,
            message_scroll: self.scroll,
            details: self.details,
            list_focused: false,
            message_focused: self.focused,
        };
        let rows = [0];
        let list = ListRows {
            rows: &rows,
            filter: "",
            more: false,
            cut: false,
        };
        navigator.render_as(view, list, area, &mut buf);
        let (list_width, message_width) = split_width(self.columns);
        Drawn {
            border: buf[(list_width + 1, 0)].clone(),
            x: list_width + 1,
            width: message_width - 2,
            height: self.inner_rows,
            buf,
        }
    }
}

impl Drawn {
    fn cell(&self, row: u16, col: u16) -> &ratatui::buffer::Cell {
        &self.buf[(self.x + col, 1 + row)]
    }

    /// The text of the message panel's inner `row`, trailing spaces removed.
    fn text(&self, row: u16) -> String {
        (0..self.width)
            .map(|col| self.cell(row, col).symbol())
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    fn texts(&self) -> Vec<String> {
        (0..self.height).map(|row| self.text(row)).collect()
    }

    /// Whether the whole inner `row` is `─`.
    fn is_rule(&self, row: u16) -> bool {
        (0..self.width).all(|col| self.cell(row, col).symbol() == "─")
    }

    fn rule_rows(&self) -> Vec<u16> {
        (0..self.height).filter(|row| self.is_rule(*row)).collect()
    }

    /// Whether the cell at `row`, `col` is bold.
    fn bold(&self, row: u16, col: u16) -> bool {
        self.cell(row, col).modifier.contains(Modifier::BOLD)
    }

    /// The columns of `row` that are bold.
    fn bold_columns(&self, row: u16) -> Vec<u16> {
        (0..self.width).filter(|col| self.bold(row, *col)).collect()
    }

    /// The row whose text starts with `start`.
    fn row_starting(&self, start: &str) -> u16 {
        (0..self.height)
            .find(|row| self.text(*row).starts_with(start))
            .unwrap_or_else(|| panic!("no row starts with {start:?}: {:?}", self.texts()))
    }
}

/// A message of `count` lines, `line 1` to `line <count>`.
fn lines(count: usize) -> String {
    (1..=count)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n")
}

// AC1: the rule

#[test]
fn ac1_a_rule_fills_the_row_above_the_details() {
    // Ten inner rows, three details rows: the rule on row 6, the details on rows 7 to 9.
    let drawn = Setup::new().draw(commit("describe the fixture"));
    assert!(drawn.is_rule(6), "{:?}", drawn.texts());
    assert_eq!(drawn.rule_rows(), [6], "{:?}", drawn.texts());
    assert!(drawn.text(7).starts_with("commit "), "{:?}", drawn.texts());
    assert!(drawn.text(8).starts_with("author "), "{:?}", drawn.texts());
    assert!(drawn.text(9).starts_with("parent "), "{:?}", drawn.texts());
    assert_eq!(drawn.text(0), "describe the fixture");
}

#[test]
fn ac1_the_message_has_one_row_fewer_than_before() {
    // Before: seven message rows; now six, the rule taking the seventh.
    let drawn = Setup::new().draw(commit(&lines(12)));
    let message: Vec<String> = (0..6).map(|row| drawn.text(row)).collect();
    assert_eq!(
        message,
        ["line 1", "line 2", "line 3", "line 4", "line 5", "line 6"]
    );
    assert!(drawn.is_rule(6), "{:?}", drawn.texts());
}

#[test]
fn ac1_the_rule_has_the_border_style_of_an_unfocused_panel() {
    let drawn = Setup::new().draw(commit("describe the fixture"));
    assert!(drawn.is_rule(6), "{:?}", drawn.texts());
    // The unfocused border is the plain style: no colour and no modifier.
    assert_eq!(drawn.border.fg, Color::Reset);
    assert_eq!(drawn.border.bg, Color::Reset);
    assert_eq!(drawn.border.modifier, Modifier::empty());
    for col in 0..drawn.width {
        let cell = drawn.cell(6, col);
        assert_eq!(cell.fg, Color::Reset, "column {col}");
        assert_eq!(cell.bg, Color::Reset, "column {col}");
        assert_eq!(cell.modifier, Modifier::empty(), "column {col}");
        assert_eq!(cell.fg, drawn.border.fg, "column {col}");
        assert_eq!(cell.bg, drawn.border.bg, "column {col}");
        assert_eq!(cell.modifier, drawn.border.modifier, "column {col}");
    }
    assert!(!drawn.bold(6, 0));
}

#[test]
fn ac1_the_rule_has_the_focused_border_style_while_the_panel_has_focus() {
    let drawn = Setup::new().focused().draw(commit("describe the fixture"));
    assert!(drawn.border.modifier.contains(Modifier::BOLD));
    assert_eq!(drawn.border.fg, Color::Cyan);
    for col in 0..drawn.width {
        let cell = drawn.cell(6, col);
        assert_eq!(cell.symbol(), "─", "column {col}");
        assert_eq!(cell.fg, Color::Cyan, "column {col}");
        assert_eq!(cell.modifier, drawn.border.modifier, "column {col}");
    }
}

#[test]
fn ac1_the_rule_spans_the_inner_width_of_a_narrower_panel() {
    let drawn = Setup::new()
        .columns(70)
        .draw(commit("describe the fixture"));
    assert_eq!(drawn.width, 33);
    // At 33 columns the hash and the author wrap: five rows of details, the rule on row 4.
    assert!(drawn.is_rule(4), "{:?}", drawn.texts());
    assert!(drawn.text(5).starts_with("commit "), "{:?}", drawn.texts());
}

// AC2: the details hidden

#[test]
fn ac2_without_the_details_there_is_no_rule_and_the_message_has_every_row() {
    let drawn = Setup::new().hidden().draw(commit(&lines(12)));
    assert_eq!(drawn.rule_rows(), Vec::<u16>::new(), "{:?}", drawn.texts());
    let message: Vec<String> = (0..10).map(|row| drawn.text(row)).collect();
    let want: Vec<String> = (1..=10).map(|n| format!("line {n}")).collect();
    assert_eq!(message, want);
}

// AC3: a panel too short for all three

#[test]
fn ac3_a_scrolled_message_keeps_the_rule_and_the_details_in_place() {
    // Twelve lines in six rows, scrolled by four: lines 5 to 10 above the rule on row 6.
    let drawn = Setup::new().scrolled(4).draw(commit(&lines(12)));
    let message: Vec<String> = (0..6).map(|row| drawn.text(row)).collect();
    assert_eq!(
        message,
        ["line 5", "line 6", "line 7", "line 8", "line 9", "line 10"]
    );
    assert_eq!(drawn.rule_rows(), [6], "{:?}", drawn.texts());
    assert!(drawn.text(7).starts_with("commit "), "{:?}", drawn.texts());
    assert!(drawn.text(8).starts_with("author "), "{:?}", drawn.texts());
    assert!(drawn.text(9).starts_with("parent "), "{:?}", drawn.texts());
}

#[test]
fn ac3_a_message_scrolled_to_its_end_stops_above_the_rule() {
    // Scrolled past its end, the message shows its last six lines and no more.
    let drawn = Setup::new().scrolled(100).draw(commit(&lines(12)));
    let message: Vec<String> = (0..6).map(|row| drawn.text(row)).collect();
    assert_eq!(
        message,
        [
            "line 7", "line 8", "line 9", "line 10", "line 11", "line 12"
        ]
    );
    assert_eq!(drawn.rule_rows(), [6], "{:?}", drawn.texts());
    assert!(drawn.text(7).starts_with("commit "), "{:?}", drawn.texts());
}

#[test]
fn ac3_the_rule_stays_right_above_the_details_when_the_message_gets_one_row() {
    let drawn = Setup::new().rows(5).draw(commit(&lines(4)));
    assert_eq!(drawn.text(0), "line 1");
    assert!(drawn.is_rule(1), "{:?}", drawn.texts());
    assert!(drawn.text(2).starts_with("commit "), "{:?}", drawn.texts());
    assert!(drawn.text(4).starts_with("parent "), "{:?}", drawn.texts());
}

#[test]
fn ac3_with_no_row_left_for_the_message_the_rule_is_above_the_details() {
    let drawn = Setup::new().rows(4).draw(commit(&lines(4)));
    assert!(drawn.is_rule(0), "{:?}", drawn.texts());
    assert!(drawn.text(1).starts_with("commit "), "{:?}", drawn.texts());
    assert!(drawn.text(3).starts_with("parent "), "{:?}", drawn.texts());
    assert!(
        !drawn.texts().iter().any(|row| row.starts_with("line")),
        "{:?}",
        drawn.texts()
    );
}

#[test]
fn ac3_with_just_the_rows_of_the_details_there_is_no_rule_and_no_message() {
    let drawn = Setup::new().rows(3).draw(commit(&lines(4)));
    assert_eq!(drawn.rule_rows(), Vec::<u16>::new(), "{:?}", drawn.texts());
    assert!(drawn.text(0).starts_with("commit "), "{:?}", drawn.texts());
    assert!(drawn.text(2).starts_with("parent "), "{:?}", drawn.texts());
}

#[test]
fn ac3_a_panel_shorter_than_the_details_shows_what_it_can_as_before() {
    let drawn = Setup::new().rows(2).draw(commit(&lines(4)));
    assert_eq!(drawn.rule_rows(), Vec::<u16>::new(), "{:?}", drawn.texts());
    assert!(drawn.text(0).starts_with("commit "), "{:?}", drawn.texts());
    assert!(drawn.text(1).starts_with("author "), "{:?}", drawn.texts());
}

// AC4: bold keys

/// The columns of the first `len` characters of a row, to compare with the bold columns.
fn first(len: usize) -> Vec<u16> {
    (0..u16::try_from(len).unwrap_or(0)).collect()
}

#[test]
fn ac4_the_keys_are_bold_in_the_normal_text_colour_and_their_values_plain() {
    let drawn = Setup::new().draw(commit("describe the fixture"));
    for (key, row) in [("commit", 7), ("author", 8), ("parent", 9)] {
        assert!(drawn.text(row).starts_with(key), "{:?}", drawn.texts());
        assert_eq!(drawn.bold_columns(row), first(key.len()), "{key}");
        for col in 0..u16::try_from(key.len()).unwrap_or(0) {
            assert_eq!(drawn.cell(row, col).fg, Color::Reset, "{key} column {col}");
        }
        let value = u16::try_from(key.len() + 1).unwrap_or(0);
        assert!(!drawn.bold(row, value), "{key}'s value starts bold");
        assert_eq!(drawn.cell(row, value).fg, Color::Reset, "{key}'s value");
    }
}

#[test]
fn ac4_committer_and_parents_are_keys_too() {
    // Rows: message 4 rows (rule on row 4 of a 10-row panel with 5 details), details 5 to 9.
    let drawn = Setup::new().draw(merge());
    for (key, row) in [
        ("commit", 5),
        ("author", 6),
        ("committer", 7),
        ("parents", 8),
    ] {
        assert!(drawn.text(row).starts_with(key), "{:?}", drawn.texts());
        assert_eq!(drawn.bold_columns(row), first(key.len()), "{key}");
    }
}

#[test]
fn ac4_the_names_line_and_the_message_are_plain() {
    let drawn = Setup::new().draw(merge());
    assert_eq!(drawn.text(9), "main, v1.0");
    assert_eq!(drawn.bold_columns(9), Vec::<u16>::new());
    assert_eq!(drawn.text(0), "merge the topic");
    assert_eq!(drawn.bold_columns(0), Vec::<u16>::new());
    assert!(drawn.is_rule(4), "{:?}", drawn.texts());
    assert_eq!(
        drawn.bold_columns(4),
        Vec::<u16>::new(),
        "the rule is plain"
    );
}

// AC5: wrapped items

#[test]
fn ac5_a_wrapped_item_keeps_its_key_bold_on_its_first_row_only() {
    let mut commit = commit("describe the fixture");
    commit.author_name = "Augusta Ada King Countess of Lovelace".to_string();
    commit.committer_name = commit.author_name.clone();
    // 50 columns: the message panel's inside is 23 columns wide.
    let drawn = Setup::new().rows(14).columns(50).draw(commit);
    let first_row = drawn.row_starting("author ");
    assert_eq!(
        drawn.bold_columns(first_row),
        first(6),
        "{:?}",
        drawn.texts()
    );
    let end = drawn.row_starting("parent ");
    assert!(end - first_row > 2, "the item wraps: {:?}", drawn.texts());
    for row in first_row + 1..end {
        assert_eq!(
            drawn.bold_columns(row),
            Vec::<u16>::new(),
            "row {row}: {:?}",
            drawn.texts()
        );
    }
}

#[test]
fn ac5_the_full_hash_still_wraps_whole_with_its_key_bold_on_the_first_row_only() {
    // 40 columns: 18 inside; `commit ` and the 40-character hash take three rows.
    let drawn = Setup::new()
        .rows(14)
        .columns(40)
        .draw(commit("describe the fixture"));
    let first_row = drawn.row_starting("commit ");
    assert_eq!(
        drawn.bold_columns(first_row),
        first(6),
        "{:?}",
        drawn.texts()
    );
    let end = drawn.row_starting("author ");
    assert!(end - first_row >= 3, "the hash wraps: {:?}", drawn.texts());
    let rows: Vec<String> = (first_row..end).map(|row| drawn.text(row)).collect();
    assert_eq!(rows.concat().replace(' ', ""), format!("commit{ID}"));
    for row in first_row + 1..end {
        assert_eq!(drawn.bold_columns(row), Vec::<u16>::new(), "row {row}");
    }
}

// AC6: colour off

#[test]
fn ac6_with_colour_off_the_keys_are_bold() {
    let drawn = Setup::new()
        .depth(Depth::None)
        .draw(commit("describe the fixture"));
    for (key, row) in [("commit", 7), ("author", 8), ("parent", 9)] {
        assert!(drawn.text(row).starts_with(key), "{:?}", drawn.texts());
        assert_eq!(drawn.bold_columns(row), first(key.len()), "{key}");
        let value = u16::try_from(key.len() + 1).unwrap_or(0);
        assert!(!drawn.bold(row, value), "{key}'s value starts bold");
    }
}

#[test]
fn ac6_with_colour_off_the_rule_is_drawn_without_colour() {
    for focused in [false, true] {
        let setup = Setup::new().depth(Depth::None);
        let setup = if focused { setup.focused() } else { setup };
        let drawn = setup.draw(commit("describe the fixture"));
        assert!(drawn.is_rule(6), "{:?}", drawn.texts());
        for col in 0..drawn.width {
            let cell = drawn.cell(6, col);
            assert_eq!(cell.fg, Color::Reset, "focused {focused}, column {col}");
            assert_eq!(cell.bg, Color::Reset, "focused {focused}, column {col}");
            assert_eq!(
                cell.modifier, drawn.border.modifier,
                "focused {focused}, column {col}"
            );
        }
    }
}
