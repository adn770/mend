//! Editing the panes: keys mend passes on reach edtui in the vim keymap and mend's own editing
//! table in the meld keymap; the left pane, the index and files that cannot be edited are
//! read-only; the meld keymap's selection and word-wise undo steps (S047; D006, D015, D017, D033,
//! D043, D046, D052, D054, D055, D056, D063); the indentation keys of both keymaps (S048, D057).

use std::collections::HashMap;
use std::time::Duration;

use crossterm::event::{KeyCode as CtKey, KeyModifiers};
use edtui::actions as ed;
use edtui::clipboard::ClipboardTrait;
use edtui::events::{KeyEventHandler, KeyEventRegister, KeyInput};
use edtui::{EditorEventHandler, EditorMode, EditorState, Index2, Lines, RowIndex, Selection};
use mend_core::compare::Side;
use mend_core::config::{KeySection, KeymapName};
use mend_core::keymap::{Action, Focus, KeyCode, KeyEvent, Keymap, VimMode, vim_editing_commands};

use super::App;
use super::file::FileView;
use super::indent::{
    Indentation, backspace_len, cursor_to_first_non_blank, insert_indentation, shift_rows,
};

/// The pause in typing after which the meld keymap starts a new undo step (D056).
const TYPING_PAUSE: Duration = Duration::from_secs(1);

/// The meld keymap's typing in progress, which decides where its undo steps start (D056).
#[derive(Clone, Copy, Debug)]
struct Typing {
    /// When the last character was typed.
    at: Duration,
    /// The last character typed ended a word: a space, punctuation or a new line after a letter
    /// or digit, so the next one starts a step.
    after_word: bool,
}

/// What editing needs besides the buffers: the editor tables and the typing in progress.
pub(super) struct Editing {
    /// The meld keymap's editing keys and their actions (D054); empty in the vim keymap.
    meld: HashMap<KeyEvent, Action>,
    /// edtui's vim table, for an editable pane.
    vim: EditorEventHandler,
    /// edtui's vim table without its editing commands, for a read-only pane (D015).
    vim_read_only: EditorEventHandler,
    /// The meld keymap's typing in progress, set by a character the current key typed.
    typing: Option<Typing>,
    /// The typing in progress before the current key: only a typed character continues it.
    before: Option<Typing>,
    /// The first `>` or `<` of a vim `>>` or `<<` the current key sends (D057).
    shift_pending: Option<char>,
}

impl Editing {
    /// The editor tables of `keymap`.
    pub(super) fn new(keymap: &Keymap) -> Editing {
        let mut meld = HashMap::new();
        let listing = keymap
            .table(KeySection::Meld)
            .map(|table| table.listing())
            .unwrap_or_default();
        for binding in listing.into_iter().flat_map(|context| context.bindings) {
            if let (Some(action), [key]) = (binding.action, binding.keys.events())
                && action.is_editing()
            {
                meld.entry(key.normalized()).or_insert(action);
            }
        }
        Editing {
            meld,
            vim: EditorEventHandler::vim_mode(),
            vim_read_only: EditorEventHandler::new(read_only_vim()),
            typing: None,
            before: None,
            shift_pending: None,
        }
    }

    /// Starts a key press: the typing in progress so far is the one the key may continue, and
    /// only a character the key types continues it further (D056).
    pub(super) fn begin_key(&mut self) {
        self.before = self.typing.take();
        // The matcher sends both keys of a `>>` or `<<` for one key press (D056).
        self.shift_pending = None;
    }
}

/// edtui's vim table with the editing commands removed (D015).
fn read_only_vim() -> KeyEventHandler {
    let mut handler = KeyEventHandler::vim_mode();
    for (sequence, mode) in vim_editing_commands() {
        let mode = match mode {
            VimMode::Normal => EditorMode::Normal,
            VimMode::Insert => EditorMode::Insert,
            VimMode::Visual => EditorMode::Visual,
        };
        let inputs: Option<Vec<KeyInput>> =
            sequence.events().iter().map(|&e| key_input(e)).collect();
        if let Some(inputs) = inputs {
            handler.remove(&KeyEventRegister::new(inputs, mode));
        }
    }
    handler
}

