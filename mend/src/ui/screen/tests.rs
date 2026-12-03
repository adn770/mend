//! S044 tests: the screen layout and the narrow-terminal rule (D009, D012, D014, D035, D061,
//! D063).
//!
//! Expected widths were worked out by hand from D063 (docked: a quarter of the width, 20 to 32;
//! floating: 60%, 20 to 40; the rest after the gutter in two halves, the odd column to the right
//! pane) and every figure is repeated in the comment of its test. The screen is the comparison
//! area (every row but the last) and the status line (the last row).

use std::path::PathBuf;

use edtui::{EditorState, Lines};
use mend_core::compare::{Side, diff_lines, diff_words_all};
use mend_core::config::{BandStyle, GutterWidth, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile};
use mend_core::review::ReviewModel;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;

use super::{Placement, Screen, ScreenLayout, SidebarState};
use crate::ui::colors::{Background, Change, Depth, Styles};
use crate::ui::gutter::Gutter;
use crate::ui::pane::Pane;
use crate::ui::sidebar::Sidebar;
use crate::ui::status::{Bar, Counted, Position, StatusLine};

/// Five lines each; changes `1..2 / 1..2`, `3..4 / 3..3`, `5..5 / 4..5` (as in the S039 tests).
const LEFT: &str = "one\ntwo\nthree\nfour\nfive\n";
const RIGHT: &str = "one\nTWO\nthree\nfive\nsix\n";

const LEFT_TITLE: &str = "HEAD:a.rs";
const RIGHT_TITLE: &str = "working tree";
const HINTS: &str = ":q quit";

fn modified(path: &str) -> ChangedFile {
    ChangedFile {
        status: ChangeStatus::Modified,
        path: PathBuf::from(path),
        old_path: None,
        old_mode: Some(0o100644),
        new_mode: Some(0o100644),
        old_id: None,
        binary: false,
    }
}

fn model() -> ReviewModel {
    let mut model = ReviewModel::new();
    model.refresh(&[modified("a.rs"), modified("b.rs")], &[], &[], &[]);
    model
}

fn styles() -> Styles {
    Styles::new(Depth::Truecolor, Background::Dark, true)
}

fn position() -> Position {
    Position {
        commit: None,
        file: 1,
        files: 2,
        counted: Counted::Changes,
        current: Some(1),
        total: 3,
    }
}

fn rect(x: u16, y: u16, width: u16, height: u16) -> Rect {
    Rect::new(x, y, width, height)
}

fn area(width: u16, height: u16) -> Rect {
    rect(0, 0, width, height)
}

fn compute(width: u16, placement: Placement, gutter: GutterWidth) -> ScreenLayout {
    ScreenLayout::compute(area(width, 30), placement, gutter, 0)
}

fn auto(width: u16, placement: Placement) -> ScreenLayout {
    compute(width, placement, GutterWidth::Auto)
}

/// Everything the screen is drawn from; widgets are built afresh for each drawing.
struct Setup {
    /// The top-left corner of the screen's area in the buffer.
    origin: (u16, u16),
    width: u16,
    height: u16,
    placement: Placement,
    gutter: GutterWidth,
    sidebar: bool,
    bar: Option<Bar>,
}

impl Setup {
    fn new(width: u16, placement: Placement) -> Setup {
        Setup {
            origin: (0, 0),
            width,
            height: 30,
            placement,
            gutter: GutterWidth::Auto,
            sidebar: true,
            bar: None,
        }
    }

    fn without_sidebar(mut self) -> Setup {
        self.sidebar = false;
        self
    }

    fn bar(mut self, bar: Bar) -> Setup {
        self.bar = Some(bar);
        self
    }

    /// The screen's area in the buffer.
    fn area(&self) -> Rect {
        rect(self.origin.0, self.origin.1, self.width, self.height)
    }

    fn layout(&self) -> ScreenLayout {
        ScreenLayout::compute(self.area(), self.placement, self.gutter, 0)
    }
}

fn editor(text: &str) -> EditorState {
    EditorState::new(Lines::from(text))
}

