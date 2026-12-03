//! Key sequence matching in front of the editor (D031, D033, D046, D055, D056, D061, D063).

use super::editor::{VIM_LEAVING_NORMAL, VIM_NORMAL, VIM_NORMAL_MEND, VIM_NORMAL_WITH_ARGUMENT};
use super::{Action, Context, KeyCode, KeyEvent, KeySequence, Keymap, Modifiers, PaneScope};
use crate::config::{KeySection, KeymapName};

/// The region that has the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// The file list.
    Sidebar,
    /// The left, read-only pane.
    LeftPane,
    /// The right, editable pane.
    RightPane,
    /// The commit list of history mode (S086; D076).
    CommitList,
    /// The message panel of history mode (S086; D076).
    MessagePanel,
}

/// The vim mode of the focused pane; the meld keymap has no modes and is always `Normal`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VimMode {
    /// Normal mode.
    Normal,
    /// Insert mode.
    Insert,
    /// Visual mode.
    Visual,
}

/// What the matcher needs to know about the screen for one key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Situation {
    /// The focused region.
    pub focus: Focus,
    /// The vim mode.
    pub mode: VimMode,
}

/// What the matcher asks its caller to do with a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// Run one of mend's actions.
    Action(Action),
    /// Pass this key to the editor, as it arrived.
    Editor(KeyEvent),
}

/// An event other than a key that discards what the matcher holds (D063).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interrupt {
    /// The focus moved to another region.
    FocusChange,
    /// A mouse click.
    MouseClick,
    /// Another file was opened.
    FileSwitch,
    /// The comparison was refreshed.
    Refresh,
}

/// The matcher's whole state, a value that can be inspected and compared (D033).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatcherState {
    /// The keys held back, as they arrived.
    pub held: Vec<KeyEvent>,
    /// The count typed so far, if any.
    pub count: Option<u32>,
}

/// The largest count; larger ones are reduced to it (D056).
const MAX_COUNT: u32 = 999;

/// One of mend's own bindings, with where it applies.
#[derive(Clone, Debug)]
struct MendBinding {
    /// The keys, normalized.
    keys: Vec<KeyEvent>,
    /// The action it runs.
    action: Action,
    /// The one pane it is limited to, if any (D046).
    scope: Option<PaneScope>,
    /// Whether it is bound only while the kitty protocol is active (D055).
    kitty_only: bool,
    /// Whether it applies with a pane focused: it is bound in a pane context.
    in_pane: bool,
    /// Whether it applies with the sidebar focused: it is bound in the sidebar context, or it is
    /// a global action that also works there (D063). A global action has both flags.
    in_sidebar: bool,
    /// Whether, among the regions that take the sidebar's keys, it applies only in the commit
    /// list and the message panel (D076).
    only_in_navigator: bool,
}

/// A command of the editor: its keys, whether it waits for a character argument and whether it
/// leaves normal mode.
#[derive(Clone, Debug)]
struct EditorCommand {
    /// The keys, normalized.
    keys: Vec<KeyEvent>,
    /// Whether the command takes the next key as a character argument (D063).
    argument: bool,
    /// Whether the command enters insert or visual mode, so a count sends it once (S034 AC23).
    leaves_normal: bool,
    /// Whether it is bound only while the kitty protocol is active (D055).
    kitty_only: bool,
}

/// How a sequence of keys relates to a set of bindings.
enum Match<T> {
    /// It equals a binding.
    Exact(T),
    /// It is a proper prefix of a binding.
    Prefix,
    /// Neither.
    Neither,
}

/// The matcher: a pure state machine over key events.
#[derive(Clone, Debug)]
pub struct Matcher {
    vim: bool,
    mend: Vec<MendBinding>,
    editor: Vec<EditorCommand>,
    kitty: bool,
    state: MatcherState,
}

