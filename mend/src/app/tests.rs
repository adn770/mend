//! S045 tests: the terminal session (D030, D036, D037, D044, D049, D058, D060, D063). Signals
//! are driven through the handling logic, never through real signals.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use mend_core::config::{Config, parse_config};

use super::Command::*;
use super::*;
use crate::app::capabilities::BACKGROUND_QUERY_TIMEOUT;
use crate::ui::colors::{Background, Env, Rgb, Terminfo};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Step {
    Cmd(Command),
    Recovery,
}

type Log = Arc<Mutex<Vec<Step>>>;

/// Records every command; fails the command `fail_on` after recording it.
struct FakeTerminal {
    log: Log,
    fail_on: Option<Command>,
}

impl TerminalOps for FakeTerminal {
    fn apply(&mut self, command: Command) -> io::Result<()> {
        lock(&self.log).push(Step::Cmd(command));
        if self.fail_on == Some(command) {
            return Err(io::Error::other("the fake terminal refuses"));
        }
        Ok(())
    }
}

fn lock(log: &Log) -> MutexGuard<'_, Vec<Step>> {
    log.lock().unwrap_or_else(|e| e.into_inner())
}

fn recording_hook(log: &Log) -> RecoveryHook {
    let hook_log = Arc::clone(log);
    Box::new(move || lock(&hook_log).push(Step::Recovery))
}

fn caps(kitty: bool, focus: bool) -> Capabilities {
    Capabilities {
        kitty_keyboard: kitty,
        focus_reporting: focus,
        ..Capabilities::default()
    }
}

fn start(kitty: bool, focus: bool, mouse: bool) -> (Session<FakeTerminal>, Log) {
    let log: Log = Arc::default();
    let session = Session::start(
        FakeTerminal {
            log: Arc::clone(&log),
            fail_on: None,
        },
        &caps(kitty, focus),
        mouse,
        recording_hook(&log),
    )
    .expect("the fake terminal accepts every command");
    (session, log)
}

/// The full restore after a set-up with every mode on, in order.
const FULL_RESTORE: [Command; 7] = [
    PopKittyFlags,
    DisableBracketedPaste,
    DisableFocusReporting,
    DisableMouseCapture,
    LeaveAlternateScreen,
    DisableRawMode,
    ShowCursor,
];

fn commands(log: &Log) -> Vec<Command> {
    lock(log)
        .iter()
        .filter_map(|s| if let Step::Cmd(c) = s { Some(*c) } else { None })
        .collect()
}

fn take(log: &Log) -> Vec<Step> {
    std::mem::take(&mut *lock(log))
}

fn config(text: &str) -> Config {
    parse_config(Path::new("cfg/config.toml"), Some(text)).expect("valid test configuration")
}

#[derive(Default)]
struct FakeProbe {
    kitty: bool,
    answer: Option<Rgb>,
    terminfo: Terminfo,
    background_calls: Vec<Duration>,
}

impl Probe for FakeProbe {
    fn kitty_keyboard(&mut self) -> bool {
        self.kitty
    }
    fn background(&mut self, timeout: Duration) -> Option<Rgb> {
        self.background_calls.push(timeout);
        self.answer
    }
    fn terminfo(&mut self) -> Terminfo {
        self.terminfo
    }
}

fn env(colorfgbg: Option<&str>, tmux: Option<&str>) -> Env {
    Env {
        colorfgbg: colorfgbg.map(str::to_string),
        tmux: tmux.map(str::to_string),
        ..Env::default()
    }
}

// AC1 (D044, D037, D058, D049): set-up order.

#[test]
fn ac1_setup_enables_everything_in_order_with_kitty() {
    let (_session, log) = start(true, true, true);
    assert_eq!(
        commands(&log),
        [
            EnableRawMode,
            EnterAlternateScreen,
            EnableMouseCapture,
            EnableFocusReporting,
            EnableBracketedPaste,
            PushKittyFlags
        ]
    );
}

/// The session's gate alone: a capability without focus reporting gets no mode 1004. No real
/// terminal reaches this state, since focus reporting is always enabled (AC15).
#[test]
fn ac1_session_skips_focus_reporting_when_the_capability_is_off() {
    let (_session, log) = start(true, false, true);
    assert_eq!(
        commands(&log),
        [
            EnableRawMode,
            EnterAlternateScreen,
            EnableMouseCapture,
            EnableBracketedPaste,
            PushKittyFlags
        ]
    );
}

