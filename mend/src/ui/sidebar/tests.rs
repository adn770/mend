//! S038 tests: the sidebar (D009, D010, D011, D017, D042, D044, D058, D059, D061, D063).

use std::path::{Path, PathBuf};

use mend_core::git::{ChangeStatus, ChangedFile, ConflictVersion, UnmergedFile};
use mend_core::review::{RecoveredFile, ReviewModel};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Widget;

use super::Sidebar;
use crate::ui::colors::{Background, Depth, Styles};

fn changed(status: ChangeStatus, path: &str, old: Option<&str>) -> ChangedFile {
    ChangedFile {
        status,
        path: PathBuf::from(path),
        old_path: old.map(PathBuf::from),
        old_mode: Some(0o100644),
        new_mode: Some(0o100644),
        old_id: None,
        binary: false,
    }
}

fn modified(path: &str) -> ChangedFile {
    changed(ChangeStatus::Modified, path, None)
}

fn unmerged(path: &str) -> UnmergedFile {
    let version = Some(ConflictVersion {
        mode: 0o100644,
        id: "0".repeat(40),
    });
    UnmergedFile {
        path: PathBuf::from(path),
        xy: "UU".to_string(),
        ancestor: version.clone(),
        ours: version.clone(),
        theirs: version,
    }
}

fn recovered(path: &str) -> RecoveredFile {
    RecoveredFile {
        path: PathBuf::from(path),
        content: Vec::new(),
    }
}

fn model(changes: &[ChangedFile]) -> ReviewModel {
    let mut model = ReviewModel::new();
    model.refresh(changes, &[], &[], &[]);
    model
}

fn paths(list: &[&str]) -> Vec<PathBuf> {
    list.iter().map(PathBuf::from).collect()
}

fn styles(depth: Depth) -> Styles {
    Styles::new(depth, Background::Dark, false)
}

fn render(
    model: &ReviewModel,
    unsaved: &[PathBuf],
    styles: &Styles,
    focused: bool,
    width: u16,
    height: u16,
) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    Sidebar::new(model, unsaved, styles, focused).render(area, &mut buf);
    buf
}

/// The text of one buffer row, all columns.
fn line(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width)
        .map(|x| buf[(x, y)].symbol().to_string())
        .collect()
}

/// The title row: the first line of the border.
fn title(buf: &Buffer) -> String {
    line(buf, 0)
}

/// The text inside the border of one row, trailing blanks removed.
fn row(buf: &Buffer, y: u16) -> String {
    let inner: String = (1..buf.area.width - 1)
        .map(|x| buf[(x, y)].symbol().to_string())
        .collect();
    inner.trim_end().to_string()
}

/// The inner rows, from the first row under the title to the last above the bottom border.
fn rows(buf: &Buffer) -> Vec<String> {
    (1..buf.area.height - 1).map(|y| row(buf, y)).collect()
}

/// The non-empty inner rows.
fn shown(buf: &Buffer) -> Vec<String> {
    rows(buf).into_iter().filter(|r| !r.is_empty()).collect()
}

fn plain() -> Styles {
    styles(Depth::None)
}

#[test]
fn ac1_title_is_files() {
    let m = model(&[modified("a.rs")]);
    let buf = render(&m, &[], &plain(), true, 20, 5);
    assert!(title(&buf).contains("files"), "{:?}", title(&buf));
    assert!(!title(&buf).contains('/'), "{:?}", title(&buf));
}

#[test]
fn ac1_rows_are_status_space_path_in_model_order() {
    let m = model(&[
        modified("src/a.rs"),
        modified("src/b.rs"),
        changed(ChangeStatus::Added, "README.md", None),
    ]);
    // Git order is by path bytes: `README.md` sorts before `src/`.
    let expected: Vec<String> = m
        .rows()
        .iter()
        .map(|e| format!("{} {}", e.status.code(), e.path.display()))
        .collect();
    assert_eq!(expected, ["A README.md", "M src/a.rs", "M src/b.rs"]);
    for depth in [Depth::Truecolor, Depth::None] {
        let buf = render(&m, &[], &styles(depth), true, 14, 7);
        assert_eq!(shown(&buf), expected, "{depth:?}");
    }
}

#[test]
fn ac1_one_row_per_file_and_nothing_below() {
    let m = model(&[modified("a"), modified("b")]);
    let buf = render(&m, &[], &plain(), true, 14, 8);
    assert_eq!(rows(&buf), ["M a", "M b", "", "", "", ""]);
}

