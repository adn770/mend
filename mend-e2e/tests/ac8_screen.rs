//! S071 AC8: the screen as a grid (D072).

mod common;

use common::start;
use mend_e2e::{Attrs, Color, CursorShape, Mend, Options, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac8_the_grid_has_the_size_of_the_terminal() {
    let mend = start!(Term::iterm2());
    let screen = mend.screen();
    assert_eq!(screen.size(), (120, 40));
    assert_eq!(screen.cells().len(), 120 * 40);
    assert!(screen.cell(119, 39).is_some());
    assert!(screen.cell(120, 0).is_none());
    assert!(screen.cell(0, 40).is_none());
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_cells_hold_their_characters() {
    let mend = start!(Term::iterm2());
    let screen = mend.screen();
    assert_eq!(screen.cell(0, 0).unwrap().ch, '┌');
    assert_eq!(screen.cell(1, 0).unwrap().ch, 'f');
    assert_eq!(screen.cell(1, 1).unwrap().ch, 'M');
    assert_eq!(screen.cell(3, 1).unwrap().ch, 'n');
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_row_text_and_text_read_the_rows() {
    let mend = start!(Term::iterm2());
    let screen = mend.screen();
    assert!(screen.row_text(0).starts_with("┌files"));
    assert!(screen.row_text(1).starts_with("│M notes.txt"));
    assert!(
        screen.row_text(0).contains("HEAD:notes.txt"),
        "{}",
        screen.row_text(0)
    );
    let rows: Vec<String> = (0..40).map(|r| screen.row_text(r)).collect();
    assert_eq!(screen.text(), rows.join("\n"));
    assert!(
        !screen.row_text(1).ends_with(' '),
        "trailing spaces are removed"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_a_wide_character_has_a_continuation_cell() {
    let Some(mend) = Mend::start("wide-chars", Term::iterm2()) else {
        return;
    };
    let screen = mend.screen();
    // Row 1 of the left pane reads `1~中文文本`; the gutter takes columns 31 and 32.
    let first = screen.cell(33, 1).unwrap();
    let second = screen.cell(34, 1).unwrap();
    let third = screen.cell(35, 1).unwrap();
    assert_eq!(first.ch, '中');
    assert!(!first.wide_continuation);
    assert!(second.wide_continuation);
    assert_eq!(third.ch, '文');
    assert!(!third.wide_continuation);
    assert!(
        screen.row_text(1).contains("中文文本"),
        "{}",
        screen.row_text(1)
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_cells_hold_truecolor_colours_on_a_truecolor_profile() {
    let mend = start!(Term::iterm2());
    let screen = mend.screen();
    let cells = screen.cells();
    assert!(
        cells.iter().any(|c| matches!(c.bg, Color::Rgb(..))),
        "a background colour"
    );
    assert!(
        cells.iter().any(|c| matches!(c.fg, Color::Rgb(..))),
        "a foreground colour"
    );
    assert!(
        cells.iter().any(|c| c.bg == Color::Default),
        "the default background"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_a_profile_without_colour_shows_no_colour_and_keeps_attributes() {
    let mend = start!(Term::mono());
    let screen = mend.screen();
    let cells = screen.cells();
    assert!(
        cells
            .iter()
            .all(|c| c.fg == Color::Default && c.bg == Color::Default)
    );
    assert!(
        cells
            .iter()
            .any(|c| c.attrs.bold || c.attrs.reverse || c.attrs.underline),
        "attributes carry the meaning that colours do not"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_the_cursor_is_inside_the_grid() {
    let mend = start!(Term::iterm2());
    let cursor = mend.screen().cursor();
    assert!(cursor.col < 120 && cursor.row < 40, "{cursor:?}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_the_modes_of_a_running_mend() {
    let mend = start!(Term::iterm2());
    let modes = mend.screen().modes();
    assert!(modes.alt_screen);
    assert_eq!(modes.kitty_flags, 1);
    assert!(modes.mouse_reporting);
    assert!(modes.bracketed_paste);
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_the_modes_without_kitty_keys() {
    let mend = start!(Term::apple_terminal());
    let modes = mend.screen().modes();
    assert!(modes.alt_screen);
    assert_eq!(modes.kitty_flags, 0);
    assert!(modes.mouse_reporting);
    assert!(modes.bracketed_paste);
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_the_cursor_is_a_visible_block_in_the_editor() {
    let mend = start!(Term::iterm2());
    let cursor = mend.screen().cursor();
    assert_eq!(cursor.shape, CursorShape::Block, "{cursor:?}");
    assert!(cursor.visible, "{cursor:?}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_the_cursor_is_hidden_while_the_find_prompt_is_open() {
    let mut mend = start!(Term::iterm2());
    mend.press("ctrl+f");
    mend.wait_for_text("find:");
    assert!(!mend.screen().cursor().visible);
    mend.press("esc");
    mend.wait_for_gone("find:");
    assert!(mend.screen().cursor().visible);
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_the_cursor_is_a_bar_in_the_vim_insert_mode() {
    let options = Options::new().arg("--keymap").arg("vim");
    let Some(mut mend) = Mend::start_with("modified", Term::iterm2(), options) else {
        return;
    };
    assert_eq!(mend.screen().cursor().shape, CursorShape::Block);
    mend.press("i");
    mend.wait_for(|screen| screen.row_text(39).contains("INSERT"));
    let cursor = mend.screen().cursor();
    assert_eq!(cursor.shape, CursorShape::Bar, "{cursor:?}");
    assert!(cursor.visible);
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_a_cell_holds_its_own_attributes() {
    let mend = start!(Term::mono());
    let screen = mend.screen();
    // The selected file of the sidebar is bold.
    let selected = screen.cell(1, 1).unwrap();
    assert_eq!(selected.ch, 'M');
    assert_eq!(
        selected.attrs,
        Attrs {
            bold: true,
            ..Attrs::default()
        }
    );
    // The next file is plain.
    let plain = screen.cell(1, 2).unwrap();
    assert_eq!(plain.ch, 'M');
    assert_eq!(plain.attrs, Attrs::default());
    // The changed words of `line 5, changed` are reversed on the changed line.
    let changed = screen.cell(87, 5).unwrap();
    assert_eq!(changed.ch, ',');
    assert_eq!(
        changed.attrs,
        Attrs {
            bold: true,
            reverse: true,
            ..Attrs::default()
        }
    );
}
