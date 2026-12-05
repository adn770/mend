//! S078 AC2: a character macOS composes with Option, as iTerm2 sends it with Option at its
//! default, is inserted as typed and runs no command (S061 AC9 item 9.7; D036, D074).
//!
//! The `modified` fixture at 120 x 40; the cursor starts on line 5 of the right pane, whose text
//! starts at column 81.

mod common;

use common::start;
use mend_e2e::{Term, snapshot};

#[test]
#[ignore = "full e2e suite"]
fn ac2_s061_9_7_option_a_types_the_ring_a() {
    let mut mend = start!(Term::iterm2());
    mend.type_text("å");
    mend.wait_for_text("5~ålin");
    let screen = mend.screen();
    assert!(
        screen.row_text(5).contains("5~åline 5, changed"),
        "{}",
        screen.text()
    );
    snapshot!(mend, "option_a");
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_s061_9_7_option_letters_type_their_characters_and_run_nothing() {
    // The characters Option gives on the letters of a US layout, among them those a command
    // could be bound to if mend read them as Alt+letter: `å` (⌥A), `∫` (⌥B), `ç` (⌥C),
    // `∂` (⌥D), `©` (⌥G), `˙` (⌥H), `∆` (⌥J), `ø` (⌥O), `®` (⌥R), `ß` (⌥S).
    let typed = "å∫ç∂©˙∆ø®ß";
    let mut mend = start!(Term::iterm2());
    mend.type_text(typed);
    mend.wait_for_text(&format!("5~{typed}line 5, changed"));
    let screen = mend.screen();
    // Nothing else happened: the same file, the same change under the cursor, the right pane
    // focused, no message in the status line beyond the counters and the hints.
    let status = screen.row_text(39);
    assert!(status.contains("file 1/2 · change 1/3"), "{status}");
    assert!(status.contains("⌥⇧→ take"), "{status}");
    assert!(
        screen.text().contains("┌HEAD:notes.txt"),
        "{}",
        screen.text()
    );
    assert!(!screen.text().contains("terminal too small"));
    snapshot!(mend, "option_letters");
}
