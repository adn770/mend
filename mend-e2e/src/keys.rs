//! The bytes a terminal sends for a key (D031, D072): the legacy encoding, or the kitty keyboard
//! protocol's with its first flag (disambiguate escape codes), the only one mend pushes.

use alacritty_terminal::term::TermMode;
use mend_core::keymap::{KeyCode, KeyEvent, Modifiers};

const ESC: u8 = 0x1b;

/// How the terminal currently encodes keys.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Encoding {
    /// The kitty protocol is active.
    pub kitty: bool,
    /// The cursor keys are in application mode (`DECCKM`).
    pub app_cursor: bool,
}

impl Encoding {
    /// The encoding of a terminal in `mode`: the kitty protocol's while the program has flags
    /// pushed, the legacy one otherwise.
    pub(crate) fn of(mode: TermMode) -> Encoding {
        Encoding {
            kitty: mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL),
            app_cursor: mode.contains(TermMode::APP_CURSOR),
        }
    }
}

/// The bytes the terminal sends for `key`.
pub(crate) fn encode(key: &KeyEvent, encoding: Encoding) -> Vec<u8> {
    let m = key.modifiers;
    match key.code {
        KeyCode::Char(c) => char_key(c, m, encoding.kitty),
        KeyCode::Enter => text_like(13, b'\r', m, encoding.kitty),
        KeyCode::Tab if m.shift && !m.ctrl && !m.alt && !encoding.kitty => b"\x1b[Z".to_vec(),
        KeyCode::Tab => text_like(9, b'\t', m, encoding.kitty),
        KeyCode::Backspace => text_like(127, 0x7f, m, encoding.kitty),
        KeyCode::Esc if encoding.kitty => csi_u(27, m),
        KeyCode::Esc => alt_prefixed(m, &[ESC]),
        KeyCode::Up => cursor_key(b'A', m, encoding.app_cursor),
        KeyCode::Down => cursor_key(b'B', m, encoding.app_cursor),
        KeyCode::Right => cursor_key(b'C', m, encoding.app_cursor),
        KeyCode::Left => cursor_key(b'D', m, encoding.app_cursor),
        KeyCode::Home => cursor_key(b'H', m, encoding.app_cursor),
        KeyCode::End => cursor_key(b'F', m, encoding.app_cursor),
        KeyCode::Insert => tilde(2, m),
        KeyCode::Delete => tilde(3, m),
        KeyCode::PageUp => tilde(5, m),
        KeyCode::PageDown => tilde(6, m),
        KeyCode::F(n @ 1..=4) => cursor_key(b"PQRS"[usize::from(n - 1)], m, true),
        KeyCode::F(n) => tilde(function_number(n), m),
    }
}

/// The kitty and xterm modifier parameter: 1 plus shift 1, alt 2, ctrl 4.
fn modifier_param(m: Modifiers) -> u8 {
    1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.ctrl)
}

fn has_modifiers(m: Modifiers) -> bool {
    m.ctrl || m.alt || m.shift
}

/// `CSI <code> u`, or `CSI <code> ; <modifiers> u` with modifiers.
fn csi_u(code: u32, m: Modifiers) -> Vec<u8> {
    if has_modifiers(m) {
        format!("\x1b[{code};{}u", modifier_param(m)).into_bytes()
    } else {
        format!("\x1b[{code}u").into_bytes()
    }
}

fn alt_prefixed(m: Modifiers, bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 1);
    if m.alt {
        out.push(ESC);
    }
    out.extend_from_slice(bytes);
    out
}

/// A character key: text as typed, unless ctrl or alt is held.
fn char_key(c: char, m: Modifiers, kitty: bool) -> Vec<u8> {
    let typed = if m.shift { upper(c) } else { c };
    if !m.ctrl && !m.alt {
        return typed.to_string().into_bytes();
    }
    if kitty {
        // The protocol reports the key's own, unshifted code with the modifiers.
        return csi_u(u32::from(lower(c)), m);
    }
    if let Some(byte) = control_byte(lower(c)).filter(|_| m.ctrl) {
        return alt_prefixed(m, &[byte]);
    }
    alt_prefixed(m, typed.to_string().as_bytes())
}

/// Enter, tab and backspace keep their legacy byte without modifiers, even in the kitty
/// protocol.
fn text_like(code: u32, legacy: u8, m: Modifiers, kitty: bool) -> Vec<u8> {
    if kitty && has_modifiers(m) {
        csi_u(code, m)
    } else {
        alt_prefixed(m, &[legacy])
    }
}

/// The arrows, home, end and F1 to F4: `CSI <final>` (`SS3 <final>` in application mode),
/// `CSI 1 ; <modifiers> <final>` with modifiers.
fn cursor_key(last: u8, m: Modifiers, ss3: bool) -> Vec<u8> {
    if has_modifiers(m) {
        format!("\x1b[1;{}{}", modifier_param(m), char::from(last)).into_bytes()
    } else if ss3 {
        vec![ESC, b'O', last]
    } else {
        vec![ESC, b'[', last]
    }
}

/// `CSI <n> ~`, or `CSI <n> ; <modifiers> ~` with modifiers.
fn tilde(n: u8, m: Modifiers) -> Vec<u8> {
    if has_modifiers(m) {
        format!("\x1b[{n};{}~", modifier_param(m)).into_bytes()
    } else {
        format!("\x1b[{n}~").into_bytes()
    }
}

/// The number of F5 to F12 in `CSI <n> ~`; mend's notation has no other function key.
fn function_number(n: u8) -> u8 {
    match n {
        5 => 15,
        6 => 17,
        7 => 18,
        8 => 19,
        9 => 20,
        10 => 21,
        11 => 23,
        12 => 24,
        _ => panic!("F{n} is not a key the terminal sends: only F1 to F12 are"),
    }
}

/// The legacy control byte of ctrl with `c`, when there is one.
fn control_byte(c: char) -> Option<u8> {
    match c {
        'a'..='z' => Some(c as u8 - b'a' + 1),
        ' ' | '@' | '2' => Some(0),
        '[' | '3' => Some(0x1b),
        '\\' | '4' => Some(0x1c),
        ']' | '5' => Some(0x1d),
        '^' | '6' => Some(0x1e),
        '_' | '/' | '7' => Some(0x1f),
        '?' | '8' => Some(0x7f),
        _ => None,
    }
}

fn upper(c: char) -> char {
    c.to_uppercase().next().unwrap_or(c)
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}
