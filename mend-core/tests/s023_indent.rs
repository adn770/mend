//! S023: indentation detection (D031, D057, D063).
//!
//! `d(right, left, setting, indent_width)` runs detection with `tab_width` 4 and returns the
//! label; the helpers below keep each test about one criterion.

use mend_core::review::{
    DEFAULT_INDENT, DEFAULT_INDENT_WIDTH, DEFAULT_TAB_WIDTH, Indent, IndentSetting, IndentSettings,
    IndentStyle, detect_indent,
};

#[allow(dead_code)]
mod common;

use common::TempDir;

fn settings(indent: IndentSetting, indent_width: usize) -> IndentSettings {
    IndentSettings {
        indent,
        indent_width,
        tab_width: 4,
    }
}

/// Auto detection of `text` (right side, empty left) with `indent_width` 3, so a width that
/// comes from the settings differs from every width measured in the texts below.
fn auto(text: &str) -> Indent {
    detect_indent(text, "", &settings(IndentSetting::Auto, 3))
}

/// A text whose lines have the given indentation in spaces, each line `x`.
fn spaces_text(indents: &[usize]) -> String {
    indents
        .iter()
        .map(|n| format!("{}x\n", " ".repeat(*n)))
        .collect()
}

fn is(style: IndentStyle, width: usize) -> Indent {
    Indent { style, width }
}

#[test]
fn ac1_most_tab_lines_means_tabs() {
    let text = "func f() {\n\tif a {\n\t\tb()\n\t}\n  x\n\n}\n";
    let got = auto(text);
    assert_eq!(got.style, IndentStyle::Tabs);
    assert_eq!(got.label(), "tabs:4");
}

#[test]
fn ac1_blank_and_unindented_lines_do_not_count() {
    // One tab line against one space line, plus many blank, whitespace-only-with-tabs and
    // unindented lines: the tie rule (AC11) would give spaces if those counted for tabs.
    let text = "a\nb\nc\n\n\n\t\n\t\n\t\n\tx\n    y\n";
    // Indented lines: "\tx" (tab) and "    y" (spaces); whitespace-only lines are not indented
    // lines, so this is an exact tie, hence spaces.
    assert_eq!(auto(text).style, IndentStyle::Spaces);
    // A third indented tab line makes tabs the majority.
    let text = format!("{text}\tz\n");
    assert_eq!(auto(&text).style, IndentStyle::Tabs);
}

#[test]
fn ac1_line_starting_with_space_then_tab_counts_as_spaces() {
    let text = " \tx\n \ty\n\tz\n";
    assert_eq!(auto(text).style, IndentStyle::Spaces);
}

#[test]
fn ac2_width_four_from_steps() {
    let got = auto(&spaces_text(&[0, 4, 8, 4, 8, 0]));
    assert_eq!(got, is(IndentStyle::Spaces, 4));
}

#[test]
fn ac2_width_two_from_steps() {
    let got = auto(&spaces_text(&[0, 2, 4, 2, 0]));
    assert_eq!(got, is(IndentStyle::Spaces, 2));
}

#[test]
fn ac2_most_spaces_means_spaces_even_with_some_tabs() {
    let text = format!("{}\tx\n", spaces_text(&[0, 4, 8, 4]));
    assert_eq!(auto(&text), is(IndentStyle::Spaces, 4));
}

#[test]
fn ac3_runs_of_equal_indentation_do_not_decide_the_width() {
    // Zero differences would be the most common (6 of 8); the increases are 2, 2.
    let got = auto(&spaces_text(&[0, 2, 4, 4, 4, 4, 4, 4, 4]));
    assert_eq!(got, is(IndentStyle::Spaces, 2));
}

#[test]
fn ac3_decreases_are_not_steps() {
    // Increases: 4, 4. Decreases: 4, 1, 1, 1, 1: counting them would make 1 the winner.
    let got = auto(&spaces_text(&[0, 4, 0, 4, 3, 2, 1, 0]));
    assert_eq!(got, is(IndentStyle::Spaces, 4));
}

#[test]
fn ac4_alignment_spaces_after_tabs_do_not_change_the_style() {
    let text = "\tfoo(a,\n\t    b,\n\t    c)\n\tbar\n";
    let got = auto(text);
    assert_eq!(got.style, IndentStyle::Tabs);
    assert_eq!(got.label(), "tabs:4");
}

#[test]
fn ac5_empty_text_uses_the_settings() {
    assert_eq!(
        detect_indent("", "", &settings(IndentSetting::Auto, 3)),
        is(IndentStyle::Spaces, 3)
    );
    assert_eq!(
        detect_indent("", "", &settings(IndentSetting::Spaces, 5)),
        is(IndentStyle::Spaces, 5)
    );
    let got = detect_indent("", "", &settings(IndentSetting::Tabs, 5));
    assert_eq!(got.style, IndentStyle::Tabs);
    assert_eq!(got.label(), "tabs:4");
}