/// A key of mend's notation as edtui receives it from a terminal: a letter with shift is the
/// upper-case letter. `None` for keys edtui has no code for (function keys, `insert`).
fn key_input(event: KeyEvent) -> Option<KeyInput> {
    let m = event.modifiers;
    let code = match event.code {
        KeyCode::Char(c) if m.shift => CtKey::Char(c.to_uppercase().next().unwrap_or(c)),
        KeyCode::Char(c) => CtKey::Char(c),
        KeyCode::Up => CtKey::Up,
        KeyCode::Down => CtKey::Down,
        KeyCode::Left => CtKey::Left,
        KeyCode::Right => CtKey::Right,
        KeyCode::Home => CtKey::Home,
        KeyCode::End => CtKey::End,
        KeyCode::PageUp => CtKey::PageUp,
        KeyCode::PageDown => CtKey::PageDown,
        KeyCode::Enter => CtKey::Enter,
        KeyCode::Esc => CtKey::Esc,
        KeyCode::Tab => CtKey::Tab,
        KeyCode::Backspace => CtKey::Backspace,
        KeyCode::Delete => CtKey::Delete,
        KeyCode::Insert | KeyCode::F(_) => return None,
    };
    let mut modifiers = KeyModifiers::NONE;
    for (on, modifier) in [
        (m.ctrl, KeyModifiers::CONTROL),
        (m.alt, KeyModifiers::ALT),
        (m.shift, KeyModifiers::SHIFT),
    ] {
        if on {
            modifiers |= modifier;
        }
    }
    Some(KeyInput::with_modifiers(code, modifiers))
}

/// The character a key types: a character without ctrl or alt, upper case with shift.
fn printable(event: KeyEvent) -> Option<char> {
    match event.code {
        KeyCode::Char(c) if !event.modifiers.ctrl && !event.modifiers.alt => {
            Some(if event.modifiers.shift {
                c.to_uppercase().next().unwrap_or(c)
            } else {
                c
            })
        }
        _ => None,
    }
}

/// The length of row `row` of `lines`, 0 for a row that does not exist.
fn row_len(lines: &Lines, row: usize) -> usize {
    lines.len_col(row).unwrap_or(0)
}

/// Brings the cursor's column within its line, as edtui allows it in the pane's mode: on a
/// character in normal and visual mode, also after the last one in insert mode. Linked scrolling
/// can leave it past the end of a short line (S049).
pub(super) fn clamp_column(state: &mut EditorState) {
    let length = row_len(&state.lines, state.cursor.row);
    let last = match state.mode {
        EditorMode::Insert => length,
        _ => length.saturating_sub(1),
    };
    state.cursor.col = state.cursor.col.min(last);
}

/// The caret just before `at`, which must not be the start of the text: the previous character,
/// or the line break at the end of the previous line.
fn before(lines: &Lines, at: Index2) -> Index2 {
    if at.col > 0 {
        Index2::new(at.row, at.col - 1)
    } else {
        let row = at.row.saturating_sub(1);
        Index2::new(row, row_len(lines, row))
    }
}

/// Removes the text between the carets `from` and `to` (`from` first), line breaks included.
fn delete_range(lines: &mut Lines, from: Index2, to: Index2) {
    let mut rest = lines.split_off(to);
    lines.truncate(from);
    lines.merge(&mut rest);
}

/// The text between the carets `from` and `to` (`from` first), line breaks included.
fn text_between(lines: &Lines, from: Index2, to: Index2) -> String {
    let mut text = String::new();
    for row in from.row..=to.row {
        let chars = lines
            .get(RowIndex::new(row))
            .map_or(&[][..], |chars| chars.as_slice());
        let start = if row == from.row { from.col } else { 0 };
        let end = if row == to.row { to.col } else { chars.len() };
        // Carets past the end of a line hold no more text.
        text.extend(chars.get(start..end.min(chars.len())).unwrap_or_default());
        if row < to.row {
            text.push('\n');
        }
    }
    text
}

