//! Key events and the key notation of the configuration and the tables (D027, D031).

use std::fmt;

mod command_line;
mod editor;
mod matcher;
mod notation;
mod table;

pub use command_line::{
    CommandLine, CommandLineError, CommandLineOutput, CommandStep, parse_command,
};
pub use matcher::{Focus, Interrupt, Matcher, MatcherState, Output, Situation, VimMode};

pub use editor::vim_editing_commands;
pub use notation::KeyNotation;

pub use table::{
    Action, ActionParseError, Binding, Command, Context, ContextListing, Keymap, KeymapError,
    Lookup, PaneScope, Table, Topic,
};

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

impl Modifiers {
    /// The same modifiers with the shift flag set to `shift`.
    fn with_shift(self, shift: bool) -> Modifiers {
        Modifiers { shift, ..self }
    }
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
    UnknownKey,
    EmptyKey,
    EmptySequence,
}

impl KeyParseError {
    fn new(kind: ErrorKind, token: &str) -> KeyParseError {
        KeyParseError {
            kind,
            token: token.to_string(),
        }
    }

    /// The offending token of the notation: an unknown modifier or key name, the whole key when
    /// its key name is missing, or the whole text of an empty sequence or of a sequence with an
    /// empty key.
    pub fn token(&self) -> &str {
        &self.token
    }
}

impl fmt::Display for KeyParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            ErrorKind::UnknownModifier => "unknown modifier",
            ErrorKind::UnknownKey => "unknown key name",
            ErrorKind::EmptyKey => "missing key name in",
            ErrorKind::EmptySequence => "empty key sequence",
        };
        write!(f, "{what} '{}'", self.token)
    }
}

impl std::error::Error for KeyParseError {}

/// The keys written by name; every other key is a single character written as itself (D063).
const NAMED_KEYS: [(&str, KeyCode); 16] = [
    ("space", KeyCode::Char(' ')),
    ("plus", KeyCode::Char('+')),
    ("enter", KeyCode::Enter),
    ("esc", KeyCode::Esc),
    ("tab", KeyCode::Tab),
    ("backspace", KeyCode::Backspace),
    ("delete", KeyCode::Delete),
    ("insert", KeyCode::Insert),
    ("home", KeyCode::Home),
    ("end", KeyCode::End),
    ("pageup", KeyCode::PageUp),
    ("pagedown", KeyCode::PageDown),
    ("up", KeyCode::Up),
    ("down", KeyCode::Down),
    ("left", KeyCode::Left),
    ("right", KeyCode::Right),
];

/// The lower-case form of an upper-case letter, if it is one with a single-character lower case.
fn lower_letter(c: char) -> Option<char> {
    if !c.is_uppercase() {
        return None;
    }
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) if l != c => Some(l),
        _ => None,
    }
}

fn parse_key_name(name: &str) -> Option<KeyCode> {
    if let Some((_, code)) = NAMED_KEYS.iter().find(|(n, _)| *n == name) {
        return Some(*code);
    }
    if let Some(digits) = name.strip_prefix('f')
        && !digits.starts_with('0')
        && digits.bytes().all(|b| b.is_ascii_digit())
        && let Ok(n) = digits.parse::<u8>()
        && (1..=12).contains(&n)
    {
        return Some(KeyCode::F(n));
    }
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c != '+' && !c.is_whitespace() && !c.is_control() => {
            Some(KeyCode::Char(c))
        }
        _ => None,
    }
}

impl KeyEvent {
    /// An event for `code` with `modifiers`, taken as given (see [`KeyEvent::normalized`]).
    pub fn new(code: KeyCode, modifiers: Modifiers) -> KeyEvent {
        KeyEvent { code, modifiers }
    }

