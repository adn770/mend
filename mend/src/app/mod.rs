//! The terminal session: capabilities, set-up, restore on every way out, signals and panics
//! (S045; D030, D036, D037, D044, D049, D058, D060, D063). The terminal commands go through a
//! trait, so their order is tested against a fake.

pub mod capabilities;
pub mod probe;
pub mod shutdown;
pub mod terminal;

#[cfg(test)]
mod tests;

use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

use mend_core::config::Config;

pub use capabilities::{Capabilities, Probe, gather};
pub use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use crate::ui::colors::Env;
use probe::TerminalProbe;
use shutdown::{SharedSession, end_shared, install_panic_hook, install_signal_thread};
use terminal::CrosstermTerminal;

/// Gathers the capabilities and sets `terminal` up with them, the mouse as `config` says (AC1,
/// AC6, AC7, AC8, AC15). [`start_terminal`] calls it with the real probe and terminal.
pub fn open<T: TerminalOps>(
    config: &Config,
    env: &Env,
    probe: &mut dyn Probe,
    terminal: T,
    recovery: RecoveryHook,
) -> io::Result<(Capabilities, Session<T>)> {
        todo!("S045")
    }

/// Starts mend's terminal session on the process's terminal: probes it, sets it up, and installs
/// the signal thread and the panic hook that end it (D044, D065). Must be called on the main
/// thread, whose panic is the one that ends the session; the main thread then ends it through
/// [`shutdown::end_shared`] and never holds its lock across event handling.
pub fn start_terminal(
    config: &Config,
    env: &Env,
    recovery: RecoveryHook,
) -> io::Result<(Capabilities, SharedSession<CrosstermTerminal<io::Stdout>>)> {
        todo!("S045")
    }

/// One command mend gives the terminal at set-up or restore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Enter raw mode.
    EnableRawMode,
    /// Enter the alternate screen.
    EnterAlternateScreen,
    /// Capture the mouse.
    EnableMouseCapture,
    /// Ask for focus events.
    EnableFocusReporting,
    /// Turn bracketed paste on.
    EnableBracketedPaste,
    /// Push the kitty keyboard protocol flags.
    PushKittyFlags,
    /// Pop the kitty keyboard protocol flags.
    PopKittyFlags,
    /// Turn bracketed paste off.
    DisableBracketedPaste,
    /// Stop focus events.
    DisableFocusReporting,
    /// Release the mouse.
    DisableMouseCapture,
    /// Leave the alternate screen.
    LeaveAlternateScreen,
    /// Leave raw mode.
    DisableRawMode,
    /// Show the cursor.
    ShowCursor,
}

/// Where the terminal commands go: the real terminal, or a fake in tests.
pub trait TerminalOps {
    /// Carries out one command.
    fn apply(&mut self, command: Command) -> io::Result<()>;
}

/// The ways mend ends (D044).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// A normal exit.
    Normal,
    /// SIGHUP.
    Sighup,
    /// SIGTERM.
    Sigterm,
    /// SIGINT.
    Sigint,
    /// A panic.
    Panic,
}

impl Ending {
    /// The exit code: 129, 143, 130 and 101 (D063); a normal quit exits with 0 (`design/mend.md`
    /// section 6).
    pub fn exit_code(self) -> i32 {
        todo!("S045")
    }

    /// Whether the recovery hook runs before the restore: on SIGHUP, SIGTERM and a panic, not on
    /// SIGINT or a normal exit (D044).
    fn recovers(self) -> bool {
        todo!("S045")
    }
}

/// The ending a signal number causes: SIGHUP, SIGINT and SIGTERM; `None` for every other signal,
/// in particular for the suspend signal, which mend does not handle (D044).
pub fn ending_for_signal(signal: i32) -> Option<Ending> {
        todo!("S045")
    }

/// The recovery hook: writes the recovery copies (S052). It is `Send + 'static` because the signal
/// thread and the panic hook may be the ones that end the session (D065).
pub type RecoveryHook = Box<dyn FnMut() + Send + 'static>;

/// A terminal that has been set up and is put back on the first ending.
pub struct Session<T: TerminalOps> {
    terminal: T,
    recovery: RecoveryHook,
    /// The undoing command of each mode set-up enabled, in the order they were enabled.
    enabled: Vec<Command>,
    /// The first ending, once the session has ended.
    ended: Option<Ending>,
}

impl<T: TerminalOps> Session<T> {
    /// Sets the terminal up, in the order of AC1, enabling the mouse only when `mouse` is set,
    /// focus reporting and the kitty protocol only where `capabilities` say they are supported.
    pub fn start(
        mut terminal: T,
        capabilities: &Capabilities,
        mouse: bool,
        recovery: RecoveryHook,
    ) -> io::Result<Session<T>> {
        todo!("S045")
    }

    /// Ends the session: on SIGHUP, SIGTERM and a panic the recovery hook runs first, then the
    /// terminal is restored; only the first ending does anything. Returns the exit code of the
    /// first ending, which is the one that ends the process: a later ending gets that code too,
    /// whatever its own, so a signal after a normal exit still exits with 0. A session already
    /// put back by [`Drop`] has ended as [`Ending::Normal`].
    pub fn finish(&mut self, ending: Ending) -> i32 {
        todo!("S045")
    }
}
