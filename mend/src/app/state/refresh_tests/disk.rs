//! S053 tests of the shown file checked on disk by a refresh: what counts as a change, silent
//! reloads, unsaved edits, timed-out reads, deleted and unreadable files (AC2, AC3, AC4, AC11, AC13,
//! AC14, AC15).

use super::*;

// ---- AC2: a change is a different time or size, and then different content ----

#[test]
fn ac2_a_new_time_with_identical_content_reloads_nothing() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        // Edit and save, so that the buffer has undo history and a recorded stamp of its own.
        fx.edit();
        fx.save();
        assert_eq!(fx.disk("a.rs"), EDITED, "{keymap:?}");
        fx.outside("a.rs", EDITED, 9);
        fx.refresh();
        assert_eq!(fx.relists(), 1, "{keymap:?}: the refresh ran");
        assert!(!fx.reloaded_message(), "{keymap:?}: {:?}", fx.message());
        // The history survives: nothing was reloaded.
        fx.undo();
        assert_eq!(fx.right_text(), DISK, "{keymap:?}");
    }
}

#[test]
fn ac2_a_new_time_with_other_content_reloads() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.outside("a.rs", FORMATTED, 5);
        fx.refresh();
        assert_eq!(fx.right_text(), FORMATTED, "{keymap:?}");
        assert!(fx.reloaded_message(), "{keymap:?}");
    }
}

#[test]
fn ac2_a_new_size_with_the_same_time_reloads() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        let longer = format!("{DISK}fourth\n");
        fx.outside("a.rs", &longer, 0);
        fx.refresh();
        assert_eq!(fx.right_text(), longer, "{keymap:?}");
        assert!(fx.reloaded_message(), "{keymap:?}");
    }
}

#[test]
fn ac2_a_file_that_did_not_change_is_left_alone() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.refresh();
        assert_eq!(fx.relists(), 1, "{keymap:?}: the refresh ran");
        assert!(!fx.reloaded_message(), "{keymap:?}: {:?}", fx.message());
        assert_eq!(fx.right_text(), DISK, "{keymap:?}");
    }
}

// ---- AC3: a silent reload keeps the place, clears the undo history and says so ----

#[test]
fn ac3_a_changed_file_without_edits_is_reloaded_with_a_message() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.outside("a.rs", FORMATTED, 5);
        fx.refresh();
        assert_eq!(fx.right_text(), FORMATTED, "{keymap:?}");
        assert_eq!(
            fx.message(),
            Some(Message::Info("reloaded a.rs".to_string())),
            "{keymap:?}"
        );
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac3_the_cursor_and_scroll_stay_on_the_same_lines() {
    for keymap in BOTH {
        let text = lines(30);
        let mut fx = Fx::files(keymap, &[("a.rs", &text)]);
        fx.down(20);
        // The pane scrolls when it is drawn.
        fx.screen();
        let (row, offset) = (fx.app.right_cursor_row(), fx.app.right_view_offset());
        assert_eq!(row, 20, "{keymap:?}");
        assert!(offset > 0, "{keymap:?}: the pane has scrolled");
        let changed = text.replace("line 29\n", "line 29 changed\n");
        fx.outside("a.rs", &changed, 5);
        fx.refresh();
        fx.screen();
        assert_eq!(fx.right_text(), changed, "{keymap:?}");
        assert_eq!(fx.app.right_cursor_row(), row, "{keymap:?}");
        assert_eq!(fx.app.right_view_offset(), offset, "{keymap:?}");
    }
}

#[test]
fn ac3_the_cursor_and_scroll_are_clamped_to_the_new_length() {
    for keymap in BOTH {
        let text = lines(30);
        let mut fx = Fx::files(keymap, &[("a.rs", &text)]);
        fx.down(20);
        fx.screen();
        let offset = fx.app.right_view_offset();
        fx.outside("a.rs", "a\nb\nc\nd\ne\n", 5);
        fx.refresh();
        fx.screen();
        assert_eq!(fx.right_text(), "a\nb\nc\nd\ne\n", "{keymap:?}");
        assert_eq!(fx.app.right_cursor_row(), 4, "{keymap:?}: the last line");
        assert_eq!(fx.app.right_view_offset(), offset.min(4), "{keymap:?}");
    }
}

#[test]
fn ac3_the_undo_history_of_the_reloaded_buffer_is_cleared() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.save();
        fx.outside("a.rs", FORMATTED, 5);
        fx.refresh();
        assert_eq!(fx.right_text(), FORMATTED, "{keymap:?}");
        fx.undo();
        assert_eq!(
            fx.right_text(),
            FORMATTED,
            "{keymap:?}: there is nothing to undo"
        );
    }
}

// ---- AC4 and AC11: unsaved edits survive, the status line warns, saving asks ----

#[test]
fn ac4_unsaved_edits_survive_and_the_status_line_warns() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.outside("a.rs", FORMATTED, 5);
        fx.refresh();
        assert_eq!(fx.right_text(), EDITED, "{keymap:?}: the edits are kept");
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
        assert_eq!(
            fx.message(),
            Some(Message::Error("a.rs changed on disk".to_string())),
            "{keymap:?}"
        );
        assert_eq!(fx.disk("a.rs"), FORMATTED, "{keymap:?}: nothing is written");
    }
}

#[test]
fn ac4_saving_afterwards_asks_to_overwrite_reload_or_cancel() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.outside("a.rs", FORMATTED, 5);
        fx.refresh();
        assert_eq!(fx.relists(), 1, "{keymap:?}: the refresh ran");
        fx.save();
        assert_eq!(
            fx.app.disk_prompt_bar(),
            Some(Bar::DiskChanged {
                path: "a.rs".to_string()
            }),
            "{keymap:?}"
        );
        assert_eq!(fx.disk("a.rs"), FORMATTED, "{keymap:?}: not written yet");
    }
}