/// Draws the whole screen into a buffer filled with `x` that reaches from the origin of the
/// buffer to the screen's bottom-right corner, so a cell nothing draws shows.
fn draw(setup: &Setup) -> Buffer {
    let model = model();
    let styles = styles();
    let diff = diff_lines(LEFT, RIGHT);
    let words = diff_words_all(LEFT, RIGHT, &diff.changes);
    let (mut left, mut right) = (editor(LEFT), editor(RIGHT));
    let pane = |state, side, title| Pane {
        state,
        side,
        diff: &diff,
        words: &words,
        styles: &styles,
        title,
        highlighter: None,
        tab_width: 4,
        focused: false,
    };
    let screen = Screen {
        sidebar: setup
            .sidebar
            .then(|| Sidebar::new(&model, &[], &styles, false)),
        placement: setup.placement,
        left: pane(&mut left, Side::Left, LEFT_TITLE),
        gutter: Gutter {
            changes: &diff.changes,
            left_offset: 0,
            right_offset: 0,
            styles: &styles,
            style: BandStyle::Smooth,
        },
        right: pane(&mut right, Side::Right, RIGHT_TITLE),
        gutter_width: setup.gutter,
        navigator_rows: 0,
        status: StatusLine {
            mode: None,
            position: position(),
            message: None,
            context_hints: "",
            quit_and_keys: HINTS,
            bar: setup.bar.as_ref(),
        },
    };
    let into = setup.area();
    let mut buf = Buffer::filled(area(into.right(), into.bottom()), Cell::new("x"));
    screen.render(into, &mut buf);
    buf
}

/// A widget drawn alone into a blank buffer of the size of `into`, to compare the screen with.
fn alone(into: Rect, render: impl FnOnce(Rect, &mut Buffer)) -> Buffer {
    let local = rect(0, 0, into.width, into.height);
    let mut buf = Buffer::empty(local);
    render(local, &mut buf);
    buf
}

fn alone_pane(side: Side, into: Rect) -> Buffer {
    let styles = styles();
    let diff = diff_lines(LEFT, RIGHT);
    let words = diff_words_all(LEFT, RIGHT, &diff.changes);
    let (text, title) = match side {
        Side::Left => (LEFT, LEFT_TITLE),
        Side::Right => (RIGHT, RIGHT_TITLE),
    };
    let mut state = editor(text);
    alone(into, |local, buf| {
        Pane {
            state: &mut state,
            side,
            diff: &diff,
            words: &words,
            styles: &styles,
            title,
            highlighter: None,
            tab_width: 4,
            focused: false,
        }
        .render(local, buf)
    })
}

fn alone_gutter(into: Rect) -> Buffer {
    let styles = styles();
    let diff = diff_lines(LEFT, RIGHT);
    alone(into, |local, buf| {
        Gutter {
            changes: &diff.changes,
            left_offset: 0,
            right_offset: 0,
            styles: &styles,
            style: BandStyle::Smooth,
        }
        .render(local, buf)
    })
}

fn alone_sidebar(into: Rect) -> Buffer {
    let model = model();
    let styles = styles();
    alone(into, |local, buf| {
        Sidebar::new(&model, &[], &styles, false).render(local, buf)
    })
}

fn alone_status(into: Rect, bar: Option<&Bar>) -> Buffer {
    alone(into, |local, buf| {
        StatusLine {
            mode: None,
            position: position(),
            message: None,
            context_hints: "",
            quit_and_keys: HINTS,
            bar,
        }
        .render(local, buf)
    })
}

/// The cells of `region` of `buf`, row by row.
fn cells(buf: &Buffer, region: Rect) -> Vec<Cell> {
    (region.y..region.bottom())
        .flat_map(|y| (region.x..region.right()).map(move |x| (x, y)))
        .map(|position| buf[position].clone())
        .collect()
}

/// The cells of a whole buffer.
fn all(buf: &Buffer) -> Vec<Cell> {
    cells(buf, buf.area)
}

fn text(buf: &Buffer, y: u16, from: u16, to: u16) -> String {
    (from..to).map(|x| buf[(x, y)].symbol()).collect()
}

fn row(buf: &Buffer, y: u16) -> String {
    text(buf, y, 0, buf.area.width)
}

/// Asserts that `region` of the screen holds exactly what `alone` drew.
#[track_caller]
fn assert_region(screen: &Buffer, region: Rect, alone: &Buffer, what: &str) {
    assert_eq!(cells(screen, region), all(alone), "{what} at {region:?}");
}

// ---- AC1

/// 120x30: sidebar 30, left 42, gutter 5, right 43 (see AC10 and AC11), status on row 30.
#[test]
fn ac1_layout_at_120_columns() {
    let layout = auto(120, Placement::Docked);
    assert_eq!(layout.sidebar, Some(rect(0, 0, 30, 29)));
    assert_eq!(layout.left, rect(30, 0, 42, 29));
    assert_eq!(layout.gutter, rect(72, 0, 5, 29));
    assert_eq!(layout.right, rect(77, 0, 43, 29));
    assert_eq!(layout.status, rect(0, 29, 120, 1));
}

