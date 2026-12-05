//! The end-to-end driver (S071, D072, D073): runs the real `mend` binary in a pseudo-terminal
//! played by a named terminal profile, and reads its screen as a grid of cells.
//!
//! The harness panics, as an assertion does, when it cannot do what a test asks: the fixture
//! cannot be made, mend cannot start, or a wait times out.
//!
//! Besides the calls the story names, a few items marked *test support* exist so that the
//! harness's own tests can check what it does: the run's folders, the bytes it sent, a shorter
//! timeout, and starting with arguments and a configuration file.
//!
//! # The smoke set and the full suite
//!
//! `cargo test --workspace` runs only a smoke set of the suites in `tests/`, one or two tests
//! for each area, all under the `iterm2` profile (D079):
//!
//! | Area | Test |
//! |---|---|
//! | start and quit | `smoke::ac10_quitting_exits_zero_and_restores_the_terminal` |
//! | review walk: next change | `smoke::ac3_alt_down_moves_to_the_next_change` |
//! | review walk: next file | `s078_ac1_review_keys::ac1_s061_9_3_alt_shift_down_opens_the_next_file` |
//! | edit and save | `smoke::ac5_an_edit_typed_and_saved_changes_the_file_and_it_stays_modified` |
//! | restore a deleted file | `demos::ac3_the_edit_scene_rewords_saves_and_restores_the_deleted_file` |
//! | history mode with the commit details | `s085_ac3_ac4_navigator::ac3_the_message_panel_holds_the_message_and_the_details_at_its_bottom` |
//! | the bands scene, played without filming | `demos::ac5_the_bands_scene_runs_from_the_scenes_table` |
//!
//! Every other test carries `#[ignore = "full e2e suite"]`; the full suite is
//! `cargo test --workspace -- --include-ignored`.

pub mod film;
mod folders;
pub mod gallery;
mod grid;
mod keys;
mod profile;
mod screen;
mod session;
mod snapshot;
#[cfg(test)]
mod tests;
mod tmux;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::test::TermSize;
use mend_core::keymap::KeySequence;
use portable_pty::PtySize;

use folders::Folders;
use session::{Session, Watch, lock};
use tmux::Tmux;

// Test support: a scene reads a fixture's files before mend starts on it (S097).
pub use folders::make_fixture;
pub use profile::{Options, Term};
pub use screen::{Attrs, Cell, Color, Cursor, CursorShape, Modes, Screen};
pub use snapshot::{Snapshot, SnapshotError};

// For `snapshot!`, which asserts with insta in the calling test.
#[doc(hidden)]
pub use insta;

/// What a pane shows while its file loads (D034).
const LOADING: &str = "loading…";

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    /// The left button.
    Left,
    /// The middle button.
    Middle,
    /// The right button.
    Right,
}

/// What a mouse event does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseKind {
    /// A button goes down.
    Down(MouseButton),
    /// A button comes up.
    Up(MouseButton),
    /// The pointer moves with a button held.
    Drag(MouseButton),
    /// The wheel turns up.
    ScrollUp,
    /// The wheel turns down.
    ScrollDown,
}

/// Modifier keys held during a mouse event, as SGR mouse reports encode them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseModifiers {
    /// Shift is held (adds 4 to the button code).
    pub shift: bool,
    /// Alt, also called meta, is held (adds 8).
    pub alt: bool,
    /// Control is held (adds 16).
    pub ctrl: bool,
}

impl MouseModifiers {
    /// No modifier.
    pub const NONE: Self = Self {
        shift: false,
        alt: false,
        ctrl: false,
    };
    /// Only shift.
    pub const SHIFT: Self = Self {
        shift: true,
        ..Self::NONE
    };
    /// Only alt.
    pub const ALT: Self = Self {
        alt: true,
        ..Self::NONE
    };
    /// Only control.
    pub const CTRL: Self = Self {
        ctrl: true,
        ..Self::NONE
    };

    /// What SGR adds to the button code for these modifiers.
    fn code(self) -> u32 {
        4 * u32::from(self.shift) + 8 * u32::from(self.alt) + 16 * u32::from(self.ctrl)
    }
}

/// A signal `Mend::signal` sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// `SIGTERM`.
    Terminate,
    /// `SIGHUP`.
    Hangup,
    /// `SIGINT`.
    Interrupt,
}

