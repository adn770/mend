//! S039 tests: the pane widget (D013, D014, D020, D024, D033, D038, D043, D047, D052, D053, D057,
//! D061, D063).
//!
//! Layout of every drawn pane: the border takes the first row, the last row and both outer
//! columns; inside it each row is the line-number column (the digits of the larger line count,
//! right-aligned, then the marker column), then the text.

use edtui::{EditorState, Lines};
use mend_core::compare::{
    Change as DiffChange, ChangeKind, LineDiff, Side, WordMarks, diff_lines, diff_words_all,
};
use mend_core::review::{Indent, IndentStyle, ModeChange};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;

use edtui::syntect::highlighting::Color as SyntectColor;

use super::{
    Pane, PaneTitle, TitleHead, TitleNotes, ansi_colour, highlighter, nearest_256,
    number_column_width, syntax_name,
};
use crate::ui::colors::{Background, Change, Depth, Rgb, Styles, rgb_to_256};

const THEME: &str = "Monokai Extended";

/// Five lines each: line 2 is changed (`two` to `TWO`, the word is the whole line), the left line
/// 4 (`four`) is removed, the right line 5 (`six`) is added. Checked with `diff_lines`:
/// changes `1..2 / 1..2`, `3..4 / 3..3`, `5..5 / 4..5`.
const MARK_LEFT: &str = "one\ntwo\nthree\nfour\nfive\n";
const MARK_RIGHT: &str = "one\nTWO\nthree\nfive\nsix\n";

/// Two lines inserted after line 4 (S039 scenario): one change `4..4 / 4..6`.
const INS_LEFT: &str = "l1\nl2\nl3\nl4\nl5\nl6\n";
const INS_RIGHT: &str = "l1\nl2\nl3\nl4\nn1\nn2\nl5\nl6\n";

fn styles(depth: Depth) -> Styles {
    Styles::new(depth, Background::Dark, true)
}

fn editor(text: &str) -> EditorState {
    EditorState::new(Lines::from(text))
}

/// Everything a drawing needs besides the buffer text.
#[derive(Clone)]
struct Setup {
    depth: Depth,
    coloured_underline: bool,
    background: Background,
    highlight: Option<(&'static str, &'static str)>,
    tab_width: usize,
    width: u16,
    height: u16,
    title: String,
    focused: bool,
}

impl Setup {
    fn new() -> Setup {
        Setup {
            depth: Depth::Truecolor,
            coloured_underline: true,
            background: Background::Dark,
            highlight: None,
            tab_width: 4,
            width: 30,
            height: 12,
            title: "title".to_string(),
            focused: false,
        }
    }

    fn focused(mut self) -> Setup {
        self.focused = true;
        self
    }

    fn depth(mut self, depth: Depth) -> Setup {
        self.depth = depth;
        self
    }

    fn plain_underline(mut self) -> Setup {
        self.coloured_underline = false;
        self
    }

    fn light(mut self) -> Setup {
        self.background = Background::Light;
        self
    }

    fn rust(mut self) -> Setup {
        self.highlight = Some((THEME, "a.rs"));
        self
    }

    fn tab_width(mut self, tab_width: usize) -> Setup {
        self.tab_width = tab_width;
        self
    }

    fn size(mut self, width: u16, height: u16) -> Setup {
        self.width = width;
        self.height = height;
        self
    }

    fn title(mut self, title: &str) -> Setup {
        self.title = title.to_string();
        self
    }

    fn styles(&self) -> Styles {
        Styles::new(self.depth, self.background, self.coloured_underline)
    }
}

/// Draws the pane of `side` for the texts `left` and `right`; `shown` is what the pane holds
/// (normally its own side's text).
fn draw_text(side: Side, left: &str, right: &str, shown: &str, setup: &Setup) -> Buffer {
    let diff = diff_lines(left, right);
    let words = diff_words_all(left, right, &diff.changes);
    draw_with(side, shown, &diff, &words, setup)
}

fn draw(side: Side, left: &str, right: &str, setup: &Setup) -> Buffer {
    let shown = match side {
        Side::Left => left,
        Side::Right => right,
    };
    draw_text(side, left, right, shown, setup)
}

fn draw_with(
    side: Side,
    shown: &str,
    diff: &LineDiff,
    words: &[WordMarks],
    setup: &Setup,
) -> Buffer {
    let styles = setup.styles();
    let mut state = editor(shown);
    let area = Rect::new(0, 0, setup.width, setup.height);
    let mut buf = Buffer::empty(area);
    Pane {
        state: &mut state,
        side,
        diff,
        words,
        styles: &styles,
        title: &setup.title,
        highlighter: setup
            .highlight
            .and_then(|(theme, file)| highlighter(theme, setup.depth, file, "")),
        tab_width: setup.tab_width,
        focused: setup.focused,
    }
    .render(area, &mut buf);
    buf
}

/// The same diff with its changes taken away: the line colours, markers and underline are gone,
/// the syntax colours are what is left.
fn baseline(side: Side, left: &str, right: &str, setup: &Setup) -> Buffer {
    let mut diff = diff_lines(left, right);
    diff.changes.clear();
    let shown = match side {
        Side::Left => left,
        Side::Right => right,
    };
    draw_with(side, shown, &diff, &[], setup)
}

/// The row of a buffer line `index` (counted from 0): the border takes the first row.
fn y(index: u16) -> u16 {
    1 + index
}

/// The column where the text starts, for a line-number column `number_width` wide.
fn text_x(number_width: u16) -> u16 {
    1 + number_width
}

fn cell(buf: &Buffer, x: u16, y: u16) -> &Cell {
    &buf[(x, y)]
}

