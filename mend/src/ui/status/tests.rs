//! S041 tests: the status line, find bar, command line and prompts (D014, D017, D018, D050, D055,
//! D059, D061, D063).
//!
//! Rows are drawn with `TestBackend`-sized buffers at several widths. Column counts in the
//! comments were recounted by hand and by script: ` NORMAL  file 1/3 · change 2/5` is 30 columns,
//! `:q quit · ? keys` 16 and `ctrl+q quit · ctrl+p keys` 25.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::widgets::Widget;

use mend_core::config::KeymapName as Keymap;
use mend_core::keymap::VimMode as Mode;

use super::{Bar, CommitCount, Counted, Message, Position, StatusLine, StatusState};

const VIM_HINTS: &str = ":q quit · ? keys";
const MELD_HINTS: &str = "ctrl+q quit · ctrl+p keys";

fn position(file: usize, current: Option<usize>, total: usize) -> Position {
    Position {
        commit: None,
        file,
        files: 3,
        counted: Counted::Changes,
        current,
        total,
    }
}

fn row(buf: &Buffer) -> String {
    (0..buf.area.width).map(|x| buf[(x, 0)].symbol()).collect()
}

fn draw(line: StatusLine<'_>, width: u16) -> Buffer {
    let area = Rect::new(0, 0, width, 1);
    let mut buf = Buffer::empty(area);
    line.render(area, &mut buf);
    buf
}

fn vim_line<'a>(
    pos: Position,
    message: Option<&'a Message>,
    context: &'a str,
    bar: Option<&'a Bar>,
) -> StatusLine<'a> {
    StatusLine {
        mode: Some(Mode::Normal),
        position: pos,
        message,
        context_hints: context,
        quit_and_keys: VIM_HINTS,
        bar,
    }
}

fn meld_line<'a>(pos: Position, message: Option<&'a Message>) -> StatusLine<'a> {
    StatusLine {
        mode: None,
        position: pos,
        message,
        context_hints: "",
        quit_and_keys: MELD_HINTS,
        bar: None,
    }
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn info(text: &str) -> Message {
    Message::Info(text.to_string())
}

fn error(text: &str) -> Message {
    Message::Error(text.to_string())
}

fn bar_row(bar: &Bar, width: u16) -> String {
    row(&draw(
        vim_line(position(1, Some(1), 1), None, "", Some(bar)),
        width,
    ))
}

// AC1

#[test]
fn ac1_vim_line_starts_with_mode_and_position() {
    let buf = draw(vim_line(position(1, Some(2), 5), None, "", None), 80);
    assert!(
        row(&buf).starts_with(" NORMAL  file 1/3 · change 2/5"),
        "{:?}",
        row(&buf)
    );
}

#[test]
fn ac1_modes_insert_and_visual() {
    for (mode, word) in [(Mode::Insert, "INSERT"), (Mode::Visual, "VISUAL")] {
        let mut line = vim_line(position(1, Some(2), 5), None, "", None);
        line.mode = Some(mode);
        let text = row(&draw(line, 80));
        assert!(
            text.starts_with(&format!(" {word}  file 1/3 · change 2/5")),
            "{text:?}"
        );
    }
}

#[test]
fn ac1_meld_line_starts_with_the_position() {
    let text = row(&draw(meld_line(position(1, Some(2), 5), None), 80));
    assert!(text.starts_with(" file 1/3 · change 2/5"), "{text:?}");
    for word in ["NORMAL", "INSERT", "VISUAL"] {
        assert!(!text.contains(word), "{text:?}");
    }
}

#[test]
fn ac1_message_comes_after_the_position_on_the_right() {
    let message = info("saved src/a.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        80,
    ));
    let at_position = text.find("change 2/5").expect("position");
    let at_message = text.find("saved src/a.rs").expect("message");
    let at_hints = text.find(VIM_HINTS).expect("hints");
    assert!(
        at_position < at_message && at_message < at_hints,
        "{text:?}"
    );
}

