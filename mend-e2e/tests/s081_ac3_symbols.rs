//! S081 AC3: in `iterm2`, every Mac symbol the keys overlay writes takes exactly one cell, the
//! footer reads `⎋ or ⌃P to close` and the status line ends `⌃Q quit · ⌃P keys`, after the right
//! pane's hints `⌥↓ next · ⌥⇧→ take ·` (S067 AC13 items 3 and 4; D070, D074).
//!
//! The `modified` fixture at 120 x 40 (200 x 40 for the overlay, where the whole list shows),
//! the right pane focused.

mod common;

use common::{open_overlay, overlay_box, row_chars, start, status_line};
use mend_e2e::Term;

/// The Mac symbols the overlay writes for the meld keymap (D070); `⇞ ⇟ ↖ ↘ ⌦` are not among them
/// on a MacBook (D071).
const SYMBOLS: [char; 11] = ['⌃', '⌥', '⇧', '↑', '↓', '←', '→', '⎋', '↩', '⌫', '⇥'];

#[test]
#[ignore = "full e2e suite"]
fn ac3_s067_13_3_every_mac_symbol_takes_one_cell() {
    let mut mend = start!(Term::iterm2().size(200, 40));
    open_overlay(&mut mend);
    let screen = mend.screen();
    let frame = overlay_box(&screen);
    let mut seen = Vec::new();
    for row in frame.rows() {
        // The frame's right border stands in one column on every row: a symbol of two cells
        // would push it.
        let chars = row_chars(&screen, row);
        assert_eq!(
            chars[usize::from(frame.right)],
            '│',
            "right border, row {row}"
        );
        for col in frame.columns() {
            let cell = screen.cell(col, row).expect("a cell");
            if SYMBOLS.contains(&cell.ch) {
                assert!(!cell.wide_continuation, "{:?} follows a wide cell", cell.ch);
                let next = screen.cell(col + 1, row).expect("a cell");
                assert!(!next.wide_continuation, "{:?} takes two cells", cell.ch);
                if !seen.contains(&cell.ch) {
                    seen.push(cell.ch);
                }
            }
        }
    }
    for symbol in SYMBOLS {
        assert!(
            seen.contains(&symbol),
            "{symbol:?} is not written\n{}",
            screen.text()
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_s067_13_3_the_footer_reads_close_with_esc_or_ctrl_p() {
    let mut mend = start!(Term::iterm2());
    mend.press("ctrl+p");
    mend.wait_for_text("⎋ or ⌃P to close");
    let screen = mend.screen();
    let frame = overlay_box(&screen);
    let bottom: String = row_chars(&screen, frame.bottom)
        [usize::from(frame.left)..=usize::from(frame.right)]
        .iter()
        .collect();
    assert!(bottom.contains("⎋ or ⌃P to close"), "{bottom}");
    assert!(bottom.starts_with('└') && bottom.ends_with('┘'), "{bottom}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_s067_13_4_the_status_line_ends_quit_and_keys_after_the_right_panes_hints() {
    let mend = start!(Term::iterm2());
    let screen = mend.screen();
    let status = status_line(&screen);
    assert!(
        status.ends_with("⌥↓ next · ⌥⇧→ take · ⌃Q quit · ⌃P keys"),
        "{status:?}"
    );
    assert!(status.ends_with("⌃Q quit · ⌃P keys"), "{status:?}");
}
