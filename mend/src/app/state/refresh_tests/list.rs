//! S053 tests of the list a refresh rebuilds: files that start or stop differing, the
//! selection, `(no longer changed)` rows, renames and resolved conflicts (AC1, AC5, AC6, AC7, AC9).

use super::*;

// ---- AC1: the refresh command re-reads the whole review, including the list ----

#[test]
fn ac1_refresh_lists_a_file_that_starts_differing() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.appears("b.rs", DISK);
        assert_eq!(fx.row_paths(), ["a.rs"], "{keymap:?}: not listed yet");
        fx.refresh();
        assert_eq!(fx.row_paths(), ["a.rs", "b.rs"], "{keymap:?}");
        assert!(
            fx.screen_contains("b.rs"),
            "{keymap:?}: the sidebar shows it"
        );
        assert_eq!(fx.relists(), 1, "{keymap:?}: the review is read once");
    }
}

#[test]
fn ac1_refresh_drops_a_file_that_stops_differing() {
    for keymap in BOTH {
        let mut fx = Fx::files(keymap, &[("a.rs", DISK), ("b.rs", DISK)]);
        fx.stops_differing("b.rs");
        fx.refresh();
        assert_eq!(fx.row_paths(), ["a.rs"], "{keymap:?}");
        assert!(!fx.screen_contains("b.rs"), "{keymap:?}");
    }
}

#[test]
fn ac1_both_meld_keys_refresh() {
    for key in ["ctrl+r", "f5"] {
        let mut fx = Fx::new(KeymapName::Meld);
        fx.appears("b.rs", DISK);
        fx.keys(key);
        assert_eq!(fx.row_paths(), ["a.rs", "b.rs"], "{key}");
    }
}

#[test]
fn ac1_refresh_works_with_the_sidebar_focused() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.app.set_focus(Focus::Sidebar);
        fx.appears("b.rs", DISK);
        fx.refresh();
        assert_eq!(fx.row_paths(), ["a.rs", "b.rs"], "{keymap:?}");
    }
}

// ---- AC5: the selected file stays selected, by path; the order is recomputed ----

#[test]
fn ac5_the_selected_file_stays_selected_by_path() {
    for keymap in BOTH {
        let mut fx = Fx::files(keymap, &[("a.rs", DISK), ("b.rs", DISK)]);
        fx.keys(match keymap {
            KeymapName::Meld => "alt+shift+down",
            KeymapName::Vim => "] f",
        });
        assert_eq!(fx.selected_path().as_deref(), Some("b.rs"), "{keymap:?}");
        // A file that sorts before both appears.
        fx.appears("0new.rs", DISK);
        fx.refresh();
        assert_eq!(fx.row_paths(), ["0new.rs", "a.rs", "b.rs"], "{keymap:?}");
        assert_eq!(fx.selected_path().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("b.rs")),
            "{keymap:?}"
        );
    }
}

#[test]
fn ac5_the_sidebar_order_is_recomputed() {
    for keymap in BOTH {
        let mut fx = Fx::files(keymap, &[("b.rs", DISK), ("c.rs", DISK)]);
        fx.appears("a.rs", DISK);
        fx.world.borrow_mut().changes.reverse();
        fx.refresh();
        assert_eq!(fx.row_paths(), ["a.rs", "b.rs", "c.rs"], "{keymap:?}");
    }
}

// ---- AC6: an open file that left the list ----

#[test]
fn ac6_a_file_with_unsaved_edits_stays_listed_as_no_longer_changed() {
    for keymap in BOTH {
        let mut fx = Fx::files(keymap, &[("a.rs", DISK), ("b.rs", DISK)]);
        fx.edit();
        fx.stops_differing("a.rs");
        fx.refresh();
        assert_eq!(
            fx.rows(),
            [
                ('M', "a.rs".to_string(), true),
                ('M', "b.rs".to_string(), false)
            ],
            "{keymap:?}"
        );
        assert!(fx.screen_contains("(no longer changed)"), "{keymap:?}");
        assert_eq!(fx.right_text(), EDITED, "{keymap:?}: its edits are kept");
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
    }
}

