//! How keys are written on screen: Mac symbols or the configuration notation (D070).

use super::{KeyEvent, KeySequence};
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
        let _ = (symbols, macos, term_program, lc_terminal);
        todo!("S067")
    }

    /// One key in this notation.
    pub fn key(self, key: &KeyEvent) -> String {
        let _ = key;
        todo!("S067")
    }

    /// A key sequence in this notation: the keys separated by a space.
    pub fn sequence(self, keys: &KeySequence) -> String {
        let _ = keys;
        todo!("S067")
    }
}
