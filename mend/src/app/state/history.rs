//! History mode in the application: the commits of the walk, the selected one, the commit
//! navigator below the panes and moving through the commits (S085, S086; D076). Reading the walk
//! on is [`walk`]'s.

use std::io;
use std::time::Duration;

use jiff::tz::TimeZone;
use mend_core::git::{Commit, CommitFile, GitError, GitRunner};
use mend_core::keymap::{Action, Focus};
use mend_core::review::ReviewModel;
use ratatui::layout::Rect;
use ratatui::widgets::Block;

use super::App;
use crate::app::loader::GitLoader;
use crate::ui::navigator::{
    CommitFilter, MessagePanel, NavigatorView, list_top, navigator_rows, panels, short_id,
    starts_hidden,
};
use crate::ui::status::Message;

mod filter;
mod walk;

use walk::{Listing, Walk};

/// How long the selection rests before the sidebar and the panes show its commit (D076).
const REST: Duration = Duration::from_millis(100);

/// The next page of the walk is read once the selection comes within this many commits of the
/// end of what is loaded (D076).
const READ_AHEAD: usize = 50;

/// The message of `next-commit` on the last commit (S086 AC5).
const LAST_COMMIT: &str = "last commit";
/// The message of `previous-commit` on the first commit (S086 AC5).
const FIRST_COMMIT: &str = "first commit";

/// The rows inside the commit list's borders in a navigator drawn in `area`.
fn list_height(area: Rect) -> usize {
    let (list, _) = panels(area);
    usize::from(Block::bordered().inner(list).height)
}

/// What history mode starts from: the first page of the walk (D076).
pub struct HistoryRun {
    /// The commits loaded, in the walk's order; the first is shown.
    pub commits: Vec<Commit>,
    /// Commits remain to load after these.
    pub more: bool,
}

/// The state of history mode.
pub(super) struct History {
    /// The commits loaded, in the walk's order.
    pub(super) commits: Vec<Commit>,
    /// Commits remain to load after these.
    pub(super) more: bool,
    /// A page after the first failed: the list says it was cut short, and no page is read
    /// again until `refresh` reads on (S091; D076, Q309).
    pub(super) cut: bool,
    /// The index of the selected commit, which the commit list marks and the message panel shows.
    pub(super) selected: usize,
    /// The commit whose files the sidebar lists and the panes show; it follows the selection once
    /// the selection has rested (D076).
    pub(super) showing: Option<Commit>,
    /// The navigator is shown; it starts hidden on a screen under 20 rows (D076).
    pub(super) shown: bool,
    /// The details subpanel is shown (D076).
    pub(super) details: bool,
    /// The first commit the list shows.
    pub(super) list_top: usize,
    /// The list keeps the selection in view; the wheel lets it go until the next keyboard move
    /// of the selection, as in the sidebar (D063).
    pub(super) list_follows: bool,
    /// The first row of the message the message panel shows.
    pub(super) message_scroll: usize,
    /// When the selection last moved to a commit not yet shown, on the application's clock.
    pub(super) moved_at: Option<Duration>,
    /// The zone the details' dates are shown in: the system's (D067).
    pub(super) zone: TimeZone,
    /// The commit list's filter; empty without one (S088).
    pub(super) filter: String,
    /// The commit list's filter input is open and takes every key (S088; D059).
    pub(super) filter_input: bool,
    /// The walk being read, once it is given (S086).
    walk: Option<Walk>,
    /// The commit whose files are being listed, to be shown once they arrive.
    listing: Option<Listing>,
}

impl History {
    /// The selected commit.
    pub(super) fn commit(&self) -> Option<&Commit> {
        self.commits.get(self.selected)
    }

    /// The indices of the commits the list shows, in the walk's order: those the filter matches,
    /// or every one without a filter (S088). A caller that needs them more than once per key or
    /// frame keeps them.
    pub(super) fn shown(&self) -> Vec<usize> {
        if self.filter.is_empty() {
            return (0..self.commits.len()).collect();
        }
        let filter = CommitFilter::new(&self.filter);
        self.commits
            .iter()
            .enumerate()
            .filter(|(_, commit)| filter.matches(commit))
            .map(|(index, _)| index)
            .collect()
    }