#[test]
fn ac2_every_status_letter_is_drawn_in_its_palette_colour() {
    let changes = [
        modified("m"),
        changed(ChangeStatus::Added, "a", None),
        changed(ChangeStatus::Deleted, "d", None),
        changed(ChangeStatus::Renamed, "r", Some("r0")),
        changed(ChangeStatus::Copied, "c", Some("c0")),
        changed(ChangeStatus::TypeChanged, "t", None),
        changed(ChangeStatus::Untracked, "u", None),
        // Sorts last, and is the selected row, so the rest are plain rows.
        modified("zz"),
    ];
    let mut m = ReviewModel::new();
    m.refresh(
        &changes,
        &[unmerged("conflict"), unmerged("resolved")],
        &[recovered("recovered")],
        &[],
    );
    m.set_has_markers(Path::new("resolved"), false);
    assert!(m.select_path(Path::new("zz")));
    let codes: Vec<char> = m.rows().iter().map(|e| e.status.code()).collect();
    for code in ['M', 'A', 'D', 'R', 'C', 'T', '?', 'U', '✓', '!'] {
        assert!(codes.contains(&code), "model lacks {code}");
    }

    let styles = styles(Depth::Truecolor);
    let buf = render(&m, &[], &styles, true, 40, 14);
    for (i, entry) in m.rows().iter().enumerate() {
        if entry.path == Path::new("zz") {
            continue;
        }
        let y = i as u16 + 1;
        let code = entry.status.code();
        let letter = &buf[(1, y)];
        assert_eq!(letter.symbol(), code.to_string(), "row {i}");
        assert_eq!(letter.fg, styles.status(code).fg.unwrap(), "letter {code}");
        assert_ne!(letter.fg, Color::Reset, "letter {code} has a colour");
        // The path is in the default style.
        let path_cell = &buf[(3, y)];
        assert_eq!(path_cell.fg, Color::Reset, "path of {code}");
        assert_eq!(path_cell.bg, Color::Reset, "path of {code}");
    }
}

#[test]
fn ac2_colour_off_leaves_the_letters_alone() {
    let m = model(&[modified("a.rs"), changed(ChangeStatus::Added, "b.rs", None)]);
    let buf = render(&m, &[], &plain(), false, 20, 6);
    assert_eq!(shown(&buf), ["M a.rs", "A b.rs"]);
    for y in 1..=2 {
        for x in 1..4 {
            assert_eq!(buf[(x, y)].fg, Color::Reset, "({x},{y})");
            assert_eq!(buf[(x, y)].bg, Color::Reset, "({x},{y})");
        }
    }
    // Row 1 is the selected one (bold); the plain row's letter carries no modifier either.
    assert!(
        buf[(1, 2)].modifier.is_empty(),
        "{:?}",
        buf[(1, 2)].modifier
    );
    assert!(
        buf[(3, 2)].modifier.is_empty(),
        "{:?}",
        buf[(3, 2)].modifier
    );
}

#[test]
fn ac3_renamed_row_reads_old_arrow_new() {
    let m = model(&[changed(ChangeStatus::Renamed, "new/path", Some("old/path"))]);
    let buf = render(&m, &[], &plain(), true, 30, 4);
    assert_eq!(shown(&buf), ["R old/path → new/path"]);
}

#[test]
fn ac3_renamed_row_that_does_not_fit_is_shortened_by_the_path_rule() {
    let m = model(&[changed(
        ChangeStatus::Renamed,
        "lib/xxx/yyy/zzz/mod.rs",
        Some("src/aaa/bbb/ccc/mod.rs"),
    )]);
    // Inner width 32; whole, the row is 49 wide.
    let buf = render(&m, &[], &plain(), true, 34, 4);
    assert_eq!(shown(&buf), ["R src/…/mod.rs → lib/…/mod.rs"]);
}

#[test]
fn ac4_long_path_is_shortened_in_the_middle() {
    let m = model(&[modified("src/deeply/nested/dir/mod.rs")]);
    let buf = render(&m, &[], &plain(), true, 20, 4);
    assert_eq!(shown(&buf), ["M src/…/mod.rs"]);
}

#[test]
fn ac4_a_path_that_just_fits_is_shown_whole() {
    // Inner width 14, status column 2, room 12; `src/a/mod.rs` is exactly 12.
    let m = model(&[modified("src/a/mod.rs")]);
    let buf = render(&m, &[], &plain(), true, 16, 4);
    assert_eq!(shown(&buf), ["M src/a/mod.rs"]);
}

