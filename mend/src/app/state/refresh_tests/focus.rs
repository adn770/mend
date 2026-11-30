//! S053 tests of the refresh on focus regained and of `:e` (AC8, AC12; D058, D063).

use super::*;

// ---- AC8: refresh on focus regained, and only then ----

#[test]
fn ac8_focus_regained_refreshes_the_list_and_checks_the_shown_file() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.appears("b.rs", DISK);
        fx.outside("a.rs", FORMATTED, 5);
        fx.focus_gained();
        assert_eq!(fx.row_paths(), ["a.rs", "b.rs"], "{keymap:?}");
        assert_eq!(fx.right_text(), FORMATTED, "{keymap:?}");
        assert_eq!(
            fx.message(),
            Some(Message::Info("reloaded a.rs".to_string())),
            "{keymap:?}"
        );
        assert_eq!(fx.relists(), 1, "{keymap:?}");
    }
}

#[test]
fn ac8_focus_regained_acts_as_the_refresh_command_does() {
    for keymap in BOTH {
        let mut by_command = Fx::new(keymap);
        let mut by_focus = Fx::new(keymap);
        for fx in [&mut by_command, &mut by_focus] {
            fx.edit();
            fx.appears("b.rs", DISK);
            fx.stops_differing("a.rs");
            fx.outside("a.rs", FORMATTED, 5);
        }
        by_command.refresh();
        by_focus.focus_gained();
        let expected = [
            ('M', "a.rs".to_string(), true),
            ('M', "b.rs".to_string(), false),
        ];
        assert_eq!(by_command.rows(), expected, "{keymap:?}");
        assert_eq!(by_focus.rows(), by_command.rows(), "{keymap:?}");
        assert_eq!(by_focus.right_text(), by_command.right_text(), "{keymap:?}");
        assert_eq!(by_focus.message(), by_command.message(), "{keymap:?}");
        assert_eq!(by_focus.screen(), by_command.screen(), "{keymap:?}");
    }
}

#[test]
fn ac8_without_a_focus_event_nothing_refreshes() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.appears("b.rs", DISK);
        fx.outside("a.rs", FORMATTED, 5);
        // The terminal reports no focus: other events and idle passes of the loop change nothing,
        // and the files are not watched.
        fx.event(Event::FocusLost);
        fx.event(Event::Resize(WIDTH, HEIGHT));
        for _ in 0..3 {
            fx.app.poll();
        }
        assert_eq!(fx.relists(), 0, "{keymap:?}");
        assert_eq!(fx.row_paths(), ["a.rs"], "{keymap:?}");
        assert_eq!(fx.right_text(), DISK, "{keymap:?}");
        assert_eq!(fx.message(), None, "{keymap:?}");
    }
}

// ---- AC12: refresh on focus in every mode; `:e` from normal mode only ----

#[test]
fn ac12_focus_regained_refreshes_in_vim_insert_mode() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.keys("i");
    fx.appears("b.rs", DISK);
    fx.outside("a.rs", FORMATTED, 5);
    fx.focus_gained();
    assert_eq!(fx.row_paths(), ["a.rs", "b.rs"]);
    assert_eq!(
        fx.right_text(),
        FORMATTED,
        "nothing was edited, so it reloads"
    );
}

#[test]
fn ac12_focus_regained_never_reloads_unsaved_edits_in_insert_mode() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.keys("i");
    fx.typed("Z");
    fx.appears("b.rs", DISK);
    fx.outside("a.rs", FORMATTED, 5);
    fx.focus_gained();
    assert_eq!(fx.row_paths(), ["a.rs", "b.rs"], "the list is refreshed");
    assert_eq!(fx.right_text(), EDITED, "the edit is kept");
    assert_eq!(fx.unsaved(), ["a.rs"]);
    assert_eq!(
        fx.message(),
        Some(Message::Error("a.rs changed on disk".to_string()))
    );
    // Typing goes on in insert mode.
    fx.typed("Y");
    assert!(
        fx.right_text().starts_with("ZYhello"),
        "{:?}",
        fx.right_text()
    );
}

#[test]
fn ac12_focus_regained_never_reloads_unsaved_edits_in_any_keymap() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.outside("a.rs", FORMATTED, 5);
        fx.focus_gained();
        assert_eq!(fx.right_text(), EDITED, "{keymap:?}");
        assert_eq!(fx.disk("a.rs"), FORMATTED, "{keymap:?}");
        assert_eq!(
            fx.message(),
            Some(Message::Error("a.rs changed on disk".to_string())),
            "{keymap:?}"
        );
    }
}

#[test]
fn ac12_focus_regained_refreshes_while_the_command_line_is_open_and_keeps_it() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.typed(":w");
    fx.appears("b.rs", DISK);
    fx.outside("a.rs", FORMATTED, 5);
    fx.focus_gained();
    assert_eq!(fx.row_paths(), ["a.rs", "b.rs"], "the list is refreshed");
    assert_eq!(
        fx.right_text(),
        FORMATTED,
        "nothing was edited, so it reloads"
    );
    let screen = fx.screen();
    assert!(
        screen
            .last()
            .is_some_and(|row| row.trim_start().starts_with(":w")),
        "the command line stays open: {screen:?}"
    );
    // The command line still takes the keys: `:w` saves the reloaded file unchanged.
    fx.keys("enter");
    assert_eq!(fx.disk("a.rs"), FORMATTED);
}

#[test]
fn ac12_focus_regained_refreshes_while_the_quit_prompt_is_open_and_keeps_it() {
    let mut fx = Fx::new(KeymapName::Meld);
    fx.edit();
    fx.keys("ctrl+q");
    assert!(fx.app.quit_prompt, "the quit prompt is open");
    let prompt = fx.screen().last().cloned().unwrap_or_default();
    fx.appears("b.rs", DISK);
    fx.focus_gained();
    assert_eq!(fx.row_paths(), ["a.rs", "b.rs"], "the list is refreshed");
    assert_eq!(fx.right_text(), EDITED, "the edit is kept");
    assert_eq!(
        fx.screen().last().cloned().unwrap_or_default(),
        prompt,
        "the quit prompt stays open"
    );
    assert!(fx.app.quit_prompt);
}

#[test]
fn ac12_the_vim_command_e_refreshes_from_normal_mode() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.appears("b.rs", DISK);
    fx.command(":e");
    assert_eq!(fx.row_paths(), ["a.rs", "b.rs"]);
    assert_eq!(fx.relists(), 1);
}

#[test]
fn ac12_the_vim_command_e_is_not_available_in_insert_mode() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.keys("i");
    fx.appears("b.rs", DISK);
    fx.typed(":e");
    fx.keys("enter");
    assert_eq!(fx.relists(), 0, "`:e` typed in insert mode is text");
    assert_eq!(fx.row_paths(), ["a.rs"]);
    assert!(fx.right_text().starts_with(":e"), "{:?}", fx.right_text());
}