#[test]
fn ac1_each_region_holds_its_widget() {
    let setup = Setup::new(120, Placement::Docked);
    let layout = setup.layout();
    let screen = draw(&setup);
    let sidebar = layout.sidebar.expect("docked sidebar");
    assert_region(&screen, sidebar, &alone_sidebar(sidebar), "sidebar");
    assert_region(
        &screen,
        layout.left,
        &alone_pane(Side::Left, layout.left),
        "left pane",
    );
    assert_region(
        &screen,
        gutter_rows(layout.gutter),
        &alone_gutter(gutter_rows(layout.gutter)),
        "gutter",
    );
    assert_region(
        &screen,
        layout.right,
        &alone_pane(Side::Right, layout.right),
        "right pane",
    );
    assert_region(
        &screen,
        layout.status,
        &alone_status(layout.status, None),
        "status line",
    );
}

/// Each title starts one column after its region's corner; the sidebar is titled `files`.
#[test]
fn ac1_titles_are_on_the_top_border() {
    let setup = Setup::new(120, Placement::Docked);
    let screen = draw(&setup);
    let top = |from: u16, title: &str| {
        text(
            &screen,
            0,
            from + 1,
            from + 1 + title.chars().count() as u16,
        )
    };
    assert_eq!(top(0, "files"), "files");
    assert_eq!(top(30, LEFT_TITLE), LEFT_TITLE);
    assert_eq!(top(77, RIGHT_TITLE), RIGHT_TITLE);
    // The gutter has no border and no title.
    assert!(!text(&screen, 0, 72, 77).contains('\u{250c}'));
}

#[test]
fn ac1_status_line_is_alone_on_the_last_row() {
    let screen = draw(&Setup::new(120, Placement::Docked));
    let last = row(&screen, 29);
    assert!(last.contains("file 1/2"), "{last:?}");
    assert!(last.contains(HINTS), "{last:?}");
    // Nothing of the comparison is on that row: no border characters.
    assert!(
        !last.contains('\u{2502}') && !last.contains('\u{2514}'),
        "{last:?}"
    );
    // And the status line is not drawn on any other row.
    for y in 0..29 {
        assert!(!row(&screen, y).contains("file 1/2"), "row {y}");
    }
}

/// A screen drawn into an area away from the origin, at column 2 and row 3: every region moves
/// with it, and nothing is drawn outside the area.
#[test]
fn ac1_the_screen_is_laid_out_in_its_area() {
    let mut setup = Setup::new(120, Placement::Docked);
    setup.origin = (2, 3);
    let layout = setup.layout();
    assert_eq!(layout.sidebar, Some(rect(2, 3, 30, 29)));
    assert_eq!(layout.left, rect(32, 3, 42, 29));
    assert_eq!(layout.gutter, rect(74, 3, 5, 29));
    assert_eq!(layout.right, rect(79, 3, 43, 29));
    assert_eq!(layout.status, rect(2, 32, 120, 1));
    let screen = draw(&setup);
    let sidebar = layout.sidebar.expect("docked sidebar");
    assert_region(&screen, sidebar, &alone_sidebar(sidebar), "sidebar");
    assert_region(
        &screen,
        layout.left,
        &alone_pane(Side::Left, layout.left),
        "left pane",
    );
    assert_region(
        &screen,
        gutter_rows(layout.gutter),
        &alone_gutter(gutter_rows(layout.gutter)),
        "gutter",
    );
    assert_region(
        &screen,
        layout.right,
        &alone_pane(Side::Right, layout.right),
        "right pane",
    );
    assert_region(
        &screen,
        layout.status,
        &alone_status(layout.status, None),
        "status line",
    );
    // The rows above the area and the columns left of it keep the fill.
    let untouched = Cell::new("x");
    for outside in [rect(0, 0, 122, 3), rect(0, 3, 2, 30)] {
        assert!(
            cells(&screen, outside)
                .iter()
                .all(|cell| *cell == untouched)
        );
    }
}

// ---- AC2

#[test]
fn ac2_sidebar_shown_from_120_columns() {
    assert_eq!(SidebarState::new(120, true).placement(), Placement::Docked);
    assert_eq!(SidebarState::new(121, true).placement(), Placement::Docked);
    assert_eq!(SidebarState::new(200, true).placement(), Placement::Docked);
}

#[test]
fn ac2_sidebar_hidden_below_120_columns() {
    assert_eq!(SidebarState::new(119, true).placement(), Placement::Hidden);
    assert_eq!(SidebarState::new(80, true).placement(), Placement::Hidden);
}

/// 119x30 at start: no sidebar title, the left pane starts at column 0.
#[test]
fn ac2_start_at_119_columns_draws_no_sidebar() {
    let placement = SidebarState::new(119, true).placement();
    let screen = draw(&Setup::new(119, placement));
    assert!(!row(&screen, 0).contains("files"), "{:?}", row(&screen, 0));
    assert!(row(&screen, 0).starts_with(&format!("\u{250c}{LEFT_TITLE}")));
}

