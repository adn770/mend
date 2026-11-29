//! Actions and the default vim and meld key tables (D003, D031, D036, D050, D055, D063).

use std::fmt;

use super::{KeyCode, KeyEvent, KeySequence, Modifiers};
use crate::config::{KeyOverride, KeySection, KeymapName};

/// Declares the action table: one row per action with its kebab-case name, its label for the
/// keys overlay and its kind (D031, D050, D063).
macro_rules! actions {
    ($($variant:ident => $name:literal, $label:literal, $kind:ident;)*) => {
        /// A bindable action (D031, D063).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Action {
            $(
                #[doc = concat!("`", $name, "`: ", $label, ".")]
                $variant,
            )*
        }

        const ACTIONS: &[Action] = &[$(Action::$variant),*];

        impl Action {
            /// The name, label and kind of the action's row.
            fn row(self) -> (&'static str, &'static str, Kind) {
                match self {
                    $(Action::$variant => ($name, $label, Kind::$kind),)*
                }
            }
        }
    };
}

/// What an action is for, which decides where it applies and where an override lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A review action that works only in a pane.
    Pane,
    /// A review action that also works with the sidebar focused (D055, D063).
    Global,
    /// A review action on conflict blocks (D042).
    Conflict,
    /// A review action of the sidebar.
    SidebarReview,
    /// Moving in and leaving the sidebar (D055).
    Sidebar,
    /// An editing action of the editor (D054, D055).
    Editing,
}

actions! {
    NextChange => "next-change", "next change", Pane;
    PreviousChange => "previous-change", "previous change", Pane;
    NextFile => "next-file", "next file", Global;
    PreviousFile => "previous-file", "previous file", Global;
    FocusLeft => "focus-left", "focus the region on the left", Global;
    FocusRight => "focus-right", "focus the region on the right", Global;
    FocusNext => "focus-next", "focus the next region", Global;
    FocusPrevious => "focus-previous", "focus the previous region", Global;
    TakeChange => "take-change", "take change from the left", Pane;
    PutChange => "put-change", "put change to the right", Pane;
    ToggleSidebar => "toggle-sidebar", "show or hide the sidebar", Global;
    RestoreFile => "restore-file", "restore deleted file", SidebarReview;
    DiscardRecovery => "discard-recovery", "discard recovery copy", SidebarReview;
    ShowKeys => "show-keys", "show keys", Global;
    FilterFiles => "filter-files", "filter files", SidebarReview;
    NextConflict => "next-conflict", "next conflict", Conflict;
    PreviousConflict => "previous-conflict", "previous conflict", Conflict;
    TakeBoth => "take-both", "take both sides", Conflict;
    CycleConflictSide => "cycle-conflict-side", "cycle conflict side", Conflict;
    Save => "save", "save", Global;
    SaveAll => "save-all", "save all", Global;
    Refresh => "refresh", "refresh", Global;
    Quit => "quit", "quit", Global;
    QuitDiscard => "quit-discard", "quit discarding edits", Pane;
    Find => "find", "find", Pane;
    FindNext => "find-next", "next match", Pane;
    FindPrevious => "find-previous", "previous match", Pane;
    GoToLine => "go-to-line", "go to line", Pane;
    Undo => "undo", "undo", Pane;
    Redo => "redo", "redo", Pane;
    SidebarUp => "sidebar-up", "select previous file", Sidebar;
    SidebarDown => "sidebar-down", "select next file", Sidebar;
    SidebarFirst => "sidebar-first", "select first file", Sidebar;
    SidebarLast => "sidebar-last", "select last file", Sidebar;
    OpenFile => "open-file", "open file", Sidebar;
    CloseSidebar => "close-sidebar", "close floating sidebar", Sidebar;
    MoveUp => "move-up", "cursor up", Editing;
    MoveDown => "move-down", "cursor down", Editing;
    MoveLeft => "move-left", "cursor left", Editing;
    MoveRight => "move-right", "cursor right", Editing;
    MoveWordLeft => "move-word-left", "word left", Editing;
    MoveWordRight => "move-word-right", "word right", Editing;
    MoveLineStart => "move-line-start", "line start", Editing;
    MoveLineEnd => "move-line-end", "line end", Editing;
    MoveFileStart => "move-file-start", "file start", Editing;
    MoveFileEnd => "move-file-end", "file end", Editing;
    MovePageUp => "move-page-up", "page up", Editing;
    MovePageDown => "move-page-down", "page down", Editing;
    SelectUp => "select-up", "select up", Editing;
    SelectDown => "select-down", "select down", Editing;
    SelectLeft => "select-left", "select left", Editing;
    SelectRight => "select-right", "select right", Editing;
    SelectWordLeft => "select-word-left", "select word left", Editing;
    SelectWordRight => "select-word-right", "select word right", Editing;
    SelectLineStart => "select-line-start", "select to line start", Editing;
    SelectLineEnd => "select-line-end", "select to line end", Editing;
    SelectFileStart => "select-file-start", "select to file start", Editing;
    SelectFileEnd => "select-file-end", "select to file end", Editing;
    SelectPageUp => "select-page-up", "select page up", Editing;
    SelectPageDown => "select-page-down", "select page down", Editing;
    SelectAll => "select-all", "select all", Editing;
    Copy => "copy", "copy", Editing;
    Cut => "cut", "cut", Editing;
    Paste => "paste", "paste", Editing;
    DeleteBefore => "delete-before", "delete before cursor", Editing;
    DeleteAfter => "delete-after", "delete after cursor", Editing;
    DeleteWordBefore => "delete-word-before", "delete word before cursor", Editing;
    NewLine => "new-line", "new line", Editing;
    Indent => "indent", "indent", Editing;
    Unindent => "unindent", "un-indent", Editing;
    ClearSelection => "clear-selection", "clear selection", Editing;
    DeleteLine => "delete-line", "delete line", Editing;
}