#[test]
fn ac4_a_path_one_column_too_wide_is_shortened() {
    // 13 wide against room 12; the shortened form is `src/…/mod.rs` (12).
    let m = model(&[modified("src/ab/mod.rs")]);
    let buf = render(&m, &[], &plain(), true, 16, 4);
    assert_eq!(shown(&buf), ["M src/…/mod.rs"]);
}

#[test]
fn ac4_a_two_component_path_that_fits_is_shown_whole() {
    let m = model(&[modified("src/mod.rs")]);
    let buf = render(&m, &[], &plain(), true, 16, 4);
    assert_eq!(shown(&buf), ["M src/mod.rs"]);
}

#[test]
fn ac4_the_first_component_and_file_name_are_kept() {
    let m = model(&[modified("crates/core/src/review/model.rs")]);
    // Room 20: whole is 31, shortened `crates/…/model.rs` is 17.
    let buf = render(&m, &[], &plain(), true, 24, 4);
    assert_eq!(shown(&buf), ["M crates/…/model.rs"]);
}

#[test]
fn ac5_exactly_one_row_is_highlighted_and_it_is_the_selected_one() {
    let mut m = model(&[modified("a"), modified("b"), modified("c")]);
    assert!(m.select_path(Path::new("b")));
    for depth in [Depth::Truecolor, Depth::None] {
        for focused in [true, false] {
            let buf = render(&m, &[], &styles(depth), focused, 14, 7);
            let highlighted: Vec<u16> = (1..=3)
                .filter(|&y| !buf[(3, y)].modifier.is_empty())
                .collect();
            assert_eq!(highlighted, [2], "{depth:?} focused={focused}");
        }
    }
}

#[test]
fn ac5_the_highlight_follows_a_change_of_selection() {
    let mut m = model(&[modified("a"), modified("b"), modified("c")]);
    m.next_file();
    m.next_file();
    let buf = render(&m, &[], &plain(), true, 14, 7);
    assert!(buf[(3, 3)].modifier.contains(Modifier::REVERSED));
    assert!(buf[(3, 1)].modifier.is_empty());
    assert!(buf[(3, 2)].modifier.is_empty());
}

#[test]
fn ac6_a_file_that_left_the_list_with_unsaved_edits_ends_with_the_note() {
    let mut m = ReviewModel::new();
    m.refresh(&[modified("src/b.rs"), modified("a.rs")], &[], &[], &[]);
    // `src/b.rs` is committed elsewhere while its buffer has unsaved edits.
    m.refresh(&[modified("a.rs")], &[], &[], &paths(&["src/b.rs"]));
    let buf = render(&m, &[], &plain(), true, 40, 6);
    assert_eq!(shown(&buf), ["M a.rs", "M src/b.rs (no longer changed)"]);
}

#[test]
fn ac6_ordinary_rows_carry_no_note() {
    let m = model(&[modified("a.rs")]);
    let buf = render(&m, &[], &plain(), true, 40, 4);
    assert!(!shown(&buf)[0].contains("no longer changed"));
}

#[test]
fn ac7_a_row_with_unsaved_edits_shows_a_dot() {
    let m = model(&[modified("a.rs"), modified("b.rs")]);
    let buf = render(&m, &paths(&["b.rs"]), &plain(), true, 24, 5);
    let rows = shown(&buf);
    assert!(!rows[0].contains('●'), "{rows:?}");
    assert!(rows[1].contains('●'), "{rows:?}");
    assert!(rows[1].starts_with("M b.rs"), "{rows:?}");
}

#[test]
fn ac7_no_unsaved_files_no_dots() {
    let m = model(&[modified("a.rs"), modified("b.rs")]);
    let buf = render(&m, &[], &plain(), true, 24, 5);
    assert!(shown(&buf).iter().all(|r| !r.contains('●')));
}

#[test]
fn ac8_filter_draws_only_the_rows_the_model_gives() {
    let mut m = model(&[
        modified("README.md"),
        modified("src/a.rs"),
        modified("src/mod.rs"),
    ]);
    m.set_filter("mod");
    assert_eq!(m.rows().len(), 1);
    let buf = render(&m, &[], &plain(), true, 24, 6);
    assert_eq!(shown(&buf), ["M src/mod.rs"]);
    assert!(title(&buf).contains("mod"), "{:?}", title(&buf));
}