// AC2

#[test]
fn ac2_position_reads_file_and_change() {
    let text = row(&draw(meld_line(position(3, Some(2), 5), None), 80));
    assert!(text.contains("file 3/3 · change 2/5"), "{text:?}");
}

#[test]
fn ac2_unmerged_file_counts_conflicts() {
    let mut pos = position(3, Some(2), 3);
    pos.files = 12;
    pos.counted = Counted::Conflicts;
    let text = row(&draw(meld_line(pos, None), 80));
    assert!(text.contains("file 3/12 · conflict 2/3"), "{text:?}");
}

#[test]
fn ac2_before_the_first_change_the_number_is_a_dash() {
    let text = row(&draw(meld_line(position(1, None, 5), None), 80));
    assert!(text.contains("file 1/3 · change –/5"), "{text:?}");
}

#[test]
fn ac2_before_the_first_conflict_the_number_is_a_dash() {
    let mut pos = position(1, None, 3);
    pos.counted = Counted::Conflicts;
    let text = row(&draw(meld_line(pos, None), 80));
    assert!(text.contains("file 1/3 · conflict –/3"), "{text:?}");
}

// AC3

#[test]
fn ac3_vim_row_ends_with_quit_and_keys() {
    let text = row(&draw(vim_line(position(1, Some(2), 5), None, "", None), 80));
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
}

#[test]
fn ac3_meld_row_ends_with_quit_and_keys() {
    let text = row(&draw(meld_line(position(1, Some(2), 5), None), 80));
    assert!(text.ends_with(MELD_HINTS), "{text:?}");
}

#[test]
fn ac3_hints_are_the_given_strings_not_the_default_keys() {
    let mut line = meld_line(position(1, Some(2), 5), None);
    line.quit_and_keys = "f10 quit · f1 keys";
    let text = row(&draw(line, 80));
    assert!(text.ends_with("f10 quit · f1 keys"), "{text:?}");
    assert!(!text.contains("ctrl+q"), "{text:?}");
}

#[test]
fn ac3_hints_stay_with_an_information_message() {
    let message = info("saved src/a.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        80,
    ));
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
}

// AC4

#[test]
fn ac4_context_hints_come_before_quit_and_keys() {
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), None, "r restore", None),
        80,
    ));
    let at_context = text.find("r restore").expect("context hints");
    let at_hints = text.find(VIM_HINTS).expect("quit and keys");
    assert!(at_context < at_hints, "{text:?}");
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
}

#[test]
fn ac4_context_hints_need_room() {
    // 50 columns: 30 on the left and 16 on the right leave 4, too few for `r restore`.
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), None, "r restore", None),
        50,
    ));
    assert!(!text.contains("r restore"), "{text:?}");
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
}

// AC5

#[test]
fn ac5_information_message_replaces_context_hints() {
    let message = info("saved src/a.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "r restore", None),
        80,
    ));
    assert!(text.contains("saved src/a.rs"), "{text:?}");
    assert!(!text.contains("r restore"), "{text:?}");
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
}

#[test]
fn ac5_information_message_is_removed_by_the_next_key() {
    let mut state = StatusState::new();
    state.show(info("saved src/a.rs"));
    assert_eq!(state.message(), Some(&info("saved src/a.rs")));
    state.key_pressed(key(KeyCode::Char('j')));
    assert_eq!(state.message(), None);
}

#[test]
fn ac5_information_message_is_removed_by_any_key_including_esc() {
    for code in [KeyCode::Esc, KeyCode::Enter, KeyCode::Down] {
        let mut state = StatusState::new();
        state.show(info("saved src/a.rs"));
        state.key_pressed(key(code));
        assert_eq!(state.message(), None, "{code:?}");
    }
}