/// An action name that is not in the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionParseError {
    name: String,
}

impl fmt::Display for ActionParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown action '{}'", self.name)
    }
}

impl std::error::Error for ActionParseError {}

impl Action {
    /// Every action of the table, once each.
    pub fn all() -> &'static [Action] {
        ACTIONS
    }

    /// The action with the kebab-case `name`; `none` and unknown names are errors.
    pub fn parse(name: &str) -> Result<Action, ActionParseError> {
        ACTIONS
            .iter()
            .copied()
            .find(|a| a.name() == name)
            .ok_or_else(|| ActionParseError {
                name: name.to_string(),
            })
    }

    /// The kebab-case name.
    pub fn name(self) -> &'static str {
        self.row().0
    }

    /// The short human label used by the keys overlay (D050, D063).
    pub fn label(self) -> &'static str {
        self.row().1
    }

    /// Whether this is one of mend's review actions (not an editing or sidebar action).
    pub fn is_review(self) -> bool {
        matches!(
            self.row().2,
            Kind::Pane | Kind::Global | Kind::Conflict | Kind::SidebarReview
        )
    }

    /// Whether the action also applies with the sidebar focused (D055, D063).
    pub fn applies_in_sidebar(self) -> bool {
        matches!(
            self.row().2,
            Kind::Global | Kind::SidebarReview | Kind::Sidebar
        )
    }

    /// Whether this is an editing action, the only kind the vim insert and visual tables may
    /// bind (D061).
    pub(super) fn is_editing(self) -> bool {
        self.row().2 == Kind::Editing
    }

    /// The context an override binding this action lands in.
    fn home(self) -> Context {
        match self.row().2 {
            Kind::Conflict => Context::Conflicts,
            Kind::SidebarReview | Kind::Sidebar => Context::Sidebar,
            Kind::Pane | Kind::Global | Kind::Editing => Context::Comparison,
        }
    }

    /// The pane the action's keys act in (D036, D046).
    fn scope(self) -> Option<PaneScope> {
        match self {
            Action::TakeChange => Some(PaneScope::Right),
            Action::PutChange => Some(PaneScope::Left),
            _ => None,
        }
    }
}