#[test]
fn ac8_clearing_the_filter_draws_every_row_again() {
    let mut m = model(&[modified("a.rs"), modified("mod.rs")]);
    m.set_filter("mod");
    m.clear_filter();
    let buf = render(&m, &[], &plain(), true, 24, 6);
    assert_eq!(shown(&buf), ["M a.rs", "M mod.rs"]);
    assert!(!title(&buf).contains('/'), "{:?}", title(&buf));
}

#[test]
fn ac9_an_empty_model_draws_border_and_title_and_no_rows() {
    let m = ReviewModel::new();
    for depth in [Depth::Truecolor, Depth::None] {
        let buf = render(&m, &[], &styles(depth), true, 20, 6);
        assert!(title(&buf).contains("files"), "{:?}", title(&buf));
        assert_eq!(rows(&buf), ["", "", "", ""]);
        // The border is drawn on all four sides.
        let last = buf.area.height - 1;
        for y in 0..=last {
            assert_ne!(buf[(0, y)].symbol(), " ", "left border at {y}");
            assert_ne!(buf[(19, y)].symbol(), " ", "right border at {y}");
        }
        for x in 0..20 {
            assert_ne!(buf[(x, last)].symbol(), " ", "bottom border at {x}");
        }
    }
}

#[test]
fn ac10_selected_row_is_reversed_while_the_sidebar_has_focus() {
    let mut m = model(&[modified("a.rs"), modified("b.rs")]);
    assert!(m.select_path(Path::new("b.rs")));
    for depth in [Depth::Truecolor, Depth::None] {
        let buf = render(&m, &[], &styles(depth), true, 20, 5);
        for x in [1, 3, 5] {
            let m = buf[(x, 2)].modifier;
            assert!(m.contains(Modifier::REVERSED), "{depth:?} x={x}");
            assert!(!m.contains(Modifier::BOLD), "{depth:?} x={x}");
        }
        assert!(buf[(3, 1)].modifier.is_empty(), "{depth:?}");
    }
}

#[test]
fn ac10_selected_row_is_bold_when_another_region_has_focus() {
    let mut m = model(&[modified("a.rs"), modified("b.rs")]);
    assert!(m.select_path(Path::new("b.rs")));
    for depth in [Depth::Truecolor, Depth::None] {
        let buf = render(&m, &[], &styles(depth), false, 20, 5);
        for x in [1, 3, 5] {
            let m = buf[(x, 2)].modifier;
            assert!(m.contains(Modifier::BOLD), "{depth:?} x={x}");
            assert!(!m.contains(Modifier::REVERSED), "{depth:?} x={x}");
        }
        assert!(buf[(3, 1)].modifier.is_empty(), "{depth:?}");
    }
}

#[test]
fn ac11_the_dot_is_at_the_right_end_of_the_row_in_the_text_colour() {
    let m = model(&[modified("a.rs"), modified("b.rs")]);
    let styles = styles(Depth::Truecolor);
    // Select a.rs so that b.rs is a plain row.
    let buf = render(&m, &paths(&["b.rs"]), &styles, true, 24, 5);
    let last_inner = 24 - 2;
    let dot = &buf[(last_inner, 2)];
    assert_eq!(dot.symbol(), "●");
    assert_eq!(dot.fg, buf[(3, 2)].fg, "the row's text colour");
    assert_eq!(dot.fg, Color::Reset);
    // Nothing else is drawn between the path and the dot.
    let between: String = (7..last_inner)
        .map(|x| buf[(x, 2)].symbol().to_string())
        .collect();
    assert!(between.trim().is_empty(), "{between:?}");
    assert_eq!(row(&buf, 2), format!("M b.rs{}●", " ".repeat(15)));
}

#[test]
fn ac11_the_dot_stays_at_the_right_end_on_the_selected_row() {
    let m = model(&[modified("a.rs")]);
    let buf = render(&m, &paths(&["a.rs"]), &plain(), true, 24, 4);
    assert_eq!(buf[(22, 1)].symbol(), "●");
}

#[test]
fn ac12_an_active_filter_shows_in_the_title() {
    let mut m = model(&[modified("src/a.rs"), modified("src/mod.rs")]);
    m.set_filter("mod");
    let buf = render(&m, &[], &plain(), true, 24, 5);
    assert!(title(&buf).contains("files /mod"), "{:?}", title(&buf));
}

fn numbered(count: usize) -> Vec<ChangedFile> {
    (0..count).map(|i| modified(&format!("f{i:02}"))).collect()
}

fn window(selected: usize) -> Vec<String> {
    let mut m = model(&numbered(20));
    assert!(m.select_path(Path::new(&format!("f{selected:02}"))));
    // Five inner rows.
    shown(&render(&m, &[], &plain(), true, 12, 7))
}