#[test]
fn ac5_error_stays_through_other_keys() {
    let mut state = StatusState::new();
    state.show(error("disk full"));
    for code in [
        KeyCode::Char('j'),
        KeyCode::Enter,
        KeyCode::Down,
        KeyCode::Char('q'),
    ] {
        state.key_pressed(key(code));
        assert_eq!(state.message(), Some(&error("disk full")), "{code:?}");
    }
}

#[test]
fn ac5_error_is_removed_by_esc() {
    let mut state = StatusState::new();
    state.show(error("disk full"));
    state.key_pressed(key(KeyCode::Char('j')));
    state.key_pressed(key(KeyCode::Esc));
    assert_eq!(state.message(), None);
}

#[test]
fn ac5_a_new_message_replaces_the_old_one() {
    let mut state = StatusState::new();
    state.show(error("disk full"));
    state.show(info("saved src/a.rs"));
    assert_eq!(state.message(), Some(&info("saved src/a.rs")));
}

#[test]
fn ac5_a_new_state_has_no_message() {
    assert_eq!(StatusState::new().message(), None);
}

#[test]
fn ac5_error_is_drawn_with_the_hints_while_there_is_room() {
    let message = error("cannot save");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        80,
    ));
    assert!(text.contains("cannot save"), "{text:?}");
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
}

// AC6

#[test]
fn ac6_context_hints_are_dropped_before_the_quit_hints() {
    // 46 columns hold the left part and the quit hints with nothing between them.
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), None, "r restore", None),
        47,
    ));
    assert!(!text.contains("r restore"), "{text:?}");
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
}

#[test]
fn ac6_the_message_is_shortened_from_the_left_before_the_hints_go() {
    // 60 columns: 30 on the left, 16 of hints, 14 at most for the message and its gaps.
    let message = error("error: something went wrong in src/a.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "r restore", None),
        60,
    ));
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
    assert!(!text.contains("r restore"), "{text:?}");
    assert!(!text.contains("error: something"), "{text:?}");
    let fragment = text[..text.len() - VIM_HINTS.len()]
        .split("change 2/5")
        .nth(1)
        .expect("position")
        .trim();
    assert!(fragment.starts_with('…'), "{text:?}");
    assert!(fragment.ends_with("a.rs"), "{text:?}");
    assert!(fragment.chars().count() >= 5, "{text:?}");
}

#[test]
fn ac6_the_row_never_overflows_and_the_hints_stay_at_the_right_end() {
    let message = error("a very long message that cannot possibly fit in this narrow terminal");
    for width in [48, 52, 60, 80] {
        let buf = draw(
            vim_line(position(1, Some(2), 5), Some(&message), "", None),
            width,
        );
        let text = row(&buf);
        assert_eq!(text.chars().count(), usize::from(width));
        assert!(text.ends_with(VIM_HINTS), "{width}: {text:?}");
        assert!(text.contains("file 1/3 · change 2/5"), "{width}: {text:?}");
    }
}

// AC7

#[test]
fn ac7_a_bar_takes_the_whole_line() {
    let bar = Bar::Find {
        keymap: Keymap::Vim,
        text: "foo".to_string(),
        cursor: 3,
    };
    let text = bar_row(&bar, 80);
    assert!(text.trim_start().starts_with("/foo"), "{text:?}");
    assert!(!text.contains("file 1/3"), "{text:?}");
    assert!(!text.contains("NORMAL"), "{text:?}");
    assert!(!text.contains(VIM_HINTS), "{text:?}");
}

