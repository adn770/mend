//! S081 AC4: in `ssh_linux` the overlay and the status line follow `key_symbols`: `auto` uses
//! the Mac symbols (the profile forwards `LC_TERMINAL=iTerm2`), `"plain"` the words of the
//! configuration notation (S067 AC13 items 5 and 6; D070, D074).
//!
//! The `modified` fixture at 120 x 40, meld keymap, the right pane focused.

mod common;

use common::{start, start_with, status_line, topic_first_line};
use mend_e2e::{Options, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac4_s067_13_5_ssh_linux_with_auto_the_overlay_uses_the_mac_symbols() {
    let mut mend = start!(Term::ssh_linux());
    assert_eq!(
        mend.env().get("LC_TERMINAL").map(String::as_str),
        Some("iTerm2"),
        "the profile forwards LC_TERMINAL"
    );
    assert!(!mend.env().contains_key("TERM_PROGRAM"));
    let status = status_line(&mend.screen());
    assert!(
        status.ends_with("⌥↓ next · ⌥⇧→ take · ⌃Q quit · ⌃P keys"),
        "{status:?}"
    );
    mend.press("ctrl+p");
    mend.wait_for_text("⎋ or ⌃P to close");
    assert_eq!(
        topic_first_line(&mend.screen(), "Changes"),
        "⌥↓, ⌃D  next change"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_s067_13_6_ssh_linux_with_plain_the_overlay_and_hints_use_words() {
    let options = Options::new().config("key_symbols = \"plain\"\n");
    let mut mend = start_with!("modified", Term::ssh_linux(), options);
    let status = status_line(&mend.screen());
    assert!(status.ends_with("ctrl+q quit · ctrl+p keys"), "{status:?}");
    assert!(
        status.contains("alt+down next · alt+shift+right take · "),
        "{status:?}"
    );
    mend.press("ctrl+p");
    mend.wait_for_text("Changes");
    let screen = mend.screen();
    assert_eq!(
        topic_first_line(&screen, "Changes"),
        "alt+down, ctrl+d  next change"
    );
    let text = screen.text();
    assert!(text.contains("esc or ctrl+p to close"), "{text}");
    for symbol in ['⌃', '⌥', '⇧', '⎋'] {
        assert!(!text.contains(symbol), "{symbol:?} on\n{text}");
    }
}
