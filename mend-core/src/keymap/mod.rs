//! Key events and the key notation of the configuration and the tables (D027, D031).

use std::fmt;

/// A key, independent of any terminal library.
///
/// Every key that [`KeyEvent::parse`] produces prints back as notation that parses again. Codes
/// built by hand must keep to the same keys: a printable character other than whitespace, and
/// function keys 1 to 12 only (the converter of terminal events in the `mend` crate does so).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCode {
    /// A printable character, including space (`space`) and plus (`plus`).
    Char(char),
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    Esc,
    Tab,
    Backspace,
    Delete,
    Insert,
    /// A function key, `F(1)` to `F(12)`; other numbers are not keys of the notation.
    F(u8),
}

/// A set of modifier keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// The Control key, written `ctrl`.
    pub ctrl: bool,
    /// The Alt (Option, Meta) key, written `alt`.
    pub alt: bool,
    /// The Shift key, written `shift`.
    pub shift: bool,
}

/// A key with its modifiers; two events are the same key only if both are equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub modifiers: Modifiers,
}

/// One or more keys pressed one after the other; never empty, made by [`KeySequence::parse`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeySequence(Vec<KeyEvent>);

/// A notation error, naming the offending token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyParseError {
    kind: ErrorKind,
    token: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ErrorKind {
    UnknownModifier,
}

impl KeyParseError {
    /// The offending token of the notation: an unknown modifier or key name, the whole key when
    /// its key name is missing, or the whole text of an empty sequence or of a sequence with an
    /// empty key.
    pub fn token(&self) -> &str {
        todo!("S031")
    }
}

impl fmt::Display for KeyParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S031")
    }
}

impl std::error::Error for KeyParseError {}

impl KeyEvent {
    /// An event for `code` with `modifiers`, taken as given (see [`KeyEvent::normalized`]).
    pub fn new(code: KeyCode, modifiers: Modifiers) -> KeyEvent {
        KeyEvent { code, modifiers }
    }

    /// Parses one key such as `ctrl+shift+z`: modifiers `ctrl`, `alt` and `shift` in any order,
    /// joined with `+` to a lower-case key name. A single upper-case letter such as `G` is the
    /// same key as `shift+g` (D031, D063).
    pub fn parse(text: &str) -> Result<KeyEvent, KeyParseError> {
        todo!("S031")
    }

    /// The canonical form of an event arriving from a terminal (D063): an upper-case letter
    /// becomes its lower-case letter with shift, whether or not the shift flag came with it, and
    /// a character without case other than space drops the shift flag, since shifted symbols
    /// depend on the keyboard layout. Named keys keep their modifiers exactly.
    pub fn normalized(self) -> KeyEvent {
        todo!("S031")
    }
}

impl fmt::Display for KeyEvent {
    /// Prints the notation, modifiers in the order `ctrl`, `alt`, `shift`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S031")
    }
}

impl KeySequence {
    /// Parses keys separated by single spaces, such as `ctrl+w l` (D031). A leading, trailing
    /// or doubled space leaves an empty key, an error that names the whole text.
    pub fn parse(text: &str) -> Result<KeySequence, KeyParseError> {
        todo!("S031")
    }

    /// The keys of the sequence, in order.
    pub fn events(&self) -> &[KeyEvent] {
        todo!("S031")
    }
}

impl fmt::Display for KeySequence {
    /// Prints the keys in notation, separated by spaces.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S031")
    }
}
