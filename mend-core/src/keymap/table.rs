//! Actions and the default vim and meld key tables (D003, D031, D036, D050, D055, D063).

use std::fmt;

use super::KeySequence;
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

    };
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
        todo!("S033")
    }

    /// The action with the kebab-case `name`; `none` and unknown names are errors.
    pub fn parse(name: &str) -> Result<Action, ActionParseError> {
        let _ = name;
        todo!("S033")
    }

    /// The kebab-case name.
    pub fn name(self) -> &'static str {
        todo!("S033")
    }

    /// The short human label used by the keys overlay (D050, D063).
    pub fn label(self) -> &'static str {
        todo!("S033")
    }

    /// Whether this is one of mend's review actions (not an editing or sidebar action).
    pub fn is_review(self) -> bool {
        todo!("S033")
    }

    /// Whether the action also applies with the sidebar focused (D055, D063).
    pub fn applies_in_sidebar(self) -> bool {
        todo!("S033")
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
        todo!("S033")
    }

    /// What `keys` is in `context`: bound, a prefix, both or neither (D033).
    pub fn lookup(&self, context: Context, keys: &KeySequence) -> Lookup {
        let _ = (context, keys);
        todo!("S033")
    }
}

/// A keymap: its tables, with any overrides applied.
#[derive(Clone, Debug)]
pub struct Keymap {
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
        todo!("S033")
    }
}

impl fmt::Display for KeymapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("S033")
    }
}

impl std::error::Error for KeymapError {}

impl Keymap {
    /// The default tables of `name`.
    pub fn defaults(name: KeymapName) -> Keymap {
        let _ = name;
        todo!("S033")
    }

    /// The default tables of `name` with `overrides` merged over them in order (D031, D061).
    /// Every override is validated; those of the other keymap's sections change nothing.
    pub fn with_overrides(
        name: KeymapName,
        overrides: &[KeyOverride],
    ) -> Result<Keymap, KeymapError> {
        let _ = (name, overrides);
        todo!("S033")
    }

    /// The table of a section, `None` if the keymap has no such table.
    pub fn table(&self, section: KeySection) -> Option<&Table> {
        let _ = section;
        todo!("S033")
    }
}