/// A group of bindings, in the order of the keys overlay (D050).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Context {
    /// The keys of a focused pane.
    Comparison,
    /// The keys of the focused sidebar (D055).
    Sidebar,
    /// The conflict keys, active in a pane together with the comparison keys (D042).
    Conflicts,
    /// The fixed answers of the quit and file-changed prompts (D017, D018, D055).
    Prompts,
    /// The fixed keys inside the find bar (D055).
    FindBar,
    /// The vim command-line commands (D055).
    CommandLine,
}

/// The contexts in the order of the listing (D050).
const CONTEXT_ORDER: [Context; 6] = [
    Context::Comparison,
    Context::Sidebar,
    Context::Conflicts,
    Context::Prompts,
    Context::FindBar,
    Context::CommandLine,
];

impl Context {
    /// Whether keys of the two contexts are active together, so that one key sequence names
    /// one binding across both: the comparison and conflict keys of a pane (D042).
    fn shares_keys_with(self, other: Context) -> bool {
        let pane = |c| matches!(c, Context::Comparison | Context::Conflicts);
        self == other || (pane(self) && pane(other))
    }
}

/// The pane a binding acts in (D046).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneScope {
    /// Only with the left pane focused.
    Left,
    /// Only with the right pane focused.
    Right,
}

/// One key binding of a table.
///
/// One key sequence may have two bindings in a pane: meld's `alt+right` is `put-change`,
/// scoped to the left pane, and also `move-word-right`, unscoped but meant for the right pane
/// where `put-change` does not apply (D046, D055). Only take and put change carry a scope
/// (D036), so telling the pair apart by pane is left to the pane gating of S034.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    /// The keys, in the notation of S031.
    pub keys: KeySequence,
    /// The action; `None` for the fixed keys of prompts and the find bar (D055, D063).
    pub action: Option<Action>,
    /// The pane it acts in, if restricted.
    pub scope: Option<PaneScope>,
    /// Bound only while the kitty keyboard protocol is active (D055).
    pub kitty_only: bool,
}

impl Binding {
    /// The words the keys overlay and the prompts show beside the keys (D050, D055, D063).
    pub fn label(&self) -> &'static str {
        todo!("S043")
    }

    /// A binding of `keys` to `action`, with the scope of the action and the kitty mark of the
    /// keys.
    fn new(keys: KeySequence, action: Option<Action>) -> Binding {
        // Without the kitty protocol ctrl+i arrives as tab (D055).
        let ctrl_i = KeyEvent::new(
            KeyCode::Char('i'),
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            },
        );
        Binding {
            kitty_only: keys.events().contains(&ctrl_i),
            scope: action.and_then(Action::scope),
            keys,
            action,
        }
    }
}

/// A vim command-line command and the actions it runs in order (D055).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    /// The command as typed, with its colon: `:w`, `:q!`, `:<n>`.
    pub name: String,
    /// The actions it runs.
    pub actions: Vec<Action>,
}

/// The bindings of one context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextListing {
    /// The context.
    pub context: Context,
    /// Its key bindings, in table order.
    pub bindings: Vec<Binding>,
    /// Its commands; only the vim command line has any.
    pub commands: Vec<Command>,
}

/// The answer to asking a table about a key sequence (D033).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lookup {
    /// The action the sequence is bound to, if any.
    pub action: Option<Action>,
    /// Whether the sequence is a proper prefix of a longer binding.
    pub prefix: bool,
}

/// One table: key sequences to actions for a keymap and mode.
#[derive(Clone, Debug)]
pub struct Table {
    entries: Vec<(Context, Binding)>,
    commands: Vec<Command>,
}