/// How mend ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exit {
    /// The exit code.
    pub code: i32,
    /// What mend wrote to standard error.
    pub stderr: String,
}

/// A running `mend` in its pseudo-terminal.
pub struct Mend {
    session: Session,
    folders: Folders,
    args: Vec<String>,
    env: BTreeMap<String, String>,
    timeout: Duration,
    profile: String,
    /// The tmux mend runs in, when the profile runs it through tmux (D074).
    tmux: Option<Tmux>,
}

impl Mend {
    /// How long a wait lasts before it fails: 10 s.
    pub const TIMEOUT: Duration = Duration::from_secs(10);
    /// How long mend must have written nothing for a wait to return: 50 ms.
    pub const QUIET: Duration = Duration::from_millis(50);

    /// Makes `fixture` (a name of `scripts/fixtures/make.py`) in a fresh folder, starts mend in
    /// it as `term` and returns once the first screen is drawn. `None`, after a message on
    /// standard error, when the machine lacks the profile's terminfo entry (the test is skipped).
    pub fn start(fixture: &str, term: Term) -> Option<Mend> {
        Mend::start_with(fixture, term, Options::new())
    }
    /// Test support: as [`Mend::start`], with the test's arguments and configuration file.
    pub fn start_with(fixture: &str, term: Term, options: Options) -> Option<Mend> {
        if let Some(reason) = term.skip_reason() {
            // Straight to standard error: libtest captures `eprintln!` and shows it only for a
            // failed test, and a skipped test passes.
            let _ = writeln!(std::io::stderr(), "{reason}");
            return None;
        }
        let binary = folders::mend_binary();
        let folders = Folders::create();
        folders::make_fixture(fixture, &folders.repo);
        if let Some(text) = folders::run_config(&term, options.config.as_deref()) {
            folders::write_config(&folders, &text);
        }
        let env = folders::environment(&folders, &term);
        let mut args = vec!["--clipboard".to_string(), "terminal".to_string()];
        args.extend(options.args.iter().cloned());
        let mut mend = Mend::launch(&binary, folders, &term, args, env);
        mend.wait_first_screen();
        Some(mend)
    }

    /// Waits for the first screen, then finds tmux's server when mend runs through tmux.
    fn wait_first_screen(&mut self) {
        // tmux keeps the last row for its status line, below mend's screen.
        let below = u16::from(self.tmux.is_some());
        self.wait_until("the first screen", |screen| {
            first_screen_drawn(screen, below)
        });
        if let Some(tmux) = &mut self.tmux {
            tmux.find_server();
        }
    }

    /// Starts `program` in `folders` as `term`, through tmux when the profile says so, without
    /// waiting for anything.
    fn launch(
        program: &Path,
        folders: Folders,
        term: &Term,
        args: Vec<String>,
        env: BTreeMap<String, String>,
    ) -> Mend {
        let tmux = term
            .tmux_run()
            .map(|command| Tmux::new(command, &folders.root));
        let session = match &tmux {
            None => session::spawn(program, &folders, term, &args, &env),
            Some(tmux) => {
                let (tmux_program, line) = tmux.command_line(program, &args, &folders.stderr);
                session::spawn(&tmux_program, &folders, term, &line, &env)
            }
        };
        Mend {
            session,
            folders,
            args,
            env,
            timeout: Mend::TIMEOUT,
            profile: term.name().to_string(),
            tmux,
        }
    }

    /// Test support: starts mend again, as `term`, in the folders of this run (its home, state
    /// and repository) once this one has ended, and returns once the first screen is drawn.
    pub fn restart(mut self, term: Term) -> Mend {
        // The folders outlive this run: dropping it below must not remove them.
        let folders = self.folders.hand_over();
        let args = std::mem::take(&mut self.args);
        let timeout = self.timeout;
        drop(self);
        let env = folders::environment(&folders, &term);
        let mut mend = Mend::launch(&folders::mend_binary(), folders, &term, args, env);
        mend.timeout = timeout;
        mend.wait_first_screen();
        mend
    }

    /// The name of the terminal profile mend runs as.
    pub fn profile(&self) -> &str {
        &self.profile
    }