#[test]
fn ac7_the_bar_shows_the_cursor_after_the_typed_text() {
    let bar = Bar::Command {
        text: "wq".to_string(),
        cursor: 2,
    };
    let buf = draw(vim_line(position(1, Some(1), 1), None, "", Some(&bar)), 40);
    let start = row(&buf).find(':').expect("prefix") as u16;
    assert!(buf[(start + 3, 0)].modifier.contains(Modifier::REVERSED));
    assert!(!buf[(start + 1, 0)].modifier.contains(Modifier::REVERSED));
    assert!(!buf[(start + 2, 0)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn ac7_the_cursor_can_sit_inside_the_text() {
    let bar = Bar::Command {
        text: "wq".to_string(),
        cursor: 1,
    };
    let buf = draw(vim_line(position(1, Some(1), 1), None, "", Some(&bar)), 40);
    let start = row(&buf).find(':').expect("prefix") as u16;
    assert!(buf[(start + 2, 0)].modifier.contains(Modifier::REVERSED));
    assert!(!buf[(start + 3, 0)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn ac7_the_line_returns_to_its_layout_when_the_bar_closes() {
    let bar = Bar::Command {
        text: "w".to_string(),
        cursor: 1,
    };
    let open = row(&draw(
        vim_line(position(1, Some(2), 5), None, "", Some(&bar)),
        80,
    ));
    assert!(!open.contains("file 1/3"), "{open:?}");
    let closed = row(&draw(vim_line(position(1, Some(2), 5), None, "", None), 80));
    assert!(
        closed.starts_with(" NORMAL  file 1/3 · change 2/5"),
        "{closed:?}"
    );
    assert!(closed.ends_with(VIM_HINTS), "{closed:?}");
}

#[test]
fn ac7_a_prompt_takes_the_whole_line_too() {
    let text = bar_row(&Bar::QuitPrompt { unsaved: 2 }, 80);
    assert!(!text.contains("file 1/3"), "{text:?}");
    assert!(!text.contains(VIM_HINTS), "{text:?}");
}

// AC8, AC12

#[test]
fn ac8_quit_prompt_shows_its_choices() {
    let text = bar_row(&Bar::QuitPrompt { unsaved: 3 }, 80);
    for choice in ["s save all", "d discard", "c cancel"] {
        assert!(text.contains(choice), "{text:?}");
    }
}

#[test]
fn ac8_disk_prompts_show_their_choices() {
    for bar in [
        Bar::DiskChanged {
            path: "src/a.rs".to_string(),
        },
        Bar::DiskDeleted {
            path: "src/a.rs".to_string(),
        },
    ] {
        let text = bar_row(&bar, 100);
        for choice in ["o overwrite", "r reload", "c cancel"] {
            assert!(text.contains(choice), "{text:?}");
        }
    }
}

#[test]
fn ac12_quit_prompt_text_plural() {
    let text = bar_row(&Bar::QuitPrompt { unsaved: 3 }, 80);
    assert_eq!(
        text.trim(),
        "3 unsaved files: s save all · d discard · c cancel"
    );
}

#[test]
fn ac12_quit_prompt_text_singular() {
    let text = bar_row(&Bar::QuitPrompt { unsaved: 1 }, 80);
    assert_eq!(
        text.trim(),
        "1 unsaved file: s save all · d discard · c cancel"
    );
}

// AC9

#[test]
fn ac9_go_to_line_shows_the_digits_typed() {
    let bar = Bar::GoToLine {
        digits: "142".to_string(),
    };
    let text = bar_row(&bar, 80);
    assert!(text.contains("142"), "{text:?}");
}

#[test]
fn ac9_command_line_shows_the_text_after_the_colon() {
    let bar = Bar::Command {
        text: "wqa".to_string(),
        cursor: 3,
    };
    let text = bar_row(&bar, 80);
    assert!(text.trim().starts_with(":wqa"), "{text:?}");
}

#[test]
fn ac9_unknown_command_error_is_shown_once_the_line_closed() {
    let message = error("not a mend command: foo");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        80,
    ));
    assert!(text.contains("not a mend command: foo"), "{text:?}");
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
    let mut state = StatusState::new();
    state.show(message);
    state.key_pressed(key(KeyCode::Char('x')));
    assert!(state.message().is_some(), "an error waits for Esc");
}

// AC10

#[test]
fn ac10_search_wrapped_is_shown() {
    let mut state = StatusState::new();
    state.search_wrapped();
    let message = state.message().cloned().expect("a message");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        80,
    ));
    assert!(text.contains("search wrapped"), "{text:?}");
}

#[test]
fn ac10_search_wrapped_is_an_information_message() {
    let mut state = StatusState::new();
    state.search_wrapped();
    assert_eq!(state.message(), Some(&info("search wrapped")));
    state.key_pressed(key(KeyCode::Char('n')));
    assert_eq!(state.message(), None);
}

// AC11

#[test]
fn ac11_command_line_prefix() {
    let bar = Bar::Command {
        text: "w".to_string(),
        cursor: 1,
    };
    assert_eq!(bar_row(&bar, 40).trim(), ":w");
}

#[test]
fn ac11_find_bar_prefix_in_the_vim_keymap() {
    let bar = Bar::Find {
        keymap: Keymap::Vim,
        text: "foo".to_string(),
        cursor: 3,
    };
    assert_eq!(bar_row(&bar, 40).trim(), "/foo");
}

#[test]
fn ac11_find_bar_prefix_in_the_meld_keymap() {
    let bar = Bar::Find {
        keymap: Keymap::Meld,
        text: "foo".to_string(),
        cursor: 3,
    };
    assert_eq!(bar_row(&bar, 40).trim(), "find: foo");
}

#[test]
fn ac11_go_to_line_prefix() {
    let bar = Bar::GoToLine {
        digits: "12".to_string(),
    };
    assert_eq!(bar_row(&bar, 40).trim(), "line: 12");
}

// AC13

#[test]
fn ac13_changed_on_disk_prompt_text() {
    let bar = Bar::DiskChanged {
        path: "src/a.rs".to_string(),
    };
    assert_eq!(
        bar_row(&bar, 100).trim(),
        "src/a.rs changed on disk: o overwrite · r reload · c cancel"
    );
}

#[test]
fn ac13_deleted_on_disk_prompt_text() {
    let bar = Bar::DiskDeleted {
        path: "src/a.rs".to_string(),
    };
    assert_eq!(
        bar_row(&bar, 100).trim(),
        "src/a.rs was deleted on disk: o overwrite · r reload · c cancel"
    );
}

// AC14

#[test]
fn ac14_a_long_message_is_cut_at_the_start_and_keeps_its_end() {
    // 60 columns leave 14 at most between the position and the hints.
    let message = info("saved a long path/to/some/dir/file_name.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        60,
    ));
    let fragment = text[..text.len() - VIM_HINTS.len()]
        .split("change 2/5")
        .nth(1)
        .expect("position")
        .trim();
    assert!(fragment.starts_with('…'), "{text:?}");
    assert!(fragment.ends_with("file_name.rs"), "{text:?}");
    assert!(!text.contains("saved a long"), "{text:?}");
}

#[test]
fn ac14_a_message_that_fits_is_not_cut() {
    let message = info("saved src/a.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        80,
    ));
    assert!(text.contains("saved src/a.rs"), "{text:?}");
    assert!(!text.contains('…'), "{text:?}");
}

