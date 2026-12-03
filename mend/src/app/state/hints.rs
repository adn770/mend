//! The hints of the status line: the quit and keys hints at its right end and the context hints
//! before them, taken from the active keymap so that configured keys show as they are (D050,
//! D063; S041 note: widgets take the hint strings from the keymap).

use mend_core::config::{KeySection, KeymapName};
use mend_core::keymap::{
    Action, Context, ContextListing, KeyCode, KeyNotation, KeySequence, Keymap,
};

/// What the hints call the two actions (D050).
const HINTS: [(Action, &str); 2] = [(Action::Quit, "quit"), (Action::ShowKeys, "keys")];
/// What separates the two hints (D050).
const SEPARATOR: &str = " \u{b7} ";

/// The context hints of the right pane: next and take (D063).
pub(super) const RIGHT_PANE: [(Context, Action, &str); 2] = [
    (Context::Comparison, Action::NextChange, "next"),
    (Context::Comparison, Action::TakeChange, "take"),
];
/// The context hints of the left pane: next and put (D063).
pub(super) const LEFT_PANE: [(Context, Action, &str); 2] = [
    (Context::Comparison, Action::NextChange, "next"),
    (Context::Comparison, Action::PutChange, "put"),
];
/// The context hints of a conflict file: side and both (D063).
pub(super) const CONFLICT: [(Context, Action, &str); 2] = [
    (Context::Conflicts, Action::CycleConflictSide, "side"),
    (Context::Conflicts, Action::TakeBoth, "both"),
];
/// The context hints of the sidebar: open and filter (D063).
pub(super) const SIDEBAR: [(Context, Action, &str); 2] = [
    (Context::Sidebar, Action::OpenFile, "open"),
    (Context::Sidebar, Action::FilterFiles, "filter"),
];
/// The context hints of the commit list: `enter` shows the diff, and the next commit, which moves
/// through the history from any region (D076).
pub(super) const COMMIT_LIST: [(Context, Action, &str); 2] = [
    (Context::Sidebar, Action::OpenFile, "diff"),
    (Context::Comparison, Action::NextCommit, "next commit"),
];
/// The sidebar's hint on a deleted file's row (D050).
pub(super) const RESTORE: (Context, Action, &str) =
    (Context::Sidebar, Action::RestoreFile, "restore");
/// The sidebar's hint on a recovered file's row (D063).
pub(super) const DISCARD: (Context, Action, &str) =
    (Context::Sidebar, Action::DiscardRecovery, "discard");

/// The listing of the table the matcher uses in the keymap `name`, which the hints are taken
/// from.
pub(super) fn listing(keymap: &Keymap, name: KeymapName) -> Vec<ContextListing> {
    let section = match name {
        KeymapName::Meld => KeySection::Meld,
        KeymapName::Vim => KeySection::VimNormal,
    };
    keymap
        .table(section)
        .map(|table| table.listing())
        .unwrap_or_default()
}

/// The first key of `context` that runs `action`, outside the kitty protocol, as a hint shows it
/// in `notation`.
fn key_in(
    listing: &[ContextListing],
    context: Context,
    action: Action,
    notation: KeyNotation,
) -> Option<String> {
    listing
        .iter()
        .filter(|l| l.context == context)
        .flat_map(|l| &l.bindings)
        .find(|b| b.action == Some(action) && !b.kitty_only)
        .map(|b| hint_keys(&b.keys, notation))
}

/// `keys` as a hint writes them: a sequence of plain characters without spaces, as vim users
/// type them (`]c`, `do`, D063); any other sequence in `notation` (D070). A space or a plus is
/// written as a word (`space`, `plus`), so a sequence holding one keeps the spaces between its
/// keys.
fn hint_keys(keys: &KeySequence, notation: KeyNotation) -> String {
    let plain = keys.events().iter().all(|e| {
        matches!(e.code, KeyCode::Char(c) if c != ' ' && c != '+')
            && e.modifiers == Default::default()
    });
    if plain {
        keys.events().iter().map(ToString::to_string).collect()
    } else {
        notation.sequence(keys)
    }
}

/// `ctrl+q quit · ctrl+p keys` in the meld keymap, `:q quit · ? keys` in the vim one (D050): for
/// each action the first key of the comparison that runs it, else the first vim command that
/// runs it alone, the keys written in `notation` (D070). An action with neither has no hint.
pub(super) fn quit_and_keys(listing: &[ContextListing], notation: KeyNotation) -> String {
    let key_of = |action: Action| {
        key_in(listing, Context::Comparison, action, notation).or_else(|| {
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

/// The context hints `hints` from `listing`, each the first key of its context that runs its
/// action, written in `notation`, followed by its word, such as `alt+down next · alt+shift+right
/// take ·` (D050, D063, D070). An action left without a key has no hint; none leaves the text
/// empty.
///
/// The text ends with the separator that parts it from the quit and keys hints: the status line
/// puts a space between the two, as it does after a message, which needs none.
pub(super) fn context_hints(
    listing: &[ContextListing],
    hints: &[(Context, Action, &str)],
    notation: KeyNotation,
) -> String {
    let hints: Vec<String> = hints
        .iter()
        .filter_map(|&(context, action, word)| {
            key_in(listing, context, action, notation).map(|key| format!("{key} {word}"))
        })
        .collect();
    if hints.is_empty() {
        return String::new();
    }
    format!("{}{}", hints.join(SEPARATOR), SEPARATOR.trim_end())
}