// AC2 (D044, D063): restore in reverse.

#[test]
fn ac2_restore_undoes_setup_in_reverse_order() {
    let (mut session, log) = start(true, true, true);
    take(&log);
    session.finish(Ending::Normal);
    assert_eq!(
        commands(&log),
        [
            PopKittyFlags,
            DisableBracketedPaste,
            DisableFocusReporting,
            DisableMouseCapture,
            LeaveAlternateScreen,
            DisableRawMode,
            ShowCursor
        ]
    );
}

#[test]
fn ac2_restore_only_undoes_what_was_enabled() {
    let (mut session, log) = start(false, false, false);
    take(&log);
    session.finish(Ending::Normal);
    assert_eq!(
        commands(&log),
        [
            DisableBracketedPaste,
            LeaveAlternateScreen,
            DisableRawMode,
            ShowCursor
        ]
    );
}

// AC3 (D044): restore on every ending, once.

#[test]
fn ac3_restore_runs_on_every_ending() {
    for ending in [
        Ending::Normal,
        Ending::Sighup,
        Ending::Sigterm,
        Ending::Sigint,
        Ending::Panic,
    ] {
        let (mut session, log) = start(true, true, true);
        take(&log);
        session.finish(ending);
        assert_eq!(commands(&log), FULL_RESTORE, "{ending:?}");
    }
}

#[test]
fn ac3_restore_runs_once_when_two_endings_follow() {
    let pairs = [
        (Ending::Sigterm, Ending::Panic),
        (Ending::Sighup, Ending::Sigint),
        (Ending::Sigint, Ending::Sigterm),
        (Ending::Sigint, Ending::Normal),
        (Ending::Panic, Ending::Panic),
    ];
    for (first, second) in pairs {
        let (mut session, log) = start(true, true, true);
        take(&log);
        session.finish(first);
        let after_first = take(&log);
        session.finish(second);
        drop(session);
        assert_eq!(
            take(&log),
            [],
            "{first:?} then {second:?} did something again"
        );
        let recoveries = after_first.iter().filter(|s| **s == Step::Recovery).count();
        assert_eq!(
            recoveries,
            usize::from(first != Ending::Sigint),
            "{first:?} then {second:?}"
        );
        assert_eq!(
            after_first
                .iter()
                .filter(|s| **s == Step::Cmd(ShowCursor))
                .count(),
            1
        );
    }
}

/// The failing command may have written part of its sequence (mouse capture is five modes), so
/// its own undo is written too, before the modes enabled earlier.
#[test]
fn ac3_failed_setup_undoes_the_modes_already_enabled() {
    let log: Log = Arc::default();
    let result = Session::start(
        FakeTerminal {
            log: Arc::clone(&log),
            fail_on: Some(EnableBracketedPaste),
        },
        &caps(true, true),
        true,
        recording_hook(&log),
    );
    assert!(result.is_err());
    assert_eq!(
        take(&log),
        [
            EnableRawMode,
            EnterAlternateScreen,
            EnableMouseCapture,
            EnableFocusReporting,
            EnableBracketedPaste,
            DisableBracketedPaste,
            DisableFocusReporting,
            DisableMouseCapture,
            LeaveAlternateScreen,
            DisableRawMode,
            ShowCursor
        ]
        .map(Step::Cmd)
    );
}

#[test]
fn ac3_restore_continues_after_a_failing_command() {
    let log: Log = Arc::default();
    let mut session = Session::start(
        FakeTerminal {
            log: Arc::clone(&log),
            fail_on: Some(LeaveAlternateScreen),
        },
        &caps(false, false),
        false,
        recording_hook(&log),
    )
    .expect("set-up does not leave the alternate screen");
    take(&log);
    assert_eq!(session.finish(Ending::Normal), 0);
    assert_eq!(
        commands(&log),
        [
            DisableBracketedPaste,
            LeaveAlternateScreen,
            DisableRawMode,
            ShowCursor
        ]
    );
}

#[test]
fn ac3_restore_runs_even_when_the_recovery_hook_panics() {
    let log: Log = Arc::default();
    let mut session = Session::start(
        FakeTerminal {
            log: Arc::clone(&log),
            fail_on: None,
        },
        &caps(false, false),
        false,
        Box::new(|| panic!("the recovery hook fails")),
    )
    .expect("the fake terminal accepts every command");
    take(&log);
    assert_eq!(session.finish(Ending::Sigterm), 143);
    assert_eq!(
        commands(&log),
        [
            DisableBracketedPaste,
            LeaveAlternateScreen,
            DisableRawMode,
            ShowCursor
        ]
    );
}