    /// Test support: the fixture's repository folder, where mend runs.
    pub fn repo(&self) -> &Path {
        &self.folders.repo
    }
    /// Test support: the run's `HOME`.
    pub fn home(&self) -> &Path {
        &self.folders.home
    }
    /// Test support: the run's `XDG_CONFIG_HOME`.
    pub fn config_home(&self) -> &Path {
        &self.folders.config_home
    }
    /// Test support: the run's `XDG_STATE_HOME`.
    pub fn state_home(&self) -> &Path {
        &self.folders.state_home
    }
    /// Test support: the run's `TMPDIR`.
    pub fn tmpdir(&self) -> &Path {
        &self.folders.tmpdir
    }
    /// Test support: the arguments mend was started with.
    pub fn args(&self) -> &[String] {
        &self.args
    }
    /// Test support: the whole environment the harness gave mend.
    pub fn env(&self) -> &BTreeMap<String, String> {
        &self.env
    }
    /// Test support: every byte the harness has written to mend so far, replies to its queries
    /// and input.
    pub fn sent(&self) -> Vec<u8> {
        lock(&self.session.shared.state).sent.clone()
    }
    /// Test support: mend's process id.
    pub fn pid(&self) -> Option<u32> {
        self.session.pid
    }
    /// Test support: sets how long a wait lasts before it fails.
    pub fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }
    /// Presses a key or a sequence in the notation of S031.
    pub fn press(&mut self, keys: &str) {
        let sequence = KeySequence::parse(keys).unwrap_or_else(|e| panic!("press({keys:?}): {e}"));
        let encoding = keys::Encoding::of(*lock(&self.session.shared.state).emulator.mode());
        let bytes: Vec<u8> = sequence
            .events()
            .iter()
            .flat_map(|key| keys::encode(key, encoding))
            .collect();
        self.input(bytes);
    }
    /// Types text as typed.
    pub fn type_text(&mut self, text: &str) {
        self.input(text.as_bytes().to_vec());
    }
    /// Pastes text as a bracketed paste.
    pub fn paste(&mut self, text: &str) {
        let mode = *lock(&self.session.shared.state).emulator.mode();
        // A terminal brackets a paste only when the program asked it to.
        let bytes = if mode.contains(TermMode::BRACKETED_PASTE) {
            format!("\x1b[200~{text}\x1b[201~")
        } else {
            text.to_string()
        };
        self.input(bytes.into_bytes());
    }
    /// Sends a mouse event at `col`, `row`, both from 0, as SGR reports.
    pub fn mouse(&mut self, kind: MouseKind, col: u16, row: u16) {
        self.mouse_with(kind, MouseModifiers::NONE, col, row);
    }
    /// Sends a mouse event with modifier keys held; as [`Mend::mouse`] otherwise.
    pub fn mouse_with(&mut self, kind: MouseKind, modifiers: MouseModifiers, col: u16, row: u16) {
        let button = |b: MouseButton| match b {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
        };
        let (code, last) = match kind {
            MouseKind::Down(b) => (button(b), 'M'),
            MouseKind::Up(b) => (button(b), 'm'),
            MouseKind::Drag(b) => (32 + button(b), 'M'),
            MouseKind::ScrollUp => (64, 'M'),
            MouseKind::ScrollDown => (65, 'M'),
        };
        let report = format!(
            "\x1b[<{};{};{}{last}",
            code + modifiers.code(),
            u32::from(col) + 1,
            u32::from(row) + 1
        );
        self.input(report.into_bytes());
    }
    /// Sends focus-out (`false`) or focus-in (`true`) as the outer terminal does. Like a real
    /// terminal, it sends nothing while the program has not asked for focus reports (mode
    /// 1004), so a test that needs the report checks that it had an effect.
    pub fn focus(&mut self, focused: bool) {
        let mode = *lock(&self.session.shared.state).emulator.mode();
        if mode.contains(TermMode::FOCUS_IN_OUT) {
            let report: &[u8] = if focused { b"\x1b[I" } else { b"\x1b[O" };
            self.input(report.to_vec());
        }
    }
    /// Test support: the socket of the run's tmux server; `None` when mend does not run through
    /// tmux.
    pub fn tmux_socket(&self) -> Option<&Path> {
        self.tmux.as_ref().map(Tmux::socket)
    }
    /// Resizes the pseudo-terminal.
    pub fn resize(&mut self, columns: u16, rows: u16) {
        lock(&self.session.shared.state)
            .emulator
            .resize(TermSize::new(usize::from(columns), usize::from(rows)));
        let size = PtySize {
            rows,
            cols: columns,
            pixel_width: 0,
            pixel_height: 0,
        };
        if let Err(e) = self.session.master.resize(size) {
            panic!("cannot resize the pseudo-terminal: {e}");
        }
    }
    /// Sends a signal to mend.
    pub fn signal(&mut self, signal: Signal) {
        if let Err(e) = self.kill(signal) {
            panic!("cannot send {signal:?} to mend: {e}");
        }
    }
    /// Waits until the screen shows `text` and mend has written nothing for [`Mend::QUIET`].
    pub fn wait_for_text(&mut self, text: &str) {
        self.wait_until(&format!("the text {text:?}"), |screen| {
            screen.text().contains(text)
        });
    }
    /// Waits until the screen no longer shows `text`, then for the quiet.
    pub fn wait_for_gone(&mut self, text: &str) {
        self.wait_until(&format!("the text {text:?} to go"), |screen| {
            !screen.text().contains(text)
        });
    }
    /// Waits until `predicate` holds on the screen, then for the quiet. A timeout names the
    /// predicate by where it is written (its closure's path, holding the test's name).
    pub fn wait_for<F: Fn(&Screen) -> bool>(&mut self, predicate: F) {
        let condition = format!("the predicate {}", std::any::type_name::<F>());
        self.wait_until(&condition, predicate);
    }
    /// Test support: waits until mend has written nothing for [`Mend::QUIET`].
    pub fn settle(&mut self) {
        self.wait_until("the quiet", |_| true);
    }
    /// The screen as it is now.
    pub fn screen(&self) -> Screen {
        grid::snapshot(&lock(&self.session.shared.state).emulator)
    }
    /// The texts mend sent through OSC 52, decoded, in order.
    pub fn clipboard(&self) -> Vec<String> {
        lock(&self.session.shared.state).clipboard.clone()
    }
    /// Presses mend's quit key and waits for it to exit.
    pub fn quit(&mut self) -> Exit {
        self.press("ctrl+q");
        self.wait_exit()
    }
    /// Test support: waits for mend to exit by itself.
    pub fn wait_exit(&mut self) -> Exit {
        let deadline = Instant::now() + self.timeout;
        let ended = self.session.shared.watch(|state, now| {
            if let (Some(code), true) = (state.exit_code, state.eof) {
                Watch::Done(Ok(code))
            } else if now >= deadline {
                Watch::Done(Err(grid::snapshot(&state.emulator).text()))
            } else {
                Watch::Until(deadline)
            }
        });
        match ended {
            Ok(code) => Exit {
                code,
                stderr: self.folders.stderr(),
            },
            Err(screen) => panic!(
                "timed out after {:?} waiting for mend to exit\n--- screen ---\n{screen}",
                self.timeout
            ),
        }
    }

    /// Writes input to mend and waits until it is written, while the reader thread keeps
    /// draining mend's output; mend no longer reading it is a failure of the test.
    fn input(&mut self, bytes: Vec<u8>) {
        let shared = &self.session.shared;
        let ticket = lock(&shared.state).enqueue(bytes, true);
        let deadline = Instant::now() + self.timeout;
        let failure = shared.watch(|state, now| match &state.failed_input {
            Some((failed, e)) if *failed == ticket => Watch::Done(Some(e.clone())),
            _ if state.written >= ticket => Watch::Done(None),
            _ if now >= deadline => {
                Watch::Done(Some(format!("still writing after {:?}", self.timeout)))
            }
            _ => Watch::Until(deadline),
        });
        if let Some(e) = failure {
            panic!("cannot write to mend: {e}");
        }
    }

    /// Sends `signal` with the `kill` command: portable-pty can only kill a child, not send it
    /// any other signal, and no story names a crate (`libc`, `nix`) that would.
    /// The state's lock is held throughout, so that mend's exit cannot be recorded meanwhile and
    /// a process id the system has since given to another process is never signalled.
    fn kill(&self, signal: Signal) -> std::io::Result<()> {
        let name = match signal {
            Signal::Terminate => "TERM",
            Signal::Hangup => "HUP",
            Signal::Interrupt => "INT",
        };
        let state = lock(&self.session.shared.state);
        if state.exit_code.is_some() {
            return Err(std::io::Error::other("mend has exited"));
        }
        let pid = self
            .session
            .pid
            .ok_or_else(|| std::io::Error::other("mend has no process id"))?;
        let status = std::process::Command::new("kill")
            .args(["-s", name, &pid.to_string()])
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(format!("kill exited with {status}")))
        }
    }

    /// Waits until `holds` is true of the screen and mend has been quiet for [`Mend::QUIET`]
    /// (AC7): woken by mend's output, never sleeping for a fixed time.
    fn wait_until(&self, condition: &str, holds: impl Fn(&Screen) -> bool) {
        let deadline = Instant::now() + self.timeout;
        let failed = self.session.shared.watch(|state, now| {
            let screen = grid::snapshot(&state.emulator);
            let seen = Seen {
                held: holds(&screen),
                ended: state.eof,
                pending: state.pending(),
                last_activity: state.last_output.max(state.last_input),
            };
            match quiet_step(&seen, now, deadline) {
                Watch::Done(Ok(())) => Watch::Done(None),
                Watch::Done(Err(why)) => Watch::Done(Some((why, screen.text()))),
                Watch::Until(until) => Watch::Until(until),
            }
        });
        if let Some((why, screen)) = failed {
            let why = match why {
                WaitFailure::Ended => "mend ended while waiting".to_string(),
                WaitFailure::TimedOut => format!("timed out after {:?}", self.timeout),
            };
            panic!(
                "{why} for {condition}\n--- screen ---\n{screen}\n--- standard error ---\n{}",
                self.folders.stderr()
            );
        }
    }
}