// ---- AC3

/// 119 columns: gutter 3, panes 58 and 58. 125 columns at a fixed 5: panes 60 and 60; here with
/// the sidebar hidden at 130: gutter 5, 125 left, 62 and 63.
#[test]
fn ac3_hidden_sidebar_gives_the_panes_the_full_width() {
    let layout = auto(119, Placement::Hidden);
    assert_eq!(layout.sidebar, None);
    assert_eq!(layout.left, rect(0, 0, 58, 29));
    assert_eq!(layout.gutter, rect(58, 0, 3, 29));
    assert_eq!(layout.right, rect(61, 0, 58, 29));
    assert_eq!(layout.status, rect(0, 29, 119, 1));

    let layout = auto(130, Placement::Hidden);
    assert_eq!(layout.sidebar, None);
    assert_eq!(layout.left, rect(0, 0, 62, 29));
    assert_eq!(layout.gutter, rect(62, 0, 5, 29));
    assert_eq!(layout.right, rect(67, 0, 63, 29));
}

#[test]
fn ac3_hidden_sidebar_draws_the_panes_over_the_full_width() {
    let setup = Setup::new(130, Placement::Hidden);
    let layout = setup.layout();
    let screen = draw(&setup);
    assert_region(
        &screen,
        layout.left,
        &alone_pane(Side::Left, layout.left),
        "left pane",
    );
    assert_region(
        &screen,
        gutter_rows(layout.gutter),
        &alone_gutter(gutter_rows(layout.gutter)),
        "gutter",
    );
    assert_region(
        &screen,
        layout.right,
        &alone_pane(Side::Right, layout.right),
        "right pane",
    );
    assert!(!row(&screen, 0).contains("files"));
}

// ---- AC4

#[test]
fn ac4_toggle_on_a_narrow_terminal_floats_the_sidebar() {
    let mut state = SidebarState::new(100, true);
    assert_eq!(state.placement(), Placement::Hidden);
    state.toggle();
    assert_eq!(state.placement(), Placement::Floating);
}

#[test]
fn ac4_selecting_a_file_hides_the_floating_sidebar() {
    let mut state = SidebarState::new(100, true);
    state.toggle();
    state.file_selected();
    assert_eq!(state.placement(), Placement::Hidden);
    state.toggle();
    assert_eq!(state.placement(), Placement::Floating);
    state.toggle();
    assert_eq!(state.placement(), Placement::Hidden);
}

/// The docked sidebar of a wide terminal stays when a file is selected, and toggles between
/// docked and hidden.
#[test]
fn ac4_a_docked_sidebar_stays_when_a_file_is_selected() {
    let mut state = SidebarState::new(130, true);
    state.file_selected();
    assert_eq!(state.placement(), Placement::Docked);
    state.toggle();
    assert_eq!(state.placement(), Placement::Hidden);
    state.toggle();
    assert_eq!(state.placement(), Placement::Docked);
}

/// The floating sidebar leaves the panes where they are without it: 100 columns, gutter 3, panes
/// 48 and 49; 50 columns, gutter 3, panes 23 and 24.
#[test]
fn ac4_the_floating_sidebar_is_over_the_comparison() {
    for (width, (left, right)) in [(100, (48, 49)), (50, (23, 24))] {
        let floating = auto(width, Placement::Floating);
        let hidden = auto(width, Placement::Hidden);
        assert!(floating.sidebar.is_some(), "{width} columns");
        assert_eq!(
            (floating.left, floating.gutter, floating.right),
            (hidden.left, hidden.gutter, hidden.right),
            "{width} columns"
        );
        assert_eq!(floating.left, rect(0, 0, left, 29), "{width} columns");
        assert_eq!(floating.gutter, rect(left, 0, 3, 29), "{width} columns");
        assert_eq!(
            floating.right,
            rect(left + 3, 0, right, 29),
            "{width} columns"
        );
    }
}

// ---- AC5

#[test]
fn ac5_crossing_up_applies_the_start_rule_again() {
    let mut state = SidebarState::new(100, true);
    state.resize(130);
    assert_eq!(state.placement(), Placement::Docked);
    // The same on exactly the threshold.
    let mut state = SidebarState::new(100, true);
    state.resize(120);
    assert_eq!(state.placement(), Placement::Docked);
}

#[test]
fn ac5_crossing_down_hides_the_sidebar() {
    let mut state = SidebarState::new(130, true);
    state.resize(100);
    assert_eq!(state.placement(), Placement::Hidden);
    let mut state = SidebarState::new(120, true);
    state.resize(119);
    assert_eq!(state.placement(), Placement::Hidden);
}

