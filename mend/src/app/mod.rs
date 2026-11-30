//! The terminal session: capabilities, set-up, restore on every way out, signals and panics
//! (S045; D030, D036, D037, D044, D049, D058, D060, D063). The terminal commands go through a
//! trait, so their order is tested against a fake.

// `refresh_on_focus` waits for S053 and `tmux` for S054; `effective_background` is read only by
// its tests.
#[allow(dead_code)]
pub mod capabilities;
pub mod clipboard;
pub mod loader;
pub mod probe;
pub mod shutdown;
pub mod startup;
pub mod state;
pub mod terminal;

#[cfg(test)]
mod test_repo;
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
    let capabilities = gather(config, env, probe);
    let session = Session::start(terminal, &capabilities, config.mouse, recovery)?;
    Ok((capabilities, session))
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
    let mut probe = TerminalProbe::new(env);
    let (capabilities, session) = open(
        config,
        env,
        &mut probe,
        CrosstermTerminal::stdout(),
        recovery,
    )?;
    let shared = Arc::new(Mutex::new(session));
    if let Err(error) = install_signal_thread(Arc::clone(&shared)) {
        // Without the signal thread a signal would leave the terminal set up, so it is undone.
        end_shared(&shared, Ending::Normal);
        return Err(error);
    }
    install_panic_hook(Arc::clone(&shared));
    Ok((capabilities, shared))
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
    /// Make the cursor a bar, for the vim keymap's insert mode (S047, D063).
    BarCursor,
    /// Put back the cursor shape the user set (crossterm's `SetCursorStyle::DefaultUserShape`).
    UserCursorShape,
}

/// The shape of the terminal cursor while mend runs (S047, D063).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorShape {
    /// The shape the user set in the terminal.
    #[default]
    User,
    /// A bar, while the focused pane is in the vim keymap's insert mode.
    Bar,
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
        match self {
            Ending::Normal => 0,
            Ending::Sighup => 129,
            Ending::Sigint => 130,
            Ending::Sigterm => 143,
            Ending::Panic => 101,
        }
    }

    /// Whether the recovery hook runs before the restore: on SIGHUP, SIGTERM and a panic, not on
    /// SIGINT or a normal exit (D044).
    fn recovers(self) -> bool {
        matches!(self, Ending::Sighup | Ending::Sigterm | Ending::Panic)
    }
}

/// The ending a signal number causes: SIGHUP, SIGINT and SIGTERM; `None` for every other signal,
/// in particular for the suspend signal, which mend does not handle (D044).
pub fn ending_for_signal(signal: i32) -> Option<Ending> {
    match signal {
        SIGHUP => Some(Ending::Sighup),
        SIGINT => Some(Ending::Sigint),
        SIGTERM => Some(Ending::Sigterm),
        _ => None,
    }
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
    /// The cursor shape last given to the terminal.
    shape: CursorShape,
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
        let plan = [
            (true, Command::EnableRawMode, Command::DisableRawMode),
            (
                true,
                Command::EnterAlternateScreen,
                Command::LeaveAlternateScreen,
            ),
            (
                mouse,
                Command::EnableMouseCapture,
                Command::DisableMouseCapture,
            ),
            (
                capabilities.focus_reporting,
                Command::EnableFocusReporting,
                Command::DisableFocusReporting,
            ),
            (
                true,
                Command::EnableBracketedPaste,
                Command::DisableBracketedPaste,
            ),
            (
                capabilities.kitty_keyboard,
                Command::PushKittyFlags,
                Command::PopKittyFlags,
            ),
        ];
        let mut enabled = Vec::new();
        for (wanted, enable, undo) in plan {
            if !wanted {
                continue;
            }
            // The undo is recorded first: a command that fails may have taken effect in part
            // (mouse capture writes five modes), and undoing a mode that is off is harmless.
            enabled.push(undo);
            if let Err(error) = terminal.apply(enable) {
                // A half set-up terminal is put back before the error is reported.
                restore(&mut terminal, &mut enabled);
                return Err(error);
            }
        }
        Ok(Session {
            terminal,
            recovery,
            enabled,
            ended: None,
            shape: CursorShape::User,
        })
    }

    /// Gives the terminal cursor `shape` (S047 AC17, D063). The bar is undone like a mode set-up
    /// enabled, so every ending puts the user's shape back; an ended session changes nothing.
    pub fn set_cursor_shape(&mut self, shape: CursorShape) -> io::Result<()> {
        if self.ended.is_some() || shape == self.shape {
            return Ok(());
        }
        match shape {
            CursorShape::Bar => {
                // As in `start`, the undo is recorded before the command that may half succeed.
                self.enabled.push(Command::UserCursorShape);
                self.shape = CursorShape::Bar;
                self.terminal.apply(Command::BarCursor)
            }
            CursorShape::User => {
                self.terminal.apply(Command::UserCursorShape)?;
                self.enabled.retain(|&c| c != Command::UserCursorShape);
                self.shape = CursorShape::User;
                Ok(())
            }
        }
    }

    /// Ends the session: on SIGHUP, SIGTERM and a panic the recovery hook runs first, then the
    /// terminal is restored; only the first ending does anything. Returns the exit code of the
    /// first ending, which is the one that ends the process: a later ending gets that code too,
    /// whatever its own, so a signal after a normal exit still exits with 0. A session already
    /// put back by [`Drop`] has ended as [`Ending::Normal`].
    pub fn finish(&mut self, ending: Ending) -> i32 {
        if let Some(first) = self.ended {
            return first.exit_code();
        }
        self.ended = Some(ending);
        if ending.recovers() {
            // A failing hook must not keep the terminal from being put back; the panic has
            // already been reported by the panic hook.
            let _ = panic::catch_unwind(AssertUnwindSafe(&mut self.recovery));
        }
        restore(&mut self.terminal, &mut self.enabled);
        ending.exit_code()
    }
}

impl<T: TerminalOps> Drop for Session<T> {
    /// A session left without `finish`, such as by an early error return, still puts the terminal
    /// back; the recovery hook does not run, as on a normal exit.
    fn drop(&mut self) {
        if self.ended.is_none() {
            self.ended = Some(Ending::Normal);
            restore(&mut self.terminal, &mut self.enabled);
        }
    }
}

/// Undoes the enabled modes in reverse and shows the cursor. The restore is best effort: a
/// command that fails must not keep the others from putting the terminal back.
fn restore(terminal: &mut impl TerminalOps, enabled: &mut Vec<Command>) {
    for undo in enabled.drain(..).rev().chain([Command::ShowCursor]) {
        let _ = terminal.apply(undo);
    }
}
