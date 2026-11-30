//! The real terminal: the session's commands as crossterm writes them to an output (S045; D036,
//! D044, D049, D063). Raw mode is a setting of the terminal device, not bytes in the output, so it
//! goes through an injected switch; everything else is written and flushed one command at a time,
//! which keeps the order of the two testable against a byte buffer.

use std::io::{self, Write};

use crossterm::cursor::SetCursorStyle;
use crossterm::event::{
    DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
    EnableFocusChange, EnableMouseCapture, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::{cursor, execute, terminal};

use super::{Command, TerminalOps};

/// Turns raw mode on (`true`) or off (`false`).
pub type RawModeSwitch = Box<dyn FnMut(bool) -> io::Result<()> + Send>;

/// The kitty keyboard flags mend pushes: disambiguation only, without alternate keys or event
/// types, so only key presses arrive, in one form (AC14; D036, D063).
pub const KITTY_FLAGS: KeyboardEnhancementFlags =
    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES;

/// A [`TerminalOps`] that writes crossterm's escape sequences to `out` and flushes each one, and
/// switches raw mode through `raw_mode`.
pub struct CrosstermTerminal<W: Write> {
    out: W,
    raw_mode: RawModeSwitch,
}

impl<W: Write> CrosstermTerminal<W> {
    /// A terminal writing to `out`, switching raw mode with `raw_mode`.
    pub fn new(out: W, raw_mode: RawModeSwitch) -> Self {
        CrosstermTerminal { out, raw_mode }
    }
}

impl CrosstermTerminal<io::Stdout> {
    /// The process's terminal: standard output and crossterm's raw mode.
    pub fn stdout() -> Self {
        Self::new(
            io::stdout(),
            Box::new(|on| {
                if on {
                    terminal::enable_raw_mode()
                } else {
                    terminal::disable_raw_mode()
                }
            }),
        )
    }
}

impl<W: Write> TerminalOps for CrosstermTerminal<W> {
    fn apply(&mut self, command: Command) -> io::Result<()> {
        // `execute!` flushes after each command, so the bytes reach the terminal before a later
        // raw-mode switch.
        let out = &mut self.out;
        match command {
            Command::EnableRawMode => (self.raw_mode)(true),
            Command::DisableRawMode => (self.raw_mode)(false),
            Command::EnterAlternateScreen => execute!(out, EnterAlternateScreen),
            Command::LeaveAlternateScreen => execute!(out, LeaveAlternateScreen),
            Command::EnableMouseCapture => execute!(out, EnableMouseCapture),
            Command::DisableMouseCapture => execute!(out, DisableMouseCapture),
            Command::EnableFocusReporting => execute!(out, EnableFocusChange),
            Command::DisableFocusReporting => execute!(out, DisableFocusChange),
            Command::EnableBracketedPaste => execute!(out, EnableBracketedPaste),
            Command::DisableBracketedPaste => execute!(out, DisableBracketedPaste),
            Command::PushKittyFlags => execute!(out, PushKeyboardEnhancementFlags(KITTY_FLAGS)),
            Command::PopKittyFlags => execute!(out, PopKeyboardEnhancementFlags),
            Command::ShowCursor => execute!(out, cursor::Show),
            Command::BarCursor => execute!(out, SetCursorStyle::BlinkingBar),
            Command::UserCursorShape => execute!(out, SetCursorStyle::DefaultUserShape),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex, MutexGuard};

    use std::path::Path;

    use mend_core::config::parse_config;

    use super::super::{Capabilities, Ending, Probe, Session, open};
    use super::*;
    use crate::ui::colors::{Env, Rgb, Terminfo};

    /// What reached the terminal, in order: flushed bytes and raw-mode switches.
    #[derive(Default)]
    struct Screen {
        flushed: Vec<u8>,
        pending: Vec<u8>,
    }

    type Shared = Arc<Mutex<Screen>>;

    fn screen(shared: &Shared) -> MutexGuard<'_, Screen> {
        shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A writer whose bytes count as sent only once flushed, like a buffered terminal.
    struct FakeOut(Shared);

    impl Write for FakeOut {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            screen(&self.0).pending.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            let mut s = screen(&self.0);
            let pending = std::mem::take(&mut s.pending);
            s.flushed.extend_from_slice(&pending);
            Ok(())
        }
    }

    fn fake() -> (CrosstermTerminal<FakeOut>, Shared) {
        let shared: Shared = Arc::default();
        let raw = Arc::clone(&shared);
        let switch: RawModeSwitch = Box::new(move |on| {
            let marker: &[u8] = if on { b"<raw on>" } else { b"<raw off>" };
            screen(&raw).flushed.extend_from_slice(marker);
            Ok(())
        });
        (
            CrosstermTerminal::new(FakeOut(Arc::clone(&shared)), switch),
            shared,
        )
    }

    fn sent(shared: &Shared) -> String {
        let s = screen(shared);
        String::from_utf8_lossy(&s.flushed).into_owned()
    }

    const MOUSE_ON: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1015h\x1b[?1006h";
    const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1015l\x1b[?1003l\x1b[?1002l\x1b[?1000l";

    fn caps(kitty: bool, focus: bool) -> Capabilities {
        Capabilities {
            kitty_keyboard: kitty,
            focus_reporting: focus,
            ..Capabilities::default()
        }
    }

    #[test]
    fn ac14_kitty_push_writes_only_the_disambiguate_flag() {
        assert_eq!(
            KITTY_FLAGS,
            KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
        );
        let (mut terminal, shared) = fake();
        terminal
            .apply(Command::PushKittyFlags)
            .expect("the fake accepts");
        // Flags value 1 is disambiguate alone: no alternate keys (4), no event types (2).
        assert_eq!(sent(&shared), "\x1b[>1u");
    }

    #[test]
    fn ac1_writer_terminal_sets_up_in_order_and_flushes_each_command() {
        let (terminal, shared) = fake();
        let _session = Session::start(terminal, &caps(true, true), true, Box::new(|| {}))
            .expect("the fake accepts");
        assert_eq!(
            sent(&shared),
            format!("<raw on>\x1b[?1049h{MOUSE_ON}\x1b[?1004h\x1b[?2004h\x1b[>1u")
        );
        assert!(screen(&shared).pending.is_empty(), "everything is flushed");
    }

    #[test]
    fn ac2_ac13_writer_terminal_restores_in_reverse_and_shows_the_cursor() {
        let (terminal, shared) = fake();
        let mut session = Session::start(terminal, &caps(true, true), true, Box::new(|| {}))
            .expect("the fake accepts");
        screen(&shared).flushed.clear();
        session.finish(Ending::Normal);
        assert_eq!(
            sent(&shared),
            format!("\x1b[<1u\x1b[?2004l\x1b[?1004l{MOUSE_OFF}\x1b[?1049l<raw off>\x1b[?25h")
        );
    }

    #[test]
    fn ac6_writer_terminal_writes_no_mouse_sequence_with_mouse_false() {
        let (terminal, shared) = fake();
        let mut session = Session::start(terminal, &caps(false, false), false, Box::new(|| {}))
            .expect("the fake accepts");
        session.finish(Ending::Normal);
        let all = sent(&shared);
        assert!(!all.contains("\x1b[?1000"), "{all:?}");
        assert!(!all.contains("\x1b[?1006"), "{all:?}");
    }

    #[test]
    fn ac17_writer_terminal_writes_the_bar_and_the_user_shape() {
        let (mut terminal, shared) = fake();
        terminal
            .apply(Command::BarCursor)
            .expect("the fake accepts");
        // DECSCUSR: 5 is a blinking bar, 0 the shape the user set.
        assert_eq!(sent(&shared), "\x1b[5 q");
        screen(&shared).flushed.clear();
        terminal
            .apply(Command::UserCursorShape)
            .expect("the fake accepts");
        assert_eq!(sent(&shared), "\x1b[0 q");
    }

    /// A terminal that supports nothing and answers nothing.
    struct Silent;

    impl Probe for Silent {
        fn kitty_keyboard(&mut self) -> bool {
            false
        }
        fn background(&mut self, _timeout: std::time::Duration) -> Option<Rgb> {
            None
        }
        fn terminfo(&mut self) -> Terminfo {
            Terminfo::default()
        }
    }

    #[test]
    fn ac15_writer_terminal_turns_focus_reporting_on_for_every_terminal() {
        let (terminal, shared) = fake();
        let config = parse_config(Path::new("cfg/config.toml"), Some("mouse = false\n"))
            .expect("valid test configuration");
        let (_caps, mut session) = open(
            &config,
            &Env::default(),
            &mut Silent,
            terminal,
            Box::new(|| {}),
        )
        .expect("the fake accepts");
        assert_eq!(sent(&shared), "<raw on>\x1b[?1049h\x1b[?1004h\x1b[?2004h");
        screen(&shared).flushed.clear();
        session.finish(Ending::Normal);
        assert_eq!(
            sent(&shared),
            "\x1b[?2004l\x1b[?1004l\x1b[?1049l<raw off>\x1b[?25h"
        );
    }

    #[test]
    fn ac3_raw_mode_failure_is_reported() {
        let (_, shared) = fake();
        let mut terminal = CrosstermTerminal::new(
            FakeOut(shared),
            Box::new(|_| Err(io::Error::other("no tty"))),
        );
        assert!(terminal.apply(Command::EnableRawMode).is_err());
    }
}