/// Scenario: a manual toggle holds until the next crossing, which discards it.
#[test]
fn ac5_a_manual_toggle_holds_until_the_next_crossing() {
    let mut state = SidebarState::new(130, true);
    state.toggle();
    assert_eq!(state.placement(), Placement::Hidden);
    state.resize(125);
    assert_eq!(state.placement(), Placement::Hidden, "same side of 120");
    state.resize(100);
    assert_eq!(
        state.placement(),
        Placement::Hidden,
        "rule: hidden below 120"
    );
    state.toggle();
    assert_eq!(state.placement(), Placement::Floating);
    state.resize(90);
    assert_eq!(state.placement(), Placement::Floating, "same side of 120");
    state.resize(121);
    assert_eq!(
        state.placement(),
        Placement::Docked,
        "crossing: the rule again"
    );
}

/// A manual hide on a wide terminal is undone by a crossing there and back.
#[test]
fn ac5_a_crossing_discards_a_manual_hide() {
    let mut state = SidebarState::new(130, true);
    state.toggle();
    assert_eq!(state.placement(), Placement::Hidden);
    state.resize(100);
    state.resize(130);
    assert_eq!(state.placement(), Placement::Docked);
}

/// A floating sidebar is hidden by a crossing in either direction.
#[test]
fn ac5_a_crossing_hides_a_floating_sidebar() {
    let mut state = SidebarState::new(100, true);
    state.toggle();
    state.resize(130);
    state.resize(100);
    assert_eq!(state.placement(), Placement::Hidden);
}

// ---- AC6

#[test]
fn ac6_auto_gutter_is_5_from_120_columns_and_3_below() {
    assert_eq!(auto(120, Placement::Docked).gutter.width, 5);
    assert_eq!(auto(119, Placement::Hidden).gutter.width, 3);
    assert_eq!(auto(200, Placement::Hidden).gutter.width, 5);
    assert_eq!(auto(100, Placement::Floating).gutter.width, 3);
    assert_eq!(auto(60, Placement::Hidden).gutter.width, 3);
}

#[test]
fn ac6_fixed_gutter_is_the_set_number() {
    for columns in [3, 4, 7, 9] {
        let setting = GutterWidth::Columns(columns);
        for width in [100, 119, 120, 160] {
            let placement = if width >= 120 {
                Placement::Docked
            } else {
                Placement::Hidden
            };
            let layout = compute(width, placement, setting);
            assert_eq!(layout.gutter.width, u16::from(columns), "{width} columns");
        }
    }
}

/// The width follows the terminal: the same setting evaluated after a resize.
#[test]
fn ac6_gutter_width_is_evaluated_again_after_a_resize() {
    let mut state = SidebarState::new(130, true);
    assert_eq!(auto(130, state.placement()).gutter.width, 5);
    state.resize(100);
    assert_eq!(auto(100, state.placement()).gutter.width, 3);
    state.resize(130);
    assert_eq!(auto(130, state.placement()).gutter.width, 5);
}

#[test]
fn ac6_drawn_gutter_has_the_width_of_the_setting() {
    for (width, placement, expected) in [(120, Placement::Docked, 5), (119, Placement::Hidden, 3)] {
        let setup = Setup::new(width, placement);
        let layout = setup.layout();
        assert_eq!(layout.gutter.width, expected);
        let screen = draw(&setup);
        assert_region(
            &screen,
            gutter_rows(layout.gutter),
            &alone_gutter(gutter_rows(layout.gutter)),
            "gutter",
        );
    }
    let mut setup = Setup::new(120, Placement::Docked);
    setup.gutter = GutterWidth::Columns(8);
    let layout = setup.layout();
    assert_eq!(layout.gutter.width, 8);
    assert_region(
        &draw(&setup),
        gutter_rows(layout.gutter),
        &alone_gutter(gutter_rows(layout.gutter)),
        "gutter",
    );
}

// ---- AC7

/// The first line of each file is `one`: its number `1` is the first cell inside the border,
/// and the marker column follows before the text.
#[test]
fn ac7_line_numbers_are_inside_the_pane_borders() {
    let setup = Setup::new(120, Placement::Docked);
    let layout = setup.layout();
    let screen = draw(&setup);
    for pane in [layout.left, layout.right] {
        assert_eq!(screen[(pane.x, 1)].symbol(), "\u{2502}", "left border");
        assert_eq!(screen[(pane.x + 1, 1)].symbol(), "1", "number of line 1");
        assert_eq!(screen[(pane.x + 2, 1)].symbol(), " ", "marker column");
        assert_eq!(text(&screen, 1, pane.x + 3, pane.x + 6), "one");
        assert_eq!(screen[(pane.x + 1, 3)].symbol(), "3");
    }
}

