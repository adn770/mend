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
    let section = match name {
        KeymapName::Meld => KeySection::Meld,
        KeymapName::Vim => KeySection::VimNormal,
    };
    let listing = keymap
        .table(section)
        .map(|table| table.listing())
        .unwrap_or_default();
    let key_of = |action: Action| {
        let binding = listing
            .iter()
            .filter(|l| l.context == Context::Comparison)
            .flat_map(|l| &l.bindings)
            .find(|b| b.action == Some(action) && !b.kitty_only)
            .map(|b| b.keys.to_string());
        binding.or_else(|| {
            listing
                .iter()
                .flat_map(|l| &l.commands)
                .find(|c| c.actions == [action])
                .map(|c| c.name.clone())
        })
    };
    HINTS
        .iter()
        .filter_map(|&(action, word)| key_of(action).map(|key| format!("{key} {word}")))
        .collect::<Vec<_>>()
        .join(SEPARATOR)
}