#[test]
fn ac3_dropping_an_unfinished_session_restores_without_recovery() {
    let (session, log) = start(true, true, true);
    take(&log);
    drop(session);
    assert_eq!(
        take(&log),
        [
            PopKittyFlags,
            DisableBracketedPaste,
            DisableFocusReporting,
            DisableMouseCapture,
            LeaveAlternateScreen,
            DisableRawMode,
            ShowCursor
        ]
        .map(Step::Cmd)
    );
}

// AC4 (D044), AC11 (D044, D063): recovery first, then restore; SIGINT only restores.

#[test]
fn ac4_ac11_recovery_runs_before_restore_on_sighup_sigterm_and_panic() {
    for ending in [Ending::Sighup, Ending::Sigterm, Ending::Panic] {
        let (mut session, log) = start(true, true, true);
        take(&log);
        session.finish(ending);
        let mut expected = vec![Step::Recovery];
        expected.extend(FULL_RESTORE.map(Step::Cmd));
        assert_eq!(*lock(&log), expected, "{ending:?}");
    }
}

#[test]
fn ac4_sigint_and_normal_exit_only_restore() {
    for ending in [Ending::Sigint, Ending::Normal] {
        let (mut session, log) = start(true, true, true);
        take(&log);
        session.finish(ending);
        assert_eq!(*lock(&log), FULL_RESTORE.map(Step::Cmd), "{ending:?}");
    }
}

#[test]
fn ac4_scenario_sigterm_with_unsaved_edits_calls_hook_and_restores() {
    let (mut session, log) = start(true, true, true);
    take(&log);
    session.finish(ending_for_signal(SIGTERM).expect("SIGTERM ends mend"));
    let steps = lock(&log);
    assert_eq!(steps[0], Step::Recovery);
    assert!(steps.contains(&Step::Cmd(DisableRawMode)));
}

// AC5 (D044): no Ctrl+Z handler.

#[test]
fn ac5_only_hup_int_and_term_are_handled_so_suspend_is_not() {
    assert_eq!(ending_for_signal(SIGHUP), Some(Ending::Sighup));
    assert_eq!(ending_for_signal(SIGINT), Some(Ending::Sigint));
    assert_eq!(ending_for_signal(SIGTERM), Some(Ending::Sigterm));
    // SIGTSTP is 18 on macOS and 20 on Linux; no other signal number is handled.
    for signal in (0..=64).filter(|s| ![SIGHUP, SIGINT, SIGTERM].contains(s)) {
        assert_eq!(ending_for_signal(signal), None, "signal {signal}");
    }
}

// AC6 (D037): no mouse command with mouse = false.

#[test]
fn ac6_no_mouse_command_with_mouse_false() {
    let mouse = config("mouse = false\n").mouse;
    let (mut session, log) = start(true, true, mouse);
    session.finish(Ending::Normal);
    let c = commands(&log);
    assert!(!c.contains(&EnableMouseCapture));
    assert!(!c.contains(&DisableMouseCapture));
    assert!(c.contains(&EnterAlternateScreen));
}

// AC7 (D030): the background query.

#[test]
fn ac7_background_is_queried_without_theme_and_classified() {
    let cases = [
        (Some(Rgb(0, 0, 0)), Some(Background::Dark)),
        (Some(Rgb(255, 255, 255)), Some(Background::Light)),
        (None, None),
    ];
    for (answer, expected) in cases {
        let mut probe = FakeProbe {
            answer,
            ..FakeProbe::default()
        };
        let got = gather(&config(""), &env(None, None), &mut probe);
        assert_eq!(probe.background_calls.len(), 1);
        assert_eq!(got.background, expected);
    }
}

#[test]
fn ac7_no_query_when_theme_is_set() {
    let mut probe = FakeProbe {
        answer: Some(Rgb(255, 255, 255)),
        ..FakeProbe::default()
    };
    let got = gather(&config("theme = \"Nord\"\n"), &env(None, None), &mut probe);
    assert!(probe.background_calls.is_empty());
    assert_eq!(got.background, None);
}

// AC8 (D036, D058, D060, D063): the capabilities and their fallbacks.