    /// Where the selected commit is among `shown`, the commits the list shows; `None` when the
    /// filter hides it.
    pub(super) fn position(&self, shown: &[usize]) -> Option<usize> {
        shown.iter().position(|&index| index == self.selected)
    }

    /// The rows of the commit list showing `shown`: one per commit, and the row that ends the list
    /// of a walk cut short (S091).
    fn list_rows(&self, shown: &[usize]) -> usize {
        shown.len() + usize::from(self.cut)
    }

    /// A page of the walk failed with `error`: nothing more is read (D034), and the list says it
    /// was cut short unless the walk was stopped on purpose, by being replaced or dropped (S091;
    /// D076).
    fn page_failed(&mut self, error: &GitError) {
        self.more = false;
        if !matches!(error, GitError::Stopped) {
            self.cut = true;
        }
    }

    /// The id of the commit the sidebar and the panes show, or are about to show once its files
    /// have been listed.
    fn target(&self) -> Option<&str> {
        self.listing
            .as_ref()
            .map(|listing| &listing.commit)
            .or(self.showing.as_ref())
            .map(|commit| commit.id.as_str())
    }

    /// The short id of the shown commit's first parent, as long as the commit's own short id;
    /// `None` for a root commit (D076).
    pub(super) fn short_parent(&self) -> Option<&str> {
        let commit = self.showing.as_ref()?;
        let parent = commit.parents.first()?;
        Some(short_id(parent, commit.short_id.len()))
    }
}

/// The review of one commit's `files`: the model listing them and the loader reading their sides
/// with `root`, a runner working in the repository's root (D076).
pub fn commit_review(
    files: Vec<CommitFile>,
    root: GitRunner,
) -> io::Result<(ReviewModel, GitLoader)> {
    let entries: Vec<_> = files.iter().map(|file| file.file.clone()).collect();
    let mut model = ReviewModel::new();
    model.refresh(&entries, &[], &[], &[]);
    let loader = GitLoader::for_commit(files, root)?;
    Ok((model, loader))
}

impl App {
    /// Starts history mode on the first commit of `run`, whose files the review holds; both
    /// panes are read-only (D076).
    pub fn set_history(&mut self, run: HistoryRun) {
        // A commit's sides are read-only as `--staged` makes a review's: nothing is edited,
        // checked on disk, saved or restored (D006, D076). The panes' titles are history mode's
        // own (`commit_titles`), without the `--staged` note.
        self.set_staged(true);
        self.history = Some(History {
            showing: run.commits.first().cloned(),
            commits: run.commits,
            more: run.more,
            cut: false,
            selected: 0,
            shown: !starts_hidden(self.size.1),
            details: true,
            list_top: 0,
            list_follows: true,
            message_scroll: 0,
            moved_at: None,
            zone: TimeZone::system(),
            filter: String::new(),
            filter_input: false,
            walk: None,
            listing: None,
        });
    }

    /// The rows the navigator takes at the terminal's height: `navigator_height` percent of
    /// them, kept through a resize; none outside history mode or while it is hidden (D076).
    pub(super) fn navigator_rows(&self) -> u16 {
        match &self.history {
            Some(history) if history.shown => navigator_rows(self.size.1, self.navigator_height),
            _ => 0,
        }
    }

    /// Whether the focus is in one of the navigator's panels while it is hidden (D076).
    pub(super) fn focus_in_hidden_navigator(&self) -> bool {
        matches!(self.focus, Focus::CommitList | Focus::MessagePanel) && self.navigator_rows() == 0
    }