/// Whether `symbol` is one the default `smooth` style draws with colour on (S066 AC5; D069): a
/// space, a half block on the side, a sextant or a smooth diagonal wedge.
fn is_smooth_symbol(symbol: &str) -> bool {
    let mut chars = symbol.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => matches!(c, ' ' | '\u{258C}' | '\u{2590}' | '\u{1FB00}'..='\u{1FB67}'),
        _ => false,
    }
}

#[test]
fn ac7_the_gutter_holds_only_bands() {
    let setup = Setup::new(120, Placement::Docked);
    let layout = setup.layout();
    let screen = draw(&setup);
    let mut filled = 0;
    for cell in cells(&screen, layout.gutter) {
        assert!(is_smooth_symbol(cell.symbol()), "{:?}", cell.symbol());
        filled += usize::from(cell.bg != Color::Reset);
    }
    assert!(filled > 0, "the fixture has changes, so bands are drawn");
}

/// The gutter's rows beside the panes' text: its column without the rows of the panes' top and
/// bottom borders.
fn gutter_rows(column: Rect) -> Rect {
    rect(
        column.x,
        column.y + 1,
        column.width,
        column.height.saturating_sub(2),
    )
}

/// The first change is line 2 on both sides (`two` / `TWO`), drawn on screen row 2 below the top
/// border on row 0 and line 1 on row 1: its band fills gutter row 2 and nothing above it, so the
/// bands line up with the lines they join.
#[test]
fn ac7_gutter_bands_line_up_with_the_pane_text_rows() {
    let setup = Setup::new(120, Placement::Docked);
    let layout = setup.layout();
    let screen = draw(&setup);
    assert_eq!(
        text(&screen, 2, layout.left.x + 3, layout.left.x + 6),
        "two"
    );
    let gutter = layout.gutter;
    let blank = " ".repeat(usize::from(gutter.width));
    for y in [0, 1] {
        assert_eq!(
            text(&screen, y, gutter.x, gutter.right()),
            blank,
            "gutter row {y} has no band"
        );
    }
    let band = styles()
        .band(Change::Changed)
        .expect("the changed colour with colour on");
    for x in gutter.x..gutter.right() {
        assert_eq!(screen[(x, 2)].symbol(), " ", "({x}, 2) is a whole cell");
        assert_eq!(
            screen[(x, 2)].bg,
            band,
            "the band of line 2 fills gutter row 2 at column {x}"
        );
    }
}

/// The gutter's rows beside the panes' top and bottom borders stay blank.
#[test]
fn ac7_gutter_border_rows_are_blank() {
    let setup = Setup::new(120, Placement::Docked);
    let layout = setup.layout();
    let screen = draw(&setup);
    let gutter = layout.gutter;
    let blank = " ".repeat(usize::from(gutter.width));
    for y in [gutter.y, gutter.bottom() - 1] {
        assert_eq!(
            text(&screen, y, gutter.x, gutter.right()),
            blank,
            "gutter row {y}"
        );
    }
}

// ---- AC8

fn bars() -> Vec<Bar> {
    vec![
        Bar::Find {
            keymap: KeymapName::Vim,
            text: "abc".to_string(),
            cursor: 3,
        },
        Bar::Command {
            text: "w".to_string(),
            cursor: 1,
        },
        Bar::GoToLine {
            digits: "42".to_string(),
        },
        Bar::QuitPrompt { unsaved: 2 },
    ]
}

#[test]
fn ac8_an_open_bar_takes_the_whole_status_row() {
    for bar in bars() {
        let setup = Setup::new(120, Placement::Docked).bar(bar.clone());
        let layout = setup.layout();
        let screen = draw(&setup);
        let last = row(&screen, 29);
        // Not the normal status line: the bar replaces it.
        assert!(!last.contains("file 1/2"), "{last:?} for {bar:?}");
        assert!(!last.contains(HINTS), "{last:?} for {bar:?}");
        assert_region(
            &screen,
            layout.status,
            &alone_status(layout.status, Some(&bar)),
            "status line",
        );
    }
}

/// The bar replaces the status line only: the rows of the comparison are what they are without
/// it.
#[test]
fn ac8_an_open_bar_leaves_the_comparison_alone() {
    let bar = bars().remove(0);
    let with = draw(&Setup::new(120, Placement::Docked).bar(bar));
    let without = draw(&Setup::new(120, Placement::Docked));
    let body = rect(0, 0, 120, 29);
    assert_eq!(cells(&with, body), cells(&without, body));
}