impl Matcher {
    /// A matcher over `keymap`, with the kitty protocol off and nothing held.
    pub fn new(keymap: &Keymap) -> Matcher {
        let vim = keymap.name() == KeymapName::Vim;
        // mend binds nothing of its own in vim's insert and visual modes (D061), so the normal
        // table holds every binding the matcher needs.
        let table = keymap.table(if vim {
            KeySection::VimNormal
        } else {
            KeySection::Meld
        });
        let mut mend = Vec::new();
        let mut editor = Vec::new();
        for listing in table.map(|t| t.listing()).unwrap_or_default() {
            let in_pane = matches!(listing.context, Context::Comparison | Context::Conflicts);
            if !in_pane && listing.context != Context::Sidebar {
                continue;
            }
            for binding in listing.bindings {
                let Some(action) = binding.action else {
                    continue;
                };
                let keys = normalized(binding.keys.events());
                if action.is_editing() {
                    // Editing keys reach the editor; they only tell when a command is complete.
                    editor.push(EditorCommand {
                        keys,
                        argument: false,
                        leaves_normal: false,
                        kitty_only: binding.kitty_only,
                    });
                    continue;
                }
                mend.push(MendBinding {
                    keys,
                    action,
                    scope: binding.scope,
                    kitty_only: binding.kitty_only,
                    in_pane,
                    in_sidebar: !in_pane || action.applies_in_sidebar(),
                    only_in_navigator: action.only_in_navigator(),
                });
            }
        }
        if vim {
            let builtin = |list: &[&str], argument| {
                list.iter()
                    .map(|text| EditorCommand {
                        // The lists are constant, so a failure is a bug in them; the S034 tests
                        // build every vim matcher.
                        keys: normalized(
                            KeySequence::parse(text)
                                .expect("editor table uses valid key notation")
                                .events(),
                        ),
                        argument,
                        leaves_normal: VIM_LEAVING_NORMAL.contains(text),
                        kitty_only: false,
                    })
                    .collect::<Vec<_>>()
            };
            editor.extend(builtin(VIM_NORMAL_WITH_ARGUMENT, true));
            editor.extend(builtin(VIM_NORMAL, false));
            editor.extend(builtin(VIM_NORMAL_MEND, false));
        }
        Matcher {
            vim,
            mend,
            editor,
            kitty: false,
            state: MatcherState::default(),
        }
    }

    /// Tells the matcher whether the kitty keyboard protocol is active (D055).
    pub fn set_kitty(&mut self, active: bool) {
        self.kitty = active;
    }

    /// Feeds one key; returns what to do with it and with any keys held before it. An empty
    /// result means the key was held or ignored.
    pub fn key(&mut self, event: KeyEvent, situation: Situation) -> Vec<Output> {
        // The sidebar and the commit navigator's panels are no editor (D063, D076).
        let in_sidebar = !matches!(situation.focus, Focus::LeftPane | Focus::RightPane);
        if self.vim && !in_sidebar && situation.mode != VimMode::Normal {
            // mend binds nothing in vim's insert and visual modes (D055, D061).
            return self.replay(event, 1);
        }
        let key = event.normalized();
        if key.code == KeyCode::Esc && self.state != MatcherState::default() {
            self.state = MatcherState::default();
            if !in_sidebar {
                return vec![Output::Editor(event)];
            }
        }
        if self.vim && self.state.held.is_empty() && self.take_count_digit(key) {
            return Vec::new();
        }
        let times = self.state.count.unwrap_or(1);
        let mut keys = normalized(&self.state.held);
        // An editor command waiting for its character argument, which this key completes.
        let pending_argument = match self.editor_match(&keys) {
            Match::Exact(command) if command.argument => Some(command.leaves_normal),
            _ => None,
        };
        // An editor command started but not complete, such as `d` before `w` (D056, D063).
        let operator_pending =
            !keys.is_empty() && matches!(self.editor_match(&keys), Match::Prefix);
        keys.push(key);
        match self.mend_match(&keys, situation.focus) {
            Match::Exact(action) => {
                self.state = MatcherState::default();
                return repeat(&[Output::Action(action)], times);
            }
            Match::Prefix => return self.hold(event),
            Match::Neither => {}
        }
        if in_sidebar {
            // The sidebar and the navigator are no editor: keys without a binding there are
            // ignored (D063, D076).
            self.state = MatcherState::default();
            return Vec::new();
        }
        if let Some(leaves_normal) = pending_argument {
            return self.replay(event, if leaves_normal { 1 } else { times });
        }
        if self.vim && operator_pending && digit(key).is_some() {
            // A count inside an operator is not supported: the digits are dropped (D056).
            return Vec::new();
        }
        match self.editor_match(&keys) {
            Match::Exact(command) if command.argument => self.hold(event),
            Match::Prefix => self.hold(event),
            // A command leaving normal mode runs once: the count is dropped (S034 AC23).
            Match::Exact(command) if command.leaves_normal => self.replay(event, 1),
            Match::Exact(_) => self.replay(event, times),
            Match::Neither => self.replay(event, 1),
        }
    }