fn expect(first: usize, last: usize) -> Vec<String> {
    (first..=last).map(|i| format!("M f{i:02}")).collect()
}

#[test]
fn ac13_the_selection_keeps_two_rows_of_context_on_both_sides() {
    assert_eq!(window(10), expect(8, 12));
    assert_eq!(window(7), expect(5, 9));
}

#[test]
fn ac13_context_is_cut_where_the_list_ends() {
    assert_eq!(window(0), expect(0, 4));
    assert_eq!(window(1), expect(0, 4));
    assert_eq!(window(2), expect(0, 4));
    assert_eq!(window(18), expect(15, 19));
    assert_eq!(window(19), expect(15, 19));
}

#[test]
fn ac13_the_selected_row_is_among_the_drawn_ones() {
    let mut m = model(&numbered(20));
    assert!(m.select_path(Path::new("f12")));
    let buf = render(&m, &[], &plain(), true, 12, 7);
    let at: Vec<u16> = (1..=5)
        .filter(|&y| buf[(3, y)].modifier.contains(Modifier::REVERSED))
        .collect();
    // Two rows above it and two below.
    assert_eq!(at, [3]);
    assert_eq!(row(&buf, 3), "M f12");
}

#[test]
fn ac13_a_list_that_fits_is_not_scrolled() {
    let mut m = model(&numbered(4));
    assert!(m.select_path(Path::new("f03")));
    let buf = render(&m, &[], &plain(), true, 12, 7);
    assert_eq!(shown(&buf), expect(0, 3));
}

#[test]
fn ac14_a_path_that_cannot_fit_keeps_the_end_of_its_file_name() {
    // Inner width 10, room 8; `src/…/very_long_file_name.rs` still does not fit.
    let m = model(&[modified("src/deeply/very_long_file_name.rs")]);
    let buf = render(&m, &[], &plain(), true, 12, 4);
    assert_eq!(shown(&buf), ["M …name.rs"]);
}

#[test]
fn ac14_a_file_name_that_fits_whole_follows_the_ellipsis_whole() {
    // Room 8: `src/…/a.rs` is 10 wide, too wide, so the file name follows `…` and all of it fits.
    let m = model(&[modified("src/deeply/a.rs")]);
    let buf = render(&m, &[], &plain(), true, 12, 4);
    assert_eq!(shown(&buf), ["M …a.rs"]);
}

#[test]
fn ac3_copied_row_reads_source_arrow_destination() {
    // D063 (S012): a copy is shown like a rename, `C src → dst`.
    let m = model(&[changed(ChangeStatus::Copied, "dst/path", Some("src/path"))]);
    let buf = render(&m, &[], &plain(), true, 30, 4);
    assert_eq!(shown(&buf), ["C src/path → dst/path"]);
}

#[test]
fn ac3_copied_row_that_does_not_fit_is_shortened_by_the_path_rule() {
    let m = model(&[changed(
        ChangeStatus::Copied,
        "lib/xxx/yyy/zzz/mod.rs",
        Some("src/aaa/bbb/ccc/mod.rs"),
    )]);
    let buf = render(&m, &[], &plain(), true, 34, 4);
    assert_eq!(shown(&buf), ["C src/…/mod.rs → lib/…/mod.rs"]);
}

#[test]
fn ac11_the_dot_never_covers_the_status_letter() {
    let m = model(&[modified("a.rs"), modified("b.rs")]);
    // Inner widths 1 and 2: only the letter and its space fit.
    for width in [3, 4] {
        let buf = render(&m, &paths(&["b.rs"]), &plain(), true, width, 5);
        assert_eq!(buf[(1, 2)].symbol(), "M", "width {width}");
        let inner: String = (1..width - 1).map(|x| buf[(x, 2)].symbol()).collect();
        assert!(!inner.contains('●'), "width {width}: {inner:?}");
    }
}

#[test]
fn ac11_the_dot_never_covers_the_note() {
    let mut m = ReviewModel::new();
    m.refresh(&[modified("b.rs"), modified("a.rs")], &[], &[], &[]);
    m.refresh(&[modified("a.rs")], &[], &[], &paths(&["b.rs"]));
    // Inner width 16: the text room (14) is narrower than the note and the dot.
    let buf = render(&m, &paths(&["b.rs"]), &plain(), true, 18, 5);
    let text = row(&buf, 2);
    assert!(text.ends_with('●'), "{text:?}");
    // The dot keeps its blank column before it, the note being cut short instead.
    let before: Vec<char> = text.chars().rev().take(2).collect();
    assert_eq!(before, ['●', ' '], "{text:?}");
}

