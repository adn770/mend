//! The keys overlay: every binding of the active keymap, by context (S043; D050, D055, D063).

use crossterm::event::{KeyEvent, MouseEventKind};
use mend_core::config::KeymapName;
use mend_core::keymap::Keymap;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// One row of a section: the keys in the notation of the configuration file and the label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The keys, such as `ctrl+w l` or `:help`.
    pub keys: String,
    /// The human label, such as `next change`.
    pub label: String,
}

/// A context's heading and rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The heading: `Comparison`, `Sidebar`, `Conflicts`, `Prompts`, `Find` or `Command line`.
    pub title: &'static str,
    /// The rows, in table order.
    pub rows: Vec<Row>,
}

/// What the overlay did with a key: the key never goes on to the panes (D050, D063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The overlay took the key and stays open.
    Consumed,
    /// The overlay took the key and closed.
    Closed,
}

/// The overlay and its scroll position.
#[derive(Debug, Clone)]
pub struct KeysOverlay {
    _todo: (),
}

impl KeysOverlay {
    /// An overlay over `keymap`, the active keymap `name` with its overrides applied.
    pub fn new(keymap: &Keymap, name: KeymapName, kitty: bool) -> KeysOverlay {
        let _ = (keymap, name, kitty);
        todo!("S043")
    }

    /// The sections, in the order of the contexts; a context without rows is left out.
    pub fn sections(&self) -> &[Section] {
        todo!("S043")
    }

    /// How to close the overlay.
    pub fn close_hint(&self) -> &str {
        todo!("S043")
    }

    /// The box of the overlay on a screen of `screen`.
    pub fn frame(&self, screen: Rect) -> Rect {
        let _ = screen;
        todo!("S043")
    }

    /// The first line of the list shown, from 0.
    pub fn scroll(&self) -> usize {
        todo!("S043")
    }

    /// Takes a key: scrolls, closes, or ignores it.
    pub fn key(&mut self, key: KeyEvent, screen: Rect) -> Outcome {
        let _ = (key, screen);
        todo!("S043")
    }

    /// Takes a mouse wheel step.
    pub fn wheel(&mut self, kind: MouseEventKind, screen: Rect) {
        let _ = (kind, screen);
        todo!("S043")
    }

    /// Draws the overlay's box, centred on `screen`, into `buf`.
    pub fn render(&self, screen: Rect, buf: &mut Buffer) {
        let _ = (screen, buf);
        todo!("S043")
    }
}

#[cfg(test)]
mod tests;
