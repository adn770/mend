//! S035: vim command line (D017, D055, D063).

use mend_core::keymap::{
    Action, CommandLine, CommandLineOutput, CommandStep, KeyEvent, parse_command,
};

fn k(text: &str) -> KeyEvent {
    KeyEvent::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

/// An open line with no history.
fn opened() -> CommandLine {
    let mut line = CommandLine::new();
    line.open();
    line
}

/// Types the characters of `text`, each as a key, and checks the line stays open.
fn type_text(line: &mut CommandLine, text: &str) {
    for c in text.chars() {
        let out = line.key(
            KeyEvent::new(mend_core::keymap::KeyCode::Char(c), Default::default()).normalized(),
        );
        assert_eq!(out, CommandLineOutput::Editing, "typing {c:?}");
    }
}

fn press(line: &mut CommandLine, key: &str) -> CommandLineOutput {
    line.key(k(key))
}

/// Types `text`, presses enter and returns what the run reports.
fn run(line: &mut CommandLine, text: &str) -> CommandLineOutput {
    type_text(line, text);
    press(line, "enter")
}

fn act(a: Action) -> CommandStep {
    CommandStep::Action(a)
}

fn ok(text: &str) -> Vec<CommandStep> {
    parse_command(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

fn err(text: &str) -> String {
    match parse_command(text) {
        Err(e) => e.to_string(),
        Ok(steps) => panic!("{text:?} should be rejected, got {steps:?}"),
    }
}

/// The text of the line after pressing `up` or `down` once; the cursor is then at its end.
fn recalled(line: &mut CommandLine, key: &str) -> String {
    assert_eq!(press(line, key), CommandLineOutput::Editing);
    assert_eq!(
        line.cursor(),
        line.text().chars().count(),
        "cursor after {key} on {:?}",
        line.text()
    );
    line.text().to_string()
}

#[test]
fn ac1_simple_commands_parse_to_actions() {
    for (text, action) in [
        ("w", Action::Save),
        ("wa", Action::SaveAll),
        ("e", Action::Refresh),
        ("help", Action::ShowKeys),
        ("q", Action::Quit),
        ("qa", Action::Quit),
        ("q!", Action::QuitDiscard),
        ("qa!", Action::QuitDiscard),
    ] {
        assert_eq!(ok(text), vec![act(action)], "command {text:?}");
    }
}

#[test]
fn ac2_write_and_quit_commands_save_then_quit() {
    // `:x` and `:xa` save only an edited buffer, a step of their own (D063, Q220).
    for (text, save) in [
        ("wq", act(Action::Save)),
        ("x", CommandStep::SaveIfEdited),
        ("wqa", act(Action::SaveAll)),
        ("xa", CommandStep::SaveAllIfEdited),
    ] {
        assert_eq!(ok(text), vec![save, act(Action::Quit)], "command {text:?}");
    }
}

#[test]
fn ac3_digits_parse_to_go_to_line() {
    assert_eq!(ok("42"), vec![CommandStep::GoToLine(42)]);
    assert_eq!(ok("7"), vec![CommandStep::GoToLine(7)]);
}

#[test]
fn ac4_any_other_command_is_an_error() {
    assert_eq!(err("foo"), "not a mend command: foo");
    assert_eq!(err("quit"), "not a mend command: quit");
    assert_eq!(err("wqq"), "not a mend command: wqq");
}

#[test]
fn ac4_enter_reports_the_error_for_a_typed_command() {
    let mut line = opened();
    let CommandLineOutput::Run(result) = run(&mut line, "quit") else {
        panic!("enter should run the line");
    };
    assert_eq!(
        result.map_err(|e| e.to_string()),
        Err("not a mend command: quit".to_string())
    );
}

#[test]
fn ac5_typing_inserts_at_the_cursor() {
    let mut line = opened();
    type_text(&mut line, "ac");
    assert_eq!((line.text(), line.cursor()), ("ac", 2));
    assert_eq!(press(&mut line, "left"), CommandLineOutput::Editing);
    type_text(&mut line, "b");
    assert_eq!((line.text(), line.cursor()), ("abc", 2));
}

#[test]
fn ac5_left_and_right_stop_at_the_ends() {
    let mut line = opened();
    type_text(&mut line, "ab");
    for _ in 0..5 {
        press(&mut line, "left");
    }
    assert_eq!(line.cursor(), 0);
    for _ in 0..5 {
        press(&mut line, "right");
    }
    assert_eq!(line.cursor(), 2);
    assert_eq!(line.text(), "ab");
}

#[test]
fn ac5_backspace_deletes_the_character_before_the_cursor() {
    let mut line = opened();
    type_text(&mut line, "abc");
    press(&mut line, "left");
    assert_eq!(press(&mut line, "backspace"), CommandLineOutput::Editing);
    assert_eq!((line.text(), line.cursor()), ("ac", 1));
}

#[test]
fn ac5_cursor_counts_characters_not_bytes() {
    let mut line = opened();
    type_text(&mut line, "aé");
    assert_eq!(line.cursor(), 2);
    press(&mut line, "backspace");
    assert_eq!((line.text(), line.cursor()), ("a", 1));
}

#[test]
fn ac5_shifted_letters_are_typed_as_capitals() {
    let mut line = opened();
    assert_eq!(press(&mut line, "W"), CommandLineOutput::Editing);
    assert_eq!(line.text(), "W");
}

#[test]
fn ac5_control_characters_are_not_inserted() {
    let mut line = opened();
    type_text(&mut line, "w");
    for c in ['\n', '\t', '\u{7f}'] {
        line.key(KeyEvent::new(
            mend_core::keymap::KeyCode::Char(c),
            Default::default(),
        ));
    }
    assert_eq!((line.text(), line.cursor()), ("w", 1));
    assert!(line.is_open());
}

#[test]
fn ac5_modifiers_other_than_shift_are_not_text() {
    let mut line = opened();
    type_text(&mut line, "a");
    press(&mut line, "ctrl+b");
    press(&mut line, "alt+c");
    assert_eq!((line.text(), line.cursor()), ("a", 1));
    assert!(line.is_open());
}

#[test]
fn ac6_enter_runs_the_line_and_closes_it() {
    let mut line = opened();
    assert_eq!(
        run(&mut line, "wq"),
        CommandLineOutput::Run(Ok(vec![act(Action::Save), act(Action::Quit)]))
    );
    assert!(!line.is_open());
}

#[test]
fn ac6_enter_runs_a_line_number() {
    let mut line = opened();
    assert_eq!(
        run(&mut line, "42"),
        CommandLineOutput::Run(Ok(vec![CommandStep::GoToLine(42)]))
    );
    assert!(!line.is_open());
}

#[test]
fn ac6_an_error_closes_the_line_too() {
    let mut line = opened();
    assert!(matches!(
        run(&mut line, "foo"),
        CommandLineOutput::Run(Err(_))
    ));
    assert!(!line.is_open());
}

#[test]
fn ac6_enter_on_an_empty_or_blank_line_reports_an_empty_command() {
    for text in ["", "   "] {
        let mut line = opened();
        type_text(&mut line, text);
        let CommandLineOutput::Run(result) = press(&mut line, "enter") else {
            panic!("enter should run the line {text:?}");
        };
        assert_eq!(
            result.map_err(|e| e.to_string()),
            Err("not a mend command: ".to_string())
        );
        assert!(!line.is_open());
    }
}

#[test]
fn ac7_esc_cancels_and_closes() {
    let mut line = opened();
    type_text(&mut line, "wq");
    assert_eq!(press(&mut line, "esc"), CommandLineOutput::Cancelled);
    assert!(!line.is_open());
}

#[test]
fn ac7_backspace_on_an_empty_line_cancels_and_closes() {
    let mut line = opened();
    assert_eq!(press(&mut line, "backspace"), CommandLineOutput::Cancelled);
    assert!(!line.is_open());
}

#[test]
fn ac7_backspace_on_a_non_empty_line_only_deletes() {
    let mut line = opened();
    type_text(&mut line, "w");
    assert_eq!(press(&mut line, "backspace"), CommandLineOutput::Editing);
    assert!(line.is_open());
    assert_eq!(line.text(), "");
    assert_eq!(press(&mut line, "backspace"), CommandLineOutput::Cancelled);
}

#[test]
fn ac7_backspace_at_the_start_of_a_non_empty_line_does_not_cancel() {
    let mut line = opened();
    type_text(&mut line, "ab");
    press(&mut line, "left");
    press(&mut line, "left");
    assert_eq!(press(&mut line, "backspace"), CommandLineOutput::Editing);
    assert!(line.is_open());
    assert_eq!(line.text(), "ab");
}

#[test]
fn ac8_up_recalls_commands_newest_first() {
    let mut line = opened();
    run(&mut line, "w");
    line.open();
    run(&mut line, "wa");
    line.open();
    run(&mut line, "q");
    line.open();
    assert_eq!(recalled(&mut line, "up"), "q");
    assert_eq!(recalled(&mut line, "up"), "wa");
    assert_eq!(recalled(&mut line, "up"), "w");
    assert_eq!(recalled(&mut line, "down"), "wa");
    assert_eq!(recalled(&mut line, "down"), "q");
}

#[test]
fn ac8_a_recalled_command_runs_again() {
    let mut line = opened();
    run(&mut line, "wq");
    line.open();
    press(&mut line, "up");
    assert_eq!(
        press(&mut line, "enter"),
        CommandLineOutput::Run(Ok(vec![act(Action::Save), act(Action::Quit)]))
    );
}

#[test]
fn ac8_with_no_history_up_changes_nothing() {
    let mut line = opened();
    type_text(&mut line, "w");
    assert_eq!(recalled(&mut line, "up"), "w");
    assert_eq!(recalled(&mut line, "down"), "w");
}

#[test]
fn ac8_a_command_never_run_is_not_in_the_history() {
    let mut line = opened();
    run(&mut line, "w");
    line.open();
    type_text(&mut line, "wa");
    press(&mut line, "esc");
    line.open();
    assert_eq!(recalled(&mut line, "up"), "w");
    assert_eq!(recalled(&mut line, "up"), "w");
}

#[test]
fn ac8_a_command_that_failed_is_in_the_history() {
    let mut line = opened();
    run(&mut line, "w");
    line.open();
    assert!(matches!(
        run(&mut line, "foo"),
        CommandLineOutput::Run(Err(_))
    ));
    line.open();
    assert_eq!(recalled(&mut line, "up"), "foo");
    assert_eq!(recalled(&mut line, "up"), "w");
}

#[test]
fn ac8_a_blank_line_run_is_not_in_the_history() {
    let mut line = opened();
    run(&mut line, "w");
    line.open();
    run(&mut line, "  ");
    line.open();
    assert_eq!(recalled(&mut line, "up"), "w");
    assert_eq!(recalled(&mut line, "up"), "w");
}

#[test]
fn ac9_a_new_line_starts_empty() {
    let mut line = opened();
    run(&mut line, "w");
    line.open();
    assert!(line.is_open());
    assert_eq!((line.text(), line.cursor()), ("", 0));
}

#[test]
fn ac9_a_cancelled_line_does_not_come_back() {
    let mut line = opened();
    type_text(&mut line, "wq");
    press(&mut line, "esc");
    line.open();
    assert_eq!((line.text(), line.cursor()), ("", 0));
}

#[test]
fn ac9_a_machine_started_anew_has_no_history() {
    let mut old = opened();
    run(&mut old, "w");
    let mut fresh = opened();
    assert_eq!(recalled(&mut fresh, "up"), "");
}

#[test]
fn ac10_q_asks_and_q_bang_discards() {
    assert_eq!(ok("q"), vec![act(Action::Quit)]);
    assert_eq!(ok("qa"), vec![act(Action::Quit)]);
    assert_eq!(ok("q!"), vec![act(Action::QuitDiscard)]);
    assert_eq!(ok("qa!"), vec![act(Action::QuitDiscard)]);
}

#[test]
fn ac10_typed_q_commands_run_as_quit_and_quit_discard() {
    let mut line = opened();
    assert_eq!(
        run(&mut line, "qa"),
        CommandLineOutput::Run(Ok(vec![act(Action::Quit)]))
    );
    line.open();
    assert_eq!(
        run(&mut line, "qa!"),
        CommandLineOutput::Run(Ok(vec![act(Action::QuitDiscard)]))
    );
}

#[test]
fn ac11_surrounding_spaces_are_ignored() {
    assert_eq!(ok("  w"), vec![act(Action::Save)]);
    assert_eq!(ok("wq  "), vec![act(Action::Save), act(Action::Quit)]);
    assert_eq!(ok("  42 "), vec![CommandStep::GoToLine(42)]);
}

#[test]
fn ac11_arguments_are_rejected() {
    assert_eq!(err("w file"), "arguments not supported: w file");
    assert_eq!(err("e other.txt"), "arguments not supported: e other.txt");
    assert_eq!(err("q now"), "arguments not supported: q now");
}

#[test]
fn ac11_arguments_are_rejected_without_the_surrounding_spaces() {
    assert_eq!(err("  w   file  "), "arguments not supported: w   file");
    assert_eq!(err("4 2"), "arguments not supported: 4 2");
}

#[test]
fn ac11_a_space_typed_as_a_key_separates_arguments() {
    let mut line = opened();
    let CommandLineOutput::Run(result) = run(&mut line, " w file ") else {
        panic!("enter should run the line");
    };
    assert_eq!(
        result.map_err(|e| e.to_string()),
        Err("arguments not supported: w file".to_string())
    );
}

#[test]
fn ac12_digits_mixed_with_text_are_not_a_line_number() {
    assert_eq!(err("42abc"), "not a mend command: 42abc");
    assert_eq!(err("w42"), "not a mend command: w42");
}

#[test]
fn ac12_line_zero_goes_to_line_one() {
    assert_eq!(ok("0"), vec![CommandStep::GoToLine(1)]);
    assert_eq!(ok("000"), vec![CommandStep::GoToLine(1)]);
}

#[test]
fn ac12_a_number_beyond_the_end_is_left_to_the_viewer_to_clamp() {
    // The line count is not known here: the number is passed on, saturating instead of failing.
    assert_eq!(ok("100000"), vec![CommandStep::GoToLine(100_000)]);
    assert_eq!(
        ok("99999999999999999999999999999"),
        vec![CommandStep::GoToLine(usize::MAX)]
    );
}

#[test]
fn ac12_signed_numbers_are_not_commands() {
    assert_eq!(err("+3"), "not a mend command: +3");
    assert_eq!(err("-3"), "not a mend command: -3");
}

#[test]
fn ac13_up_stops_at_the_oldest_command() {
    let mut line = opened();
    for c in ["w", "wa"] {
        run(&mut line, c);
        line.open();
    }
    assert_eq!(recalled(&mut line, "up"), "wa");
    assert_eq!(recalled(&mut line, "up"), "w");
    for _ in 0..3 {
        assert_eq!(recalled(&mut line, "up"), "w");
    }
}

#[test]
fn ac13_down_past_the_newest_restores_the_typed_text() {
    let mut line = opened();
    for c in ["w", "wa"] {
        run(&mut line, c);
        line.open();
    }
    type_text(&mut line, "wq");
    assert_eq!(recalled(&mut line, "up"), "wa");
    assert_eq!(recalled(&mut line, "up"), "w");
    assert_eq!(recalled(&mut line, "down"), "wa");
    assert_eq!(recalled(&mut line, "down"), "wq");
    assert_eq!(recalled(&mut line, "down"), "wq");
}

#[test]
fn ac13_consecutive_duplicates_are_stored_once() {
    let mut line = opened();
    for c in ["w", "wa", "wa"] {
        run(&mut line, c);
        line.open();
    }
    assert_eq!(recalled(&mut line, "up"), "wa");
    assert_eq!(recalled(&mut line, "up"), "w");
}

#[test]
fn ac13_history_stores_commands_without_surrounding_spaces() {
    let mut line = opened();
    for c in ["w", " w ", "wa  "] {
        run(&mut line, c);
        line.open();
    }
    assert_eq!(recalled(&mut line, "up"), "wa");
    assert_eq!(recalled(&mut line, "up"), "w");
    assert_eq!(recalled(&mut line, "up"), "w");
}

#[test]
fn ac13_a_repeated_command_that_is_not_consecutive_is_stored_again() {
    let mut line = opened();
    for c in ["w", "wa", "w"] {
        run(&mut line, c);
        line.open();
    }
    assert_eq!(recalled(&mut line, "up"), "w");
    assert_eq!(recalled(&mut line, "up"), "wa");
    assert_eq!(recalled(&mut line, "up"), "w");
}

#[test]
fn ac13_at_most_100_commands_are_kept() {
    let mut line = opened();
    for n in 1..=101 {
        run(&mut line, &n.to_string());
        line.open();
    }
    for _ in 0..150 {
        press(&mut line, "up");
    }
    // Command 1 was dropped: the oldest kept is 2.
    assert_eq!(line.text(), "2");
    let mut shown = 1;
    while !recalled(&mut line, "down").is_empty() {
        shown += 1;
        assert!(shown <= 100, "more than 100 commands in the history");
    }
    assert_eq!(shown, 100);
}

#[test]
fn ac14_commands_are_case_sensitive() {
    assert_eq!(err("W"), "not a mend command: W");
    assert_eq!(err("Q!"), "not a mend command: Q!");
    assert_eq!(err("Help"), "not a mend command: Help");
}
