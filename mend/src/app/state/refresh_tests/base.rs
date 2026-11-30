//! S053 tests of the left side resolved again by a refresh (AC10; D047).

use super::*;

// ---- AC10: the left side is resolved again ----

#[test]
fn ac10_a_refresh_picks_up_a_moved_base() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        assert!(fx.screen_contains("old first"), "{keymap:?}");
        {
            let mut world = fx.world.borrow_mut();
            world.base = base("main (b2c3d4e)");
            world.left = MOVED_LEFT.to_string();
        }
        fx.refresh();
        assert!(
            fx.screen_contains("main (b2c3d4e)"),
            "{keymap:?}: the title"
        );
        assert!(
            fx.screen_contains("brand new left line"),
            "{keymap:?}: the text"
        );
        assert!(!fx.screen_contains("old first"), "{keymap:?}");
        assert_eq!(
            fx.right_text(),
            DISK,
            "{keymap:?}: the right side is untouched"
        );
    }
}

#[test]
fn ac10_a_moved_base_keeps_unsaved_edits() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        {
            let mut world = fx.world.borrow_mut();
            world.base = base("main (b2c3d4e)");
            world.left = MOVED_LEFT.to_string();
        }
        fx.refresh();
        assert!(fx.screen_contains("brand new left line"), "{keymap:?}");
        assert_eq!(fx.right_text(), EDITED, "{keymap:?}");
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
    }
}

#[test]
fn ac10_only_a_moved_base_replaces_the_left_side_of_a_kept_file() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        // A reading that arrives without the left side having moved, as after a retry.
        fx.world.borrow_mut().pending.push(Loaded {
            path: PathBuf::from("a.rs"),
            left: MOVED_LEFT.to_string(),
            right: FORMATTED.to_string(),
            right_read_only: None,
        });
        fx.app.poll();
        assert!(fx.screen_contains("old first"), "{keymap:?}");
        assert!(!fx.screen_contains("brand new left line"), "{keymap:?}");
        assert_eq!(fx.right_text(), DISK, "{keymap:?}");
    }
}
