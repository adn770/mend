//! S082 AC2 and AC3: the profiles decide the key notation, on every machine (D075, Q284).
//!
//! The `modified` fixture at 120 x 40, meld keymap, the right pane focused.

mod common;

use common::{start, status_line};
use mend_e2e::Term;

#[test]
#[ignore = "full e2e suite"]
fn ac2_iterm2_through_tmux_the_status_line_reads_mac_symbols() {
    let mend = start!(Term::iterm2().through_tmux());
    assert_eq!(
        mend.env().get("LC_TERMINAL").map(String::as_str),
        Some("iTerm2")
    );
    // Through tmux the bottom row is tmux's status line; mend's is the row above it.
    let screen = mend.screen();
    let status = screen.row_text(screen.size().1 - 2);
    assert!(status.contains("⌥↓ next"), "{status:?}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_iterm2_light_the_status_line_reads_mac_symbols() {
    let mend = start!(Term::iterm2_light());
    let status = status_line(&mend.screen());
    assert!(status.contains("⌥↓ next"), "{status:?}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_mono_the_status_line_reads_plain_names() {
    let mend = start!(Term::mono());
    let status = status_line(&mend.screen());
    assert!(status.contains("alt+down next"), "{status:?}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_tmux_and_kitty_and_basic16_the_status_line_reads_plain_names() {
    for term in [Term::tmux(), Term::kitty(), Term::basic16()] {
        let name = term.name().to_string();
        let mend = start!(term);
        let status = status_line(&mend.screen());
        assert!(status.contains("alt+down next"), "{name}: {status:?}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_key_symbols_of_the_test_wins_over_the_profile() {
    let options = mend_e2e::Options::new().config("key_symbols = \"mac\"\n");
    let mend = common::start_with!("modified", Term::mono(), options);
    let status = status_line(&mend.screen());
    assert!(status.contains("⌥↓ next"), "{status:?}");
}