// Review fixes: narrow widths, boundaries, dirty buffers and long bar text.
//
// Widths with the vim line: the left part is 30 columns and the quit hints 16, so the hints need
// 47 columns (a space before them); `r restore` (9) needs 57; a message of 14 columns with the
// hints needs 62; a cut message needs 49, the `…` and one column of text.

fn drawn_over(line: StatusLine<'_>, width: u16) -> Buffer {
    let area = Rect::new(0, 0, width, 1);
    let mut buf = Buffer::empty(area);
    for x in 0..width {
        buf[(x, 0)].set_symbol("x");
    }
    line.render(area, &mut buf);
    buf
}

/// The row as a person reads it: the cell a wide character spills into is not repeated.
fn visible(buf: &Buffer) -> String {
    let mut text = String::new();
    let mut x = 0;
    while x < buf.area.width {
        let symbol = buf[(x, 0)].symbol();
        text.push_str(symbol);
        x += u16::try_from(ratatui::text::Span::raw(symbol).width().max(1)).unwrap_or(1);
    }
    text
}

#[test]
fn ac1_the_line_clears_what_was_drawn_before() {
    let text = row(&drawn_over(
        vim_line(position(1, Some(2), 5), None, "", None),
        80,
    ));
    assert!(!text.contains('x'), "{text:?}");
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
}