/// What a wait sees of the screen and of mend at one moment.
#[derive(Clone, Copy, Debug)]
struct Seen {
    /// The condition holds on the screen.
    held: bool,
    /// mend's output has ended.
    ended: bool,
    /// Input the test gave is not written to mend yet.
    pending: bool,
    /// When mend last wrote, or the harness last wrote to mend.
    last_activity: Instant,
}

/// Why a wait failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaitFailure {
    /// mend's output ended without the condition holding.
    Ended,
    /// The deadline passed.
    TimedOut,
}

/// What a wait does next (AC7): it returns once the condition holds and nothing has gone either
/// way for [`Mend::QUIET`], looks again when the quiet would be reached, and fails at the
/// deadline or when mend's output has ended without the condition.
fn quiet_step(seen: &Seen, now: Instant, deadline: Instant) -> Watch<Result<(), WaitFailure>> {
    let quiet_from = seen.last_activity + Mend::QUIET;
    if seen.held && !seen.pending && (now >= quiet_from || seen.ended) {
        return Watch::Done(Ok(()));
    }
    if seen.ended && !seen.held {
        return Watch::Done(Err(WaitFailure::Ended));
    }
    if now >= deadline {
        return Watch::Done(Err(WaitFailure::TimedOut));
    }
    Watch::Until(if seen.held && !seen.pending {
        quiet_from.min(deadline)
    } else {
        deadline
    })
}

