//! The clipboard shared by both panes: copying stores the text in mend's register, sends it to the
//! system clipboard and, for small texts, to the terminal through OSC 52; pasting inside mend
//! reads the system clipboard, or the register when there is none (S054; D033, D049, D054, D056,
//! D063). With `clipboard = "terminal"` no system clipboard is opened (S070; D073). The system
//! clipboard and the terminal are reached through traits that tests replace.

use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use edtui::clipboard::ClipboardTrait;
use mend_core::config::{ClipboardMode, Config};

/// The longest text, in bytes, copied to the terminal through OSC 52 (D049, D063).
pub const OSC52_LIMIT: usize = 100_000;

/// The system clipboard, as far as mend uses it.
pub trait SystemClipboard {
    /// The system clipboard's text; `None` when there is no system clipboard or it cannot be read.
    fn get_text(&mut self) -> Option<String>;

    /// Puts `text` on the system clipboard; does nothing when there is none.
    fn set_text(&mut self, text: &str);
}

/// Where mend writes OSC 52 sequences: the terminal.
pub trait TerminalOutput {
    /// Writes `bytes` to the terminal.
    fn write(&mut self, bytes: &[u8]);
}

/// The OSC 52 sequence that sets the terminal's clipboard to `text`:
/// `ESC ] 52 ; c ; <base64 of the text> BEL` (D063), base64 with the standard alphabet and
/// padding (D068).
pub fn osc52_sequence(text: &str) -> Vec<u8> {
    format!("\x1b]52;c;{}\x07", STANDARD.encode(text)).into_bytes()
}

/// What the clones of one [`Clipboard`] share.
struct Shared {
    /// mend's register: the last text copied.
    register: String,
    system: Box<dyn SystemClipboard>,
    terminal: Box<dyn TerminalOutput>,
}

/// mend's clipboard, shared by both panes: clones are the same clipboard.
#[derive(Clone)]
pub struct Clipboard {
    shared: Rc<RefCell<Shared>>,
}

impl Clipboard {
    /// A clipboard that copies to `system` and `terminal`.
    pub fn new(system: Box<dyn SystemClipboard>, terminal: Box<dyn TerminalOutput>) -> Clipboard {
        Clipboard {
            shared: Rc::new(RefCell::new(Shared {
                register: String::new(),
                system,
                terminal,
            })),
        }
    }

    /// The clipboard of a run with the clipboard setting `mode` (D073): with `Auto` it copies to
    /// the system clipboard `open_system` makes; with `Terminal` it never calls `open_system`, so
    /// no system clipboard is opened, written or read.
    pub fn for_mode(
        mode: ClipboardMode,
        open_system: impl FnOnce() -> Box<dyn SystemClipboard>,
        terminal: Box<dyn TerminalOutput>,
    ) -> Clipboard {
        let system = match mode {
            ClipboardMode::Auto => open_system(),
            ClipboardMode::Terminal => Box::new(NoSystemClipboard),
        };
        Clipboard::new(system, terminal)
    }

    /// The clipboard of a run with the effective `config` (its `clipboard` already holds the
    /// `--clipboard` override): the only way `main` builds the clipboard (S070; D073).
    pub fn for_config(
        config: &Config,
        open_system: impl FnOnce() -> Box<dyn SystemClipboard>,
        terminal: Box<dyn TerminalOutput>,
    ) -> Clipboard {
        Clipboard::for_mode(config.clipboard, open_system, terminal)
    }

    /// The text of mend's register.
    #[cfg(test)]
    pub fn register(&self) -> String {
        self.shared.borrow().register.clone()
    }
}

impl ClipboardTrait for Clipboard {
    /// Copies `text` to the register, to the system clipboard when there is one, and to the
    /// terminal through OSC 52 when it is at most [`OSC52_LIMIT`] bytes (D049).
    fn set_text(&mut self, text: String) {
        let mut shared = self.shared.borrow_mut();
        // Without a system clipboard the register and OSC 52 still carry the copy.
        shared.system.set_text(&text);
        if text.len() <= OSC52_LIMIT {
            shared.terminal.write(&osc52_sequence(&text));
        }
        shared.register = text;
    }

    /// The system clipboard's text, or the register's when there is no system clipboard; the
    /// terminal is never asked (D049).
    fn get_text(&mut self) -> String {
        let mut shared = self.shared.borrow_mut();
        match shared.system.get_text() {
            Some(text) => text,
            None => shared.register.clone(),
        }
    }
}

/// The real system clipboard, through `arboard` (D049); `None` inside when the system has none,
/// such as on a machine reached over SSH without a display.
pub struct ArboardClipboard(Option<arboard::Clipboard>);

impl ArboardClipboard {
    /// Connects to the system clipboard, if there is one.
    pub fn new() -> ArboardClipboard {
        ArboardClipboard(arboard::Clipboard::new().ok())
    }
}

impl Default for ArboardClipboard {
    fn default() -> ArboardClipboard {
        ArboardClipboard::new()
    }
}

impl SystemClipboard for ArboardClipboard {
    fn get_text(&mut self) -> Option<String> {
        self.0.as_mut()?.get_text().ok()
    }

    fn set_text(&mut self, text: &str) {
        if let Some(clipboard) = self.0.as_mut() {
            // A system clipboard that refuses the text only loses this copy.
            let _ = clipboard.set_text(text);
        }
    }
}

/// No system clipboard, for `clipboard = "terminal"` (D073): nothing is written, and paste
/// falls back to mend's register.
struct NoSystemClipboard;

impl SystemClipboard for NoSystemClipboard {
    fn get_text(&mut self) -> Option<String> {
        None
    }

    fn set_text(&mut self, _text: &str) {}
}

/// The terminal mend runs in, reached through standard output.
pub struct StdoutTerminal;

impl TerminalOutput for StdoutTerminal {
    fn write(&mut self, bytes: &[u8]) {
        let mut out = io::stdout().lock();
        // A terminal that cannot be written to only loses the OSC 52 copy.
        let _ = out.write_all(bytes).and_then(|()| out.flush());
    }
}

#[cfg(test)]
pub(crate) mod tests;