#[test]
fn ac4_context_hints_fit_exactly() {
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), None, "r restore", None),
        57,
    ));
    assert_eq!(
        text,
        " NORMAL  file 1/3 · change 2/5 r restore :q quit · ? keys"
    );
}

#[test]
fn ac4_context_hints_one_column_short_are_dropped() {
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), None, "r restore", None),
        56,
    ));
    assert!(!text.contains("restore"), "{text:?}");
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
}

#[test]
fn ac5_error_message_replaces_context_hints() {
    let message = error("cannot save");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "r restore", None),
        80,
    ));
    assert!(text.contains("cannot save"), "{text:?}");
    assert!(!text.contains("r restore"), "{text:?}");
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
}

#[test]
fn ac5_message_and_hints_fit_exactly() {
    let message = info("saved src/a.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        62,
    ));
    assert_eq!(
        text,
        " NORMAL  file 1/3 · change 2/5 saved src/a.rs :q quit · ? keys"
    );
}

#[test]
fn ac5_one_column_short_the_message_is_cut_and_the_hints_stay() {
    let message = info("saved src/a.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        61,
    ));
    assert_eq!(
        text,
        " NORMAL  file 1/3 · change 2/5…aved src/a.rs :q quit · ? keys"
    );
}

#[test]
fn ac6_quit_hints_are_dropped_last() {
    // 40 columns: 30 on the left leave 10, too few for a space and the 16 columns of hints.
    let message = error("error: something went wrong in src/a.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "r restore", None),
        40,
    ));
    assert_eq!(text, " NORMAL  file 1/3 · change 2/5… src/a.rs");
}

#[test]
fn ac6_a_message_without_room_for_text_goes_before_the_hints() {
    // 48 columns: after the hints and their space only one column is left, no room for `…` and
    // a character of the message, so no bare `…` is drawn and the hints stay.
    let message = error("error: something went wrong in src/a.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        48,
    ));
    assert_eq!(text, " NORMAL  file 1/3 · change 2/5  :q quit · ? keys");
}

#[test]
fn ac6_the_shortest_cut_message_keeps_one_column_of_text() {
    let message = error("error: something went wrong in src/a.rs");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        49,
    ));
    assert_eq!(text, " NORMAL  file 1/3 · change 2/5…s :q quit · ? keys");
}

#[test]
fn ac6_narrow_widths_never_overflow_or_panic() {
    let message = error("error: something went wrong in src/a.rs");
    for width in 0..=50 {
        for message in [None, Some(&message)] {
            let buf = draw(
                vim_line(position(1, Some(2), 5), message, "r restore", None),
                width,
            );
            let text = row(&buf);
            assert_eq!(text.chars().count(), usize::from(width), "{text:?}");
            if width < 47 {
                assert!(!text.contains("quit"), "{width}: {text:?}");
            }
        }
    }
}

#[test]
fn ac7_a_bar_clears_what_was_drawn_before() {
    let bar = Bar::Command {
        text: "w".to_string(),
        cursor: 1,
    };
    let text = row(&drawn_over(
        vim_line(position(1, Some(2), 5), None, "", Some(&bar)),
        40,
    ));
    assert_eq!(text.trim_end(), " :w");
}

