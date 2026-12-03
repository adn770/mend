//! Actions and the default vim and meld key tables (D003, D031, D036, D050, D055, D063).

use std::fmt;

use super::{KeyCode, KeyEvent, KeySequence, Modifiers};
use crate::config::{KeyOverride, KeySection, KeymapName};

/// Declares the action table: one row per action with its kebab-case name, its label for the
/// keys overlay, its kind and its topic in the keys overlay (D031, D050, D063, D070).
macro_rules! actions {
    ($($variant:ident => $name:literal, $label:literal, $kind:ident, $topic:ident;)*) => {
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

            /// The topic the keys overlay lists the action under (D070).
            pub fn topic(self) -> Topic {
                match self {
                    $(Action::$variant => Topic::$topic,)*
                }
            }
        }
    };
}

/// A topic of the keys overlay, in the order the overlay lists them (D070).
///
/// Most topics gather actions: [`Action::topic`] names them. Three hold keys that run no single
/// action and no action is ever under them: [`Topic::Prompts`] and [`Topic::FindBar`] list the
/// fixed keys of their contexts, and [`Topic::CommandLine`] the vim commands that run more than
/// one action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Topic {
    /// Moving between changes and files, taking and putting changes.
    Changes,
    /// Moving between conflicts and resolving them.
    Conflicts,
    /// Saving, refreshing, restoring and discarding files.
    Files,
    /// Finding text, going to a line and filtering files.
    Find,
    /// Undo and redo.
    Undo,
    /// Focus, the sidebar and the keys overlay.
    View,
    /// Switching to the history view and moving through it (S086; D076).
    History,
    /// The meld editing moves.
    Cursor,
    /// The meld selection moves.
    Selection,
    /// Copying, cutting, pasting, deleting and indenting.
    Editing,
    /// Moving in the sidebar's list, opening a file and closing the sidebar.
    SidebarList,
    /// The answers of the quit and file-changed prompts: fixed keys, no action.
    Prompts,
    /// The keys of the find bar: fixed keys, no action.
    FindBar,
    /// The vim `:` commands that run more than one action: no single action.
    CommandLine,
    /// Quitting.
    Quit,
}

impl Topic {
    /// Every topic, in the order of the overlay (D070).
    pub const ALL: [Topic; 15] = [
        Topic::Changes,
        Topic::Conflicts,
        Topic::Files,
        Topic::Find,
        Topic::Undo,
        Topic::View,
        // With the review topics it belongs to, before the editing ones that history mode's
        // read-only panes do not use.
        Topic::History,
        Topic::Cursor,
        Topic::Selection,
        Topic::Editing,
        Topic::SidebarList,
        Topic::Prompts,
        Topic::FindBar,
        Topic::CommandLine,
        Topic::Quit,
    ];

    /// The heading the overlay gives the topic (D070).
    pub fn title(self) -> &'static str {
        match self {
            Topic::Changes => "Changes",
            Topic::Conflicts => "Conflicts",
            Topic::Files => "Files",
            Topic::Find => "Find",
            Topic::Undo => "Undo",
            Topic::View => "View",
            Topic::History => "History",
            Topic::Cursor => "Cursor",
            Topic::Selection => "Selection",
            Topic::Editing => "Editing",
            Topic::SidebarList => "Sidebar list",
            Topic::Prompts => "Prompts",
            Topic::FindBar => "Find bar",
            Topic::CommandLine => "Command line",
            Topic::Quit => "Quit",
        }
    }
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
    /// An action of history mode that works in every region, as a global one does (D076).
    History,
    /// An action of history mode acting only with the commit list or the message panel focused
    /// (D076).
    Navigator,
    /// An editing action of the editor (D054, D055).
    Editing,
}

