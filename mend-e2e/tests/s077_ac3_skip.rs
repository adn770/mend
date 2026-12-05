//! S077 AC3: without a `tmux` command, a start through tmux skips the test (D074).

use std::process::Command;

use mend_e2e::{Mend, Term};

const NO_TMUX: &str = "mend-e2e-no-such-tmux-command";

#[test]
#[ignore = "full e2e suite"]
fn ac3_without_tmux_the_start_is_skipped() {
    let term = Term::iterm2().through_tmux().with_tmux_command(NO_TMUX);
    assert!(Mend::start("modified", term).is_none());
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_skip_message_names_tmux() {
    let term = Term::iterm2().through_tmux().with_tmux_command(NO_TMUX);
    let reason = term.skip_reason().expect("a reason to skip");
    assert!(reason.starts_with("skipped"), "{reason}");
    assert!(reason.contains("tmux"), "{reason}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_the_message_is_written_to_standard_error_not_a_panic() {
    // Runs the skipping test above alone, in a process of its own, with libtest's capture on.
    let exe = std::env::current_exe().unwrap();
    let output = Command::new(exe)
        .args([
            "--exact",
            "--include-ignored",
            "ac3_without_tmux_the_start_is_skipped",
            "--test-threads=1",
        ])
        .env_remove("RUST_TEST_NOCAPTURE")
        .output()
        .unwrap();
    assert!(output.status.success(), "the skipped test passes, no panic");
    let shown = String::from_utf8_lossy(&output.stderr);
    assert!(
        shown.contains("skipped") && shown.contains(&format!("tmux command {NO_TMUX}")),
        "{shown}"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_a_plain_profile_is_not_skipped_for_want_of_tmux() {
    let term = Term::iterm2().with_tmux_command(NO_TMUX);
    assert_eq!(term.skip_reason(), None);
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_with_tmux_installed_the_profile_is_not_skipped() {
    if Command::new("tmux").arg("-V").output().is_err() {
        return;
    }
    assert_eq!(Term::iterm2().through_tmux().skip_reason(), None);
}
