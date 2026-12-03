//! History mode in the application: the commits of the walk, the selected one, the commit
//! navigator below the panes and moving through the commits (S085, S086; D076). Reading the walk
//! on is [`walk`]'s.

use std::io;
use std::time::Duration;

use jiff::tz::TimeZone;
use mend_core::git::{Commit, CommitFile, GitRunner};
use mend_core::keymap::{Action, Focus};
use mend_core::review::ReviewModel;
use ratatui::layout::Rect;
use ratatui::widgets::Block;

use super::App;
use crate::app::loader::GitLoader;
use crate::ui::navigator::{
    MessagePanel, NavigatorView, list_top, navigator_rows, panels, short_id, starts_hidden,
};
use crate::ui::status::Message;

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
            selected: 0,
            shown: !starts_hidden(self.size.1),
            details: true,
            list_top: 0,
            list_follows: true,
            message_scroll: 0,
            moved_at: None,
            zone: TimeZone::system(),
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
            // `toggle-history` comes with S087: outside history mode these do nothing yet.
            return matches!(
                action,
                Action::ToggleHistory
                    | Action::NextCommit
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
            // `toggle-history` comes with S087.
            Action::ToggleHistory => {}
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

    /// The sidebar's keys in the commit list move the selection; `enter` focuses the right pane
    /// (D076). The sidebar's other actions do nothing there: filtering the list comes with S088.
    fn commit_list_action(&mut self, action: Action) {
        let Some(history) = self.history.as_ref() else {
            return;
        };
        let last = history.commits.len().saturating_sub(1);
        let to = match action {
            Action::SidebarUp => history.selected.saturating_sub(1),
            Action::SidebarDown => (history.selected + 1).min(last),
            Action::SidebarFirst => 0,
            Action::SidebarLast => last,
            Action::OpenFile => {
                self.set_focus(Focus::RightPane);
                return;
            }
            _ => return,
        };
        self.select_commit(to, true);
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

    /// `next-commit` (`forward`) and `previous-commit`: the commit beside the selected one is
    /// selected and shown at once; at either end the status line says so (D076).
    fn step_commit(&mut self, forward: bool) {
        let Some(history) = self.history.as_ref() else {
            return;
        };
        let selected = history.selected;
        let to = if forward {
            Some(selected + 1).filter(|&to| to < history.commits.len())
        } else {
            selected.checked_sub(1)
        };
        let Some(to) = to else {
            // At the end of what is loaded, more may come: the page is on its way.
            if !forward || !history.more {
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
    pub(super) fn navigator_view(&mut self) -> Option<(Rect, NavigatorView)> {
        let area = self.layout().navigator?;
        let max_scroll = self.message_max_scroll();
        let list_focused = self.focus == Focus::CommitList;
        let message_focused = self.focus == Focus::MessagePanel;
        let history = self.history.as_mut()?;
        let (list, _) = panels(area);
        let height = usize::from(Block::bordered().inner(list).height);
        history.list_top = list_top(
            history.list_top,
            history.selected,
            history.commits.len(),
            height,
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
        let index = history.list_top + usize::from(row - inner.y);
        if index < history.commits.len() {
            self.select_commit(index, false);
        }
    }

    /// A wheel step of `delta` rows over the commit list drawn in `area`: the list scrolls, never
    /// past its last commit, leaving the selection where it is (D037, D063, D076).
    pub(super) fn wheel_commit_list(&mut self, area: Rect, delta: isize) {
        let height = usize::from(Block::bordered().inner(area).height);
        let Some(history) = self.history.as_mut() else {
            return;
        };
        let last = history.commits.len().saturating_sub(height);
        history.list_top = history.list_top.saturating_add_signed(delta).min(last);
        history.list_follows = false;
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
