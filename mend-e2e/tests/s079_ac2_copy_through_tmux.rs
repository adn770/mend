//! S079 AC2: through tmux, a copy reaches the outer terminal as OSC 52 (S061 AC11 item 11.2;
//! D049, D074).
//!
//! The `modified` fixture through a real tmux at 120 x 40; the cursor starts on line 5 of the
//! right pane, which reads `line 5, changed`.

mod common;

use common::{copy, start, tmux_term};

#[test]
#[ignore = "full e2e suite"]
fn ac2_s061_11_2_a_copy_reaches_the_outer_terminal_as_osc_52() {
    let mut mend = start!(tmux_term());
    assert!(mend.clipboard().is_empty(), "nothing is sent before a copy");
    copy(&mut mend, "shift+down");
    assert_eq!(mend.clipboard(), vec!["line 5, changed\n".to_string()]);
}
