//! mend's own copy of the editor's vim normal-mode table, which tells the matcher when a command
//! typed after a count is complete (D056, D063). It is a copy because `mend-core` cannot depend
//! on edtui (D027).
//!
//! The lists follow edtui 0.11.9 as the fork's `mend` branch has it (`src/events/key.rs`, the
//! normal-mode registrations `KeyEventRegister::n`). To re-sync after the fork changes, compare
//! these lists with those registrations: one entry per normal-mode key sequence, and those whose
//! action reads its target from the next key (`FindForward(None)` and the like) in
//! `VIM_NORMAL_WITH_ARGUMENT`; those whose action leaves normal mode (`SwitchMode` to insert or
//! visual, `SelectLine`, the `Change*` actions) also in `VIM_LEAVING_NORMAL`.

/// The key sequences of edtui's vim normal mode (edtui 0.11.9 with the fork's changes).
pub(super) const VIM_NORMAL: &[&str] = &[
    "i", "v", "/", "n", "N", "a", "l", "right", "h", "left", "k", "up", "j", "down", "w", "e", "b",
    "0", "_", "$", "ctrl+d", "ctrl+u", "pagedown", "pageup", "home", "end", "I", "A", "g g", "G",
    "%", "}", "{", "o", "O", "x", "delete", "d d", "d w", "d W", "d i w", "d i W", "D", "J", "c w",
    "c W", "c i w", "c i W", "c i \"", "c i '", "c i (", "c i )", "c i {", "c i }", "c i [",
    "c i ]", "d i \"", "d i '", "d i (", "d i )", "d i {", "d i }", "d i [", "d i ]", "V", "u",
    "ctrl+r", ".", "y y", "p", "P", "ctrl+e",
];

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