#[test]
fn ac8_capabilities_are_gathered() {
    let mut probe = FakeProbe {
        kitty: true,
        answer: Some(Rgb(0, 0, 0)),
        terminfo: Terminfo {
            smulx: true,
            setulc: false,
        },
        ..FakeProbe::default()
    };
    let got = gather(
        &config(""),
        &env(None, Some("/tmp/tmux-501/default,1,0")),
        &mut probe,
    );
    assert!(got.kitty_keyboard);
    assert_eq!(got.background, Some(Background::Dark));
    assert!(got.terminfo.smulx);
    assert!(!got.terminfo.setulc);
    assert!(got.tmux);
    assert!(got.focus_reporting);
}

#[test]
fn ac8_missing_capabilities_are_reported_as_missing() {
    let mut probe = FakeProbe::default();
    let got = gather(&config(""), &env(None, None), &mut probe);
    assert!(!got.kitty_keyboard && !got.tmux);
    assert_eq!(got.background, None);
    assert!(!got.terminfo.smulx && !got.terminfo.setulc);
}

#[test]
fn ac8_background_falls_back_to_colorfgbg_then_dark() {
    let mut c = caps(false, false);
    assert_eq!(
        c.effective_background(&env(Some("0;15"), None)),
        Background::Light
    );
    assert_eq!(
        c.effective_background(&env(Some("15;0"), None)),
        Background::Dark
    );
    assert_eq!(c.effective_background(&env(None, None)), Background::Dark);
    assert_eq!(
        c.effective_background(&env(Some("junk"), None)),
        Background::Dark
    );
    // An answer wins over COLORFGBG.
    c.background = Some(Background::Dark);
    assert_eq!(
        c.effective_background(&env(Some("0;15"), None)),
        Background::Dark
    );
    c.background = Some(Background::Light);
    assert_eq!(
        c.effective_background(&env(Some("15;0"), None)),
        Background::Light
    );
}

#[test]
fn ac8_no_focus_reporting_means_no_refresh_on_focus() {
    assert!(caps(false, true).refresh_on_focus());
    assert!(!caps(false, false).refresh_on_focus());
}

// AC9 (D036): kitty whenever supported.

#[test]
fn ac9_kitty_enabled_when_supported_and_not_otherwise() {
    let (_s, log) = start(true, false, false);
    assert!(commands(&log).contains(&PushKittyFlags));
    let (_s, log) = start(false, true, true);
    assert!(!commands(&log).contains(&PushKittyFlags));
}

// AC10 (D044, D063): exit codes.

#[test]
fn ac10_exit_codes_per_ending() {
    assert_eq!(Ending::Sighup.exit_code(), 129);
    assert_eq!(Ending::Sigint.exit_code(), 130);
    assert_eq!(Ending::Sigterm.exit_code(), 143);
    assert_eq!(Ending::Panic.exit_code(), 101);
}

#[test]
fn ac10_finish_returns_the_endings_code() {
    for ending in [
        Ending::Sighup,
        Ending::Sigint,
        Ending::Sigterm,
        Ending::Panic,
    ] {
        let (mut session, _log) = start(false, false, true);
        assert_eq!(session.finish(ending), ending.exit_code());
    }
}

#[test]
fn ac10_a_later_ending_returns_the_first_endings_code() {
    let (mut session, _log) = start(false, false, true);
    assert_eq!(session.finish(Ending::Sigterm), 143);
    assert_eq!(session.finish(Ending::Panic), 143);
}

// AC12 (D030, D063): the 200 ms timeout.

#[test]
fn ac12_background_query_waits_at_most_200_ms() {
    assert_eq!(BACKGROUND_QUERY_TIMEOUT, Duration::from_millis(200));
    let mut probe = FakeProbe::default();
    gather(&config(""), &env(None, None), &mut probe);
    assert_eq!(probe.background_calls, [Duration::from_millis(200)]);
}

// AC13 (D049, D063): bracketed paste always on at start and off on every restore.

#[test]
fn ac13_bracketed_paste_is_enabled_at_start_and_disabled_on_every_restore() {
    for ending in [
        Ending::Normal,
        Ending::Sighup,
        Ending::Sigterm,
        Ending::Sigint,
        Ending::Panic,
    ] {
        let (mut session, log) = start(false, false, false);
        assert!(commands(&log).contains(&EnableBracketedPaste));
        take(&log);
        session.finish(ending);
        assert_eq!(
            commands(&log)
                .iter()
                .filter(|c| **c == DisableBracketedPaste)
                .count(),
            1,
            "{ending:?}"
        );
    }
}