    /// Runs `action` as history mode does; `false` when history mode leaves it to the review:
    /// outside history mode, and for the sidebar's keys outside the navigator's panels (D076).
    pub(super) fn run_history(&mut self, action: Action) -> bool {
        if self.history.is_none() {
            // Outside history mode its own actions do nothing.
            return matches!(
                action,
                Action::NextCommit
                    | Action::PreviousCommit
                    | Action::ToggleNavigator
                    | Action::ToggleDetails
            );
        }
        match action {
            Action::NextCommit => self.step_commit(true),
            Action::PreviousCommit => self.step_commit(false),
            Action::ToggleNavigator => self.toggle_navigator(),
            Action::ToggleDetails => {
                if let Some(history) = self.history.as_mut() {
                    history.details = !history.details;
                }
            }
            // The sidebar's own actions act on the panel that has its keys (D076).
            Action::SidebarUp
            | Action::SidebarDown
            | Action::SidebarFirst
            | Action::SidebarLast
            | Action::OpenFile
            | Action::CloseSidebar
            | Action::FilterFiles
            | Action::RestoreFile
            | Action::DiscardRecovery => match self.focus {
                Focus::CommitList => self.commit_list_action(action),
                Focus::MessagePanel => self.message_panel_action(action),
                Focus::Sidebar | Focus::LeftPane | Focus::RightPane => return false,
            },
            _ => return false,
        }
        true
    }

    /// The sidebar's keys in the commit list move the selection among the commits shown; `enter`
    /// focuses the right pane and `filter-files` opens the list's filter (D076, S088). The
    /// sidebar's other actions do nothing there. The filter's input moves the selection with it
    /// too ([`filter`]).
    fn commit_list_action(&mut self, action: Action) {
        match action {
            Action::OpenFile => {
                self.set_focus(Focus::RightPane);
                return;
            }
            Action::FilterFiles => {
                if let Some(history) = self.history.as_mut() {
                    history.filter_input = true;
                }
                return;
            }
            _ => {}
        }
        let Some(history) = self.history.as_ref() else {
            return;
        };
        let shown = history.shown();
        let Some(last) = shown.len().checked_sub(1) else {
            return;
        };
        let at = history.position(&shown).unwrap_or(0);
        let to = match action {
            Action::SidebarUp => at.saturating_sub(1),
            Action::SidebarDown => (at + 1).min(last),
            Action::SidebarFirst => 0,
            Action::SidebarLast => last,
            _ => return,
        };
        if let Some(&index) = shown.get(to) {
            self.select_commit(index, true);
        }
    }

    /// The sidebar's keys in the message panel scroll the message (D076).
    fn message_panel_action(&mut self, action: Action) {
        let max = self.message_max_scroll();
        let Some(history) = self.history.as_mut() else {
            return;
        };
        let scroll = history.message_scroll.min(max);
        history.message_scroll = match action {
            Action::SidebarUp => scroll.saturating_sub(1),
            Action::SidebarDown => (scroll + 1).min(max),
            Action::SidebarFirst => 0,
            Action::SidebarLast => max,
            _ => scroll,
        };
    }

    /// `next-commit` (`forward`) and `previous-commit`: the commit shown beside the selected one
    /// is selected and shown at once; at either end, or with no commit shown, the status line
    /// says so (D076, S088).
    fn step_commit(&mut self, forward: bool) {
        let Some(history) = self.history.as_ref() else {
            return;
        };
        let shown = history.shown();
        let to = history.position(&shown).and_then(|at| {
            if forward {
                shown.get(at + 1).copied()
            } else {
                at.checked_sub(1).and_then(|to| shown.get(to).copied())
            }
        });
        let Some(to) = to else {
            // At the end of what is shown, more may come: the next page is asked for, which a
            // filter's next match may be on (S088).
            if forward && history.more {
                self.request_page();
            } else {
                let message = if forward { LAST_COMMIT } else { FIRST_COMMIT };
                self.status.show(Message::Info(message.to_string()));
            }
            return;
        };
        self.select_commit(to, true);
        self.show_selected_commit();
    }

    /// Selects the commit at `index`: the message panel shows it at once, from its top, and the
    /// sidebar and the panes once the selection has rested (D076). With `follow`, a move of the
    /// keyboard, the list scrolls to keep it in view again (D063).
    pub(super) fn select_commit(&mut self, index: usize, follow: bool) {
        let now = self.clock.now();
        let Some(history) = self.history.as_mut() else {
            return;
        };
        if index != history.selected {
            history.selected = index;
            history.message_scroll = 0;
        }
        if follow {
            history.list_follows = true;
        }
        history.moved_at =
            (history.commit().map(|commit| commit.id.as_str()) != history.target()).then_some(now);
        self.read_ahead();
    }

