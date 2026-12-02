//! The end-to-end driver (S071, D072, D073): runs the real `mend` binary in a pseudo-terminal
//! played by a named terminal profile, and reads its screen as a grid of cells.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

/// A named terminal profile (D072): its environment, its answers to mend's queries and its
/// size.
#[derive(Clone, Debug)]
pub struct Term;

impl Term {
    /// iTerm2: dark, truecolor, kitty keys; the default profile.
    pub fn iterm2() -> Term {
        todo!("S071")
    }
    /// iTerm2 with a light background.
    pub fn iterm2_light() -> Term {
        todo!("S071")
    }
    /// Apple's Terminal: 256 colours, no kitty keys.
    pub fn apple_terminal() -> Term {
        todo!("S071")
    }
    /// A Linux shell over SSH from iTerm2.
    pub fn ssh_linux() -> Term {
        todo!("S071")
    }
    /// tmux: no background answer, no kitty keys.
    pub fn tmux() -> Term {
        todo!("S071")
    }
    /// kitty.
    pub fn kitty() -> Term {
        todo!("S071")
    }
    /// A basic 16-colour `xterm`.
    pub fn basic16() -> Term {
        todo!("S071")
    }
    /// A terminal run with `NO_COLOR=1`.
    pub fn mono() -> Term {
        todo!("S071")
    }
    /// The eight profiles, in the order of D072's table.
    pub fn all() -> Vec<Term> {
        todo!("S071")
    }
    /// The profile's name as D072 writes it (`iterm2`, `apple_terminal`, ...).
    pub fn name(&self) -> &str {
        todo!("S071")
    }
    /// The same profile at another size, in columns and rows.
    pub fn size(self, columns: u16, rows: u16) -> Term {
        let _ = (columns, rows);
        todo!("S071")
    }
    /// The size in columns and rows.
    pub fn dimensions(&self) -> (u16, u16) {
        todo!("S071")
    }
    /// The value of one of the profile's variables: `TERM`, `COLORTERM`, `TERM_PROGRAM`,
    /// `LC_TERMINAL` or `NO_COLOR`; `None` when the profile leaves it unset.
    pub fn var(&self, name: &str) -> Option<String> {
        let _ = name;
        todo!("S071")
    }
    /// The colour the profile answers to the background query, as red, green, blue.
    pub fn background_answer(&self) -> Option<(u8, u8, u8)> {
        todo!("S071")
    }
    /// Whether the profile answers the kitty keyboard query.
    pub fn kitty_keys(&self) -> bool {
        todo!("S071")
    }
    /// The terminfo entry the profile's `TERM` names.
    pub fn terminfo_entry(&self) -> String {
        todo!("S071")
    }
    /// The same profile naming another terminfo entry; makes a profile whose entry the machine
    /// lacks.
    pub fn with_terminfo_entry(self, entry: &str) -> Term {
        let _ = entry;
        todo!("S071")
    }
    /// Why a test using this profile is skipped on this machine: the message names the profile
    /// and the missing terminfo entry; `None` when the machine has the entry.
    pub fn skip_reason(&self) -> Option<String> {
        todo!("S071")
    }
}

/// What a test gives `Mend::start_with` besides the fixture and the profile.
#[derive(Clone, Debug, Default)]
pub struct Options;

impl Options {
    /// No arguments and no configuration file.
    pub fn new() -> Options {
        todo!("S071")
    }
    /// Adds an argument for mend, after the harness's own `--clipboard terminal`.
    pub fn arg(self, argument: &str) -> Options {
        let _ = argument;
        todo!("S071")
    }
    /// The text of the configuration file mend finds in its configuration folder.
    pub fn config(self, text: &str) -> Options {
        let _ = text;
        todo!("S071")
    }
}

/// A colour of a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    /// The terminal's own colour.
    Default,
    /// One of the 256 palette entries.
    Indexed(u8),
    /// A truecolor value.
    Rgb(u8, u8, u8),
}

/// The attributes of a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Attrs {
    /// Bold.
    pub bold: bool,
    /// Dim.
    pub dim: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined, in any style.
    pub underline: bool,
    /// Foreground and background swapped.
    pub reverse: bool,
    /// Struck through.
    pub strikethrough: bool,
}

/// One cell of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The character; a space for an empty cell and for the continuation of a wide character.
    pub ch: char,
    /// The second cell of a wide character.
    pub wide_continuation: bool,
    /// The foreground.
    pub fg: Color,
    /// The background.
    pub bg: Color,
    /// The attributes.
    pub attrs: Attrs,
}

/// The shape of the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
    /// A filled block.
    Block,
    /// An underline.
    Underline,
    /// A vertical bar.
    Bar,
}

/// The cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// The column, from 0.
    pub col: u16,
    /// The row, from 0.
    pub row: u16,
    /// Its shape.
    pub shape: CursorShape,
    /// Whether it is shown.
    pub visible: bool,
}

/// The terminal's modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    /// The alternate screen is active.
    pub alt_screen: bool,
    /// The kitty keyboard flags at the top of the stack; 0 when none are pushed.
    pub kitty_flags: u8,
    /// Any mouse reporting mode is on.
    pub mouse_reporting: bool,
    /// Bracketed paste is on.
    pub bracketed_paste: bool,
}

/// A copy of the screen at one moment.
#[derive(Clone, Debug)]
pub struct Screen;

