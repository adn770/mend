//! Terminal input in the notation of mend-core's key tables, shared by the widgets (D027).

use crossterm::event::{KeyCode as CtKey, KeyEvent, KeyModifiers};
use mend_core::keymap;

/// A terminal key as a key of the tables, `None` for keys the notation has no name for.
pub(crate) fn key_event(key: KeyEvent) -> Option<keymap::KeyEvent> {
    let mut shift = key.modifiers.contains(KeyModifiers::SHIFT);
    let code = match key.code {
        CtKey::Char(c) => keymap::KeyCode::Char(c),
        CtKey::F(n @ 1..=12) => keymap::KeyCode::F(n),
        CtKey::Up => keymap::KeyCode::Up,
        CtKey::Down => keymap::KeyCode::Down,
        CtKey::Left => keymap::KeyCode::Left,
        CtKey::Right => keymap::KeyCode::Right,
        CtKey::Home => keymap::KeyCode::Home,
        CtKey::End => keymap::KeyCode::End,
        CtKey::PageUp => keymap::KeyCode::PageUp,
        CtKey::PageDown => keymap::KeyCode::PageDown,
        CtKey::Enter => keymap::KeyCode::Enter,
        CtKey::Esc => keymap::KeyCode::Esc,
        CtKey::Tab => keymap::KeyCode::Tab,
        CtKey::BackTab => {
            shift = true;
            keymap::KeyCode::Tab
        }
        CtKey::Backspace => keymap::KeyCode::Backspace,
        CtKey::Delete => keymap::KeyCode::Delete,
        CtKey::Insert => keymap::KeyCode::Insert,
        _ => return None,
    };
    let modifiers = keymap::Modifiers {
        ctrl: key.modifiers.contains(KeyModifiers::CONTROL),
        alt: key.modifiers.contains(KeyModifiers::ALT),
        shift,
    };
    Some(keymap::KeyEvent::new(code, modifiers).normalized())
}