#[test]
fn ac14_the_end_of_the_file_name_never_starts_with_a_combining_mark() {
    // `e` + U+0301: when the base letter does not fit, its accent is left out too.
    let m = model(&[modified("src/deeply/cafe\u{301}.rs")]);
    // Inner width 6, room 4: `…` and three columns of the name.
    let buf = render(&m, &[], &plain(), true, 8, 4);
    assert_eq!(buf[(3, 1)].symbol(), "…");
    assert_eq!(row(&buf, 1), "M ….rs");
}

/// A model holding every status letter, with `zz` (sorting last) selected.
fn every_status() -> ReviewModel {
    let changes = [
        modified("m"),
        changed(ChangeStatus::Added, "a", None),
        changed(ChangeStatus::Deleted, "d", None),
        changed(ChangeStatus::Renamed, "r", Some("r0")),
        changed(ChangeStatus::Copied, "c", Some("c0")),
        changed(ChangeStatus::TypeChanged, "t", None),
        changed(ChangeStatus::Untracked, "u", None),
        modified("zz"),
    ];
    let mut m = ReviewModel::new();
    m.refresh(
        &changes,
        &[unmerged("conflict"), unmerged("resolved")],
        &[recovered("recovered")],
        &[],
    );
    m.set_has_markers(Path::new("resolved"), false);
    assert!(m.select_path(Path::new("zz")));
    m
}

#[test]
fn ac2_every_status_letter_is_drawn_plain_with_colour_off() {
    let m = every_status();
    let buf = render(&m, &[], &plain(), true, 40, 14);
    let mut seen = Vec::new();
    for (i, entry) in m.rows().iter().enumerate() {
        if entry.path == Path::new("zz") {
            continue;
        }
        let y = i as u16 + 1;
        let code = entry.status.code();
        let letter = &buf[(1, y)];
        assert_eq!(letter.symbol(), code.to_string(), "row {i}");
        assert_eq!(letter.fg, Color::Reset, "letter {code}");
        assert_eq!(letter.bg, Color::Reset, "letter {code}");
        assert!(letter.modifier.is_empty(), "letter {code}");
        seen.push(code);
    }
    for code in ['M', 'A', 'D', 'R', 'C', 'T', '?', 'U', '✓', '!'] {
        assert!(seen.contains(&code), "{code} not drawn");
    }
}

#[test]
fn ac3_a_short_old_path_leaves_its_unused_room_to_the_new_one() {
    let m = model(&[changed(
        ChangeStatus::Renamed,
        "lib/deeply/nested/new_name.rs",
        Some("a.rs"),
    )]);
    // Room 30: whole is 36; the old side keeps all of `a.rs`, the new side gets the rest (23).
    let buf = render(&m, &[], &plain(), true, 34, 4);
    assert_eq!(shown(&buf), ["R a.rs → lib/…/new_name.rs"]);
}

#[test]
fn ac3_a_short_new_path_leaves_its_unused_room_to_the_old_one() {
    let m = model(&[changed(
        ChangeStatus::Renamed,
        "a.rs",
        Some("lib/deeply/nested/old_name.rs"),
    )]);
    let buf = render(&m, &[], &plain(), true, 34, 4);
    assert_eq!(shown(&buf), ["R lib/…/old_name.rs → a.rs"]);
}

#[test]
fn ac4_a_two_component_path_that_does_not_fit_keeps_its_file_name() {
    // Room 9 against `src/mod.rs` (10): no middle to leave out, so `…` and the file name.
    let m = model(&[modified("src/mod.rs")]);
    let buf = render(&m, &[], &plain(), true, 13, 4);
    assert_eq!(shown(&buf), ["M …mod.rs"]);
}

#[test]
fn ac4_accented_paths_are_measured_in_columns() {
    // 16 characters, 20 bytes: it fits a room of 16 whole.
    let m = model(&[modified("dès/àù/fitxer.rs")]);
    let buf = render(&m, &[], &plain(), true, 20, 4);
    assert_eq!(shown(&buf), ["M dès/àù/fitxer.rs"]);
    // One column less and it is shortened at its components.
    let buf = render(&m, &[], &plain(), true, 19, 4);
    assert_eq!(shown(&buf), ["M dès/…/fitxer.rs"]);
}