#[test]
fn ac8_a_bar_is_shown_across_the_whole_row_on_a_narrow_terminal_too() {
    let bar = bars().remove(0);
    let setup = Setup::new(100, Placement::Floating).bar(bar.clone());
    let layout = setup.layout();
    assert_eq!(layout.status, rect(0, 29, 100, 1));
    let screen = draw(&setup);
    assert_region(
        &screen,
        layout.status,
        &alone_status(layout.status, Some(&bar)),
        "status line",
    );
}

// ---- AC9

#[test]
fn ac9_no_sidebar_reserves_no_space() {
    let state = SidebarState::new(130, false);
    assert_eq!(state.placement(), Placement::Hidden);
    let setup = Setup::new(130, state.placement()).without_sidebar();
    let layout = setup.layout();
    assert_eq!(layout.sidebar, None);
    assert_eq!(layout.left.x, 0);
    let screen = draw(&setup);
    assert_region(
        &screen,
        layout.left,
        &alone_pane(Side::Left, layout.left),
        "left pane",
    );
    assert!(!row(&screen, 0).contains("files"));
}

#[test]
fn ac9_toggling_without_a_sidebar_shows_nothing() {
    let mut state = SidebarState::new(130, false);
    state.toggle();
    assert_eq!(state.placement(), Placement::Hidden);
    state.resize(100);
    state.toggle();
    assert_eq!(state.placement(), Placement::Hidden);
    state.resize(140);
    assert_eq!(state.placement(), Placement::Hidden);
}

/// A screen given no sidebar draws none, even if its placement says docked or floating.
#[test]
fn ac9_a_screen_without_a_sidebar_ignores_its_placement() {
    for placement in [Placement::Docked, Placement::Floating] {
        let setup = Setup::new(130, placement).without_sidebar();
        let screen = draw(&setup);
        let hidden = Setup::new(130, Placement::Hidden).layout();
        assert_region(
            &screen,
            hidden.left,
            &alone_pane(Side::Left, hidden.left),
            "left pane",
        );
        assert_region(
            &screen,
            hidden.right,
            &alone_pane(Side::Right, hidden.right),
            "right pane",
        );
    }
}

// ---- AC10

/// A quarter of the width, from 20 to 32 columns: 120 gives 30, 124 gives 31, 140 and 160 give
/// 35 and 40 limited to 32, 80 gives 20, and 60 gives 15 raised to 20.
#[test]
fn ac10_docked_sidebar_is_a_quarter_of_the_width_within_20_and_32() {
    for (width, expected) in [
        (120, 30),
        (124, 31),
        (128, 32),
        (140, 32),
        (160, 32),
        (80, 20),
        (60, 20),
    ] {
        let layout = auto(width, Placement::Docked);
        assert_eq!(
            layout.sidebar,
            Some(rect(0, 0, expected, 29)),
            "{width} columns"
        );
        assert_eq!(layout.left.x, expected, "the comparison starts after it");
    }
}

// ---- AC11

/// 120 docked: 90 left of the sidebar, gutter 5, 85 in two panes: 42 and 43. 124 docked: 93,
/// gutter 5, 88: 44 and 44. A fixed gutter of 4 on 100 hidden columns: 96, 48 and 48; on 101:
/// 97, 48 and 49.
#[test]
fn ac11_panes_are_equal_halves_with_the_odd_column_on_the_right() {
    let cases = [
        (120, Placement::Docked, GutterWidth::Auto, (42, 43)),
        (124, Placement::Docked, GutterWidth::Auto, (44, 44)),
        (119, Placement::Hidden, GutterWidth::Auto, (58, 58)),
        (120, Placement::Hidden, GutterWidth::Auto, (57, 58)),
        (100, Placement::Hidden, GutterWidth::Columns(4), (48, 48)),
        (101, Placement::Hidden, GutterWidth::Columns(4), (48, 49)),
    ];
    for (width, placement, gutter, (left, right)) in cases {
        let layout = compute(width, placement, gutter);
        assert_eq!(layout.left.width, left, "left at {width} {placement:?}");
        assert_eq!(layout.right.width, right, "right at {width} {placement:?}");
    }
}

#[test]
fn ac11_regions_are_contiguous_and_fill_the_width() {
    for (width, placement) in [
        (120, Placement::Docked),
        (131, Placement::Docked),
        (119, Placement::Hidden),
        (100, Placement::Floating),
    ] {
        let layout = auto(width, placement);
        let start = match (placement, layout.sidebar) {
            (Placement::Docked, Some(sidebar)) => sidebar.right(),
            _ => 0,
        };
        assert_eq!(layout.left.x, start, "{width}");
        assert_eq!(layout.left.right(), layout.gutter.x, "{width}");
        assert_eq!(layout.gutter.right(), layout.right.x, "{width}");
        assert_eq!(layout.right.right(), width, "{width}");
        for region in [layout.left, layout.gutter, layout.right] {
            assert_eq!((region.y, region.height), (0, 29), "{width}");
        }
    }
}

