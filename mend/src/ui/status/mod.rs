//! The status line, the find bar, the vim command line and the prompts (S041; D014, D017, D018,
//! D050, D055, D059, D061, D063).

use crossterm::event::KeyEvent;
use mend_core::config::KeymapName;
use mend_core::keymap::VimMode;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// What the position counts after the file number (D061).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counted {
    /// `change j/m`.
    Changes,
    /// `conflict j/k`, for an unmerged file.
    Conflicts,
}

/// The position in the review: `file i/n · change j/m` (D014, D061).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// The number of the current file, from 1.
    pub file: usize,
    /// The number of files in the review.
    pub files: usize,
    /// What the second counter counts.
    pub counted: Counted,
    /// The number of the current change or conflict from 1; `None` before the first (`–`).
    pub current: Option<usize>,
    /// The number of changes or conflicts in the file.
    pub total: usize,
}

/// A message of the status line (D050).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Removed by the next key press.
    Info(String),
    /// Stays until the Esc key.
    Error(String),
}

/// What takes the whole status line while it is open (D055, D061, D063). `cursor` is the index in
/// characters of the cursor in `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bar {
    /// The find bar: `/` in the vim keymap, `find: ` in the meld keymap.
    Find {
        keymap: KeymapName,
        text: String,
        cursor: usize,
    },
    /// The vim command line, after `:`.
    Command { text: String, cursor: usize },
    /// The meld go-to-line prompt, after `line: `; shows the digits typed.
    GoToLine { digits: String },
    /// The quit prompt with `unsaved` unsaved files.
    QuitPrompt { unsaved: usize },
    /// The prompt for a file that changed on disk.
    DiskChanged { path: String },
    /// The prompt for a file that was deleted on disk.
    DiskDeleted { path: String },
}

/// The lifetime of the status line's message (D050).
#[derive(Debug, Default)]
pub struct StatusState {
    message: Option<Message>,
}

impl StatusState {
    /// A state without a message.
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows `message`, replacing the one shown.
    pub fn show(&mut self, _message: Message) {
        todo!("S041")
    }

    /// Shows `search wrapped` after a search wrapped (D059).
    pub fn search_wrapped(&mut self) {
        todo!("S041")
    }

    /// The message shown, if any.
    pub fn message(&self) -> Option<&Message> {
        todo!("S041")
    }

    /// Takes a key press: removes an information message, and an error on Esc (D050).
    pub fn key_pressed(&mut self, _key: KeyEvent) {
        todo!("S041")
    }
}

/// The status line: one row, drawn into the first row of the area it renders in.
pub struct StatusLine<'a> {
    /// The vim mode; `None` in the meld keymap.
    pub mode: Option<VimMode>,
    /// The position in the review.
    pub position: Position,
    /// The message, which replaces the context hints.
    pub message: Option<&'a Message>,
    /// The hints of the current context, such as `r restore`; empty for none.
    pub context_hints: &'a str,
    /// How to quit and list the keys, from the active keymap, such as `:q quit · ? keys`.
    pub quit_and_keys: &'a str,
    /// The find bar, command line or prompt, when one is open; it takes the whole line.
    pub bar: Option<&'a Bar>,
}

impl Widget for StatusLine<'_> {
    fn render(self, _area: Rect, _buf: &mut Buffer) {
        todo!("S041")
    }
}

#[cfg(test)]
mod tests;