#[test]
fn ac4_wide_characters_count_two_columns() {
    // `源/深い/名前.rs`: 2+1+4+1+4+3 = 15 columns, fitting a room of 15.
    let m = model(&[modified("源/深い/名前.rs")]);
    let buf = render(&m, &[], &plain(), true, 19, 4);
    assert_eq!(row(&buf, 1).replace(' ', ""), "M源/深い/名前.rs");
    // Room 14: shortened to `源/…/名前.rs` (12 columns).
    let buf = render(&m, &[], &plain(), true, 18, 4);
    assert_eq!(row(&buf, 1).replace(' ', ""), "M源/…/名前.rs");
    assert_eq!(buf[(3, 1)].symbol(), "源");
    assert_eq!(buf[(5, 1)].symbol(), "/");
}

#[test]
fn ac14_a_wide_character_that_does_not_fit_is_left_out_whole() {
    // Room 5: `…` and four columns; `名前.rs` is 7, `前.rs` is 5, so only `.rs` fits.
    let m = model(&[modified("src/deep/名前.rs")]);
    let buf = render(&m, &[], &plain(), true, 9, 4);
    assert_eq!(row(&buf, 1), "M ….rs");
}

#[test]
fn ac6_ac7_the_note_and_the_dot_share_a_row() {
    let mut m = ReviewModel::new();
    m.refresh(&[modified("src/b.rs"), modified("a.rs")], &[], &[], &[]);
    m.refresh(&[modified("a.rs")], &[], &[], &paths(&["src/b.rs"]));
    let buf = render(&m, &paths(&["src/b.rs"]), &plain(), true, 40, 5);
    assert_eq!(
        row(&buf, 2),
        format!("M src/b.rs (no longer changed){}●", " ".repeat(7))
    );
}

#[test]
fn ac4_ac11_a_shortened_path_leaves_room_for_the_dot() {
    // Room 14 less the dot and its blank (2): 12, so `src/…/mod.rs` fits exactly.
    let m = model(&[modified("src/deeply/nested/dir/mod.rs")]);
    let buf = render(
        &m,
        &paths(&["src/deeply/nested/dir/mod.rs"]),
        &plain(),
        true,
        18,
        4,
    );
    assert_eq!(row(&buf, 1), "M src/…/mod.rs ●");
}

#[test]
fn ac3_ac11_a_renamed_row_leaves_room_for_the_dot() {
    let m = model(&[changed(
        ChangeStatus::Renamed,
        "lib/xxx/yyy/zzz/mod.rs",
        Some("src/aaa/bbb/ccc/mod.rs"),
    )]);
    // Room 34 less 2 for the dot: 32, wide enough for `src/…/mod.rs → lib/…/mod.rs` (27).
    let buf = render(
        &m,
        &paths(&["lib/xxx/yyy/zzz/mod.rs"]),
        &plain(),
        true,
        38,
        4,
    );
    assert_eq!(
        row(&buf, 1),
        format!("R src/…/mod.rs → lib/…/mod.rs{}●", " ".repeat(6))
    );
}

#[test]
fn ac9_ac13_tiny_areas_draw_without_panicking() {
    let mut m = model(&numbered(20));
    assert!(m.select_path(Path::new("f10")));
    let unsaved = paths(&["f10"]);
    for width in 0..=5 {
        for height in 0..=4 {
            for focused in [true, false] {
                let area = Rect::new(0, 0, width, height);
                let mut buf = Buffer::empty(area);
                Sidebar::new(&m, &unsaved, &plain(), focused).render(area, &mut buf);
            }
        }
    }
}

#[test]
fn ac13_a_single_row_shows_the_selection() {
    let mut m = model(&numbered(20));
    assert!(m.select_path(Path::new("f10")));
    // One inner row: no room for context, the selection alone.
    let buf = render(&m, &[], &plain(), true, 12, 3);
    assert_eq!(rows(&buf), ["M f10"]);
    assert!(buf[(3, 1)].modifier.contains(Modifier::REVERSED));
    // Two inner rows: still no room for two rows of context, the selection stays visible.
    let buf = render(&m, &[], &plain(), true, 12, 4);
    assert!(
        rows(&buf).contains(&"M f10".to_string()),
        "{:?}",
        rows(&buf)
    );
}

