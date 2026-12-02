//! How keys are written on screen: Mac symbols or the configuration notation (D070).

use super::{KeyCode, KeyEvent, KeySequence};
use crate::config::KeySymbols;

/// The notation mend writes keys in on screen; the configuration file always keeps the notation
/// of D031 (D070).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyNotation {
    /// Mac menu style: `⌃`, `⌥`, `⇧` then the key, such as `⌥⇧↓`.
    Mac,
    /// The notation of the configuration file, such as `alt+shift+down`.
    Plain,
}

impl KeyNotation {
    /// The notation the setting `symbols` chooses. `Auto` is `Mac` when `macos` is true, when
    /// `term_program` is `iTerm.app` or `Apple_Terminal`, or when `lc_terminal` is `iTerm2`, and
    /// `Plain` otherwise; `Mac` and `Plain` are taken as given.
    pub fn resolve(
        symbols: KeySymbols,
        macos: bool,
        term_program: Option<&str>,
        lc_terminal: Option<&str>,
    ) -> KeyNotation {
        match symbols {
            KeySymbols::Mac => KeyNotation::Mac,
            KeySymbols::Plain => KeyNotation::Plain,
            KeySymbols::Auto => {
                let mac_terminal = matches!(term_program, Some("iTerm.app" | "Apple_Terminal"))
                    || lc_terminal == Some("iTerm2");
                if macos || mac_terminal {
                    KeyNotation::Mac
                } else {
                    KeyNotation::Plain
                }
            }
        }
    }

    /// One key in this notation.
    pub fn key(self, key: &KeyEvent) -> String {
        match self {
            KeyNotation::Plain => key.to_string(),
            KeyNotation::Mac => mac_key(key),
        }
    }

    /// A key sequence in this notation: the keys separated by a space.
    pub fn sequence(self, keys: &KeySequence) -> String {
        keys.events()
            .iter()
            .map(|key| self.key(key))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// A key as Mac menus write it (D070): modifiers `⌃`, `⌥`, `⇧`, then the key. The keys a MacBook
/// types with `fn` are written that way, after the modifiers (D071).
fn mac_key(key: &KeyEvent) -> String {
    let m = key.modifiers;
    let mut text = String::new();
    for (on, symbol) in [(m.ctrl, '⌃'), (m.alt, '⌥'), (m.shift, '⇧')] {
        if on {
            text.push(symbol);
        }
    }
    let modified = m.ctrl || m.alt || m.shift;
    let name = match key.code {
        // D070 gives no symbol for a space or insert; they keep their names, as a blank would
        // not show, with or without modifiers. The space arm comes first: the character arms
        // below would take it.
        KeyCode::Char(' ') => "space",
        KeyCode::Char(c) if modified => return text + &c.to_uppercase().to_string(),
        KeyCode::Char(c) => return text + &c.to_string(),
        KeyCode::F(n) => return format!("{text}F{n}"),
        KeyCode::Insert => "insert",
        KeyCode::Up => "↑",
        KeyCode::Down => "↓",
        KeyCode::Left => "←",
        KeyCode::Right => "→",
        KeyCode::PageUp => "fn↑",
        KeyCode::PageDown => "fn↓",
        KeyCode::Home => "fn←",
        KeyCode::End => "fn→",
        KeyCode::Esc => "⎋",
        KeyCode::Enter => "↩",
        KeyCode::Backspace => "⌫",
        KeyCode::Delete => "fn⌫",
        KeyCode::Tab => "⇥",
    };
    text + name
}
