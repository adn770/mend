//! S055 tests of the find bar across a refresh: a refresh that leaves the searched text alone
//! keeps the bar, one that replaces the searched buffer or shows another file closes it and its
//! highlights, so the bar never points into text it did not search (AC2, AC5; D055, D058, D059).

use super::*;

/// Opens the find bar on the focused pane with the keymap's key and types `pattern`.
fn find(fx: &mut Fx, pattern: &str) {
    match fx.keymap {
        KeymapName::Meld => fx.keys("ctrl+f"),
        KeymapName::Vim => fx.typed("/"),
    }
    fx.typed(pattern);
}

/// Whether the status line shows the find bar with `pattern`.
fn bar_shows(fx: &mut Fx, pattern: &str) -> bool {
    let prefix = match fx.keymap {
        KeymapName::Meld => format!("find: {pattern}"),
        KeymapName::Vim => format!("/{pattern}"),
    };
    fx.screen()
        .last()
        .is_some_and(|row| row.trim_start().starts_with(&prefix))
}

/// The cursor of the right (`left` false) or left pane, as (row, column).
fn cursor(fx: &Fx, left: bool) -> (usize, usize) {
    let view = fx.app.open_file().expect("a file is open");
    let state = if left { &view.left } else { &view.right };
    (state.cursor.row, state.cursor.col)
}

#[test]
fn ac2_a_refresh_that_changes_nothing_keeps_the_find_bar() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        find(&mut fx, "line");
        assert!(bar_shows(&mut fx, "line"), "{keymap:?} open");
        fx.focus_gained();
        assert_eq!(fx.relists(), 1, "{keymap:?}: the refresh ran");
        assert!(bar_shows(&mut fx, "line"), "{keymap:?} kept");
        // The bar still takes the keys.
        fx.typed("x");
        assert!(bar_shows(&mut fx, "linex"), "{keymap:?} typing");
    }
}

#[test]
fn ac2_a_refresh_that_reloads_the_searched_buffer_closes_the_find_bar() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        find(&mut fx, "third");
        assert_eq!(cursor(&fx, false), (2, 0), "{keymap:?} on the match");
        fx.outside("a.rs", "jello\n", 5);
        fx.focus_gained();
        assert_eq!(fx.right_text(), "jello\n", "{keymap:?} reloaded");
        assert!(!bar_shows(&mut fx, "third"), "{keymap:?} the bar is closed");
        let (row, _) = cursor(&fx, false);
        assert!(row < 2, "{keymap:?}: the cursor is inside the new text");
    }
}

#[test]
fn ac2_a_refresh_that_shows_another_file_closes_the_find_bar() {
    for keymap in BOTH {
        let mut fx = Fx::files(keymap, &[("a.rs", DISK), ("b.rs", DISK)]);
        find(&mut fx, "second");
        assert!(bar_shows(&mut fx, "second"), "{keymap:?} open");
        fx.stops_differing("a.rs");
        fx.focus_gained();
        assert_eq!(fx.selected_path().as_deref(), Some("b.rs"), "{keymap:?}");
        assert!(
            !bar_shows(&mut fx, "second"),
            "{keymap:?} the bar is closed"
        );
    }
}

#[test]
fn ac5_a_refresh_that_moves_the_searched_left_side_clears_the_highlights() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.app.set_focus(Focus::LeftPane);
        find(&mut fx, "old");
        assert!(bar_shows(&mut fx, "old"), "{keymap:?} open");
        {
            let mut world = fx.world.borrow_mut();
            world.base = base("main (b2c3d4e)");
            world.left = MOVED_LEFT.to_string();
        }
        fx.focus_gained();
        assert!(fx.screen_contains("brand new left line"), "{keymap:?}");
        assert!(!bar_shows(&mut fx, "old"), "{keymap:?} the bar is closed");
        let _ = fx.screen();
        let view = fx.app.open_file().expect("a file is open");
        assert!(view.left.highlights.is_empty(), "{keymap:?} left");
        assert!(view.right.highlights.is_empty(), "{keymap:?} right");
    }
}