/// The text between the borders of a row, trailing blanks removed.
fn inner(buf: &Buffer, y: u16) -> String {
    (1..buf.area.width - 1)
        .map(|x| buf[(x, y)].symbol())
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// The marker of a line: the first column after the digits.
fn marker(buf: &Buffer, digits: u16, y: u16) -> String {
    buf[(1 + digits, y)].symbol().to_string()
}

/// The cells of a row from the first text column to the last column inside the border.
fn text_cells(buf: &Buffer, number_width: u16, y: u16) -> Vec<&Cell> {
    (text_x(number_width)..buf.area.width - 1)
        .map(|x| &buf[(x, y)])
        .collect()
}

fn bg(style: Style) -> Color {
    style.bg.expect("the style has a background")
}

fn has_underline(cell: &Cell) -> bool {
    cell.modifier.contains(Modifier::UNDERLINED)
}

// ---------------------------------------------------------------------------------------- AC1

fn counts(left: usize, right: usize) -> LineDiff {
    LineDiff {
        changes: Vec::new(),
        left_lines: left,
        right_lines: right,
        missing_final_newline: None,
    }
}

#[test]
fn ac1_number_column_is_the_digits_of_the_larger_line_count_plus_the_marker() {
    assert_eq!(number_column_width(&counts(120, 98)), 4);
    assert_eq!(number_column_width(&counts(98, 120)), 4);
    assert_eq!(number_column_width(&counts(9, 9)), 2);
    assert_eq!(number_column_width(&counts(10, 3)), 3);
    assert_eq!(number_column_width(&counts(99, 99)), 3);
    assert_eq!(number_column_width(&counts(99, 100)), 4);
}

#[test]
fn ac1_scenario_both_panes_use_four_columns_for_120_and_98_lines() {
    let left: String = (0..120).map(|_| "text\n").collect();
    let right: String = (0..98).map(|_| "text\n").collect();
    let setup = Setup::new().size(20, 124);
    let l = draw(Side::Left, &left, &right, &setup);
    let r = draw(Side::Right, &left, &right, &setup);
    // Three digits, the marker, then the text, on both panes.
    assert_eq!(inner(&l, y(0)), "  1 text");
    assert_eq!(inner(&r, y(0)), "  1 text");
    assert_eq!(inner(&r, y(97)), " 98 text");
    // The left pane's extra lines are removed lines: the marker follows the three digits.
    assert_eq!(inner(&l, y(119)), "120-text");
    assert_eq!(inner(&r, y(98)), "");
}

#[test]
fn ac1_the_line_number_column_sits_inside_the_border() {
    let buf = draw(Side::Left, "a\n", "a\n", &Setup::new().size(10, 3));
    assert_eq!(cell(&buf, 0, y(0)).symbol(), "│");
    assert_eq!(cell(&buf, 1, y(0)).symbol(), "1");
    assert_eq!(cell(&buf, 3, y(0)).symbol(), "a");
}

// ---------------------------------------------------------------------------------------- AC2

#[test]
fn ac2_markers_in_every_colour_mode_and_no_extra_column() {
    for depth in [
        Depth::Truecolor,
        Depth::Colors256,
        Depth::Colors16,
        Depth::None,
    ] {
        let setup = Setup::new().depth(depth).size(20, 8);
        let l = draw(Side::Left, MARK_LEFT, MARK_RIGHT, &setup);
        let r = draw(Side::Right, MARK_LEFT, MARK_RIGHT, &setup);
        let left_markers: Vec<String> = (0..5).map(|i| marker(&l, 1, y(i))).collect();
        let right_markers: Vec<String> = (0..5).map(|i| marker(&r, 1, y(i))).collect();
        assert_eq!(left_markers, [" ", "~", " ", "-", " "], "{depth:?} left");
        assert_eq!(right_markers, [" ", "~", " ", " ", "+"], "{depth:?} right");
        // The text starts in the same column on every row, marked or not.
        assert_eq!(inner(&l, y(0)), "1 one", "{depth:?}");
        assert_eq!(inner(&l, y(1)), "2~two", "{depth:?}");
        assert_eq!(inner(&l, y(3)), "4-four", "{depth:?}");
        assert_eq!(inner(&r, y(1)), "2~TWO", "{depth:?}");
        assert_eq!(inner(&r, y(4)), "5+six", "{depth:?}");
    }
}

#[test]
fn ac2_scenario_a_line_changed_in_both_files_has_the_separator_on_both_sides() {
    let setup = Setup::new().size(20, 4);
    let l = draw(Side::Left, "x = 1\n", "x = 2\n", &setup);
    let r = draw(Side::Right, "x = 1\n", "x = 2\n", &setup);
    assert_eq!(inner(&l, y(0)), "1~x = 1");
    assert_eq!(inner(&r, y(0)), "1~x = 2");
}

#[test]
fn ac2_scenario_two_lines_inserted_after_line_4_carry_plus_on_the_right_lines_5_and_6() {
    let setup = Setup::new().size(20, 10);
    let l = draw(Side::Left, INS_LEFT, INS_RIGHT, &setup);
    let r = draw(Side::Right, INS_LEFT, INS_RIGHT, &setup);
    let markers: Vec<String> = (0..8).map(|i| marker(&r, 1, y(i))).collect();
    assert_eq!(markers, [" ", " ", " ", " ", "+", "+", " ", " "]);
    assert_eq!(inner(&r, y(4)), "5+n1");
    assert_eq!(inner(&r, y(5)), "6+n2");
    // The left pane has no marker on any of its lines.
    assert!((0..6).all(|i| marker(&l, 1, y(i)) == " "));
}

// ---------------------------------------------------------------------------------------- AC3

const CODE_LEFT: &str = "let x = 1;\nlet z = 2;\n";
const CODE_RIGHT: &str = "let y = 1;\nlet z = 2;\n";

#[test]
fn ac3_changed_line_has_the_line_colour_across_the_pane_and_the_word_the_stronger_shade() {
    for background in [Background::Dark, Background::Light] {
        let mut setup = Setup::new().rust().size(24, 5);
        setup.background = background;
        let styles = setup.styles();
        for (side, shown) in [(Side::Left, CODE_LEFT), (Side::Right, CODE_RIGHT)] {
            let buf = draw_text(side, CODE_LEFT, CODE_RIGHT, shown, &setup);
            let cells = text_cells(&buf, 2, y(0));
            // The word is `x` / `y`: columns 4..5 of the line.
            for (i, c) in cells.iter().enumerate() {
                let want = if i == 4 {
                    bg(styles.word(Change::Changed))
                } else {
                    bg(styles.line(Change::Changed))
                };
                assert_eq!(c.bg, want, "{background:?} {side:?} column {i}");
            }
            // The unchanged line has no diff colour.
            assert!(
                text_cells(&buf, 2, y(1))
                    .iter()
                    .all(|c| c.bg == Color::Reset),
                "{background:?} {side:?}"
            );
        }
    }
}

#[test]
fn ac3_the_syntax_foreground_is_the_one_the_line_has_without_the_diff_highlight() {
    for depth in [Depth::Truecolor, Depth::Colors256] {
        let setup = Setup::new().rust().depth(depth).size(24, 5);
        for (side, shown) in [(Side::Left, CODE_LEFT), (Side::Right, CODE_RIGHT)] {
            let with = draw_text(side, CODE_LEFT, CODE_RIGHT, shown, &setup);
            let without = baseline(side, CODE_LEFT, CODE_RIGHT, &setup);
            let want: Vec<Color> = text_cells(&without, 2, y(0)).iter().map(|c| c.fg).collect();
            let got: Vec<Color> = text_cells(&with, 2, y(0)).iter().map(|c| c.fg).collect();
            assert!(
                want.iter().any(|fg| *fg != Color::Reset),
                "the baseline is highlighted: {want:?}"
            );
            assert_eq!(got, want, "{depth:?} {side:?}");
        }
    }
}

#[test]
fn ac3_added_and_removed_lines_have_their_own_colour_on_their_pane() {
    let setup = Setup::new().size(20, 8);
    let styles = setup.styles();
    let l = draw(Side::Left, MARK_LEFT, MARK_RIGHT, &setup);
    let r = draw(Side::Right, MARK_LEFT, MARK_RIGHT, &setup);
    // Left line 4 (`four`) is removed, right line 5 (`six`) is added; the whole line has the
    // line shade, there are no changed words in a one-sided change.
    assert!(
        text_cells(&l, 2, y(3))
            .iter()
            .all(|c| c.bg == bg(styles.line(Change::Removed)))
    );
    assert!(
        text_cells(&r, 2, y(4))
            .iter()
            .all(|c| c.bg == bg(styles.line(Change::Added)))
    );
    // Equal lines stay plain.
    assert!(text_cells(&l, 2, y(2)).iter().all(|c| c.bg == Color::Reset));
    assert!(text_cells(&r, 2, y(3)).iter().all(|c| c.bg == Color::Reset));
}

#[test]
fn ac3_none_mode_changed_lines_are_bold_and_changed_words_reverse_video() {
    let setup = Setup::new().rust().depth(Depth::None).size(24, 5);
    let buf = draw(Side::Right, CODE_LEFT, CODE_RIGHT, &setup);
    let cells = text_cells(&buf, 2, y(0));
    assert!(cells.iter().all(|c| c.modifier.contains(Modifier::BOLD)));
    assert!(cells.iter().all(|c| c.bg == Color::Reset));
    for (i, c) in cells.iter().enumerate() {
        assert_eq!(
            c.modifier.contains(Modifier::REVERSED),
            i == 4,
            "column {i}"
        );
    }
    let plain = text_cells(&buf, 2, y(1));
    assert!(plain.iter().all(|c| c.modifier.is_empty()));
}

#[test]
fn ac3_a_changed_word_after_a_tab_or_control_character_is_shaded_on_its_screen_cells() {
    let setup = Setup::new().tab_width(4).size(24, 5);
    let styles = setup.styles();
    // The word marks count characters; the shade must land on the word's display columns:
    // after a tab to column 4, after a caret pair at column 2.
    for (left, right, word_column) in [
        ("\tx = 1;\n", "\ty = 1;\n", 4),
        ("\u{1}x = 1;\n", "\u{1}y = 1;\n", 2),
    ] {
        for side in [Side::Left, Side::Right] {
            let buf = draw(side, left, right, &setup);
            for (i, c) in text_cells(&buf, 2, y(0)).iter().enumerate() {
                let want = if i == word_column {
                    bg(styles.word(Change::Changed))
                } else {
                    bg(styles.line(Change::Changed))
                };
                assert_eq!(c.bg, want, "{left:?} {side:?} column {i}");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------- AC4

#[test]
fn ac4_scenario_two_inserted_lines_underline_left_line_4_across_the_pane() {
    let setup = Setup::new().size(20, 10);
    let styles = setup.styles();
    let l = draw(Side::Left, INS_LEFT, INS_RIGHT, &setup);
    let want = styles.empty_side(Change::Added);
    // Left line 4 is the row above the gap; every column inside the border, blanks included.
    let cells = text_cells(&l, 2, y(3));
    assert_eq!(cells.len(), 16);
    for c in cells {
        assert!(has_underline(c), "{c:?}");
        assert_eq!(
            c.underline_color,
            want.underline_color.unwrap_or(Color::Reset)
        );
    }
    for i in [0, 1, 2, 4, 5] {
        assert!(
            text_cells(&l, 2, y(i)).iter().all(|c| !has_underline(c)),
            "line {}",
            i + 1
        );
    }
}

#[test]
fn ac4_a_removed_change_underlines_the_row_above_the_gap_on_the_right_pane() {
    let setup = Setup::new().size(20, 10);
    let styles = setup.styles();
    let r = draw(Side::Right, INS_RIGHT, INS_LEFT, &setup);
    let want = styles.empty_side(Change::Removed);
    for c in text_cells(&r, 2, y(3)) {
        assert!(has_underline(c));
        assert_eq!(
            c.underline_color,
            want.underline_color.unwrap_or(Color::Reset)
        );
    }
    for i in [0, 1, 2, 4, 5] {
        assert!(text_cells(&r, 2, y(i)).iter().all(|c| !has_underline(c)));
    }
}

#[test]
fn ac4_the_underline_is_in_the_stronger_shade_where_coloured_underlines_are_supported() {
    let setup = Setup::new().size(20, 10);
    let styles = setup.styles();
    let l = draw(Side::Left, INS_LEFT, INS_RIGHT, &setup);
    let colour = styles.empty_side(Change::Added).underline_color;
    let stronger = bg(styles.word(Change::Added));
    assert_eq!(colour, Some(stronger));
    assert_eq!(cell(&l, text_x(2), y(3)).underline_color, stronger);
}

#[test]
fn ac4_without_coloured_underlines_the_underline_is_plain() {
    let setup = Setup::new().plain_underline().size(20, 10);
    let l = draw(Side::Left, INS_LEFT, INS_RIGHT, &setup);
    for c in text_cells(&l, 2, y(3)) {
        assert!(has_underline(c));
        assert_eq!(c.underline_color, Color::Reset);
    }
}

#[test]
fn ac4_the_underline_stays_in_none_mode() {
    let setup = Setup::new().depth(Depth::None).size(20, 10);
    let l = draw(Side::Left, INS_LEFT, INS_RIGHT, &setup);
    assert!(text_cells(&l, 2, y(3)).iter().all(|c| has_underline(c)));
}

#[test]
fn ac4_the_underlined_row_keeps_its_syntax_colours() {
    let left = "fn a() {}\nfn b() {}\n";
    let right = "fn a() {}\nfn new() {}\nfn b() {}\n";
    let setup = Setup::new().rust().size(24, 6);
    let with = draw(Side::Left, left, right, &setup);
    let without = baseline(Side::Left, left, right, &setup);
    let want: Vec<Color> = text_cells(&without, 2, y(0)).iter().map(|c| c.fg).collect();
    let got: Vec<Color> = text_cells(&with, 2, y(0)).iter().map(|c| c.fg).collect();
    assert!(want.iter().any(|fg| *fg != Color::Reset), "{want:?}");
    assert_eq!(got, want);
    assert!(text_cells(&with, 2, y(0)).iter().all(|c| has_underline(c)));
}

#[test]
fn ac4_a_gap_at_the_very_start_of_the_file_underlines_no_row() {
    let setup = Setup::new().size(20, 8);
    // The left pane misses the first two right lines; the right pane lacks the first two left
    // lines in the opposite comparison.
    for (left, right) in [
        ("l1\nl2\n", "n1\nn2\nl1\nl2\n"),
        ("n1\nn2\nl1\nl2\n", "l1\nl2\n"),
    ] {
        for side in [Side::Left, Side::Right] {
            let buf = draw(side, left, right, &setup);
            for row in 1..buf.area.height - 1 {
                assert!(
                    text_cells(&buf, 2, row).iter().all(|c| !has_underline(c)),
                    "{side:?} row {row}"
                );
            }
        }
    }
}

#[test]
fn ac4_a_changed_row_just_above_a_gap_keeps_its_line_colour_under_the_underline() {
    // Built by hand: a changed line 2 directly followed by a gap on the left, where the right
    // side has one added line.
    let diff = LineDiff {
        changes: vec![
            DiffChange {
                left: 1..2,
                right: 1..2,
                kind: ChangeKind::Changed,
            },
            DiffChange {
                left: 2..2,
                right: 2..3,
                kind: ChangeKind::Added,
            },
        ],
        left_lines: 3,
        right_lines: 4,
        missing_final_newline: None,
    };
    let setup = Setup::new().size(20, 8);
    let styles = setup.styles();
    let l = draw_with(Side::Left, "a\nb\nc\n", &diff, &[], &setup);
    let underline = styles.empty_side(Change::Added).underline_color;
    for c in text_cells(&l, 2, y(1)) {
        assert_eq!(c.bg, bg(styles.line(Change::Changed)), "{c:?}");
        assert!(has_underline(c), "{c:?}");
        assert_eq!(Some(c.underline_color), underline, "{c:?}");
    }
}

#[test]
fn ac4_a_change_with_lines_on_both_sides_underlines_nothing() {
    let setup = Setup::new().size(20, 8);
    for side in [Side::Left, Side::Right] {
        let buf = draw(side, "a\nb\nc\n", "a\nB\nc\n", &setup);
        for row in 1..buf.area.height - 1 {
            assert!(text_cells(&buf, 2, row).iter().all(|c| !has_underline(c)));
        }
    }
}

// ---------------------------------------------------------------------------------------- AC5

#[test]
fn ac5_grammar_from_the_file_name_and_first_line() {
    assert_eq!(syntax_name("src/a.rs", "").as_deref(), Some("Rust"));
    assert_eq!(syntax_name("Makefile", "").as_deref(), Some("Makefile"));
    // No extension: the `#!` line decides.
    assert_eq!(
        syntax_name("run", "#!/bin/sh").as_deref(),
        Some("Bourne Again Shell (bash)")
    );
    assert_eq!(
        syntax_name("tool", "#!/usr/bin/env python").as_deref(),
        Some("Python")
    );
}

#[test]
fn ac5_a_file_no_grammar_recognises_has_no_grammar() {
    assert_eq!(syntax_name("notes.unknown-extension", ""), None);
    assert_eq!(syntax_name("README", "just words"), None);
}

#[test]
fn ac5_the_left_pane_is_highlighted_with_the_grammar_of_the_right_file() {
    // A file renamed from `a.txt` to `a.rs`: the caller builds one highlighter from the right
    // side's name and gives it to both panes, so the left text is highlighted as Rust although
    // its own name has no grammar.
    assert_eq!(
        syntax_name("a.txt", "fn a() {}").as_deref(),
        Some("Plain Text")
    );
    let setup = Setup::new().rust().size(24, 4);
    let left = draw(Side::Left, "fn a() {}\n", "fn b() {}\n", &setup);
    let colours: Vec<Color> = text_cells(&left, 2, y(0)).iter().map(|c| c.fg).collect();
    assert!(colours.iter().any(|&c| c != Color::Reset), "{colours:?}");
}

#[test]
fn ac5_the_highlighter_colours_the_text_and_none_leaves_it_plain() {
    let setup = Setup::new().rust().size(24, 4);
    let coloured = draw(Side::Right, "fn a() {}\n", "fn a() {}\n", &setup);
    assert!(
        text_cells(&coloured, 2, y(0))
            .iter()
            .any(|c| c.fg != Color::Reset)
    );
    let plain = Setup::new().size(24, 4);
    let uncoloured = draw(Side::Right, "fn a() {}\n", "fn a() {}\n", &plain);
    assert!(
        text_cells(&uncoloured, 2, y(0))
            .iter()
            .all(|c| c.fg == Color::Reset)
    );
}

#[test]
fn ac5_the_two_face_theme_named_is_used() {
    let dark = highlighter("Monokai Extended", Depth::Truecolor, "a.rs", "");
    let light = highlighter("Monokai Extended Light", Depth::Truecolor, "a.rs", "");
    assert!(dark.is_some());
    assert!(light.is_some());
    let mut buffers = Vec::new();
    for theme in ["Monokai Extended", "Monokai Extended Light"] {
        let mut state = editor("fn a() {}\n");
        let styles = styles(Depth::Truecolor);
        let diff = counts(1, 1);
        let area = Rect::new(0, 0, 24, 4);
        let mut buf = Buffer::empty(area);
        Pane {
            state: &mut state,
            side: Side::Right,
            diff: &diff,
            words: &[],
            styles: &styles,
            title: "t",
            highlighter: highlighter(theme, Depth::Truecolor, "a.rs", ""),
            tab_width: 4,
            focused: false,
        }
        .render(area, &mut buf);
        buffers.push(
            text_cells(&buf, 2, y(0))
                .iter()
                .map(|c| c.fg)
                .collect::<Vec<_>>(),
        );
    }
    assert_ne!(
        buffers[0], buffers[1],
        "two themes colour the same text alike"
    );
}

// ---------------------------------------------------------------------------------------- AC6

fn right_title(side_name: &'static str) -> PaneTitle<'static> {
    PaneTitle {
        head: TitleHead::Right {
            side_name,
            new_path: None,
        },
        notes: TitleNotes::default(),
        unsaved: false,
    }
}

/// The right title of a file renamed or copied to `new_path`.
fn renamed_right_title(side_name: &'static str, new_path: &'static str) -> PaneTitle<'static> {
    PaneTitle {
        head: TitleHead::Right {
            side_name,
            new_path: Some(new_path),
        },
        ..right_title(side_name)
    }
}

fn left_title(revision: &'static str, path: &'static str) -> PaneTitle<'static> {
    PaneTitle {
        head: TitleHead::Left { revision, path },
        notes: TitleNotes::default(),
        unsaved: false,
    }
}

#[test]
fn ac6_left_title_is_the_revision_and_the_path() {
    assert_eq!(left_title("HEAD", "src/a.rs").text(), "HEAD:src/a.rs");
}

#[test]
fn ac6_right_title_is_the_side() {
    assert_eq!(right_title("working tree").text(), "working tree");
    assert_eq!(right_title("index").text(), "index");
}

#[test]
fn ac6_a_bullet_follows_the_right_title_while_it_has_unsaved_edits() {
    let mut title = right_title("working tree");
    title.unsaved = true;
    assert_eq!(title.text(), "working tree ●");
    let mut title = right_title("index");
    title.unsaved = true;
    assert_eq!(title.text(), "index ●");
}

#[test]
fn ac6_scenario_a_named_base_shows_the_name_and_the_resolved_commit() {
    for (revision, want) in [
        ("main (a1b2c3d)", "main (a1b2c3d):src/a.rs"),
        (
            "merge-base(main) (a1b2c3d)",
            "merge-base(main) (a1b2c3d):src/a.rs",
        ),
        ("HEAD (a1b2c3d)", "HEAD (a1b2c3d):src/a.rs"),
    ] {
        assert_eq!(left_title(revision, "src/a.rs").text(), want);
    }
}

#[test]
fn ac6_without_commits_the_left_title_reads_no_commits_alone() {
    assert_eq!(
        left_title("(no commits)", "src/a.rs").text(),
        "(no commits)"
    );
}

#[test]
fn ac6_the_title_is_drawn_in_the_top_border() {
    let setup = Setup::new().title("HEAD:src/a.rs").size(30, 4);
    let buf = draw(Side::Left, "a\n", "a\n", &setup);
    let top: String = (0..30).map(|x| buf[(x, 0)].symbol()).collect();
    assert_eq!(top, format!("┌HEAD:src/a.rs{}┐", "─".repeat(15)));
    let setup = Setup::new().title("working tree ●").size(30, 4);
    let buf = draw(Side::Right, "a\n", "a\n", &setup);
    let top: String = (0..30).map(|x| buf[(x, 0)].symbol()).collect();
    assert_eq!(top, format!("┌working tree ●{}┐", "─".repeat(14)));
}

// ---------------------------------------------------------------------------------------- AC7

fn with_notes(notes: TitleNotes<'static>) -> String {
    let mut title = right_title("working tree");
    title.notes = notes;
    title.text()
}

#[test]
fn ac7_mode_change_note() {
    let notes = TitleNotes {
        mode_change: Some(ModeChange {
            old: 0o644,
            new: 0o755,
        }),
        ..TitleNotes::default()
    };
    assert_eq!(with_notes(notes), "working tree · mode 644 → 755");
}

#[test]
fn ac7_read_only_reasons() {
    for reason in ["not UTF-8", "mixed line endings"] {
        let notes = TitleNotes {
            read_only: Some(reason),
            ..TitleNotes::default()
        };
        assert_eq!(with_notes(notes), format!("working tree · {reason}"));
    }
}

#[test]
fn ac7_long_lines_note() {
    let notes = TitleNotes {
        long_lines: true,
        ..TitleNotes::default()
    };
    assert_eq!(
        with_notes(notes),
        "working tree · long lines: no highlighting"
    );
}

#[test]
fn ac7_indent_style_notes() {
    for (style, width, label) in [
        (IndentStyle::Spaces, 2, "spaces:2"),
        (IndentStyle::Tabs, 4, "tabs:4"),
    ] {
        let notes = TitleNotes {
            indent: Some(Indent { style, width }),
            ..TitleNotes::default()
        };
        assert_eq!(with_notes(notes), format!("working tree · {label}"));
    }
}

#[test]
fn ac7_without_syntax_highlighting_the_diff_colours_stay() {
    // `highlighter: None` is what a pane draws when either side has a long line: the caller
    // decides it from the long-line check of S024 and passes no highlighter to either pane
    // (owner ruling for S039); the pane only has to keep the diff colours without one.
    let setup = Setup::new().depth(Depth::Truecolor).size(24, 5);
    let styles = setup.styles();
    let buf = draw(Side::Right, CODE_LEFT, CODE_RIGHT, &setup);
    let cells = text_cells(&buf, 2, y(0));
    assert!(cells.iter().all(|c| c.fg == Color::Reset));
    assert_eq!(cells[0].bg, bg(styles.line(Change::Changed)));
    assert_eq!(cells[4].bg, bg(styles.word(Change::Changed)));
}

// ---------------------------------------------------------------------------------------- AC8

#[test]
fn ac8_a_symlink_shows_its_target_as_one_line_in_both_panes() {
    // The caller gives each pane a buffer holding the link target alone, read-only for the
    // left pane as every left buffer is; the pane draws that one line and nothing else.
    let setup = Setup::new().size(24, 4);
    let l = draw(Side::Left, "old/target", "new/target", &setup);
    let r = draw(Side::Right, "old/target", "new/target", &setup);
    assert_eq!(inner(&l, y(0)), "1~old/target");
    assert_eq!(inner(&r, y(0)), "1~new/target");
    assert_eq!(inner(&l, y(1)), "");
    assert_eq!(inner(&r, y(1)), "");
}

#[test]
fn ac8_the_title_marks_a_symlink() {
    let notes = TitleNotes {
        symlink: true,
        ..TitleNotes::default()
    };
    assert_eq!(with_notes(notes), "working tree · symlink");
}

// ---------------------------------------------------------------------------------------- AC9

/// The text of the first buffer line, from the text column to the last non-blank one.
fn first_line(text: &str, tab_width: usize) -> String {
    let setup = Setup::new().tab_width(tab_width).size(24, 4);
    let buf = draw(Side::Right, text, text, &setup);
    let row: String = (text_x(2)..buf.area.width - 1)
        .map(|x| buf[(x, y(0))].symbol())
        .collect();
    row.trim_end().to_string()
}

#[test]
fn ac9_a_tab_advances_to_the_next_multiple_of_tab_width() {
    assert_eq!(first_line("a\tb\n", 4), "a   b");
    assert_eq!(first_line("ab\tc\n", 4), "ab  c");
    assert_eq!(first_line("abcd\te\n", 4), "abcd    e");
    assert_eq!(first_line("a\tb\n", 8), "a       b");
}

#[test]
fn ac9_a_control_character_is_drawn_in_caret_notation_two_columns_wide() {
    assert_eq!(first_line("\u{1b}x\n", 4), "^[x");
    assert_eq!(first_line("a\u{1}b\n", 4), "a^Ab");
}

// --------------------------------------------------------------------------------------- AC10

#[test]
fn ac10_a_long_line_is_cut_at_the_edge_and_takes_one_row() {
    let long = "x".repeat(100);
    let text = format!("{long}\nnext\n");
    let setup = Setup::new().size(20, 6);
    let buf = draw(Side::Right, &text, &text, &setup);
    // Text columns 3..=18; the border stays in column 19.
    assert_eq!(inner(&buf, y(0)), format!("1 {}", "x".repeat(16)));
    assert_eq!(cell(&buf, 19, y(0)).symbol(), "│");
    assert_eq!(inner(&buf, y(1)), "2 next");
    assert_eq!(inner(&buf, y(2)), "");
}

#[test]
fn ac10_a_tab_caret_pair_or_wide_character_across_the_edge_is_cut_there() {
    // 12 columns: the border, two number columns, eight text columns (3..=10), the border.
    let setup = Setup::new().tab_width(4).size(12, 5);
    for (line, want) in [
        // The tab spans text columns 6 and 7 and ends at the edge; `Z` falls outside.
        ("abcdef\tZ\nnext\n", "1 abcdef"),
        // The tab spans text columns 7 to 11, past the edge.
        ("abcdefg\tZ\nnext\n", "1 abcdefg"),
        // `^[` starts on the last text column.
        ("abcdefg\u{1b}Z\nnext\n", "1 abcdefg^"),
        // A two-column character starting on the last text column.
        ("abcdefg\u{4e2d}Z\nnext\n", "1 abcdefg"),
    ] {
        let buf = draw(Side::Right, line, line, &setup);
        assert_eq!(inner(&buf, y(0)), want, "{line:?}");
        assert_eq!(cell(&buf, 11, y(0)).symbol(), "│", "{line:?}");
        assert_eq!(inner(&buf, y(1)), "2 next", "{line:?}");
    }
}

// --------------------------------------------------------------------------------------- AC11

#[test]
fn ac11_numbers_are_right_aligned_and_the_marker_follows_directly() {
    let left: String = (1..=12).map(|_| "a\n").collect();
    let right: String = left.replacen("a\n", "b\n", 3);
    let setup = Setup::new().size(12, 16);
    let buf = draw(Side::Right, &left, &right, &setup);
    // Ordinary lines: space-padded number, then a blank marker.
    assert_eq!(inner(&buf, y(5)), " 6 a");
    assert_eq!(inner(&buf, y(11)), "12 a");
    // Changed lines: the marker takes the blank's place.
    assert_eq!(inner(&buf, y(0)), " 1~b");
    assert_eq!(inner(&buf, y(2)), " 3~b");
    assert_eq!(cell(&buf, 1, y(0)).symbol(), " ");
    assert_eq!(cell(&buf, 2, y(0)).symbol(), "1");
    assert_eq!(cell(&buf, 3, y(0)).symbol(), "~");
}

// --------------------------------------------------------------------------------------- AC12

#[test]
fn ac12_a_renamed_file_shows_the_old_path_left_and_the_new_path_right() {
    let left = left_title("HEAD", "old/path");
    assert_eq!(left.text(), "HEAD:old/path");
    let right = renamed_right_title("working tree", "new/path");
    assert_eq!(right.text(), "working tree: new/path");
    let right = renamed_right_title("index", "new/path");
    assert_eq!(right.text(), "index: new/path");
}

#[test]
fn ac12_other_files_show_the_side_alone() {
    let right = right_title("working tree");
    assert_eq!(right.text(), "working tree");
    assert_eq!(right_title("index").text(), "index");
}

#[test]
fn ac12_a_renamed_file_with_notes_and_unsaved_edits() {
    let mut right = renamed_right_title("working tree", "new/path");
    right.unsaved = true;
    right.notes.changed_on_disk = true;
    assert_eq!(right.text(), "working tree: new/path · changed on disk ●");
}

// --------------------------------------------------------------------------------------- AC13

#[test]
fn ac13_notes_follow_the_title_in_order_and_the_bullet_comes_last() {
    let mut title = right_title("working tree");
    title.unsaved = true;
    title.notes = TitleNotes {
        read_only: Some("not UTF-8"),
        symlink: true,
        long_lines: true,
        changed_on_disk: true,
        no_final_newline: true,
        mode_change: Some(ModeChange {
            old: 0o644,
            new: 0o755,
        }),
        indent: Some(Indent {
            style: IndentStyle::Spaces,
            width: 2,
        }),
    };
    assert_eq!(
        title.text(),
        "working tree · not UTF-8 · symlink · long lines: no highlighting · changed on disk · \
         no final newline · mode 644 → 755 · spaces:2 ●"
    );
}

#[test]
fn ac13_the_example_of_the_story() {
    let mut title = right_title("working tree");
    title.unsaved = true;
    title.notes.changed_on_disk = true;
    title.notes.indent = Some(Indent {
        style: IndentStyle::Spaces,
        width: 2,
    });
    assert_eq!(title.text(), "working tree · changed on disk · spaces:2 ●");
}

#[test]
fn ac13_every_read_only_reason_is_the_first_note() {
    for reason in [
        "not UTF-8",
        "mixed line endings",
        "temporary copy",
        "broken link",
        "link to a directory",
        "link to a special file",
    ] {
        let mut title = right_title("index");
        title.notes.read_only = Some(reason);
        title.notes.symlink = true;
        title.notes.no_final_newline = true;
        assert_eq!(
            title.text(),
            format!("index · {reason} · symlink · no final newline")
        );
    }
}

#[test]
fn ac13_each_adjacent_pair_keeps_its_order() {
    // Notes set pairwise: the earlier one in the list comes first.
    let mode = Some(ModeChange {
        old: 0o600,
        new: 0o644,
    });
    let indent = Some(Indent {
        style: IndentStyle::Tabs,
        width: 4,
    });
    let mut title = right_title("working tree");
    title.notes.no_final_newline = true;
    title.notes.mode_change = mode;
    assert_eq!(
        title.text(),
        "working tree · no final newline · mode 600 → 644"
    );
    title.notes.mode_change = None;
    title.notes.indent = indent;
    assert_eq!(title.text(), "working tree · no final newline · tabs:4");
    title.notes.changed_on_disk = true;
    assert_eq!(
        title.text(),
        "working tree · changed on disk · no final newline · tabs:4"
    );
}

// --------------------------------------------------------------------------------------- AC14

#[test]
fn ac14_the_indent_note_reads_tabs_tab_width_or_spaces_width_in_use() {
    for (style, width, label) in [
        (IndentStyle::Tabs, 8, "tabs:8"),
        (IndentStyle::Tabs, 4, "tabs:4"),
        (IndentStyle::Spaces, 4, "spaces:4"),
        (IndentStyle::Spaces, 2, "spaces:2"),
    ] {
        let mut title = right_title("working tree");
        title.notes.indent = Some(Indent { style, width });
        assert_eq!(title.text(), format!("working tree · {label}"));
    }
}

// --------------------------------------------------------------------------------------- AC15

/// The foreground colours of the text of every line of the right pane of the snapshot fixture.
fn syntax_colours(depth: Depth, theme: &'static str) -> Vec<Color> {
    let mut setup = Setup::new().depth(depth).size(30, 8);
    setup.highlight = Some((theme, "a.rs"));
    let buf = draw(Side::Right, SNAP_LEFT, SNAP_RIGHT, &setup);
    (0..5)
        .flat_map(|line| text_cells(&buf, 2, y(line)))
        .map(|cell| cell.fg)
        .collect()
}

#[test]
fn ac15_none_mode_has_no_highlighter() {
    assert!(highlighter(THEME, Depth::None, "a.rs", "").is_none());
    for depth in [Depth::Truecolor, Depth::Colors256, Depth::Colors16] {
        assert!(highlighter(THEME, depth, "a.rs", "").is_some(), "{depth:?}");
    }
}

#[test]
fn ac15_none_mode_text_carries_no_colour() {
    let colours = syntax_colours(Depth::None, THEME);
    assert!(colours.iter().all(|&c| c == Color::Reset), "{colours:?}");
}

#[test]
fn ac15_256_mode_draws_the_nearest_of_indices_16_to_255() {
    let truecolor = syntax_colours(Depth::Truecolor, THEME);
    let indexed = syntax_colours(Depth::Colors256, THEME);
    assert!(indexed.iter().any(|&c| c != Color::Reset));
    for (rgb, got) in truecolor.iter().zip(&indexed) {
        let want = match *rgb {
            Color::Rgb(r, g, b) => Color::Indexed(rgb_to_256(Rgb(r, g, b))),
            other => other,
        };
        assert_eq!(*got, want, "{rgb:?}");
        if let Color::Indexed(index) = got {
            assert!(*index >= 16, "{got:?}");
        }
    }
}

#[test]
fn ac15_256_mode_maps_known_colours_to_their_palette_entries() {
    let colour = |r, g, b| SyntectColor { r, g, b, a: 255 };
    // Entries of the 6x6x6 cube and the grey ramp, never the 16 terminal colours.
    assert_eq!(nearest_256(colour(255, 0, 0)), Color::Indexed(196));
    assert_eq!(nearest_256(colour(0, 0, 0)), Color::Indexed(16));
    assert_eq!(nearest_256(colour(255, 255, 255)), Color::Indexed(231));
    assert_eq!(nearest_256(colour(128, 128, 128)), Color::Indexed(244));
    // Monokai's keyword pink, #F92672, lies nearest to cube entry (5, 0, 1).
    assert_eq!(nearest_256(colour(0xf9, 0x26, 0x72)), Color::Indexed(197));
}

#[test]
fn ac15_16_mode_decodes_the_ansi_theme_as_palette_indices() {
    let colours = syntax_colours(Depth::Colors16, "ansi");
    assert!(
        colours.iter().any(|c| matches!(c, Color::Indexed(_))),
        "{colours:?}"
    );
    for colour in &colours {
        assert!(
            matches!(colour, Color::Indexed(0..16) | Color::Reset),
            "{colour:?}"
        );
    }
}

#[test]
fn ac15_16_mode_alpha_0_is_index_r_and_alpha_1_the_default_colour() {
    let colour = |r, a| SyntectColor { r, g: 0, b: 0, a };
    assert_eq!(ansi_colour(colour(5, 0)), Color::Indexed(5));
    assert_eq!(ansi_colour(colour(12, 0)), Color::Indexed(12));
    assert_eq!(ansi_colour(colour(0, 1)), Color::Reset);
    assert_eq!(ansi_colour(colour(7, 1)), Color::Reset);
}

#[test]
fn ac15_truecolor_mode_keeps_rgb() {
    let colours = syntax_colours(Depth::Truecolor, THEME);
    assert!(colours.iter().any(|c| matches!(c, Color::Rgb(..))));
    assert!(
        colours
            .iter()
            .all(|c| matches!(c, Color::Rgb(..) | Color::Reset)),
        "{colours:?}"
    );
}

// --------------------------------------------------------------------------------------- AC16

#[test]
fn ac16_forced_rgb_theme_draws_only_the_16_ansi_colours() {
    let colours = syntax_colours(Depth::Colors16, THEME);
    assert!(colours.iter().any(|&c| c != Color::Reset), "{colours:?}");
    for colour in &colours {
        assert!(
            matches!(colour, Color::Indexed(0..=15) | Color::Reset),
            "{colour:?}"
        );
    }
}

#[test]
fn ac16_forced_rgb_theme_matches_the_nearest_of_the_truecolor_colours() {
    let truecolor = syntax_colours(Depth::Truecolor, THEME);
    let sixteen = syntax_colours(Depth::Colors16, THEME);
    for (rgb, got) in truecolor.iter().zip(&sixteen) {
        if let Color::Rgb(r, g, b) = *rgb {
            let want = ansi_colour(SyntectColor { r, g, b, a: 255 });
            assert_eq!(*got, want, "{rgb:?}");
        }
    }
}

#[test]
fn ac16_known_rgb_colours_map_to_their_nearest_ansi_index() {
    let colour = |r, g, b| SyntectColor { r, g, b, a: 255 };
    assert_eq!(ansi_colour(colour(0xff, 0, 0)), Color::Indexed(9));
    assert_eq!(ansi_colour(colour(1, 1, 1)), Color::Indexed(0));
    assert_eq!(ansi_colour(colour(0xe0, 0xe0, 0xe0)), Color::Indexed(7));
    assert_eq!(ansi_colour(colour(0xcd, 0, 0)), Color::Indexed(1));
    assert_eq!(ansi_colour(colour(0xff, 0xff, 0xff)), Color::Indexed(15));
    assert_eq!(ansi_colour(colour(0x7f, 0x7f, 0x7f)), Color::Indexed(8));
    assert_eq!(ansi_colour(colour(0x5c, 0x5c, 0xff)), Color::Indexed(12));
    // Opaque and translucent colours alike are RGB; only alpha 0 and 1 are the ansi theme's.
    assert_eq!(
        ansi_colour(SyntectColor {
            r: 0xff,
            g: 0,
            b: 0,
            a: 2
        }),
        Color::Indexed(9)
    );
}

// -------------------------------------------------------------------------------- snapshots

const SNAP_LEFT: &str = "fn main() {\n    let x = 1;\n    println!(\"a\");\n}\n";
const SNAP_RIGHT: &str =
    "fn main() {\n    let y = 1;\n    println!(\"a\");\n    println!(\"b\");\n}\n";

/// Both panes of the fixture side by side in one dump. Expected text, in every mode (30 columns,
/// 8 rows; `HEAD:src/a.rs` and `working tree · spaces:4 ●` in the borders):
///
/// ```text
/// ┌HEAD:src/a.rs───────────────┐  ┌working tree · spaces:4 ●───┐
/// │1 fn main() {               │  │1 fn main() {               │
/// │2~    let x = 1;            │  │2~    let y = 1;            │
/// │3     println!("a");        │  │3     println!("a");        │
/// │4 }                         │  │4+    println!("b");        │
/// │                            │  │5 }                         │
/// └────────────────────────────┘  └────────────────────────────┘
/// ```
///
/// (the two panes are dumped one after the other). Line 2 has the line colour and its word
/// (`x` / `y`) the stronger shade; the right line 4 has the added colour; the left line 3, the
/// row above the gap, is underlined across the pane.
fn screens(setup: Setup) -> String {
    let left = draw(
        Side::Left,
        SNAP_LEFT,
        SNAP_RIGHT,
        &setup.title_for("HEAD:src/a.rs"),
    );
    let right = draw(
        Side::Right,
        SNAP_LEFT,
        SNAP_RIGHT,
        &setup.title_for("working tree · spaces:4 ●"),
    );
    format!("{left:?}\n{right:?}")
}

impl Setup {
    fn title_for(&self, title: &str) -> Setup {
        self.clone().title(title)
    }
}

fn snap_setup(depth: Depth) -> Setup {
    let setup = Setup::new().depth(depth).size(30, 8);
    Setup {
        highlight: Some((
            if depth == Depth::Colors16 {
                "ansi"
            } else {
                THEME
            },
            "a.rs",
        )),
        ..setup
    }
}

#[test]
fn snapshot_truecolor_dark() {
    insta::assert_snapshot!(screens(snap_setup(Depth::Truecolor)));
}

#[test]
fn snapshot_truecolor_light() {
    let mut setup = snap_setup(Depth::Truecolor).light();
    setup.highlight = Some(("Monokai Extended Light", "a.rs"));
    insta::assert_snapshot!(screens(setup));
}

#[test]
fn snapshot_none() {
    insta::assert_snapshot!(screens(snap_setup(Depth::None)));
}

#[test]
fn snapshot_16_colours() {
    insta::assert_snapshot!(screens(snap_setup(Depth::Colors16)));
}

/// One pane per kind of title: the left pane of a rename, and the right pane of a read-only
/// working-tree file with a mode change; both drawn without colour. Expected top borders:
/// `HEAD:old/path` and `working tree: new/path · mode 644 → 755 ●`, each after the corner.
#[test]
fn snapshot_titles_none() {
    let mut rename_right = renamed_right_title("working tree", "new/path");
    rename_right.unsaved = true;
    rename_right.notes.mode_change = Some(ModeChange {
        old: 0o644,
        new: 0o755,
    });
    let left_text = left_title("HEAD", "old/path").text();
    let right_text = rename_right.text();
    let left = draw_text(
        Side::Left,
        "a\n",
        "a\n",
        "a\n",
        &Setup::new()
            .depth(Depth::None)
            .size(50, 3)
            .title(&left_text),
    );
    let right = draw_text(
        Side::Right,
        "a\n",
        "a\n",
        "a\n",
        &Setup::new()
            .depth(Depth::None)
            .size(50, 3)
            .title(&right_text),
    );
    insta::assert_snapshot!(format!("{left:?}\n{right:?}"));
}

// ---- M4 exit check: the focused pane's border (Q212, D063)

/// The border cells of a drawn pane that the tests read: the top-left corner, the first title
/// character, a cell of the left side and the bottom-right corner.
fn border_cells(buf: &Buffer) -> Vec<&Cell> {
    let (w, h) = (buf.area.width, buf.area.height);
    vec![
        cell(buf, 0, 0),
        cell(buf, 1, 0),
        cell(buf, 0, 3),
        cell(buf, w - 1, h - 1),
    ]
}

#[test]
fn q212_the_focused_pane_border_and_title_are_bold_cyan() {
    let buf = draw(Side::Right, MARK_LEFT, MARK_RIGHT, &Setup::new().focused());
    for cell in border_cells(&buf) {
        assert_eq!(cell.fg, Color::Cyan, "{cell:?}");
        assert!(cell.modifier.contains(Modifier::BOLD), "{cell:?}");
    }
}

#[test]
fn q212_a_pane_without_focus_has_a_plain_border() {
    let buf = draw(Side::Right, MARK_LEFT, MARK_RIGHT, &Setup::new());
    for cell in border_cells(&buf) {
        assert_eq!(cell.fg, Color::Reset, "{cell:?}");
        assert!(!cell.modifier.contains(Modifier::BOLD), "{cell:?}");
    }
}

#[test]
fn q212_without_colour_the_focused_border_is_bold_only() {
    let setup = Setup::new().depth(Depth::None).focused();
    let buf = draw(Side::Left, MARK_LEFT, MARK_RIGHT, &setup);
    for cell in border_cells(&buf) {
        assert_eq!(cell.fg, Color::Reset, "{cell:?}");
        assert!(cell.modifier.contains(Modifier::BOLD), "{cell:?}");
    }
}