/// Inserts `text` at the caret `at`, splitting its line at each line break; gives the caret
/// after the inserted text. One pass over the text, whatever its length (D056).
fn insert_text(lines: &mut Lines, at: Index2, text: &str) -> Index2 {
    while lines.len() <= at.row {
        lines.push(Vec::new());
    }
    let mut parts = text.split('\n');
    let Some(row) = lines.get_mut(RowIndex::new(at.row)) else {
        return at;
    };
    let tail = row.split_off(at.col.min(row.len()));
    row.extend(parts.next().unwrap_or_default().chars());
    let mut end = Index2::new(at.row, row.len());
    for part in parts {
        let chars: Vec<char> = part.chars().collect();
        end = Index2::new(end.row + 1, chars.len());
        lines.insert(RowIndex::new(end.row), chars);
    }
    if let Some(last) = lines.get_mut(RowIndex::new(end.row)) {
        last.extend(tail);
    }
    end
}

/// Pastes `text` into `state` at its cursor as one undo step, replacing the text between the
/// carets of `selection` if there is one (D049, D056, D063). An empty text changes nothing.
fn paste_into(state: &mut EditorState, selection: Option<(Index2, Index2)>, text: &str) {
    if text.is_empty() {
        return;
    }
    clamp_column(state);
    state.capture();
    if let Some((from, to)) = selection {
        delete_range(&mut state.lines, from, to);
        state.cursor = from;
    }
    state.cursor = insert_text(&mut state.lines, state.cursor, text);
    clamp_column(state);
}

/// Whether `c` ends a word when typed after a letter or digit (D056).
fn ends_word(c: char) -> bool {
    !c.is_alphanumeric()
}

/// The vim keymap's indentation keys in an editable pane (D057): `tab`, `shift+tab` and
/// `backspace` in insert mode, `>>` and `<<` in normal mode, whose first key waits in `pending`,
/// and `>` and `<` in visual mode. Whether `event` was one of them.
fn vim_indentation(
    state: &mut EditorState,
    rules: Indentation,
    event: KeyEvent,
    pending: &mut Option<char>,
) -> bool {
    let key = event.normalized();
    if key.modifiers.ctrl || key.modifiers.alt {
        return false;
    }
    let indent = rules.indent;
    let row = state.cursor.row;
    match (state.mode, key.code) {
        (EditorMode::Insert, KeyCode::Tab) if key.modifiers.shift => {
            shift_rows(state, row..=row, indent, false);
        }
        (EditorMode::Insert, KeyCode::Tab) => insert_indentation(state, rules),
        (EditorMode::Insert, KeyCode::Backspace) if !key.modifiers.shift => {
            let len = backspace_len(state, indent);
            if len == 1 {
                // One character: edtui's own backspace, which also joins lines.
                return false;
            }
            state.execute(ed::DeleteChar(len));
        }
        (EditorMode::Normal, KeyCode::Char(c @ ('>' | '<'))) => {
            if pending.take() == Some(c) {
                shift_rows(state, row..=row, indent, c == '>');
            } else {
                *pending = Some(c);
            }
        }
        (EditorMode::Visual, KeyCode::Char(c @ ('>' | '<'))) => {
            let (from, to) = state
                .selection
                .as_ref()
                .map_or((row, row), |s| (s.start.row, s.end.row));
            let first = from.min(to);
            shift_rows(state, first..=from.max(to), indent, c == '>');
            state.execute(ed::SwitchMode(EditorMode::Normal));
            cursor_to_first_non_blank(state, first);
        }
        _ => return false,
    }
    true
}