#[test]
fn ac7_the_cursor_of_an_empty_find_bar_follows_the_prefix() {
    for (keymap, prefix) in [(Keymap::Vim, "/"), (Keymap::Meld, "find: ")] {
        let bar = Bar::Find {
            keymap,
            text: String::new(),
            cursor: 0,
        };
        let buf = draw(vim_line(position(1, Some(1), 1), None, "", Some(&bar)), 40);
        let text = row(&buf);
        assert!(text.starts_with(&format!(" {prefix}")), "{text:?}");
        assert_eq!(text.trim_end(), format!(" {prefix}").trim_end());
        let column = 1 + prefix.len() as u16;
        assert!(buf[(column, 0)].modifier.contains(Modifier::REVERSED));
        assert!(!buf[(column - 1, 0)].modifier.contains(Modifier::REVERSED));
    }
}

#[test]
fn ac7_typed_text_longer_than_the_line_keeps_the_cursor_in_view() {
    // 20 columns: the space, `:` and 17 columns of text, the cursor in the last column.
    let text: String = ('a'..='z').collect();
    let bar = Bar::Command {
        text: text.clone(),
        cursor: 26,
    };
    let buf = draw(vim_line(position(1, Some(1), 1), None, "", Some(&bar)), 20);
    assert_eq!(row(&buf), " :jklmnopqrstuvwxyz ");
    assert!(buf[(19, 0)].modifier.contains(Modifier::REVERSED));
}

#[test]
fn ac7_a_cursor_inside_long_text_stays_in_view() {
    let text: String = ('a'..='z').collect();
    let bar = Bar::Find {
        keymap: Keymap::Meld,
        text,
        cursor: 20,
    };
    // 20 columns: ` find: ` takes 7, leaving 13; the cursor on `u` is drawn in the last column.
    let buf = draw(vim_line(position(1, Some(1), 1), None, "", Some(&bar)), 20);
    assert_eq!(row(&buf), " find: ijklmnopqrstu");
    assert!(buf[(19, 0)].modifier.contains(Modifier::REVERSED));
    let reversed = (0..20)
        .filter(|&x| buf[(x, 0)].modifier.contains(Modifier::REVERSED))
        .count();
    assert_eq!(reversed, 1);
}

#[test]
fn ac7_bars_at_tiny_widths_never_overflow_or_panic() {
    let bars = [
        Bar::Command {
            text: "wqa".to_string(),
            cursor: 3,
        },
        Bar::Find {
            keymap: Keymap::Meld,
            text: "foo".to_string(),
            cursor: 1,
        },
        Bar::GoToLine {
            digits: "12".to_string(),
        },
        Bar::QuitPrompt { unsaved: 2 },
        Bar::DiskChanged {
            path: "src/a.rs".to_string(),
        },
    ];
    for bar in &bars {
        for width in 0..=12 {
            let text = bar_row(bar, width);
            assert_eq!(text.chars().count(), usize::from(width), "{text:?}");
        }
    }
}

#[test]
fn ac8_a_long_disk_prompt_is_cut_at_the_start_and_keeps_its_choices() {
    let path = "a/very/long/path/to/some/deeply/nested/directory/file.rs";
    for bar in [
        Bar::DiskChanged {
            path: path.to_string(),
        },
        Bar::DiskDeleted {
            path: path.to_string(),
        },
    ] {
        let text = bar_row(&bar, 70);
        assert!(
            text.starts_with(" …") && text.ends_with("o overwrite · r reload · c cancel"),
            "{text:?}"
        );
        assert!(text.contains("file.rs"), "{text:?}");
        assert!(!text.contains("a/very"), "{text:?}");
    }
}

#[test]
fn ac8_prompts_keep_their_choices_in_a_narrow_line() {
    let quit = bar_row(&Bar::QuitPrompt { unsaved: 2 }, 30);
    assert_eq!(quit, " …e all · d discard · c cancel");
    let disk = bar_row(
        &Bar::DiskChanged {
            path: "src/a.rs".to_string(),
        },
        30,
    );
    assert_eq!(disk, " …rwrite · r reload · c cancel");
}