actions! {
    NextChange => "next-change", "next change", Pane, Changes;
    PreviousChange => "previous-change", "previous change", Pane, Changes;
    NextFile => "next-file", "next file", Global, Changes;
    PreviousFile => "previous-file", "previous file", Global, Changes;
    FocusLeft => "focus-left", "focus the region on the left", Global, View;
    FocusRight => "focus-right", "focus the region on the right", Global, View;
    FocusNext => "focus-next", "focus the next region", Global, View;
    FocusPrevious => "focus-previous", "focus the previous region", Global, View;
    TakeChange => "take-change", "take change from the left", Pane, Changes;
    PutChange => "put-change", "put change to the right", Pane, Changes;
    ToggleSidebar => "toggle-sidebar", "show or hide the sidebar", Global, View;
    RestoreFile => "restore-file", "restore deleted file", SidebarReview, Files;
    DiscardRecovery => "discard-recovery", "discard recovery copy", SidebarReview, Files;
    ShowKeys => "show-keys", "show keys", Global, View;
    FilterFiles => "filter-files", "filter files", SidebarReview, Find;
    NextConflict => "next-conflict", "next conflict", Conflict, Conflicts;
    PreviousConflict => "previous-conflict", "previous conflict", Conflict, Conflicts;
    TakeBoth => "take-both", "take both sides", Conflict, Conflicts;
    CycleConflictSide => "cycle-conflict-side", "cycle conflict side", Conflict, Conflicts;
    Save => "save", "save", Global, Files;
    SaveAll => "save-all", "save all", Global, Files;
    Refresh => "refresh", "refresh", Global, Files;
    Quit => "quit", "quit", Global, Quit;
    QuitDiscard => "quit-discard", "quit discarding edits", Pane, Quit;
    Find => "find", "find", Pane, Find;
    FindNext => "find-next", "next match", Pane, Find;
    FindPrevious => "find-previous", "previous match", Pane, Find;
    GoToLine => "go-to-line", "go to line", Pane, Find;
    Undo => "undo", "undo", Pane, Undo;
    Redo => "redo", "redo", Pane, Undo;
    SidebarUp => "sidebar-up", "select previous file", Sidebar, SidebarList;
    SidebarDown => "sidebar-down", "select next file", Sidebar, SidebarList;
    SidebarFirst => "sidebar-first", "select first file", Sidebar, SidebarList;
    SidebarLast => "sidebar-last", "select last file", Sidebar, SidebarList;
    OpenFile => "open-file", "open file", Sidebar, SidebarList;
    CloseSidebar => "close-sidebar", "close floating sidebar", Sidebar, SidebarList;
    MoveUp => "move-up", "cursor up", Editing, Cursor;
    MoveDown => "move-down", "cursor down", Editing, Cursor;
    MoveLeft => "move-left", "cursor left", Editing, Cursor;
    MoveRight => "move-right", "cursor right", Editing, Cursor;
    MoveWordLeft => "move-word-left", "word left", Editing, Cursor;
    MoveWordRight => "move-word-right", "word right", Editing, Cursor;
    MoveLineStart => "move-line-start", "line start", Editing, Cursor;
    MoveLineEnd => "move-line-end", "line end", Editing, Cursor;
    MoveFileStart => "move-file-start", "file start", Editing, Cursor;
    MoveFileEnd => "move-file-end", "file end", Editing, Cursor;
    MovePageUp => "move-page-up", "page up", Editing, Cursor;
    MovePageDown => "move-page-down", "page down", Editing, Cursor;
    SelectUp => "select-up", "select up", Editing, Selection;
    SelectDown => "select-down", "select down", Editing, Selection;
    SelectLeft => "select-left", "select left", Editing, Selection;
    SelectRight => "select-right", "select right", Editing, Selection;
    SelectWordLeft => "select-word-left", "select word left", Editing, Selection;
    SelectWordRight => "select-word-right", "select word right", Editing, Selection;
    SelectLineStart => "select-line-start", "select to line start", Editing, Selection;
    SelectLineEnd => "select-line-end", "select to line end", Editing, Selection;
    SelectFileStart => "select-file-start", "select to file start", Editing, Selection;
    SelectFileEnd => "select-file-end", "select to file end", Editing, Selection;
    SelectPageUp => "select-page-up", "select page up", Editing, Selection;
    SelectPageDown => "select-page-down", "select page down", Editing, Selection;
    SelectAll => "select-all", "select all", Editing, Selection;
    Copy => "copy", "copy", Editing, Editing;
    Cut => "cut", "cut", Editing, Editing;
    Paste => "paste", "paste", Editing, Editing;
    DeleteBefore => "delete-before", "delete before cursor", Editing, Editing;
    DeleteAfter => "delete-after", "delete after cursor", Editing, Editing;
    DeleteWordBefore => "delete-word-before", "delete word before cursor", Editing, Editing;
    NewLine => "new-line", "new line", Editing, Editing;
    Indent => "indent", "indent", Editing, Editing;
    Unindent => "unindent", "un-indent", Editing, Editing;
    ClearSelection => "clear-selection", "clear selection", Editing, Selection;
    DeleteLine => "delete-line", "delete line", Editing, Editing;
    ToggleHistory => "toggle-history", "show history or review", History, History;
    NextCommit => "next-commit", "next commit", History, History;
    PreviousCommit => "previous-commit", "previous commit", History, History;
    ToggleNavigator => "toggle-navigator", "show or hide the navigator", History, History;
    ToggleDetails => "toggle-details", "show or hide the details", Navigator, History;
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
            Kind::Global | Kind::SidebarReview | Kind::Sidebar | Kind::History | Kind::Navigator
        )
    }

    /// Whether the action acts only with the commit list or the message panel focused, not in
    /// the sidebar its keys are bound in (D076).
    pub(super) fn only_in_navigator(self) -> bool {
        self.row().2 == Kind::Navigator
    }

    /// Whether this is an editing action, the only kind the vim insert and visual tables may
    /// bind (D061).
    pub fn is_editing(self) -> bool {
        self.row().2 == Kind::Editing
    }

    /// The context an override binding this action lands in.
    fn home(self) -> Context {
        match self.row().2 {
            Kind::Conflict => Context::Conflicts,
            Kind::SidebarReview | Kind::Sidebar | Kind::Navigator => Context::Sidebar,
            Kind::Pane | Kind::Global | Kind::History | Kind::Editing => Context::Comparison,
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
    /// The fixed label of a key without an action, such as a prompt answer (D063); `None` for
    /// a binding to an action, which shows the action's label.
    fixed: Option<&'static str>,
}

impl Binding {
    /// The words the keys overlay and the prompts show beside the keys: the action's label, or
    /// the fixed label of a prompt answer or find-bar key (D050, D055, D063).
    ///
    /// Every binding of a table has one or the other; only a binding whose public `action` was
    /// cleared afterwards has neither, and shows an empty label.
    pub fn label(&self) -> &'static str {
        self.action
            .map(Action::label)
            .or(self.fixed)
            .unwrap_or_default()
    }

    /// A binding of `keys` to `action`, with the scope of the action and the kitty mark of the
    /// keys.
    fn new(keys: KeySequence, action: Action) -> Binding {
        Binding::build(keys, Some(action), None)
    }

    /// A binding of `keys` to no action, shown with the fixed `label` (D063).
    fn fixed(keys: KeySequence, label: &'static str) -> Binding {
        Binding::build(keys, None, Some(label))
    }

    /// A binding of `keys` to `action` or, without one, to the `fixed` label; only [`Binding::new`]
    /// and [`Binding::fixed`] call it, so a binding has exactly one of the two.
    fn build(keys: KeySequence, action: Option<Action>, fixed: Option<&'static str>) -> Binding {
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
            fixed,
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

    /// A table of `bindings`, the keys without an action `fixed` with their labels, and
    /// `commands`.
    fn new(
        bindings: &[(Context, &str, Action)],
        fixed: &[(Context, &str, &'static str)],
        commands: Vec<Command>,
    ) -> Table {
        let bound = bindings
            .iter()
            .map(|&(context, keys, action)| (context, Binding::new(notation(keys), action)));
        let fixed = fixed
            .iter()
            .map(|&(context, keys, label)| (context, Binding::fixed(notation(keys), label)));
        Table {
            entries: bound.chain(fixed).collect(),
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
        let binding = Binding::new(keys.clone(), action);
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
                (KeySection::VimInsert, Table::new(&[], &[], Vec::new())),
                (KeySection::VimVisual, Table::new(&[], &[], Vec::new())),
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
    const SIDEBAR: [(Context, &str, Action); 14] = [
        (Sidebar, "up", SidebarUp),
        (Sidebar, "k", SidebarUp),
        (Sidebar, "down", SidebarDown),
        (Sidebar, "j", SidebarDown),
        (Sidebar, "home", SidebarFirst),
        (Sidebar, "g", SidebarFirst),
        (Sidebar, "end", SidebarLast),
        (Sidebar, "G", SidebarLast),
        (Sidebar, "enter", OpenFile),
        (Sidebar, "r", RestoreFile),
        (Sidebar, "x", DiscardRecovery),
        (Sidebar, "?", ShowKeys),
        (Sidebar, "/", FilterFiles),
        (Sidebar, "esc", CloseSidebar),
    ];

    /// The keys of the commit navigator, the same in both keymaps: bound in the sidebar's context,
    /// they act only with the commit list or the message panel focused (D076).
    const NAVIGATOR: [(Context, &str, Action); 1] = [(Sidebar, "i", ToggleDetails)];

    /// The fixed answers of the quit prompt (`s`, `d`, `c`, `esc`) and the file-changed prompt
    /// (`o`, `r`, `c`, `esc`), and the find bar's keys, with the labels the overlay and the
    /// prompts show; `enter` answers no prompt (D017, D018, D055, D063).
    const PROMPTS_AND_FIND_BAR: [(Context, &str, &str); 10] = [
        (Prompts, "s", "save all"),
        (Prompts, "d", "discard"),
        (Prompts, "o", "overwrite"),
        (Prompts, "r", "reload"),
        (Prompts, "c", "cancel"),
        (Prompts, "esc", "cancel"),
        (FindBar, "enter", "next match"),
        (FindBar, "up", "previous match"),
        (FindBar, "down", "next match"),
        (FindBar, "esc", "close"),
    ];

    /// The meld keymap (D036, D042, D044, D054, D055, D059).
    pub(super) fn meld() -> Table {
        let own: &[(Context, &str, Action)] = &[
            (Comparison, "alt+down", NextChange),
            (Comparison, "ctrl+d", NextChange),
            (Comparison, "alt+up", PreviousChange),
            (Comparison, "ctrl+e", PreviousChange),
            (Comparison, "alt+shift+down", NextFile),
            (Comparison, "alt+shift+up", PreviousFile),
            (Comparison, "ctrl+o", FocusNext),
            (Comparison, "ctrl+shift+o", FocusPrevious),
            (Comparison, "alt+shift+right", TakeChange),
            (Comparison, "alt+right", PutChange),
            (Comparison, "ctrl+b", ToggleSidebar),
            (Comparison, "ctrl+s", Save),
            (Comparison, "ctrl+shift+l", SaveAll),
            (Comparison, "ctrl+r", Refresh),
            (Comparison, "f5", Refresh),
            (Comparison, "ctrl+q", Quit),
            (Comparison, "ctrl+f", Find),
            (Comparison, "ctrl+g", FindNext),
            (Comparison, "f3", FindNext),
            (Comparison, "ctrl+shift+g", FindPrevious),
            (Comparison, "shift+f3", FindPrevious),
            (Comparison, "ctrl+i", GoToLine),
            (Comparison, "ctrl+l", GoToLine),
            (Comparison, "ctrl+z", Undo),
            (Comparison, "ctrl+shift+z", Redo),
            (Comparison, "ctrl+y", Redo),
            (Comparison, "ctrl+p", ShowKeys),
            (Comparison, "ctrl+n", ToggleHistory),
            (Comparison, "ctrl+shift+down", NextCommit),
            (Comparison, "ctrl+shift+up", PreviousCommit),
            (Comparison, "ctrl+shift+b", ToggleNavigator),
            // The editing keys of D054; alt+right moves by word where put-change does not
            // apply, in the right pane (D046).
            (Comparison, "up", MoveUp),
            (Comparison, "down", MoveDown),
            (Comparison, "left", MoveLeft),
            (Comparison, "right", MoveRight),
            (Comparison, "alt+left", MoveWordLeft),
            (Comparison, "alt+right", MoveWordRight),
            (Comparison, "ctrl+left", MoveWordLeft),
            (Comparison, "ctrl+right", MoveWordRight),
            (Comparison, "home", MoveLineStart),
            (Comparison, "end", MoveLineEnd),
            (Comparison, "ctrl+home", MoveFileStart),
            (Comparison, "ctrl+end", MoveFileEnd),
            (Comparison, "pageup", MovePageUp),
            (Comparison, "pagedown", MovePageDown),
            (Comparison, "shift+up", SelectUp),
            (Comparison, "shift+down", SelectDown),
            (Comparison, "shift+left", SelectLeft),
            (Comparison, "shift+right", SelectRight),
            (Comparison, "ctrl+shift+left", SelectWordLeft),
            (Comparison, "ctrl+shift+right", SelectWordRight),
            (Comparison, "shift+home", SelectLineStart),
            (Comparison, "shift+end", SelectLineEnd),
            (Comparison, "ctrl+shift+home", SelectFileStart),
            (Comparison, "ctrl+shift+end", SelectFileEnd),
            (Comparison, "shift+pageup", SelectPageUp),
            (Comparison, "shift+pagedown", SelectPageDown),
            (Comparison, "ctrl+a", SelectAll),
            (Comparison, "ctrl+c", Copy),
            (Comparison, "ctrl+x", Cut),
            (Comparison, "ctrl+v", Paste),
            (Comparison, "backspace", DeleteBefore),
            (Comparison, "delete", DeleteAfter),
            (Comparison, "ctrl+w", DeleteWordBefore),
            (Comparison, "enter", NewLine),
            (Comparison, "tab", Indent),
            (Comparison, "shift+tab", Unindent),
            (Comparison, "esc", ClearSelection),
            (Conflicts, "ctrl+k", NextConflict),
            (Conflicts, "ctrl+j", PreviousConflict),
            (Conflicts, "ctrl+u", TakeBoth),
            (Conflicts, "ctrl+t", CycleConflictSide),
        ];
        Table::new(
            &[own, &SIDEBAR, &NAVIGATOR].concat(),
            &PROMPTS_AND_FIND_BAR,
            Vec::new(),
        )
    }

    /// The vim keymap's normal mode and command line (D036, D041, D042, D044, D050, D055).
    pub(super) fn vim_normal() -> Table {
        let own: &[(Context, &str, Action)] = &[
            (Comparison, "] c", NextChange),
            (Comparison, "[ c", PreviousChange),
            (Comparison, "] f", NextFile),
            (Comparison, "[ f", PreviousFile),
            (Comparison, "ctrl+w h", FocusLeft),
            (Comparison, "ctrl+w l", FocusRight),
            (Comparison, "ctrl+w w", FocusNext),
            (Comparison, "ctrl+w shift+w", FocusPrevious),
            (Comparison, "d o", TakeChange),
            (Comparison, "d p", PutChange),
            (Comparison, "-", ToggleSidebar),
            (Comparison, "/", Find),
            (Comparison, "n", FindNext),
            (Comparison, "shift+n", FindPrevious),
            (Comparison, "u", Undo),
            (Comparison, "ctrl+r", Redo),
            (Comparison, "?", ShowKeys),
            (Comparison, "g l", ToggleHistory),
            (Comparison, "] l", NextCommit),
            (Comparison, "[ l", PreviousCommit),
            (Comparison, "_", ToggleNavigator),
            (Conflicts, "] n", NextConflict),
            (Conflicts, "[ n", PreviousConflict),
            (Conflicts, "g b", TakeBoth),
            (Conflicts, "g s", CycleConflictSide),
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
        Table::new(
            &[own, &SIDEBAR, &NAVIGATOR].concat(),
            &PROMPTS_AND_FIND_BAR,
            commands,
        )
    }
}