impl Table {
    /// All bindings grouped by context in the order comparison, sidebar, conflicts, prompts,
    /// find bar, command line (D050); contexts without bindings or commands are left out.
    pub fn listing(&self) -> Vec<ContextListing> {
        CONTEXT_ORDER
            .iter()
            .map(|&context| ContextListing {
                context,
                bindings: self
                    .entries
                    .iter()
                    .filter(|(c, _)| *c == context)
                    .map(|(_, b)| b.clone())
                    .collect(),
                commands: if context == Context::CommandLine {
                    self.commands.clone()
                } else {
                    Vec::new()
                },
            })
            .filter(|l| !l.bindings.is_empty() || !l.commands.is_empty())
            .collect()
    }

    /// What `keys` is in `context`: bound, a prefix, both or neither. The comparison and
    /// conflict contexts are asked together, as both are active in a pane (D042). A key with
    /// a pane-scoped binding and an unscoped one, such as meld's `alt+right` (see [`Binding`]),
    /// answers with the first in table order, the scoped one; pane gating is S034's.
    pub fn lookup(&self, context: Context, keys: &KeySequence) -> Lookup {
        let wanted = keys.events();
        let mut lookup = Lookup {
            action: None,
            prefix: false,
        };
        let mut bound = false;
        for (_, b) in self
            .entries
            .iter()
            .filter(|(c, _)| c.shares_keys_with(context))
        {
            let events = b.keys.events();
            if events == wanted {
                if !bound {
                    bound = true;
                    lookup.action = b.action;
                }
            } else if events.starts_with(wanted) {
                lookup.prefix = true;
            }
        }
        lookup
    }

    /// A table of `bindings` and `commands`.
    fn new(bindings: &[(Context, &str, Option<Action>)], commands: Vec<Command>) -> Table {
        Table {
            entries: bindings
                .iter()
                .map(|&(context, keys, action)| (context, Binding::new(notation(keys), action)))
                .collect(),
            commands,
        }
    }

    /// Binds `keys` to `action` in the action's context, replacing every binding of the same
    /// keys among the keys active with it (both of meld's `alt+right` pair, see [`Binding`]).
    ///
    /// When `action` is `None` (the override `none`, D031) the override names no context: it
    /// removes the bindings of `keys` in the panes (comparison and conflicts) when there are
    /// any, and otherwise its sidebar binding, so a key bound in both places stays bound in the
    /// sidebar (D063).
    fn apply(&mut self, keys: &KeySequence, action: Option<Action>) {
        let Some(action) = action else {
            let in_pane = self
                .entries
                .iter()
                .any(|(c, b)| c.shares_keys_with(Context::Comparison) && b.keys == *keys);
            let reach = if in_pane {
                Context::Comparison
            } else {
                Context::Sidebar
            };
            self.entries
                .retain(|(c, b)| !(c.shares_keys_with(reach) && b.keys == *keys));
            return;
        };
        let home = action.home();
        let binding = Binding::new(keys.clone(), Some(action));
        let mut placed = false;
        self.entries.retain_mut(|(c, b)| {
            if !c.shares_keys_with(home) || b.keys != *keys {
                return true;
            }
            if !placed && *c == home {
                *b = binding.clone();
                placed = true;
                return true;
            }
            false
        });
        if !placed {
            self.entries.push((home, binding));
        }
    }
}

/// A key sequence of the built-in tables.
fn notation(keys: &str) -> KeySequence {
    // The tables are constant, so a failure is a bug in them; the S033 tests build every table.
    KeySequence::parse(keys).expect("built-in tables use valid key notation")
}

/// A keymap: its tables, with any overrides applied.
#[derive(Clone, Debug)]
pub struct Keymap {
    name: KeymapName,
    tables: Vec<(KeySection, Table)>,
}

/// An invalid override, naming the line it was written on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeymapError {
    line: usize,
    message: String,
}