    /// Discards what is held, and tells the caller to send the editor an `esc` (D063).
    ///
    /// Every cause acts alike; the caller names it so that the events that interrupt a key
    /// sequence are listed in one place, the [`Interrupt`] type.
    pub fn interrupt(&mut self, _cause: Interrupt) -> Vec<Output> {
        self.state = MatcherState::default();
        vec![Output::Editor(KeyEvent::new(
            KeyCode::Esc,
            Modifiers::default(),
        ))]
    }

    /// The held keys and the count.
    pub fn state(&self) -> MatcherState {
        self.state.clone()
    }

    /// Adds `key` to the count if it is a count digit: `1` to `9`, or `0` after them (D056).
    fn take_count_digit(&mut self, key: KeyEvent) -> bool {
        let Some(d) = digit(key) else {
            return false;
        };
        match self.state.count {
            None if d == 0 => false,
            count => {
                let n = count.unwrap_or(0).saturating_mul(10).saturating_add(d);
                self.state.count = Some(n.min(MAX_COUNT));
                true
            }
        }
    }

    /// Holds `event` back from the editor; nothing is output.
    fn hold(&mut self, event: KeyEvent) -> Vec<Output> {
        self.state.held.push(event);
        Vec::new()
    }

    /// The held keys and `event`, as they arrived, `times` times over; nothing is held after.
    fn replay(&mut self, event: KeyEvent, times: u32) -> Vec<Output> {
        let mut keys = std::mem::take(&mut self.state).held;
        keys.push(event);
        let once: Vec<Output> = keys.into_iter().map(Output::Editor).collect();
        repeat(&once, times)
    }

    /// `keys` against mend's bindings that apply in `focus` (D046, D055).
    fn mend_match(&self, keys: &[KeyEvent], focus: Focus) -> Match<Action> {
        let applies = |b: &&MendBinding| {
            (self.kitty || !b.kitty_only)
                && match focus {
                    Focus::Sidebar => b.in_sidebar && !b.only_in_navigator,
                    Focus::LeftPane => b.in_pane && b.scope != Some(PaneScope::Right),
                    Focus::RightPane => b.in_pane && b.scope != Some(PaneScope::Left),
                    // The navigator's panels take the sidebar's keys (D076).
                    Focus::CommitList | Focus::MessagePanel => b.in_sidebar,
                }
        };
        best_match(self.mend.iter().filter(applies), keys, |b| {
            (b.keys.as_slice(), b.action)
        })
    }

    /// `keys` against the editor's commands; an exact match gives the command.
    fn editor_match(&self, keys: &[KeyEvent]) -> Match<&EditorCommand> {
        let commands = self.editor.iter().filter(|c| self.kitty || !c.kitty_only);
        best_match(commands, keys, |c| (c.keys.as_slice(), c))
    }
}

/// The first binding equal to `keys`, else whether `keys` is a proper prefix of one.
fn best_match<'a, B: 'a, T>(
    bindings: impl Iterator<Item = &'a B>,
    keys: &[KeyEvent],
    parts: impl Fn(&'a B) -> (&'a [KeyEvent], T),
) -> Match<T> {
    let mut prefix = false;
    for binding in bindings {
        let (bound, value) = parts(binding);
        if bound == keys {
            return Match::Exact(value);
        }
        prefix |= bound.starts_with(keys);
    }
    if prefix {
        Match::Prefix
    } else {
        Match::Neither
    }
}

/// `keys`, each normalized for comparing with bindings (S031).
fn normalized(keys: &[KeyEvent]) -> Vec<KeyEvent> {
    keys.iter().map(|k| k.normalized()).collect()
}

/// The value of a plain digit key.
fn digit(key: KeyEvent) -> Option<u32> {
    match key.code {
        KeyCode::Char(c) if key.modifiers == Modifiers::default() => c.to_digit(10),
        _ => None,
    }
}

/// `outputs`, `times` times over, in order.
fn repeat(outputs: &[Output], times: u32) -> Vec<Output> {
    (0..times).flat_map(|_| outputs.iter().copied()).collect()
}