/// Whether mend's first screen is drawn: the alternate screen holds its status line, `below`
/// rows above the bottom, and no pane shows the `loading…` that stands in for a file still
/// loading (D034).
fn first_screen_drawn(screen: &Screen, below: u16) -> bool {
    let last = screen.size().1.saturating_sub(1 + below);
    screen.modes().alt_screen
        && !screen.row_text(last).is_empty()
        && !screen.text().contains(LOADING)
}

impl Drop for Mend {
    /// Waits for mend to exit, killing it after the timeout, and ends the writer thread.
    fn drop(&mut self) {
        // The test's end ends tmux's server, and with it mend and the client the harness runs.
        if let Some(tmux) = &self.tmux {
            tmux.end(self.timeout);
        }
        let shared = &self.session.shared;
        let running = lock(&shared.state).exit_code.is_none();
        // The end of a test closes the terminal mend runs in.
        if running && self.kill(Signal::Hangup).is_ok() {
            let deadline = Instant::now() + self.timeout;
            shared.watch(|state, now| {
                if state.exit_code.is_some() || now >= deadline {
                    Watch::Done(())
                } else {
                    Watch::Until(deadline)
                }
            });
        }
        if lock(&shared.state).exit_code.is_none() {
            let _ = self.session.killer.kill();
        }
        // The run's folders go when `self.folders` drops, after this.
        lock(&shared.state).close_outbox();
    }
}
