//! S071 AC10: quitting, the exit code and the restored terminal (D072).

mod common;

use common::start;
use mend_e2e::{Signal, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac10_quit_gives_exit_code_zero_and_empty_standard_error() {
    let mut mend = start!(Term::iterm2());
    let exit = mend.quit();
    assert_eq!(exit.code, 0);
    assert_eq!(exit.stderr, "");
}

#[test]
#[ignore = "full e2e suite"]
fn ac10_after_quit_the_terminal_is_restored() {
    let mut mend = start!(Term::iterm2());
    assert_eq!(mend.screen().modes().kitty_flags, 1);
    mend.quit();
    let screen = mend.screen();
    let modes = screen.modes();
    assert!(!modes.alt_screen, "main screen");
    assert_eq!(modes.kitty_flags, 0, "kitty flags popped");
    assert!(screen.cursor().visible, "cursor visible");
    assert!(!modes.mouse_reporting, "mouse off");
    assert!(!modes.bracketed_paste, "bracketed paste off");
}

#[test]
#[ignore = "full e2e suite"]
fn ac10_a_terminal_without_kitty_keys_is_restored_too() {
    let mut mend = start!(Term::apple_terminal());
    mend.quit();
    let screen = mend.screen();
    assert!(!screen.modes().alt_screen);
    assert!(screen.cursor().visible);
}

#[test]
#[ignore = "full e2e suite"]
fn ac10_a_signal_ends_mend_with_the_terminal_restored() {
    let mut mend = start!(Term::iterm2());
    mend.signal(Signal::Hangup);
    let exit = mend.wait_exit();
    assert_eq!(exit.code, 129);
    let modes = mend.screen().modes();
    assert!(!modes.alt_screen && !modes.mouse_reporting && !modes.bracketed_paste);
    assert_eq!(modes.kitty_flags, 0);
}

#[test]
#[ignore = "full e2e suite"]
fn ac10_interrupt_ends_mend_with_130() {
    let mut mend = start!(Term::iterm2());
    mend.signal(Signal::Interrupt);
    assert_eq!(mend.wait_exit().code, 130);
}

#[test]
#[ignore = "full e2e suite"]
fn ac10_the_screen_of_the_main_screen_is_back_after_exit() {
    let mut mend = start!(Term::iterm2());
    mend.quit();
    assert!(
        !mend.screen().text().contains("M notes.txt"),
        "the alternate screen is gone"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac10_dropping_a_running_mend_waits_for_it_to_end() {
    // The end of a test is the end of mend: no process is left behind and no panic follows.
    let mend = start!(Term::iterm2());
    let pid = mend.pid().expect("mend has a process id");
    assert!(alive(pid));
    drop(mend);
    assert!(!alive(pid), "mend {pid} is still running");
}

/// Whether a process `pid` exists.
fn alive(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}