#[test]
fn ac5_text_without_indented_lines_uses_the_settings() {
    let text = "a\nb\n\n   \nc\n";
    // The whitespace-only line is not an indented line.
    assert_eq!(auto(text), is(IndentStyle::Spaces, 3));
    let got = detect_indent(text, "", &settings(IndentSetting::Tabs, 3));
    assert_eq!(got.style, IndentStyle::Tabs);
}

#[test]
fn ac5_default_width_is_two() {
    let got = detect_indent("", "", &IndentSettings::default());
    assert_eq!(got, is(IndentStyle::Spaces, 2));
    assert_eq!(got.label(), "spaces:2");
}

#[test]
fn ac6_forced_tabs_on_a_space_file() {
    let text = spaces_text(&[0, 4, 8, 4]);
    let got = detect_indent(&text, "", &settings(IndentSetting::Tabs, 2));
    assert_eq!(got.style, IndentStyle::Tabs);
    assert_eq!(got.label(), "tabs:4");
}

#[test]
fn ac6_forced_spaces_on_a_tab_file() {
    let got = detect_indent("a\n\tb\n\t\tc\n", "", &settings(IndentSetting::Spaces, 2));
    assert_eq!(got.style, IndentStyle::Spaces);
}

#[test]
fn ac6_auto_detects() {
    assert_eq!(auto("a\n\tb\n").style, IndentStyle::Tabs);
    assert_eq!(auto("a\n    b\n").style, IndentStyle::Spaces);
}

#[test]
fn ac7_no_step_to_measure_uses_indent_width() {
    // Every line is indented the same: no line precedes the first, so there is no increase.
    let got = auto(&spaces_text(&[4, 4, 4]));
    assert_eq!(got, is(IndentStyle::Spaces, 3));
}

#[test]
fn ac7_only_decreases_uses_indent_width() {
    let got = auto(&spaces_text(&[8, 4, 4, 2]));
    assert_eq!(got, is(IndentStyle::Spaces, 3));
}

#[test]
fn ac8_defaults() {
    assert_eq!(DEFAULT_INDENT, IndentSetting::Auto);
    assert_eq!(DEFAULT_INDENT_WIDTH, 2);
    assert_eq!(DEFAULT_TAB_WIDTH, 4);
    let s = IndentSettings::default();
    assert_eq!(s.indent, IndentSetting::Auto);
    assert_eq!(s.indent_width, 2);
    assert_eq!(s.tab_width, 4);
}

#[test]
fn ac9_labels() {
    assert_eq!(is(IndentStyle::Spaces, 2).label(), "spaces:2");
    assert_eq!(is(IndentStyle::Spaces, 4).label(), "spaces:4");
    assert_eq!(auto(&spaces_text(&[0, 4, 8])).label(), "spaces:4");
    assert_eq!(auto("\tx\n").label(), "tabs:4");
}

#[test]
fn ac10_editorconfig_has_no_effect() {
    let dir = TempDir::new("s023-editorconfig");
    std::fs::write(
        dir.path().join(".editorconfig"),
        "[*]\nindent_style = tab\n",
    )
    .expect("write editorconfig");
    std::fs::write(dir.path().join("f.txt"), "a\n    b\n").expect("write file");
    let text = std::fs::read_to_string(dir.path().join("f.txt")).expect("read file");
    let got = auto(&text);
    assert_eq!(got, is(IndentStyle::Spaces, 4));
}

#[test]
fn ac11_exact_tie_gives_spaces_with_indent_width() {
    let got = auto("a\n\tb\n    c\n");
    assert_eq!(got, is(IndentStyle::Spaces, 3));
}

#[test]
fn ac11_tie_with_two_each() {
    let got = auto("a\n\tb\n\tc\n  d\n  e\n");
    assert_eq!(got, is(IndentStyle::Spaces, 3));
}

#[test]
fn ac12_left_side_is_used_when_right_has_no_indented_lines() {
    let s = settings(IndentSetting::Auto, 3);
    assert_eq!(
        detect_indent("a\nb\n", "a\n\tb\n", &s).style,
        IndentStyle::Tabs
    );
    assert_eq!(
        detect_indent("", "a\n      b\n", &s),
        is(IndentStyle::Spaces, 6)
    );
}

#[test]
fn ac12_right_side_wins_when_it_has_indented_lines() {
    let s = settings(IndentSetting::Auto, 3);
    assert_eq!(
        detect_indent("a\n    b\n", "a\n\tb\n\tc\n", &s),
        is(IndentStyle::Spaces, 4)
    );
}

#[test]
fn ac12_neither_side_indented_uses_the_settings() {
    let s = settings(IndentSetting::Auto, 3);
    assert_eq!(detect_indent("a\n", "b\n", &s), is(IndentStyle::Spaces, 3));
}

#[test]
fn ac12_only_the_first_thousand_indented_lines_are_read() {
    let mut text = "  x\n".repeat(1000);
    text.push_str(&"\tx\n".repeat(1001));
    assert_eq!(auto(&text).style, IndentStyle::Spaces);
}

