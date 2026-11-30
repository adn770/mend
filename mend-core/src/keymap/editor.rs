//! mend's own copy of the editor's vim normal-mode table, which tells the matcher when a command
//! typed after a count is complete (D056, D063). It is a copy because `mend-core` cannot depend
//! on edtui (D027).
//!
//! The lists follow edtui 0.11.9 as the fork's `mend` branch has it (`src/events/key.rs`, the
//! normal-mode registrations `KeyEventRegister::n`). To re-sync after the fork changes, compare
//! these lists with those registrations: one entry per normal-mode key sequence, and those whose
//! action reads its target from the next key (`FindForward(None)` and the like) in
//! `VIM_NORMAL_WITH_ARGUMENT`; those whose action leaves normal mode (`SwitchMode` to insert or
//! visual, `SelectLine`, the `Change*` actions) also in `VIM_LEAVING_NORMAL`. The commands that
//! edit the text, which a read-only pane leaves out (D015), are listed here too, so the `mend`
//! crate takes them from [`vim_editing_commands`] instead of keeping a copy of its own.

use super::{KeySequence, VimMode};

/// The key sequences of edtui's vim normal mode (edtui 0.11.9 with the fork's changes).
pub(super) const VIM_NORMAL: &[&str] = &[
    "i", "v", "/", "n", "N", "a", "l", "right", "h", "left", "k", "up", "j", "down", "w", "e", "b",
    "0", "_", "$", "ctrl+d", "ctrl+u", "pagedown", "pageup", "home", "end", "I", "A", "g g", "G",
    "%", "}", "{", "o", "O", "x", "delete", "d d", "d w", "d W", "d i w", "d i W", "D", "J", "c w",
    "c W", "c i w", "c i W", "c i \"", "c i '", "c i (", "c i )", "c i {", "c i }", "c i [",
    "c i ]", "d i \"", "d i '", "d i (", "d i )", "d i {", "d i }", "d i [", "d i ]", "V", "u",
    "ctrl+r", ".", "y y", "p", "P", "ctrl+e",
];

/// The vim normal-mode commands that mend's editing carries out itself in front of edtui, which
/// has none of them: indenting and un-indenting the current line (S048, D057). They are complete
/// commands, so a count sends them that many times (D056).
pub(super) const VIM_NORMAL_MEND: &[&str] = &["> >", "< <"];

/// The commands of edtui's vim normal mode that take the next key as a character argument.
/// `r` is listed because S034 (AC18) names it, so that a count applies to `r` and its argument
/// together.
pub(super) const VIM_NORMAL_WITH_ARGUMENT: &[&str] = &["f", "t", "r", "d f", "d t", "c f", "c t"];

/// The commands of the two lists above that leave normal mode, entering insert or visual mode: a
/// count before them sends them once (S034 AC23). edtui has no `s`, `S` or `C`.
pub(super) const VIM_LEAVING_NORMAL: &[&str] = &[
    "i", "a", "A", "I", "o", "O", "v", "V", "c w", "c W", "c f", "c t", "c i w", "c i W", "c i \"",
    "c i '", "c i (", "c i )", "c i {", "c i }", "c i [", "c i ]",
];

/// The sequences of edtui's vim normal mode that edit the text or enter insert mode; a read-only
/// pane's vim table is edtui's without them (D015). Each one is in `VIM_NORMAL` or
/// `VIM_NORMAL_WITH_ARGUMENT`.
const VIM_NORMAL_EDITING: &[&str] = &[
    "i", "a", "A", "I", "o", "O", "x", "delete", "d d", "d w", "d W", "d f", "d t", "d i w",
    "d i W", "d i \"", "d i '", "d i (", "d i )", "d i {", "d i }", "d i [", "d i ]", "D", "J",
    "c w", "c W", "c f", "c t", "c i w", "c i W", "c i \"", "c i '", "c i (", "c i )", "c i {",
    "c i }", "c i [", "c i ]", ".", "u", "ctrl+r", "p", "P",
];

/// The sequences of edtui's vim visual mode that edit the text (D015).
const VIM_VISUAL_EDITING: &[&str] = &["d", "c", "x", "p"];

/// The commands of edtui's vim tables that edit the text or enter insert mode, each with the mode
/// it is bound in: what a read-only pane's table leaves out (D015).
pub fn vim_editing_commands() -> Vec<(KeySequence, VimMode)> {
    let lists = [
        (VIM_NORMAL_EDITING, VimMode::Normal),
        (VIM_VISUAL_EDITING, VimMode::Visual),
    ];
    // The lists are constant and their tests parse every entry, so nothing is dropped here.
    lists
        .into_iter()
        .flat_map(|(list, mode)| {
            list.iter()
                .filter_map(move |text| KeySequence::parse(text).ok().map(|seq| (seq, mode)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ac2_every_normal_editing_command_is_in_the_normal_table() {
        for text in VIM_NORMAL_EDITING {
            assert!(
                VIM_NORMAL.contains(text) || VIM_NORMAL_WITH_ARGUMENT.contains(text),
                "{text} is not in the normal-mode table"
            );
        }
    }

    #[test]
    fn ac2_every_editing_command_is_valid_notation() {
        for text in VIM_NORMAL_EDITING.iter().chain(VIM_VISUAL_EDITING) {
            assert!(KeySequence::parse(text).is_ok(), "{text}");
        }
    }
}
