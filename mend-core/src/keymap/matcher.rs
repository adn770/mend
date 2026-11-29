//! Key sequence matching in front of the editor (D031, D033, D046, D055, D056, D061, D063).

use super::{Action, KeyEvent, Keymap};

/// The region that has the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// The file list.
    Sidebar,
    /// The left, read-only pane.
    LeftPane,
    /// The right, editable pane.
    RightPane,
}

/// The vim mode of the focused pane; the meld keymap has no modes and is always `Normal`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VimMode {
    /// Normal mode.
    Normal,
    /// Insert mode.
    Insert,
    /// Visual mode.
    Visual,
}

/// What the matcher needs to know about the screen for one key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Situation {
    /// The focused region.
    pub focus: Focus,
    /// The vim mode.
    pub mode: VimMode,
}

/// What the matcher asks its caller to do with a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// Run one of mend's actions.
    Action(Action),
    /// Pass this key to the editor, as it arrived.
    Editor(KeyEvent),
}

/// An event other than a key that discards what the matcher holds (D063).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interrupt {
    /// The focus moved to another region.
    FocusChange,
    /// A mouse click.
    MouseClick,
    /// Another file was opened.
    FileSwitch,
    /// The comparison was refreshed.
    Refresh,
}

/// The matcher's whole state, a value that can be inspected and compared (D033).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatcherState {
    /// The keys held back, as they arrived.
    pub held: Vec<KeyEvent>,
    /// The count typed so far, if any.
    pub count: Option<u32>,
}

/// The matcher: a pure state machine over key events.
#[derive(Clone, Debug)]
pub struct Matcher {
    _private: (),
}

impl Matcher {
    /// A matcher over `keymap`, with the kitty protocol off and nothing held.
    pub fn new(_keymap: &Keymap) -> Matcher {
        todo!("S034")
    }

    /// Tells the matcher whether the kitty keyboard protocol is active (D055).
    pub fn set_kitty(&mut self, _active: bool) {
        todo!("S034")
    }

    /// Feeds one key; returns what to do with it and with any keys held before it. An empty
    /// result means the key was held or ignored.
    pub fn key(&mut self, _event: KeyEvent, _situation: Situation) -> Vec<Output> {
        todo!("S034")
    }

    /// Discards what is held, and tells the caller to send the editor an `esc` (D063).
    pub fn interrupt(&mut self, _cause: Interrupt) -> Vec<Output> {
        todo!("S034")
    }

    /// The held keys and the count.
    pub fn state(&self) -> MatcherState {
        todo!("S034")
    }
}
