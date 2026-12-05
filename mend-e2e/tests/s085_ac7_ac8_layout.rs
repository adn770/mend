//! S085 AC7 and AC8 on screen: the navigator's height, its start hidden under 20 rows, the even
//! split of its width, and its place with the sidebar hidden and after a resize (D012, D031,
//! D076).
//!
//! The `history` fixture in `iterm2`. The navigator sits above the status line and takes
//! `navigator_height` percent of the screen's rows (33 by default), rounded down, at least 5; its
//! top row is `rows - 1 - height`. At 120 columns the sidebar is shown and takes 30; below 120 it
//! starts hidden (D012).

mod log_support;

use log_support::{Navigator, cell, nav_top, sidebar_width};
use mend_e2e::{Mend, Options, Screen, Term};

fn start_log(columns: u16, rows: u16, config: Option<&str>) -> Option<Mend> {
    let mut options = Options::new().arg("--log");
    if let Some(text) = config {
        options = options.config(text);
    }
    Mend::start_with("history", Term::iterm2().size(columns, rows), options)
}

/// Asserts the navigator's rows, top row and the even split of `width` columns from `left`.
fn assert_navigator(screen: &Screen, left: u16, height: u16, width: u16) {
    let rows = screen.size().1;
    let nav = Navigator::find(screen, left);
    assert_eq!(nav.height, height, "height on\n{}", screen.text());
    assert_eq!(nav.top, rows - 1 - height, "top on\n{}", screen.text());
    let (list, message) = (nav.middle - nav.left, nav.right - nav.middle);
    assert_eq!(list + message, width, "{}", screen.text());
    assert!(list.abs_diff(message) <= 1, "{list} and {message}");
    // Each panel is closed by its own corners on the top row and the last row above the status.
    let last = rows - 2;
    for (col, top, bottom) in [
        (nav.left, '┌', '└'),
        (nav.middle - 1, '┐', '┘'),
        (nav.middle, '┌', '└'),
        (nav.right - 1, '┐', '┘'),
    ] {
        assert_eq!(cell(screen, col, nav.top).ch, top, "col {col}");
        assert_eq!(cell(screen, col, last).ch, bottom, "col {col}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_navigator_takes_a_third_of_the_rows_by_default() {
    for (rows, height) in [(40, 13), (24, 7), (60, 19)] {
        let Some(mend) = start_log(120, rows, None) else {
            return;
        };
        let screen = mend.screen();
        assert_navigator(&screen, sidebar_width(&screen), height, 90);
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_sidebar_keeps_the_full_height_beside_the_navigator() {
    let Some(mend) = start_log(120, 40, None) else {
        return;
    };
    let screen = mend.screen();
    assert_eq!(cell(&screen, 0, 0).ch, '┌');
    assert_eq!(cell(&screen, 0, 38).ch, '└', "{}", screen.text());
    assert_eq!(cell(&screen, 29, 38).ch, '┘', "{}", screen.text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_setting_changes_the_share_of_the_rows() {
    for (percent, height) in [(50, 20), (80, 32), (20, 8)] {
        let config = format!("navigator_height = {percent}\n");
        let Some(mend) = start_log(120, 40, Some(&config)) else {
            return;
        };
        let screen = mend.screen();
        assert_navigator(&screen, sidebar_width(&screen), height, 90);
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_navigator_takes_at_least_five_rows() {
    // 20% of 20 rows is 4.
    let Some(mend) = start_log(120, 20, Some("navigator_height = 20\n")) else {
        return;
    };
    let screen = mend.screen();
    assert_navigator(&screen, sidebar_width(&screen), 5, 90);
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_on_a_screen_of_20_rows_the_navigator_is_shown() {
    let Some(mend) = start_log(120, 20, None) else {
        return;
    };
    let screen = mend.screen();
    assert_navigator(&screen, sidebar_width(&screen), 6, 90);
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_on_a_screen_under_20_rows_the_navigator_starts_hidden() {
    let Some(mend) = start_log(120, 19, None) else {
        return;
    };
    let screen = mend.screen();
    let left = sidebar_width(&screen);
    assert_eq!(nav_top(&screen, left), None, "{}", screen.text());
    // The panes have the whole height: their bottom borders sit just above the status line.
    assert_eq!(cell(&screen, left, 17).ch, '└', "{}", screen.text());
    assert!(screen.text().contains("commit 1/"), "{}", screen.text());
}

// AC8

#[test]
#[ignore = "full e2e suite"]
fn ac8_with_the_sidebar_hidden_the_navigator_spans_the_whole_width() {
    // Below 120 columns the sidebar starts hidden (D012).
    let Some(mend) = start_log(100, 40, None) else {
        return;
    };
    let screen = mend.screen();
    assert_ne!(cell(&screen, 0, 0).ch, '┐');
    assert_navigator(&screen, 0, 13, 100);
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_hiding_the_sidebar_widens_the_navigator() {
    let Some(mut mend) = start_log(120, 40, None) else {
        return;
    };
    mend.press("ctrl+b");
    mend.wait_for(|screen| nav_top(screen, 0).is_some());
    let screen = mend.screen();
    assert_navigator(&screen, 0, 13, 120);
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_a_resize_keeps_the_navigators_share_of_the_rows() {
    let Some(mut mend) = start_log(120, 40, None) else {
        return;
    };
    mend.resize(120, 30);
    mend.wait_for(|screen| screen.size() == (120, 30) && nav_top(screen, 30) == Some(20));
    let screen = mend.screen();
    assert_navigator(&screen, sidebar_width(&screen), 9, 90);
    mend.resize(120, 50);
    mend.wait_for(|screen| screen.size() == (120, 50) && nav_top(screen, 30) == Some(33));
    let screen = mend.screen();
    assert_navigator(&screen, sidebar_width(&screen), 16, 90);
}