    /// Shows or hides the navigator; focus in its hidden panels moves to the right pane (D076).
    fn toggle_navigator(&mut self) {
        if let Some(history) = self.history.as_mut() {
            history.shown = !history.shown;
        }
        self.keep_focus_visible();
    }

    /// The navigator's area and its view as the screen draws it now: the list scrolled so that the
    /// selection stays in view unless the wheel moved it, the message's scroll kept within it
    /// (D063, D076). The scroll positions found are kept.
    /// `shown` are the commits the list shows, as [`History::shown`] gives them.
    pub(super) fn navigator_view(&mut self, shown: &[usize]) -> Option<(Rect, NavigatorView)> {
        let area = self.layout().navigator?;
        let max_scroll = self.message_max_scroll();
        let list_focused = self.focus == Focus::CommitList;
        let message_focused = self.focus == Focus::MessagePanel;
        let history = self.history.as_mut()?;
        let at = history.position(shown).unwrap_or(0);
        // The row of a walk cut short follows the last commit, and comes into view with it.
        let follow_at = if history.cut && at + 1 == shown.len() {
            at + 1
        } else {
            at
        };
        history.list_top = list_top(
            history.list_top,
            follow_at,
            history.list_rows(shown),
            list_height(area),
            history.list_follows,
        );
        history.message_scroll = history.message_scroll.min(max_scroll);
        Some((
            area,
            NavigatorView {
                list_top: history.list_top,
                message_scroll: history.message_scroll,
                details: history.details,
                list_focused,
                message_focused,
            },
        ))
    }

    /// The message panel of the selected commit as the screen draws it now; `None` while the
    /// navigator is hidden.
    fn message_panel(&self) -> Option<MessagePanel> {
        let history = self.history.as_ref()?;
        let (_, message) = panels(self.layout().navigator?);
        let inner = Block::bordered().inner(message);
        Some(MessagePanel::of(
            history.commit()?,
            &history.zone,
            (inner.width, inner.height),
            u8::try_from(self.tab_width).unwrap_or(u8::MAX),
            history.details,
        ))
    }

    /// The furthest the message scrolls on screen now.
    fn message_max_scroll(&self) -> usize {
        self.message_panel().map_or(0, |panel| panel.max_scroll())
    }

    /// A click in the commit list drawn in `area`: it focuses the list, and on a commit's row
    /// selects it (D037, D076).
    pub(super) fn click_commit_list(&mut self, area: Rect, row: u16) {
        self.set_focus(Focus::CommitList);
        let inner = Block::bordered().inner(area);
        if row < inner.y || row >= inner.bottom() {
            return;
        }
        let Some(history) = self.history.as_ref() else {
            return;
        };
        let at = history.list_top + usize::from(row - inner.y);
        if let Some(&index) = history.shown().get(at) {
            self.select_commit(index, false);
        }
    }

    /// A wheel step of `delta` rows over the commit list drawn in `area`: the list scrolls, never
    /// past its last commit or the row of a walk cut short, leaving the selection where it is
    /// (D037, D063, D076).
    pub(super) fn wheel_commit_list(&mut self, area: Rect, delta: isize) {
        let height = usize::from(Block::bordered().inner(area).height);
        let Some(history) = self.history.as_mut() else {
            return;
        };
        let last = history.list_rows(&history.shown()).saturating_sub(height);
        history.list_top = history.list_top.saturating_add_signed(delta).min(last);
        history.list_follows = false;
    }

    /// The rows inside the commit list's borders on screen now; none while the navigator is
    /// hidden.
    pub(super) fn commit_list_height(&self) -> usize {
        self.layout().navigator.map_or(0, list_height)
    }

    /// A wheel step of `delta` rows over the message panel: the message scrolls within itself
    /// (D037, D076).
    pub(super) fn wheel_message(&mut self, delta: isize) {
        let max = self.message_max_scroll();
        if let Some(history) = self.history.as_mut() {
            history.message_scroll = history.message_scroll.saturating_add_signed(delta).min(max);
        }
    }
}
