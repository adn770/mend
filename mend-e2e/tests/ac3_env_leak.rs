//! S071 AC3: no variable of the test's own environment reaches mend. This suite is a process
//! of its own, since it sets variables.

mod common;

use common::{rgb_backgrounds, start};
use mend_e2e::Term;

#[test]
#[ignore = "full e2e suite"]
fn ac3_variables_of_the_test_environment_do_not_reach_mend() {
    // SAFETY: the only test of this process; no other thread reads the environment yet.
    unsafe {
        std::env::set_var("MEND_E2E_LEAK", "1");
        std::env::set_var("COLORFGBG", "0;15");
        std::env::set_var("TMUX", "/tmp/tmux-0/default,1,0");
        std::env::set_var("NO_COLOR", "1");
        std::env::set_var("LANG", "xx_XX.UTF-8");
    }
    let mend = start!(Term::iterm2());
    let env = mend.env();
    for name in ["MEND_E2E_LEAK", "COLORFGBG", "TMUX", "NO_COLOR", "LANG"] {
        assert!(
            !env.contains_key(name),
            "{name} leaked into mend's environment"
        );
    }
    assert_eq!(env["TERM"], "xterm-256color");
    // With the test's NO_COLOR, mend would draw without colour.
    assert!(!rgb_backgrounds(&mend.screen()).is_empty());
}