/// The meld keymap's `tab` (`indent`) or `shift+tab` in an editable pane, given the selection
/// the carets ran between (D057, D063): `tab` inserts the indentation at the cursor, replacing a
/// selection inside one line, and indents every line of a selection over several; `shift+tab`
/// un-indents the cursor's line or every selected line. A selection ending at the start of a
/// line holds none of its text, so that line is left alone. Each is one undo step.
fn meld_indentation(
    state: &mut EditorState,
    rules: Indentation,
    indents: bool,
    selection: Option<(Index2, Index2)>,
) {
    let (from, to) = selection.unwrap_or((state.cursor, state.cursor));
    match selection {
        Some(_) if indents && from.row == to.row => {
            state.capture();
            delete_range(&mut state.lines, from, to);
            state.cursor = from;
            insert_indentation(state, rules);
        }
        None if indents => {
            state.capture();
            insert_indentation(state, rules);
        }
        _ => {
            let last = if to.row > from.row && to.col == 0 {
                to.row - 1
            } else {
                to.row
            };
            shift_rows(state, from.row..=last, rules.indent, indents);
        }
    }
}

/// Where a movement or selection key of the meld keymap moves the cursor (D054).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Up,
    Down,
    Left,
    Right,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    FileStart,
    FileEnd,
}

/// The motion of a movement or selection action, and whether it extends the selection; `None`
/// for every other action.
fn motion_of(action: Action) -> Option<(Motion, bool)> {
    Some(match action {
        Action::MoveUp => (Motion::Up, false),
        Action::MoveDown => (Motion::Down, false),
        Action::MoveLeft => (Motion::Left, false),
        Action::MoveRight => (Motion::Right, false),
        Action::MoveWordLeft => (Motion::WordLeft, false),
        Action::MoveWordRight => (Motion::WordRight, false),
        Action::MoveLineStart => (Motion::LineStart, false),
        Action::MoveLineEnd => (Motion::LineEnd, false),
        Action::MoveFileStart => (Motion::FileStart, false),
        Action::MoveFileEnd => (Motion::FileEnd, false),
        Action::SelectUp => (Motion::Up, true),
        Action::SelectDown => (Motion::Down, true),
        Action::SelectLeft => (Motion::Left, true),
        Action::SelectRight => (Motion::Right, true),
        Action::SelectWordLeft => (Motion::WordLeft, true),
        Action::SelectWordRight => (Motion::WordRight, true),
        Action::SelectLineStart => (Motion::LineStart, true),
        Action::SelectLineEnd => (Motion::LineEnd, true),
        Action::SelectFileStart => (Motion::FileStart, true),
        Action::SelectFileEnd => (Motion::FileEnd, true),
        _ => return None,
    })
}

/// Moves the cursor of `state` by `motion`, keeping it within its line (D054).
fn motion(state: &mut EditorState, motion: Motion) {
    match motion {
        Motion::Up => state.execute(ed::MoveUp(1)),
        Motion::Down => state.execute(ed::MoveDown(1)),
        Motion::Left => state.execute(ed::MoveBackward(1)),
        Motion::Right => state.execute(ed::MoveForward(1)),
        Motion::WordLeft => state.execute(ed::MoveWordBackward(1)),
        Motion::WordRight => state.execute(ed::MoveWordForward(1)),
        Motion::LineStart => state.execute(ed::MoveToStartOfLine()),
        Motion::LineEnd => state.execute(ed::MoveToEndOfLine()),
        Motion::FileStart => {
            state.execute(ed::motion::MoveToFirstRow());
            state.execute(ed::MoveToStartOfLine());
        }
        Motion::FileEnd => {
            state.execute(ed::motion::MoveToLastRow());
            state.execute(ed::MoveToEndOfLine());
        }
    }
    clamp_column(state);
}

/// Where the meld keymap's selection of each pane started: the caret that `shift` with a
/// movement key extends from (D054).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Anchors {
    left: Option<Index2>,
    right: Option<Index2>,
}

impl Anchors {
    /// The anchor of the pane on `side`.
    fn side(&self, side: Side) -> Option<Index2> {
        match side {
            Side::Left => self.left,
            Side::Right => self.right,
        }
    }

    /// The anchor of the pane on `side`, to change it.
    fn side_mut(&mut self, side: Side) -> &mut Option<Index2> {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
        }
    }
}