impl KeymapError {
    /// The 1-based line of the offending override.
    pub fn line(&self) -> usize {
        self.line
    }
}

impl fmt::Display for KeymapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for KeymapError {}

impl Keymap {
    /// The default tables of `name`.
    pub fn defaults(name: KeymapName) -> Keymap {
        let tables = match name {
            KeymapName::Meld => vec![(KeySection::Meld, defaults::meld())],
            KeymapName::Vim => vec![
                (KeySection::VimNormal, defaults::vim_normal()),
                // mend binds nothing of its own in these modes (D055); the editor's keys are
                // edtui's.
                (KeySection::VimInsert, Table::new(&[], Vec::new())),
                (KeySection::VimVisual, Table::new(&[], Vec::new())),
            ],
        };
        Keymap { name, tables }
    }

    /// Which keymap this is.
    pub(super) fn name(&self) -> KeymapName {
        self.name
    }

    /// The default tables of `name` with `overrides` merged over them in order (D031, D061).
    /// Every override is validated; those of the other keymap's sections change nothing.
    pub fn with_overrides(
        name: KeymapName,
        overrides: &[KeyOverride],
    ) -> Result<Keymap, KeymapError> {
        let mut keymap = Keymap::defaults(name);
        for o in overrides {
            let action = override_action(o)?;
            if let Some((_, table)) = keymap.tables.iter_mut().find(|(s, _)| *s == o.section) {
                table.apply(&o.keys, action);
            }
        }
        Ok(keymap)
    }

    /// The table of a section, `None` if the keymap has no such table.
    pub fn table(&self, section: KeySection) -> Option<&Table> {
        self.tables
            .iter()
            .find(|(s, _)| *s == section)
            .map(|(_, t)| t)
    }
}

/// The action of an override, `None` for the removal marker `none`.
fn override_action(o: &KeyOverride) -> Result<Option<Action>, KeymapError> {
    if o.action == "none" {
        return Ok(None);
    }
    let action = Action::parse(&o.action).map_err(|e| KeymapError {
        line: o.line,
        message: e.to_string(),
    })?;
    let mode = match o.section {
        KeySection::Meld | KeySection::VimNormal => return Ok(Some(action)),
        KeySection::VimInsert => "insert",
        KeySection::VimVisual => "visual",
    };
    if action.is_editing() {
        return Ok(Some(action));
    }
    Err(KeymapError {
        line: o.line,
        message: format!(
            "'{}' is a mend action and cannot be bound in [keys.vim.{mode}]; \
             bind it in [keys.vim.normal]",
            action.name()
        ),
    })
}

/// The built-in tables (`design/mend.md` §6, D036, D041, D042, D044, D046, D050, D054, D055).
mod defaults {
    use super::{Action, Command, Context, Table};

    use Action::*;
    use Context::{Comparison, Conflicts, FindBar, Prompts, Sidebar};

    /// The sidebar keys, the same in both keymaps (D055).
    const SIDEBAR: [(Context, &str, Option<Action>); 14] = [
        (Sidebar, "up", Some(SidebarUp)),
        (Sidebar, "k", Some(SidebarUp)),
        (Sidebar, "down", Some(SidebarDown)),
        (Sidebar, "j", Some(SidebarDown)),
        (Sidebar, "home", Some(SidebarFirst)),
        (Sidebar, "g", Some(SidebarFirst)),
        (Sidebar, "end", Some(SidebarLast)),
        (Sidebar, "G", Some(SidebarLast)),
        (Sidebar, "enter", Some(OpenFile)),
        (Sidebar, "r", Some(RestoreFile)),
        (Sidebar, "x", Some(DiscardRecovery)),
        (Sidebar, "?", Some(ShowKeys)),
        (Sidebar, "/", Some(FilterFiles)),
        (Sidebar, "esc", Some(CloseSidebar)),
    ];