#[test]
fn ac6_the_file_leaves_the_list_once_its_edits_are_saved() {
    for keymap in BOTH {
        let mut fx = Fx::files(keymap, &[("a.rs", DISK), ("b.rs", DISK)]);
        fx.edit();
        fx.stops_differing("a.rs");
        fx.refresh();
        fx.save();
        assert_eq!(fx.disk("a.rs"), EDITED, "{keymap:?}");
        fx.refresh();
        assert_eq!(fx.row_paths(), ["b.rs"], "{keymap:?}");
        assert!(!fx.screen_contains("(no longer changed)"), "{keymap:?}");
    }
}

#[test]
fn ac6_the_file_leaves_the_list_once_its_edits_are_discarded() {
    for keymap in BOTH {
        let mut fx = Fx::files(keymap, &[("a.rs", DISK), ("b.rs", DISK)]);
        fx.edit();
        fx.stops_differing("a.rs");
        fx.refresh();
        // Another program changes the file, and saving asks; `r` reloads it, dropping the edits.
        fx.outside("a.rs", FORMATTED, 5);
        fx.save();
        fx.keys("r");
        assert!(fx.unsaved().is_empty(), "{keymap:?}: the edits are dropped");
        fx.refresh();
        assert_eq!(fx.row_paths(), ["b.rs"], "{keymap:?}");
    }
}

#[test]
fn ac6_without_unsaved_edits_the_selection_moves_to_the_next_file() {
    for keymap in BOTH {
        let mut fx = Fx::files(keymap, &[("a.rs", DISK), ("b.rs", DISK), ("c.rs", DISK)]);
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("a.rs")),
            "{keymap:?}"
        );
        fx.stops_differing("a.rs");
        fx.refresh();
        assert_eq!(fx.row_paths(), ["b.rs", "c.rs"], "{keymap:?}");
        assert_eq!(fx.selected_path().as_deref(), Some("b.rs"), "{keymap:?}");
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("b.rs")),
            "{keymap:?}"
        );
        assert_eq!(fx.right_text(), DISK, "{keymap:?}: its content is shown");
    }
}

// ---- AC7: a rename that is no longer detected ----

#[test]
fn ac7_a_file_whose_rename_is_no_longer_detected_is_selected_through_its_new_path() {
    for keymap in BOTH {
        let renamed = change(ChangeStatus::Renamed, "new.rs", Some("old.rs"));
        let mut fx = Fx::build(keymap, &[("new.rs", DISK)], vec![renamed], Vec::new(), &[]);
        assert_eq!(fx.rows()[0].0, 'R', "{keymap:?}");
        fx.world.borrow_mut().changes = vec![
            change(ChangeStatus::Deleted, "old.rs", None),
            change(ChangeStatus::Added, "new.rs", None),
        ];
        fx.refresh();
        assert_eq!(
            fx.rows(),
            [
                ('A', "new.rs".to_string(), false),
                ('D', "old.rs".to_string(), false)
            ],
            "{keymap:?}"
        );
        assert_eq!(fx.selected_path().as_deref(), Some("new.rs"), "{keymap:?}");
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("new.rs")),
            "{keymap:?}"
        );
        assert_eq!(fx.right_text(), DISK, "{keymap:?}");
    }
}

// ---- AC9: the conflict mark goes with the refresh after `git add` ----

#[test]
fn ac9_the_resolved_mark_disappears_on_the_refresh_after_git_add() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("f.txt", DISK)],
            Vec::new(),
            vec![unmerged("f.txt")],
            &[],
        );
        fx.app.model.set_has_markers(Path::new("f.txt"), false);
        assert_eq!(
            fx.rows(),
            [('\u{2713}', "f.txt".to_string(), false)],
            "{keymap:?}"
        );
        // `git add` stages the file: it is no longer unmerged, and still differs from the base.
        {
            let mut world = fx.world.borrow_mut();
            world.unmerged.clear();
            world.changes = vec![modified("f.txt")];
        }
        fx.refresh();
        assert_eq!(fx.rows(), [('M', "f.txt".to_string(), false)], "{keymap:?}");
        assert!(!fx.screen_contains("\u{2713}"), "{keymap:?}");
    }
}