// AC15 (D058, D060, D063): focus reporting on every terminal, without a query.

#[test]
fn ac15_focus_reporting_is_gathered_as_on_for_every_terminal() {
    for e in [
        env(None, None),
        env(Some("15;0"), Some("/tmp/tmux-501/default,1,0")),
        Env {
            term: Some("dumb".to_string()),
            ..Env::default()
        },
    ] {
        let got = gather(&config(""), &e, &mut FakeProbe::default());
        assert!(got.focus_reporting, "{e:?}");
        assert!(got.refresh_on_focus(), "{e:?}");
    }
}

#[test]
fn ac15_session_opened_from_the_gathered_capabilities_enables_focus_reporting() {
    let log: Log = Arc::default();
    let (got, _session) = open(
        &config(""),
        &env(None, None),
        &mut FakeProbe::default(),
        FakeTerminal {
            log: Arc::clone(&log),
            fail_on: None,
        },
        recording_hook(&log),
    )
    .expect("the fake terminal accepts every command");
    assert!(got.focus_reporting);
    assert_eq!(
        commands(&log),
        [
            EnableRawMode,
            EnterAlternateScreen,
            EnableMouseCapture,
            EnableFocusReporting,
            EnableBracketedPaste
        ]
    );
}

#[test]
fn ac6_ac9_opened_session_follows_the_configuration_and_the_probe() {
    let log: Log = Arc::default();
    let mut probe = FakeProbe {
        kitty: true,
        ..FakeProbe::default()
    };
    let (got, _session) = open(
        &config("mouse = false\n"),
        &env(None, None),
        &mut probe,
        FakeTerminal {
            log: Arc::clone(&log),
            fail_on: None,
        },
        recording_hook(&log),
    )
    .expect("the fake terminal accepts every command");
    assert!(got.kitty_keyboard);
    assert_eq!(
        commands(&log),
        [
            EnableRawMode,
            EnterAlternateScreen,
            EnableFocusReporting,
            EnableBracketedPaste,
            PushKittyFlags
        ]
    );
}

// AC17 of S047 (D063): the cursor shape goes through the same terminal commands as the set-up and
// the restore, and every ending puts the user's shape back.

#[test]
fn ac17_the_bar_and_the_user_shape_go_through_the_terminal_commands() {
    let (mut session, log) = start(true, true, true);
    take(&log);
    session
        .set_cursor_shape(CursorShape::Bar)
        .expect("the fake accepts");
    assert_eq!(commands(&log), [BarCursor]);
    take(&log);
    session
        .set_cursor_shape(CursorShape::Bar)
        .expect("the fake accepts");
    assert!(
        commands(&log).is_empty(),
        "the shape is set only when it changes"
    );
    session
        .set_cursor_shape(CursorShape::User)
        .expect("the fake accepts");
    assert_eq!(commands(&log), [UserCursorShape]);
}

#[test]
fn ac17_a_normal_end_puts_the_user_shape_back() {
    let (mut session, log) = start(true, true, true);
    session
        .set_cursor_shape(CursorShape::Bar)
        .expect("the fake accepts");
    take(&log);
    session.finish(Ending::Normal);
    let mut expected = vec![UserCursorShape];
    expected.extend(FULL_RESTORE);
    assert_eq!(commands(&log), expected);
}

#[test]
fn ac17_a_dropped_session_puts_the_user_shape_back() {
    let (mut session, log) = start(false, false, false);
    session
        .set_cursor_shape(CursorShape::Bar)
        .expect("the fake accepts");
    take(&log);
    drop(session);
    assert_eq!(commands(&log).first(), Some(&UserCursorShape));
}

#[test]
fn ac17_the_user_shape_already_back_is_not_sent_again_at_the_end() {
    let (mut session, log) = start(true, true, true);
    session
        .set_cursor_shape(CursorShape::Bar)
        .expect("the fake accepts");
    session
        .set_cursor_shape(CursorShape::User)
        .expect("the fake accepts");
    take(&log);
    session.finish(Ending::Normal);
    assert_eq!(commands(&log), FULL_RESTORE);
}

#[test]
fn ac17_an_ended_session_changes_no_shape() {
    let (mut session, log) = start(true, true, true);
    session.finish(Ending::Normal);
    take(&log);
    session
        .set_cursor_shape(CursorShape::Bar)
        .expect("an ended session accepts and ignores");
    assert!(commands(&log).is_empty());
}