    /// The fixed answers of the quit prompt (`s`, `d`, `c`, `esc`) and the file-changed prompt
    /// (`o`, `r`, `c`, `esc`); `enter` answers nothing (D017, D018, D055).
    const PROMPTS_AND_FIND_BAR: [(Context, &str, Option<Action>); 10] = [
        (Prompts, "s", None),
        (Prompts, "d", None),
        (Prompts, "o", None),
        (Prompts, "r", None),
        (Prompts, "c", None),
        (Prompts, "esc", None),
        (FindBar, "enter", None),
        (FindBar, "up", None),
        (FindBar, "down", None),
        (FindBar, "esc", None),
    ];

    /// The meld keymap (D036, D042, D044, D054, D055, D059).
    pub(super) fn meld() -> Table {
        let own: &[(Context, &str, Option<Action>)] = &[
            (Comparison, "alt+down", Some(NextChange)),
            (Comparison, "ctrl+d", Some(NextChange)),
            (Comparison, "alt+up", Some(PreviousChange)),
            (Comparison, "ctrl+e", Some(PreviousChange)),
            (Comparison, "alt+shift+down", Some(NextFile)),
            (Comparison, "alt+shift+up", Some(PreviousFile)),
            (Comparison, "ctrl+o", Some(FocusNext)),
            (Comparison, "ctrl+shift+o", Some(FocusPrevious)),
            (Comparison, "alt+shift+right", Some(TakeChange)),
            (Comparison, "alt+right", Some(PutChange)),
            (Comparison, "ctrl+b", Some(ToggleSidebar)),
            (Comparison, "ctrl+s", Some(Save)),
            (Comparison, "ctrl+shift+l", Some(SaveAll)),
            (Comparison, "ctrl+r", Some(Refresh)),
            (Comparison, "f5", Some(Refresh)),
            (Comparison, "ctrl+q", Some(Quit)),
            (Comparison, "ctrl+f", Some(Find)),
            (Comparison, "ctrl+g", Some(FindNext)),
            (Comparison, "f3", Some(FindNext)),
            (Comparison, "ctrl+shift+g", Some(FindPrevious)),
            (Comparison, "shift+f3", Some(FindPrevious)),
            (Comparison, "ctrl+i", Some(GoToLine)),
            (Comparison, "ctrl+l", Some(GoToLine)),
            (Comparison, "ctrl+z", Some(Undo)),
            (Comparison, "ctrl+shift+z", Some(Redo)),
            (Comparison, "ctrl+y", Some(Redo)),
            (Comparison, "ctrl+p", Some(ShowKeys)),
            // The editing keys of D054; alt+right moves by word where put-change does not
            // apply, in the right pane (D046).
            (Comparison, "up", Some(MoveUp)),
            (Comparison, "down", Some(MoveDown)),
            (Comparison, "left", Some(MoveLeft)),
            (Comparison, "right", Some(MoveRight)),
            (Comparison, "alt+left", Some(MoveWordLeft)),
            (Comparison, "alt+right", Some(MoveWordRight)),
            (Comparison, "ctrl+left", Some(MoveWordLeft)),
            (Comparison, "ctrl+right", Some(MoveWordRight)),
            (Comparison, "home", Some(MoveLineStart)),
            (Comparison, "end", Some(MoveLineEnd)),
            (Comparison, "ctrl+home", Some(MoveFileStart)),
            (Comparison, "ctrl+end", Some(MoveFileEnd)),
            (Comparison, "pageup", Some(MovePageUp)),
            (Comparison, "pagedown", Some(MovePageDown)),
            (Comparison, "shift+up", Some(SelectUp)),
            (Comparison, "shift+down", Some(SelectDown)),
            (Comparison, "shift+left", Some(SelectLeft)),
            (Comparison, "shift+right", Some(SelectRight)),
            (Comparison, "ctrl+shift+left", Some(SelectWordLeft)),
            (Comparison, "ctrl+shift+right", Some(SelectWordRight)),
            (Comparison, "shift+home", Some(SelectLineStart)),
            (Comparison, "shift+end", Some(SelectLineEnd)),
            (Comparison, "ctrl+shift+home", Some(SelectFileStart)),
            (Comparison, "ctrl+shift+end", Some(SelectFileEnd)),
            (Comparison, "shift+pageup", Some(SelectPageUp)),
            (Comparison, "shift+pagedown", Some(SelectPageDown)),
            (Comparison, "ctrl+a", Some(SelectAll)),
            (Comparison, "ctrl+c", Some(Copy)),
            (Comparison, "ctrl+x", Some(Cut)),
            (Comparison, "ctrl+v", Some(Paste)),
            (Comparison, "backspace", Some(DeleteBefore)),
            (Comparison, "delete", Some(DeleteAfter)),
            (Comparison, "ctrl+w", Some(DeleteWordBefore)),
            (Comparison, "enter", Some(NewLine)),
            (Comparison, "tab", Some(Indent)),
            (Comparison, "shift+tab", Some(Unindent)),
            (Comparison, "esc", Some(ClearSelection)),
            (Conflicts, "ctrl+k", Some(NextConflict)),
            (Conflicts, "ctrl+j", Some(PreviousConflict)),
            (Conflicts, "ctrl+u", Some(TakeBoth)),
            (Conflicts, "ctrl+t", Some(CycleConflictSide)),
        ];
        Table::new(&[own, &SIDEBAR, &PROMPTS_AND_FIND_BAR].concat(), Vec::new())
    }