#[test]
fn ac14_wide_characters_are_cut_by_display_width() {
    // 60 columns: 14 between the position and the hints, 13 for the cut message.
    let message = info("saved 日本語日本語日本語.rs");
    let buf = draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        60,
    );
    let text = visible(&buf);
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
    assert_eq!(buf[(44, 0)].symbol(), ":", "{text:?}");
    assert_eq!(buf[(43, 0)].symbol(), " ", "{text:?}");
    assert!(text.contains(" …語日本語.rs :q"), "{text:?}");
    assert!(!text.contains("saved"), "{text:?}");
}

#[test]
fn ac14_a_cut_never_leaves_a_combining_mark_after_the_ellipsis() {
    // 50 columns leave 3 for the cut message: `…` and 2 columns. The wide `日` does not fit,
    // so its combining accent must not be kept alone after the `…`.
    let message = info("saved 日\u{301}bc");
    let text = row(&draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        50,
    ));
    assert!(!text.contains('\u{301}'), "{text:?}");
    assert!(text.contains("…bc"), "{text:?}");
}

#[test]
fn ac14_control_characters_do_not_shift_the_layout() {
    let message = info("saved\tsrc/a.rs\n");
    let buf = draw(
        vim_line(position(1, Some(2), 5), Some(&message), "", None),
        80,
    );
    let text = row(&buf);
    assert!(text.ends_with(VIM_HINTS), "{text:?}");
    assert!(text.contains("savedsrc/a.rs :q"), "{text:?}");
}

// S085 AC6: the position in history mode

/// The position of change `change` of `changes` in file `file` of `files`, in commit `commit` of
/// `commits` loaded, `more` remaining to load.
fn history_position(
    (commit, commits, more): (usize, usize, bool),
    (file, files): (usize, usize),
    (change, changes): (Option<usize>, usize),
) -> String {
    Position {
        commit: Some(CommitCount {
            current: commit,
            loaded: commits,
            more,
            cut: false,
        }),
        file,
        files,
        counted: Counted::Changes,
        current: change,
        total: changes,
    }
    .text()
}

#[test]
fn ac6_history_position_counts_commits_files_and_changes() {
    assert_eq!(
        history_position((2, 12, false), (1, 3), (Some(2), 4)),
        "commit 2/12 \u{b7} file 1/3 \u{b7} change 2/4"
    );
}

#[test]
fn ac6_history_position_adds_a_plus_while_more_commits_remain() {
    assert_eq!(
        history_position((1, 500, true), (1, 3), (Some(1), 4)),
        "commit 1/500+ \u{b7} file 1/3 \u{b7} change 1/4"
    );
}

/// S091: the position in history mode with a walk cut short by a failed page.
fn cut_position(commit: Option<CommitCount>) -> String {
    Position {
        commit,
        file: 1,
        files: 1,
        counted: Counted::Changes,
        current: Some(1),
        total: 1,
    }
    .text()
}

#[test]
fn ac2_history_position_follows_n_with_a_bang_once_the_walk_is_cut_short() {
    assert_eq!(
        cut_position(Some(CommitCount {
            current: 500,
            loaded: 500,
            more: false,
            cut: true,
        })),
        "commit 500/500! \u{b7} file 1/1 \u{b7} change 1/1"
    );
}

#[test]
fn ac4_history_position_leaves_out_the_commit_part_when_no_commit_is_shown() {
    assert_eq!(cut_position(None), "file 1/1 \u{b7} change 1/1");
}

#[test]
fn ac6_history_position_shows_a_dash_before_the_first_change() {
    assert_eq!(
        history_position((1, 12, false), (1, 1), (None, 3)),
        "commit 1/12 \u{b7} file 1/1 \u{b7} change \u{2013}/3"
    );
}
