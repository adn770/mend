//! S081 AC5: at 60 x 20 in `iterm2` the keys overlay shows one column and scrolls with the
//! arrows, `j`, `k`, the page keys and the wheel (S067 AC13 item 7; D070, D074).
//!
//! The `modified` fixture, meld keymap. The box takes 90% of the screen; its list is far taller
//! than the box, so the whole list is one column from `Changes` to `Quit`.

mod common;

use common::{OverlayBox, cursor, headings, open_overlay, overlay_box, topic_columns};
use mend_e2e::{Mend, MouseKind, Screen, Term};

/// Opens the overlay on a 60 x 20 terminal.
fn overlay() -> Option<Mend> {
    let mut mend = Mend::start("modified", Term::iterm2().size(60, 20))?;
    open_overlay(&mut mend);
    Some(mend)
}

/// The text inside the overlay's frame now.
fn inside(mend: &Mend) -> (Screen, OverlayBox, Vec<String>) {
    let screen = mend.screen();
    let frame = overlay_box(&screen);
    let text = frame.text(&screen);
    (screen, frame, text)
}

/// Whether `after` is `before` scrolled down by exactly `lines` lines.
fn scrolled_down(before: &[String], after: &[String], lines: usize) -> bool {
    after[..after.len() - lines] == before[lines..]
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s067_13_7_at_60_by_20_the_overlay_shows_one_column() {
    let Some(mut mend) = overlay() else {
        return;
    };
    let (screen, frame, _) = inside(&mend);
    let top = headings(&screen, &frame);
    assert!(top.len() >= 2, "{}", screen.text());
    assert_eq!(topic_columns(&top).len(), 1, "{}", screen.text());
    // All the way down it is the same single column, ending with Quit.
    for _ in 0..12 {
        mend.press("pagedown");
    }
    mend.settle();
    let (screen, frame, _) = inside(&mend);
    let bottom = headings(&screen, &frame);
    assert!(
        bottom.iter().any(|h| h.topic == "Quit"),
        "{}",
        screen.text()
    );
    assert_eq!(
        topic_columns(&bottom),
        topic_columns(&top),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s067_13_7_the_arrows_scroll_a_line() {
    let Some(mut mend) = overlay() else {
        return;
    };
    let (_, _, before) = inside(&mend);
    mend.press("down");
    mend.settle();
    let (screen, _, after) = inside(&mend);
    assert!(scrolled_down(&before, &after, 1), "{}", screen.text());
    mend.press("up");
    mend.settle();
    let (screen, _, back) = inside(&mend);
    assert_eq!(back, before, "{}", screen.text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s067_13_7_j_and_k_scroll_a_line() {
    let Some(mut mend) = overlay() else {
        return;
    };
    let (_, _, before) = inside(&mend);
    mend.press("j");
    mend.settle();
    let (screen, _, after) = inside(&mend);
    assert!(scrolled_down(&before, &after, 1), "{}", screen.text());
    mend.press("k");
    mend.settle();
    let (screen, _, back) = inside(&mend);
    assert_eq!(back, before, "{}", screen.text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s067_13_7_the_page_keys_scroll_by_more_than_a_line() {
    let Some(mut mend) = overlay() else {
        return;
    };
    let (_, _, before) = inside(&mend);
    mend.press("pagedown");
    mend.settle();
    let (screen, _, after) = inside(&mend);
    assert_ne!(after, before, "{}", screen.text());
    assert!(!scrolled_down(&before, &after, 1), "{}", screen.text());
    mend.press("pageup");
    mend.settle();
    let (screen, _, back) = inside(&mend);
    assert_eq!(back, before, "{}", screen.text());
}

/// On `large-file`, whose panes have far more lines than the screen.
#[test]
#[ignore = "full e2e suite"]
fn ac5_s067_13_7_the_wheel_scrolls_the_overlay_and_nothing_behind_it() {
    let Some(mut mend) = Mend::start("large-file", Term::iterm2().size(60, 20)) else {
        return;
    };
    let panes = mend.screen().text();
    let panes_cursor = cursor(&mend);
    open_overlay(&mut mend);
    let (screen, frame, before) = inside(&mend);
    // Inside the box and over the left pane's text, where the wheel scrolls the panes when no
    // overlay is open.
    let (col, row) = (frame.left + 2, (frame.top + frame.bottom) / 2);
    assert!(col < screen.size().0 && row < screen.size().1);
    mend.mouse(MouseKind::ScrollDown, col, row);
    mend.settle();
    let (screen, _, after) = inside(&mend);
    assert_ne!(after, before, "{}", screen.text());
    mend.mouse(MouseKind::ScrollUp, col, row);
    mend.settle();
    let (screen, _, back) = inside(&mend);
    assert_eq!(back, before, "{}", screen.text());
    // One more turn down, so that a wheel passed on to the panes would leave them scrolled.
    mend.mouse(MouseKind::ScrollDown, col, row);
    mend.mouse(MouseKind::ScrollDown, col, row);
    mend.settle();
    mend.press("esc");
    mend.wait_for_gone("⎋ or ⌃P to close");
    mend.settle();
    assert_eq!(mend.screen().text(), panes, "the panes did not move");
    assert_eq!(cursor(&mend), panes_cursor, "the cursor did not move");
}
