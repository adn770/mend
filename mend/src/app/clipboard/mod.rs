//! The clipboard shared by both panes (S054; D033, D049, D054, D056, D063). Signatures only.

use edtui::clipboard::ClipboardTrait;

/// The longest text, in bytes, copied to the terminal through OSC 52 (D049, D063).
pub const OSC52_LIMIT: usize = 100_000;

/// The system clipboard, as far as mend uses it.
pub trait SystemClipboard {
    /// The system clipboard's text; `None` when there is none or it cannot be read.
    fn get_text(&mut self) -> Option<String>;

    /// Puts `text` on the system clipboard; does nothing when there is none.
    fn set_text(&mut self, text: &str);
}

/// Where mend writes OSC 52 sequences: the terminal.
pub trait TerminalOutput {
    /// Writes `bytes` to the terminal.
    fn write(&mut self, bytes: &[u8]);
}

/// The OSC 52 sequence that sets the terminal's clipboard to `text` (D063).
pub fn osc52_sequence(_text: &str) -> Vec<u8> {
    todo!("S054")
}

/// mend's clipboard, shared by both panes: clones are the same clipboard.
#[derive(Clone)]
pub struct Clipboard;

impl Clipboard {
    /// A clipboard that copies to `system` and `terminal`.
    pub fn new(_system: Box<dyn SystemClipboard>, _terminal: Box<dyn TerminalOutput>) -> Clipboard {
        todo!("S054")
    }

    /// The text of mend's register.
    #[cfg(test)]
    pub fn register(&self) -> String {
        todo!("S054")
    }
}

impl ClipboardTrait for Clipboard {
    fn set_text(&mut self, _text: String) {
        todo!("S054")
    }

    fn get_text(&mut self) -> String {
        todo!("S054")
    }
}

#[cfg(test)]
pub(crate) mod tests;