impl FileView {
    /// Shows the meld selection of the pane on `side`, from its anchor to its cursor.
    fn show_selection(&mut self, side: Side) {
        let anchor = *self.anchors.side_mut(side);
        let state = self.pane_mut(side);
        state.selection = anchor.and_then(|anchor| {
            let cursor = state.cursor;
            let (from, to) = if anchor <= cursor {
                (anchor, cursor)
            } else {
                (cursor, anchor)
            };
            // edtui's selection includes both ends; the carets bound it.
            (from != to).then(|| Selection::new(from, before(&state.lines, to)))
        });
    }

    /// The carets the meld selection of the pane on `side` runs between, if any.
    fn selection(&self, side: Side) -> Option<(Index2, Index2)> {
        let anchor = self.anchors.side(side);
        let cursor = self.pane(side).cursor;
        anchor.filter(|&anchor| anchor != cursor).map(|anchor| {
            if anchor < cursor {
                (anchor, cursor)
            } else {
                (cursor, anchor)
            }
        })
    }

    /// Drops the meld selection of the pane on `side`, giving the carets it ran between, if any.
    pub(super) fn take_selection(&mut self, side: Side) -> Option<(Index2, Index2)> {
        let selection = self.selection(side);
        self.clear_selection(side);
        selection
    }

    /// Drops the meld selection of the pane on `side`.
    pub(super) fn clear_selection(&mut self, side: Side) {
        *self.anchors.side_mut(side) = None;
        self.pane_mut(side).selection = None;
    }

    /// Makes the selection a mouse drag gave the pane on `side` through edtui the meld
    /// selection, between carets around the characters it covers, the pane staying modeless
    /// (D037, D054).
    pub(super) fn adopt_drag_selection(&mut self, side: Side) {
        let state = self.pane_mut(side);
        state.mode = EditorMode::Insert;
        let Some(selection) = state.selection.clone() else {
            return;
        };
        let after =
            |at: Index2| Index2::new(at.row, (at.col + 1).min(row_len(&state.lines, at.row)));
        let (anchor, caret) = if selection.start <= selection.end {
            (selection.start, after(selection.end))
        } else {
            (after(selection.start), selection.end)
        };
        state.cursor = caret;
        *self.anchors.side_mut(side) = Some(anchor);
        self.show_selection(side);
    }
}

impl App {
    /// Whether the pane on `side` may be edited: only the right one, not under `--staged`
    /// (D006), not the empty pane of a deleted file (D041), and only for a file that is valid
    /// UTF-8 with one line-ending style (D043).
    pub(super) fn editable(&self, side: Side) -> bool {
        side == Side::Right
            && !self.staged
            && !self.open_deleted()
            && self
                .open_file()
                .is_some_and(|view| view.right_read_only.is_none())
    }

    /// The focus of the pane on `side`, the inverse of [`App::focused_side`].
    pub(super) fn pane_focus(side: Side) -> Focus {
        match side {
            Side::Left => Focus::LeftPane,
            Side::Right => Focus::RightPane,
        }
    }

    /// The pane that has the focus, `None` while the sidebar has it.
    pub(super) fn focused_side(&self) -> Option<Side> {
        match self.focus {
            Focus::LeftPane => Some(Side::Left),
            Focus::RightPane => Some(Side::Right),
            Focus::Sidebar | Focus::CommitList | Focus::MessagePanel => None,
        }
    }

    /// A key mend passes on to the focused pane's editor (D033).
    pub(super) fn edit_key(&mut self, event: KeyEvent) {
        let Some(side) = self.focused_side() else {
            return;
        };
        match self.keymap {
            KeymapName::Vim => self.vim_key(event, side),
            KeymapName::Meld => self.meld_key(event, side),
        }
    }

    /// A key for edtui's vim table: the whole table in an editable pane, the table without its
    /// editing commands in a read-only one (D015, D033).
    fn vim_key(&mut self, event: KeyEvent, side: Side) {
        let Some(input) = key_input(event) else {
            return;
        };
        let editable = self.editable(side);
        let Some(view) = self.open.as_ref().and_then(|open| self.files.get_mut(open)) else {
            return;
        };
        let rules = Indentation {
            indent: view.indent,
            tab_width: self.tab_width,
        };
        let state = view.pane_mut(side);
        clamp_column(state);
        if editable && vim_indentation(state, rules, event, &mut self.editing.shift_pending) {
            return;
        }
        let handler = if editable {
            &mut self.editing.vim
        } else {
            &mut self.editing.vim_read_only
        };
        handler.on_key_event(input, state);
    }

