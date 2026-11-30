//! The quit and keys hints at the right of the status line, taken from the active keymap so that
//! configured keys show as they are (D050; S041 note: widgets take the hint strings from the
//! keymap).

use mend_core::config::{KeySection, KeymapName};
use mend_core::keymap::{Action, Context, Keymap};

/// What the hints call the two actions (D050).
const HINTS: [(Action, &str); 2] = [(Action::Quit, "quit"), (Action::ShowKeys, "keys")];
/// What separates the two hints (D050).
const SEPARATOR: &str = " \u{b7} ";

/// `ctrl+q quit · ctrl+p keys` in the meld keymap, `:q quit · ? keys` in the vim one (D050): for
/// each action the first key of the comparison that runs it, else the first vim command that
/// runs it alone. An action with neither has no hint.
pub(super) fn quit_and_keys(keymap: &Keymap, name: KeymapName) -> String {
    todo!("S046")
}
