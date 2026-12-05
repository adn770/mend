//! S071 AC7: waiting on the screen and the quiet output (D072).

mod common;

use std::time::{Duration, Instant};

use common::{panic_message, start};
use mend_e2e::{Mend, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_limits_are_10_seconds_and_50_milliseconds() {
    assert_eq!(Mend::TIMEOUT, Duration::from_secs(10));
    assert_eq!(Mend::QUIET, Duration::from_millis(50));
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_wait_for_text_returns_when_the_text_appears() {
    let mut mend = start!(Term::iterm2());
    mend.press("ctrl+f");
    mend.wait_for_text("find:");
    assert!(mend.screen().text().contains("find:"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_wait_for_gone_returns_when_the_text_disappears() {
    let mut mend = start!(Term::iterm2());
    mend.press("ctrl+f");
    mend.wait_for_text("find:");
    mend.press("esc");
    mend.wait_for_gone("find:");
    assert!(!mend.screen().text().contains("find:"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_wait_for_a_predicate_returns_when_it_holds() {
    let mut mend = start!(Term::iterm2());
    mend.press("alt+down");
    mend.wait_for(|screen| screen.row_text(39).contains("change 2/3"));
    assert!(mend.screen().row_text(39).contains("change 2/3"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_a_wait_that_already_holds_returns_without_a_fixed_pause() {
    let mut mend = start!(Term::iterm2());
    mend.settle();
    let begin = Instant::now();
    for _ in 0..10 {
        mend.wait_for_text("M notes.txt");
    }
    // Ten waits that hold at once cost a few quiet periods at most, never ten fixed sleeps.
    assert!(
        begin.elapsed() < Duration::from_secs(3),
        "{:?}",
        begin.elapsed()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_wait_returns_only_after_the_quiet() {
    let mut mend = start!(Term::iterm2());
    mend.press("alt+down");
    // The text is on the screen before mend answers the key, but the quiet counts from the key:
    // the wait returns only once mend has answered it and written nothing more.
    mend.wait_for_text("M notes.txt");
    assert!(
        mend.screen().row_text(39).contains("change 2/3"),
        "{}",
        mend.screen().text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_a_predicate_wait_returns_only_after_the_quiet_too() {
    let mut mend = start!(Term::iterm2());
    mend.press("alt+down");
    mend.wait_for(|_| true);
    assert!(
        mend.screen().row_text(39).contains("change 2/3"),
        "{}",
        mend.screen().text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_a_timeout_fails_with_the_condition_and_the_screen() {
    let mut mend = start!(Term::iterm2());
    mend.set_timeout(Duration::from_millis(300));
    let message = panic_message(|| mend.wait_for_text("text that is never there"));
    assert!(message.contains("text that is never there"), "{message}");
    assert!(
        message.contains("M notes.txt"),
        "the screen is in the message: {message}"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_wait_for_gone_fails_with_the_text_and_the_screen() {
    let mut mend = start!(Term::iterm2());
    mend.set_timeout(Duration::from_millis(300));
    let message = panic_message(|| mend.wait_for_gone("M notes.txt"));
    assert!(message.contains("M notes.txt"), "{message}");
    assert!(message.contains("src/app.py"), "{message}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_wait_for_a_predicate_fails_with_the_screen() {
    let mut mend = start!(Term::iterm2());
    mend.set_timeout(Duration::from_millis(300));
    let message = panic_message(|| mend.wait_for(|_| false));
    assert!(message.contains("M notes.txt"), "{message}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_a_predicate_timeout_names_where_the_predicate_is_written() {
    let mut mend = start!(Term::iterm2());
    mend.set_timeout(Duration::from_millis(300));
    let message = panic_message(|| mend.wait_for(|screen| screen.text().contains("never")));
    assert!(
        message.contains("ac7_a_predicate_timeout_names_where_the_predicate_is_written"),
        "{message}"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_failure_comes_after_the_given_timeout_and_not_at_once() {
    let mut mend = start!(Term::iterm2());
    mend.set_timeout(Duration::from_millis(300));
    let begin = Instant::now();
    let _ = panic_message(|| mend.wait_for_text("never"));
    let took = begin.elapsed();
    assert!(took >= Duration::from_millis(300), "{took:?}");
    assert!(took < Duration::from_secs(5), "{took:?}");
}