    /// A key of the meld keymap: an editing key of its table, or a character typed (D054).
    fn meld_key(&mut self, event: KeyEvent, side: Side) {
        let editable = self.editable(side);
        match self.editing.meld.get(&event).copied() {
            Some(action) => {
                let word = matches!(action, Action::MoveWordLeft | Action::MoveWordRight);
                // In the left pane `alt+right` is put-change, so moving by word there uses only
                // `ctrl+left` and `ctrl+right` (D054).
                if word && event.modifiers.alt && side == Side::Left {
                    return;
                }
                self.meld_action(action, side, editable);
            }
            None => {
                if let Some(c) = printable(event)
                    && editable
                {
                    self.type_char(c);
                }
            }
        }
    }

    /// One of the meld keymap's editing actions in the pane on `side`; in a read-only pane only
    /// movement, selection and copy act (D015, D049, D054).
    fn meld_action(&mut self, action: Action, side: Side, editable: bool) {
        if matches!(action, Action::Copy | Action::Cut | Action::Paste) {
            self.meld_clipboard(action, side, editable);
            return;
        }
        if action == Action::NewLine {
            if editable {
                self.type_char('\n');
            }
            return;
        }
        let tab_width = self.tab_width;
        let Some(view) = self.open_file_mut() else {
            return;
        };
        if let Some((by, selects)) = motion_of(action) {
            if !selects {
                view.take_selection(side);
            }
            let state = view.pane_mut(side);
            clamp_column(state);
            let cursor = state.cursor;
            motion(state, by);
            if selects {
                view.anchors.side_mut(side).get_or_insert(cursor);
                view.show_selection(side);
            }
            return;
        }
        match action {
            Action::SelectAll => {
                *view.anchors.side_mut(side) = Some(Index2::new(0, 0));
                motion(view.pane_mut(side), Motion::FileEnd);
                view.show_selection(side);
            }
            Action::ClearSelection => {
                view.take_selection(side);
            }
            Action::Indent | Action::Unindent if editable => {
                let rules = Indentation {
                    indent: view.indent,
                    tab_width,
                };
                let selection = view.take_selection(side);
                let state = view.pane_mut(side);
                clamp_column(state);
                meld_indentation(state, rules, action == Action::Indent, selection);
            }
            Action::DeleteBefore | Action::DeleteAfter | Action::DeleteWordBefore if editable => {
                let indent = view.indent;
                view.take_selection(side);
                let state = view.pane_mut(side);
                clamp_column(state);
                match action {
                    Action::DeleteBefore => {
                        let len = backspace_len(state, indent);
                        state.execute(ed::DeleteChar(len));
                    }
                    Action::DeleteAfter => state.execute(ed::DeleteCharForward(1)),
                    _ => state.execute(ed::DeleteWordBackward(1)),
                }
            }
            _ => {}
        }
    }

    /// The meld keymap's `copy`, `cut` and `paste` in the pane on `side` (D049, D054): copy puts
    /// the selection on the shared clipboard and keeps it; cut also removes it, as one undo
    /// step; paste inserts the clipboard's text at the cursor, replacing the selection, as one
    /// undo step. Cut and paste act only in an editable pane.
    fn meld_clipboard(&mut self, action: Action, side: Side, editable: bool) {
        if action != Action::Copy && !editable {
            return;
        }
        let Some(mut clipboard) = self.clipboard.clone() else {
            return;
        };
        let Some(view) = self.open_file_mut() else {
            return;
        };
        if action == Action::Paste {
            let text = clipboard.get_text();
            // An empty paste does nothing, so it keeps the selection too.
            if text.is_empty() {
                return;
            }
            let selection = view.take_selection(side);
            paste_into(view.pane_mut(side), selection, &text);
            return;
        }
        let Some((from, to)) = view.selection(side) else {
            return;
        };
        clipboard.set_text(text_between(&view.pane(side).lines, from, to));
        if action == Action::Cut {
            view.clear_selection(side);
            let state = view.pane_mut(side);
            state.capture();
            delete_range(&mut state.lines, from, to);
            state.cursor = from;
        }
    }