#[test]
fn ac11_the_message_is_given_once_per_detection() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.outside("a.rs", FORMATTED, 5);
        fx.refresh();
        assert_eq!(
            fx.message(),
            Some(Message::Error("a.rs changed on disk".to_string())),
            "{keymap:?}"
        );
        fx.keys("esc");
        assert_eq!(fx.message(), None, "{keymap:?}: dismissed");
        fx.refresh();
        assert_eq!(
            fx.message(),
            None,
            "{keymap:?}: the same detection is not repeated"
        );
        assert_eq!(fx.right_text(), EDITED, "{keymap:?}");
    }
}

// ---- AC13: a refresh retries a read that timed out ----

#[test]
fn ac13_a_refresh_retries_a_file_whose_read_timed_out() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK)],
            vec![modified("a.rs")],
            Vec::new(),
            &["a.rs"],
        );
        assert!(fx.screen_contains("git timed out"), "{keymap:?}");
        assert_eq!(fx.starts_of("a.rs"), 1, "{keymap:?}");
        fx.world.borrow_mut().timeouts.clear();
        fx.refresh();
        assert_eq!(fx.starts_of("a.rs"), 2, "{keymap:?}: read again");
        assert!(!fx.screen_contains("git timed out"), "{keymap:?}");
        assert_eq!(fx.right_text(), DISK, "{keymap:?}");
    }
}

#[test]
fn ac13_a_refresh_does_not_read_a_loaded_file_again() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.refresh();
        assert_eq!(fx.starts_of("a.rs"), 1, "{keymap:?}");
    }
}

#[test]
fn ac13_a_file_that_times_out_again_shows_the_notice_again() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK)],
            vec![modified("a.rs")],
            Vec::new(),
            &["a.rs"],
        );
        fx.refresh();
        assert_eq!(fx.starts_of("a.rs"), 2, "{keymap:?}: it was tried again");
        assert!(fx.screen_contains("git timed out"), "{keymap:?}");
    }
}

// ---- AC14: a file deleted on disk while it has unsaved edits ----

#[test]
fn ac14_a_deleted_file_with_unsaved_edits_is_reported_and_kept() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fs::remove_file(fx.dir.path().join("a.rs")).expect("delete outside");
        fx.refresh();
        assert_eq!(
            fx.message(),
            Some(Message::Error("a.rs was deleted on disk".to_string())),
            "{keymap:?}"
        );
        assert_eq!(fx.right_text(), EDITED, "{keymap:?}: the buffer is kept");
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
    }
}

#[test]
fn ac14_saving_a_deleted_file_asks_the_prompt_of_s051() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fs::remove_file(fx.dir.path().join("a.rs")).expect("delete outside");
        fx.refresh();
        assert_eq!(
            fx.message(),
            Some(Message::Error("a.rs was deleted on disk".to_string())),
            "{keymap:?}"
        );
        fx.save();
        assert_eq!(
            fx.app.disk_prompt_bar(),
            Some(Bar::DiskDeleted {
                path: "a.rs".to_string()
            }),
            "{keymap:?}"
        );
        assert!(
            !fx.dir.path().join("a.rs").exists(),
            "{keymap:?}: not recreated yet"
        );
    }
}

// ---- AC15: a file that can no longer be read ----

#[test]
fn ac15_an_unreadable_file_shows_the_message_and_keeps_the_buffer() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        let before = fx.right_text();
        // A new modification time makes mend read the file, which it then cannot.
        fx.outside("a.rs", DISK, 10);
        let full = fx.dir.path().join("a.rs");
        fs::set_permissions(&full, fs::Permissions::from_mode(0o000)).expect("unreadable");
        if !reading_is_refused(&full) {
            return;
        }
        fx.refresh();
        let message = fx.message();
        assert!(
            matches!(&message, Some(Message::Error(text)) if text.starts_with("cannot read a.rs: ")),
            "{keymap:?}: {message:?}"
        );
        assert_eq!(
            fx.right_text(),
            before,
            "{keymap:?}: the buffer is as it was"
        );
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac15_an_unreadable_file_keeps_unsaved_edits() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.outside("a.rs", FORMATTED, 10);
        let full = fx.dir.path().join("a.rs");
        fs::set_permissions(&full, fs::Permissions::from_mode(0o000)).expect("unreadable");
        if !reading_is_refused(&full) {
            return;
        }
        fx.refresh();
        let message = fx.message();
        assert!(
            matches!(&message, Some(Message::Error(text)) if text.starts_with("cannot read a.rs: ")),
            "{keymap:?}: {message:?}"
        );
        assert_eq!(fx.right_text(), EDITED, "{keymap:?}");
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
    }
}

#[test]
fn ac15_a_path_that_became_a_directory_cannot_be_read_and_the_buffer_stays() {
    // Unlike permissions, a directory cannot be read as a file by any user, root included.
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        let full = fx.dir.path().join("a.rs");
        fs::remove_file(&full).expect("remove outside");
        fs::create_dir(&full).expect("a directory in its place");
        fx.refresh();
        let message = fx.message();
        assert!(
            matches!(&message, Some(Message::Error(text)) if text.starts_with("cannot read a.rs: ")),
            "{keymap:?}: {message:?}"
        );
        assert_eq!(fx.right_text(), EDITED, "{keymap:?}");
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
    }
}