    /// Parses one key such as `ctrl+shift+z`: modifiers `ctrl`, `alt` and `shift` in any order,
    /// joined with `+` to a lower-case key name. A single upper-case letter such as `G` is the
    /// same key as `shift+g` (D031, D063).
    pub fn parse(text: &str) -> Result<KeyEvent, KeyParseError> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let name = parts.pop().unwrap_or_default();
        let mut modifiers = Modifiers::default();
        for part in parts {
            match part {
                "ctrl" => modifiers.ctrl = true,
                "alt" => modifiers.alt = true,
                "shift" => modifiers.shift = true,
                "" => return Err(KeyParseError::new(ErrorKind::EmptyKey, text)),
                _ => return Err(KeyParseError::new(ErrorKind::UnknownModifier, part)),
            }
        }
        if name.is_empty() {
            return Err(KeyParseError::new(ErrorKind::EmptyKey, text));
        }
        let code =
            parse_key_name(name).ok_or_else(|| KeyParseError::new(ErrorKind::UnknownKey, name))?;
        Ok(KeyEvent::new(code, modifiers).fold_capital())
    }

    /// The character this key types into a line of text, such as the command line or a find
    /// bar: a character without `ctrl` or `alt` that is not a control character, upper case when
    /// it is a letter normalized with shift (D063); `None` for any other key.
    pub fn typed_char(&self) -> Option<char> {
        let m = self.modifiers;
        match self.code {
            KeyCode::Char(c) if !m.ctrl && !m.alt && !c.is_control() => {
                Some(typed_char(c, m.shift))
            }
            _ => None,
        }
    }

    /// The canonical form of an event arriving from a terminal (D063): an upper-case letter
    /// becomes its lower-case letter with shift, whether or not the shift flag came with it, and
    /// a character without case other than space drops the shift flag, since shifted symbols
    /// depend on the keyboard layout. Named keys keep their modifiers exactly.
    pub fn normalized(self) -> KeyEvent {
        let event = self.fold_capital();
        match event.code {
            KeyCode::Char(c) if c != ' ' && !c.is_lowercase() => KeyEvent {
                modifiers: event.modifiers.with_shift(false),
                ..event
            },
            _ => event,
        }
    }

    /// Writes an upper-case letter as its lower-case letter with shift, so `G` is `shift+g`.
    fn fold_capital(self) -> KeyEvent {
        match self.code {
            KeyCode::Char(c) => match lower_letter(c) {
                Some(lower) => KeyEvent {
                    code: KeyCode::Char(lower),
                    modifiers: self.modifiers.with_shift(true),
                },
                None => self,
            },
            _ => self,
        }
    }
}

impl fmt::Display for KeyEvent {
    /// Prints the notation, modifiers in the order `ctrl`, `alt`, `shift`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = self.modifiers;
        for (on, name) in [(m.ctrl, "ctrl+"), (m.alt, "alt+"), (m.shift, "shift+")] {
            if on {
                f.write_str(name)?;
            }
        }
        let name = match self.code {
            KeyCode::Char(' ') => "space",
            KeyCode::Char('+') => "plus",
            KeyCode::Char(c) => return write!(f, "{c}"),
            KeyCode::F(n) => return write!(f, "f{n}"),
            KeyCode::Up => "up",
            KeyCode::Down => "down",
            KeyCode::Left => "left",
            KeyCode::Right => "right",
            KeyCode::Home => "home",
            KeyCode::End => "end",
            KeyCode::PageUp => "pageup",
            KeyCode::PageDown => "pagedown",
            KeyCode::Enter => "enter",
            KeyCode::Esc => "esc",
            KeyCode::Tab => "tab",
            KeyCode::Backspace => "backspace",
            KeyCode::Delete => "delete",
            KeyCode::Insert => "insert",
        };
        f.write_str(name)
    }
}

impl KeySequence {
    /// Parses keys separated by single spaces, such as `ctrl+w l` (D031). A leading, trailing
    /// or doubled space leaves an empty key, an error that names the whole text.
    pub fn parse(text: &str) -> Result<KeySequence, KeyParseError> {
        if text.trim().is_empty() {
            return Err(KeyParseError::new(ErrorKind::EmptySequence, text));
        }
        text.split(' ')
            .map(|key| {
                if key.is_empty() {
                    Err(KeyParseError::new(ErrorKind::EmptyKey, text))
                } else {
                    KeyEvent::parse(key)
                }
            })
            .collect::<Result<Vec<_>, _>>()
            .map(KeySequence)
    }

    /// The keys of the sequence, in order.
    pub fn events(&self) -> &[KeyEvent] {
        &self.0
    }
}

impl fmt::Display for KeySequence {
    /// Prints the keys in notation, separated by spaces.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, event) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(" ")?;
            }
            write!(f, "{event}")?;
        }
        Ok(())
    }
}

/// The character a key types: a letter arrives normalized as lower case with shift (D063).
fn typed_char(c: char, shift: bool) -> char {
    if !shift {
        return c;
    }
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}