#[test]
fn ac12_the_thousandth_indented_line_is_read() {
    // 1,000 tab lines, then 1,001 space lines: the spaces come after the limit, so tabs.
    let mut text = "\tx\n".repeat(1000);
    text.push_str(&"  x\n".repeat(1001));
    assert_eq!(auto(&text).style, IndentStyle::Tabs);
}

#[test]
fn ac13_width_is_the_most_common_increase() {
    assert_eq!(
        auto(&spaces_text(&[0, 4, 8, 12, 0, 4])),
        is(IndentStyle::Spaces, 4)
    );
}

#[test]
fn ac13_a_tie_goes_to_the_smaller_increase() {
    assert_eq!(
        auto(&spaces_text(&[0, 4, 0, 2, 0])),
        is(IndentStyle::Spaces, 2)
    );
    assert_eq!(
        auto(&spaces_text(&[0, 8, 0, 6, 0, 8, 0, 6])),
        is(IndentStyle::Spaces, 6)
    );
}

#[test]
fn ac13_whitespace_only_lines_are_ignored() {
    // Without the blank lines the increases are 4, 4, 4, 4; counting them they would be
    // 4, 2, 2, 4, 2, 2 and 2 would win.
    let text = "a\n    b\n      \n        c\na\n    b\n      \n        c\n";
    assert_eq!(auto(text), is(IndentStyle::Spaces, 4));
}

#[test]
fn ac13_increase_from_an_unindented_line_counts() {
    assert_eq!(auto("a\n    b\nc\n    d\n"), is(IndentStyle::Spaces, 4));
}

#[test]
fn ac14_forced_spaces_on_a_tab_text_uses_indent_width() {
    let got = detect_indent("a\n\tb\n\t\tc\n", "", &settings(IndentSetting::Spaces, 3));
    assert_eq!(got, is(IndentStyle::Spaces, 3));
    assert_eq!(got.label(), "spaces:3");
}

#[test]
fn ac15_note_for_tabs_uses_tab_width() {
    let s = IndentSettings {
        indent: IndentSetting::Auto,
        indent_width: 2,
        tab_width: 8,
    };
    let got = detect_indent("a\n\tb\n", "", &s);
    assert_eq!(got.style, IndentStyle::Tabs);
    assert_eq!(got.label(), "tabs:8");
}

#[test]
fn ac15_note_for_spaces_uses_the_width() {
    let s = IndentSettings {
        indent: IndentSetting::Auto,
        indent_width: 2,
        tab_width: 8,
    };
    let got = detect_indent("a\n   b\n", "", &s);
    assert_eq!(got.label(), "spaces:3");
}

#[test]
fn ac12_the_limit_is_exactly_one_thousand_indented_lines() {
    // 500 tab lines, then 500 space lines (the last is the 1,000th indented line), then 1,000
    // more tab lines. A limit of 1,000 sees a tie, hence spaces; a limit of 999 sees a tab
    // majority, and any limit above 1,000 (or none) also sees tabs.
    let mut text = "\tx\n".repeat(500);
    text.push_str(&"  x\n".repeat(500));
    text.push_str(&"\tx\n".repeat(1000));
    assert_eq!(auto(&text), is(IndentStyle::Spaces, 3));
}

#[test]
fn ac12_unindented_lines_do_not_count_towards_the_limit() {
    // 1,000 unindented lines first: a limit counting every line would see no indented line.
    let mut text = "a\n".repeat(1000);
    text.push_str(&"\tx\n".repeat(10));
    assert_eq!(auto(&text).style, IndentStyle::Tabs);
}

#[test]
fn ac12_whitespace_only_right_side_falls_back_to_the_left() {
    let s = settings(IndentSetting::Auto, 3);
    assert_eq!(
        detect_indent("   \n\t\n \t \n", "a\n\tb\n", &s).style,
        IndentStyle::Tabs
    );
}

#[test]
fn ac12_increases_after_the_first_thousand_indented_lines_are_ignored() {
    // Indented lines 1..999: 500 increases of 4, 499 of 2. The 1,000th indented line adds a
    // 2, a tie that goes to 2. After it come 1,000 more increases of 4: a limit of 999 or of
    // more than 1,000 (or none) would give 4.
    let mut indents = Vec::new();
    for _ in 0..500 {
        indents.extend([0, 4]);
    }
    for _ in 0..500 {
        indents.extend([0, 2]);
    }
    for _ in 0..1000 {
        indents.extend([0, 4]);
    }
    assert_eq!(auto(&spaces_text(&indents)), is(IndentStyle::Spaces, 2));
}

#[test]
fn ac6_forced_spaces_on_a_space_file_keeps_the_detected_width() {
    let text = spaces_text(&[0, 4, 8]);
    let got = detect_indent(&text, "", &settings(IndentSetting::Spaces, 3));
    assert_eq!(got, is(IndentStyle::Spaces, 4));
    assert_eq!(got.label(), "spaces:4");
}

#[test]
fn ac9_display_shows_the_label() {
    assert_eq!(is(IndentStyle::Spaces, 2).to_string(), "spaces:2");
    assert_eq!(is(IndentStyle::Tabs, 4).to_string(), "tabs:4");
}
