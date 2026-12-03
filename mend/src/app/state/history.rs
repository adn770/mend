//! History mode in the application: the commits of the walk, the selected one, and the commit
//! navigator below the panes (S085; D076).

use jiff::tz::TimeZone;
use std::path::PathBuf;

use mend_core::git::{Commit, CommitWalk, GitRunner};

use super::App;
use crate::ui::navigator::{navigator_rows, short_id, starts_hidden};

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
    /// The index of the selected commit, whose files the sidebar lists.
    pub(super) selected: usize,
    /// The navigator is shown; it starts hidden on a screen under 20 rows (D076).
    pub(super) shown: bool,
    /// The zone the details' dates are shown in: the system's (D067).
    pub(super) zone: TimeZone,
}

impl History {
    /// The selected commit.
    pub(super) fn commit(&self) -> Option<&Commit> {
        self.commits.get(self.selected)
    }

    /// The short id of the selected commit's first parent, as long as the commit's own short
    /// id; `None` for a root commit (D076).
    pub(super) fn short_parent(&self) -> Option<&str> {
        let commit = self.commit()?;
        let parent = commit.parents.first()?;
        Some(short_id(parent, commit.short_id.len()))
    }
}

impl App {
    /// Gives history mode its walk, which reads on as the selection goes (D076).
    #[allow(dead_code)] // main.rs calls it once the walk is implemented
    pub fn set_walk(
        &mut self,
        walk: CommitWalk,
        runner: GitRunner,
        root: GitRunner,
        range: Option<String>,
        paths: Vec<PathBuf>,
    ) {
        let _ = (walk, runner, root, range, paths);
        todo!("S086")
    }

    /// Starts history mode on the first commit of `run`, whose files the review holds; both
    /// panes are read-only (D076).
    pub fn set_history(&mut self, run: HistoryRun) {
        // A commit's sides are read-only as `--staged` makes a review's: nothing is edited,
        // checked on disk, saved or restored (D006, D076). The panes' titles are history mode's
        // own (`commit_titles`), without the `--staged` note.
        self.set_staged(true);
        self.history = Some(History {
            commits: run.commits,
            more: run.more,
            selected: 0,
            shown: !starts_hidden(self.size.1),
            zone: TimeZone::system(),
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
}