#[test]
fn ac13_a_filtered_list_scrolls_within_its_rows() {
    // `f1` keeps f10..f19.
    let mut m = model(&numbered(20));
    m.set_filter("f1");
    assert_eq!(m.rows().len(), 10);
    assert!(m.select_path(Path::new("f17")));
    let buf = render(&m, &[], &plain(), true, 12, 7);
    assert_eq!(shown(&buf), expect(15, 19));
    assert!(m.select_path(Path::new("f13")));
    let buf = render(&m, &[], &plain(), true, 12, 7);
    assert_eq!(shown(&buf), expect(11, 15));
}

/// Scenario 1 of the story: `M src/a.rs`, `M src/b.rs`, `A README.md` in 14 columns.
/// Expected: the title `files` in the top border, then `A README.md`, `M src/a.rs`, `M src/b.rs`
/// (git order), the first selected (reversed); with colour the letters carry their palette
/// colours, with `none` every cell is in the default colours.
fn scenario_one(depth: Depth) -> Buffer {
    let m = model(&[
        modified("src/a.rs"),
        modified("src/b.rs"),
        changed(ChangeStatus::Added, "README.md", None),
    ]);
    render(&m, &[], &styles(depth), true, 14, 5)
}

#[test]
fn ac1_ac2_scenario_one_snapshot_truecolor() {
    insta::assert_snapshot!(format!("{:?}", scenario_one(Depth::Truecolor)));
}

#[test]
fn ac1_ac2_scenario_one_snapshot_none() {
    insta::assert_snapshot!(format!("{:?}", scenario_one(Depth::None)));
}

/// Mixed rows under the filter `s` (`x.md` filtered out): expected the title `files /s`, then in
/// path order `M src/a.rs` with `●` at the right end, `D src/gone.rs`, `A src/new.rs`,
/// `R src/old.rs → src/ren.rs` and `? src/u.rs`, with `M src/a.rs` selected and bold (focus
/// elsewhere); with colour each letter in its colour, with `none` all in the default colours.
fn mixed(depth: Depth) -> Buffer {
    let mut m = model(&[
        modified("src/a.rs"),
        changed(ChangeStatus::Added, "src/new.rs", None),
        changed(ChangeStatus::Deleted, "src/gone.rs", None),
        changed(ChangeStatus::Renamed, "src/ren.rs", Some("src/old.rs")),
        changed(ChangeStatus::Untracked, "src/u.rs", None),
        modified("x.md"),
    ]);
    m.set_filter("s");
    assert!(m.select_path(Path::new("src/a.rs")));
    render(&m, &paths(&["src/a.rs"]), &styles(depth), false, 30, 8)
}

#[test]
fn ac2_ac3_ac5_ac7_ac12_mixed_rows_snapshot_truecolor() {
    insta::assert_snapshot!(format!("{:?}", mixed(Depth::Truecolor)));
}

#[test]
fn ac2_ac3_ac5_ac7_ac12_mixed_rows_snapshot_none() {
    insta::assert_snapshot!(format!("{:?}", mixed(Depth::None)));
}

// ---- M4 exit check: the focused sidebar's border (Q212, D063)

/// The top-left corner, the first title character and the bottom-right corner.
fn border_cells(buf: &Buffer) -> Vec<(Color, Modifier)> {
    let (w, h) = (buf.area.width, buf.area.height);
    [(0, 0), (1, 0), (w - 1, h - 1)]
        .into_iter()
        .map(|(x, y)| (buf[(x, y)].fg, buf[(x, y)].modifier))
        .collect()
}

#[test]
fn q212_the_focused_sidebar_border_is_bold_cyan() {
    let model = model(&[modified("a.rs")]);
    let buf = render(&model, &[], &styles(Depth::Truecolor), true, 30, 6);
    for (fg, modifier) in border_cells(&buf) {
        assert_eq!(fg, Color::Cyan);
        assert!(modifier.contains(Modifier::BOLD));
    }
}

#[test]
fn q212_a_sidebar_without_focus_has_a_plain_border() {
    let model = model(&[modified("a.rs")]);
    let buf = render(&model, &[], &styles(Depth::Truecolor), false, 30, 6);
    for (fg, modifier) in border_cells(&buf) {
        assert_eq!(fg, Color::Reset);
        assert!(!modifier.contains(Modifier::BOLD));
    }
}

#[test]
fn q212_without_colour_the_focused_sidebar_border_is_bold_only() {
    let model = model(&[modified("a.rs")]);
    let buf = render(&model, &[], &plain(), true, 30, 6);
    for (fg, modifier) in border_cells(&buf) {
        assert_eq!(fg, Color::Reset);
        assert!(modifier.contains(Modifier::BOLD));
    }
}