impl Screen {
    /// Columns and rows.
    pub fn size(&self) -> (u16, u16) {
        todo!("S071")
    }
    /// The cell at `col`, `row`, both from 0; `None` outside the screen.
    pub fn cell(&self, col: u16, row: u16) -> Option<Cell> {
        let _ = (col, row);
        todo!("S071")
    }
    /// Every cell, row by row.
    pub fn cells(&self) -> &[Cell] {
        todo!("S071")
    }
    /// One row as text: wide characters once, trailing spaces removed.
    pub fn row_text(&self, row: u16) -> String {
        let _ = row;
        todo!("S071")
    }
    /// All rows as text, joined with a newline.
    pub fn text(&self) -> String {
        todo!("S071")
    }
    /// The cursor.
    pub fn cursor(&self) -> Cursor {
        todo!("S071")
    }
    /// The terminal's modes.
    pub fn modes(&self) -> Modes {
        todo!("S071")
    }
}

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
    /// Shift is held.
    pub shift: bool,
    /// Alt is held.
    pub alt: bool,
    /// Control is held.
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
pub struct Mend;

impl Mend {
    /// How long a wait lasts before it fails: 10 s.
    pub const TIMEOUT: Duration = Duration::from_secs(10);
    /// How long mend must have written nothing for a wait to return: 50 ms.
    pub const QUIET: Duration = Duration::from_millis(50);

    /// Makes `fixture` (a name of `scripts/fixtures/make.py`) in a fresh folder, starts mend in
    /// it as `term` and returns once the first screen is drawn. `None`, after a message on
    /// standard error, when the machine lacks the profile's terminfo entry (the test is skipped).
    pub fn start(fixture: &str, term: Term) -> Option<Mend> {
        let _ = (fixture, term);
        todo!("S071")
    }
    /// As [`Mend::start`], with the test's arguments and configuration file.
    pub fn start_with(fixture: &str, term: Term, options: Options) -> Option<Mend> {
        let _ = (fixture, term, options);
        todo!("S071")
    }
    /// The fixture's repository folder, where mend runs.
    pub fn repo(&self) -> &Path {
        todo!("S071")
    }
    /// The test's `HOME`.
    pub fn home(&self) -> &Path {
        todo!("S071")
    }
    /// The test's `XDG_CONFIG_HOME`.
    pub fn config_home(&self) -> &Path {
        todo!("S071")
    }
    /// The test's `XDG_STATE_HOME`.
    pub fn state_home(&self) -> &Path {
        todo!("S071")
    }
    /// The test's `TMPDIR`.
    pub fn tmpdir(&self) -> &Path {
        todo!("S071")
    }
    /// The arguments mend was started with.
    pub fn args(&self) -> &[String] {
        todo!("S071")
    }
    /// The whole environment mend was started with.
    pub fn env(&self) -> &BTreeMap<String, String> {
        todo!("S071")
    }
    /// Every byte the harness has written to mend so far: replies to its queries and input.
    pub fn sent(&self) -> Vec<u8> {
        todo!("S071")
    }
    /// Test support: mend's process id.
    pub fn pid(&self) -> Option<u32> {
        todo!("S071")
    }
    /// Sets how long a wait lasts before it fails; for tests of the failure.
    pub fn set_timeout(&mut self, timeout: Duration) {
        let _ = timeout;
        todo!("S071")
    }
    /// Presses a key or a sequence in the notation of S031.
    pub fn press(&mut self, keys: &str) {
        let _ = keys;
        todo!("S071")
    }
    /// Types text as typed.
    pub fn type_text(&mut self, text: &str) {
        let _ = text;
        todo!("S071")
    }
    /// Pastes text as a bracketed paste.
    pub fn paste(&mut self, text: &str) {
        let _ = text;
        todo!("S071")
    }
    /// Sends a mouse event at `col`, `row`, both from 0, as SGR reports.
    pub fn mouse(&mut self, kind: MouseKind, col: u16, row: u16) {
        let _ = (kind, col, row);
        todo!("S071")
    }
    /// Sends a mouse event with modifier keys held.
    pub fn mouse_with(&mut self, kind: MouseKind, modifiers: MouseModifiers, col: u16, row: u16) {
        let _ = (kind, modifiers, col, row);
        todo!("S071")
    }
    /// Resizes the pseudo-terminal.
    pub fn resize(&mut self, columns: u16, rows: u16) {
        let _ = (columns, rows);
        todo!("S071")
    }
    /// Sends a signal to mend.
    pub fn signal(&mut self, signal: Signal) {
        let _ = signal;
        todo!("S071")
    }
    /// Waits until the screen shows `text` and mend has written nothing for [`Mend::QUIET`].
    pub fn wait_for_text(&mut self, text: &str) {
        let _ = text;
        todo!("S071")
    }
    /// Waits until the screen no longer shows `text`, then for the quiet.
    pub fn wait_for_gone(&mut self, text: &str) {
        let _ = text;
        todo!("S071")
    }
    /// Waits until `predicate` holds on the screen, then for the quiet.
    pub fn wait_for<F: Fn(&Screen) -> bool>(&mut self, predicate: F) {
        let _ = predicate;
        todo!("S071")
    }
    /// Waits until mend has written nothing for [`Mend::QUIET`].
    pub fn settle(&mut self) {
        todo!("S071")
    }
    /// The screen as it is now.
    pub fn screen(&self) -> Screen {
        todo!("S071")
    }
    /// The texts mend sent through OSC 52, decoded, in order.
    pub fn clipboard(&self) -> Vec<String> {
        todo!("S071")
    }
    /// Presses mend's quit key and waits for it to exit.
    pub fn quit(&mut self) -> Exit {
        todo!("S071")
    }
    /// Waits for mend to exit by itself.
    pub fn wait_exit(&mut self) -> Exit {
        todo!("S071")
    }
}

impl Drop for Mend {
    /// Waits for mend to exit, killing it after the timeout.
    fn drop(&mut self) {}
}