    /// A terminal paste (bracketed paste): inserted at the cursor of the focused pane if it is
    /// editable, as one undo step, without changing the clipboard; ignored otherwise, when empty
    /// and while a prompt or an input line is open (D033, D049, D056). Its `\r\n` and lone
    /// `\r` line breaks become line breaks of the buffer (D063). In the meld keymap it replaces
    /// the selection; in the vim keymap it leaves visual mode first.
    pub(super) fn terminal_paste(&mut self, text: &str) {
        if text.is_empty() || self.input_open() {
            return;
        }
        let Some(side) = self.focused_side().filter(|&side| self.editable(side)) else {
            return;
        };
        // A paste ends the typing in progress: the next character starts an undo step.
        self.editing.begin_key();
        let keymap = self.keymap;
        let Some(view) = self.open_file_mut() else {
            return;
        };
        let selection = match keymap {
            KeymapName::Meld => view.take_selection(side),
            KeymapName::Vim => {
                let state = view.pane_mut(side);
                if state.mode == EditorMode::Visual {
                    state.selection = None;
                    state.mode = EditorMode::Normal;
                }
                None
            }
        };
        // Terminals send the line breaks of a paste as `\r` or `\r\n` (D063).
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        paste_into(view.pane_mut(side), selection, &text);
        self.note_edits();
    }

    /// Types `c` into the right pane, replacing the selection. An undo step starts when typing
    /// starts after another action, after a word ended and after a pause of a second (D056).
    fn type_char(&mut self, c: char) {
        let now = self.clock.now();
        let typing = self.editing.before;
        let Some(view) = self.open_file_mut() else {
            return;
        };
        clamp_column(&mut view.right);
        let selection = view.take_selection(Side::Right);
        let state = &mut view.right;
        let step = match typing {
            None => true,
            Some(typing) => typing.after_word || now.saturating_sub(typing.at) >= TYPING_PAUSE,
        };
        if step || selection.is_some() {
            state.capture();
        }
        if let Some((from, to)) = selection {
            delete_range(&mut state.lines, from, to);
            state.cursor = from;
        }
        let cursor = state.cursor;
        let after_letter = cursor
            .col
            .checked_sub(1)
            .and_then(|col| state.lines.get(Index2::new(cursor.row, col)))
            .is_some_and(|before| before.is_alphanumeric());
        if c == '\n' {
            state.execute(ed::LineBreak(1));
        } else {
            state.execute(ed::InsertChar(c));
        }
        self.editing.typing = Some(Typing {
            at: now,
            after_word: after_letter && ends_word(c),
        });
    }

    /// `undo` and `redo` in the focused pane, when it may be edited (D033, D056).
    pub(super) fn undo_redo(&mut self, redo: bool) {
        let Some(side) = self.focused_side().filter(|&side| self.editable(side)) else {
            return;
        };
        let Some(view) = self.open_file_mut() else {
            return;
        };
        view.take_selection(side);
        let state = view.pane_mut(side);
        if redo {
            state.redo();
        } else {
            state.undo();
        }
    }

    /// After a key: the open file's edits change its unsaved mark and its comparison (D017,
    /// D052, D063).
    pub(super) fn note_edits(&mut self) {
        let now = self.clock.now();
        if let Some(view) = self.open_file_mut() {
            view.note_edits(now);
        }
    }

    /// Recomputes the comparisons of large files whose delay after the last edit has passed
    /// (D052).
    pub(super) fn rediff_due(&mut self) {
        let now = self.clock.now();
        for view in self.files.values_mut() {
            view.rediff_if_due(now);
        }
    }
}