// ---- AC12

/// 60% of the width, 20 to 40 columns: 100 gives 60 limited to 40, 50 gives 30, 35 gives 21,
/// 200 gives 120 limited to 40; the full height of the comparison area (30 rows less the
/// status line).
#[test]
fn ac12_floating_sidebar_is_60_percent_within_20_and_40() {
    for (width, expected) in [(100, 40), (119, 40), (50, 30), (35, 21), (200, 40)] {
        let layout = auto(width, Placement::Floating);
        assert_eq!(
            layout.sidebar,
            Some(rect(0, 0, expected, 29)),
            "{width} columns"
        );
    }
}

// ---- AC13

/// 60% of 36 is 21.6: the floating sidebar is 21 columns, not 22. It floats over the comparison,
/// which keeps the whole 36 columns; 15 of them show beside the sidebar (the fraction of a column
/// goes to the comparison).
#[test]
fn ac13_floating_sidebar_width_rounds_down_at_36_columns() {
    let layout = auto(36, Placement::Floating);
    assert_eq!(layout.sidebar, Some(rect(0, 0, 21, 29)));
    assert_eq!(layout.left.x, 0, "the comparison spans the terminal");
    assert_eq!(
        layout.right.right(),
        36,
        "the comparison spans the terminal"
    );
    assert_eq!(36 - layout.sidebar.expect("sidebar").width, 15);
}

/// A quarter of 121 is 30.25: the docked sidebar is 30 columns, and the comparison gets the
/// remaining 91 (gutter included).
#[test]
fn ac13_docked_sidebar_width_rounds_down_at_121_columns() {
    let layout = auto(121, Placement::Docked);
    assert_eq!(layout.sidebar, Some(rect(0, 0, 30, 29)));
    assert_eq!(layout.left.x, 30, "the comparison starts after the sidebar");
    assert_eq!(layout.right.right(), 121);
    let comparison = layout.left.width + layout.gutter.width + layout.right.width;
    assert_eq!(comparison, 91, "the comparison gets the remaining columns");
}

#[test]
fn ac13_docked_sidebar_width_rounds_down_at_123_columns() {
    // 123 / 4 = 30.75: rounding to nearest would give 31.
    let layout = auto(123, Placement::Docked);
    assert_eq!(layout.sidebar, Some(rect(0, 0, 30, 29)));
    let comparison = layout.left.width + layout.gutter.width + layout.right.width;
    assert_eq!(comparison, 93, "the comparison gets the remaining columns");
}

#[test]
fn ac12_the_floating_sidebar_is_drawn_over_a_cleared_area() {
    let setup = Setup::new(100, Placement::Floating);
    let layout = setup.layout();
    let sidebar = layout.sidebar.expect("floating sidebar");
    assert_eq!(sidebar, rect(0, 0, 40, 29));
    let screen = draw(&setup);
    // Equal to the sidebar drawn alone on a blank buffer: nothing of the pane shows through.
    assert_region(&screen, sidebar, &alone_sidebar(sidebar), "sidebar");
    assert_eq!(screen[(0, 0)].symbol(), "\u{250c}");
    assert_eq!(screen[(39, 0)].symbol(), "\u{2510}");
    assert_eq!(screen[(0, 28)].symbol(), "\u{2514}");
    assert_eq!(screen[(39, 28)].symbol(), "\u{2518}");
}

/// The panes stay visible beside it: the left pane from column 40 on, the gutter and the right
/// pane are what they are drawn alone.
#[test]
fn ac12_the_panes_stay_visible_beside_the_floating_sidebar() {
    let setup = Setup::new(100, Placement::Floating);
    let layout = setup.layout();
    let screen = draw(&setup);
    let visible = rect(40, 0, layout.left.right() - 40, 29);
    let left = alone_pane(Side::Left, layout.left);
    let expected: Vec<Cell> = cells(&left, rect(40, 0, visible.width, 29));
    assert_eq!(cells(&screen, visible), expected, "left pane beside it");
    assert_region(
        &screen,
        gutter_rows(layout.gutter),
        &alone_gutter(gutter_rows(layout.gutter)),
        "gutter",
    );
    assert_region(
        &screen,
        layout.right,
        &alone_pane(Side::Right, layout.right),
        "right pane",
    );
    assert_region(
        &screen,
        layout.status,
        &alone_status(layout.status, None),
        "status line",
    );
}