    /// The vim keymap's normal mode and command line (D036, D041, D042, D044, D050, D055).
    pub(super) fn vim_normal() -> Table {
        let own: &[(Context, &str, Option<Action>)] = &[
            (Comparison, "] c", Some(NextChange)),
            (Comparison, "[ c", Some(PreviousChange)),
            (Comparison, "] f", Some(NextFile)),
            (Comparison, "[ f", Some(PreviousFile)),
            (Comparison, "ctrl+w h", Some(FocusLeft)),
            (Comparison, "ctrl+w l", Some(FocusRight)),
            (Comparison, "ctrl+w w", Some(FocusNext)),
            (Comparison, "ctrl+w shift+w", Some(FocusPrevious)),
            (Comparison, "d o", Some(TakeChange)),
            (Comparison, "d p", Some(PutChange)),
            (Comparison, "-", Some(ToggleSidebar)),
            (Comparison, "/", Some(Find)),
            (Comparison, "n", Some(FindNext)),
            (Comparison, "shift+n", Some(FindPrevious)),
            (Comparison, "u", Some(Undo)),
            (Comparison, "ctrl+r", Some(Redo)),
            (Comparison, "?", Some(ShowKeys)),
            (Conflicts, "] n", Some(NextConflict)),
            (Conflicts, "[ n", Some(PreviousConflict)),
            (Conflicts, "g b", Some(TakeBoth)),
            (Conflicts, "g s", Some(CycleConflictSide)),
        ];
        let commands = [
            (":w", &[Save][..]),
            (":wa", &[SaveAll]),
            (":e", &[Refresh]),
            (":q", &[Quit]),
            (":qa", &[Quit]),
            (":q!", &[QuitDiscard]),
            (":qa!", &[QuitDiscard]),
            (":wq", &[Save, Quit]),
            (":x", &[Save, Quit]),
            (":wqa", &[SaveAll, Quit]),
            (":xa", &[SaveAll, Quit]),
            (":help", &[ShowKeys]),
            (":<n>", &[GoToLine]),
        ]
        .into_iter()
        .map(|(name, actions)| Command {
            name: name.to_string(),
            actions: actions.to_vec(),
        })
        .collect();
        Table::new(&[own, &SIDEBAR, &PROMPTS_AND_FIND_BAR].concat(), commands)
    }
}
