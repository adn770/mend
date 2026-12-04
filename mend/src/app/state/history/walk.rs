//! Reading the walk on as history mode goes: the next pages of the walk, a commit's files and the
//! walk read again by `refresh`, each on a worker thread so that the screen keeps answering keys
//! (S086; D076).

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};

use mend_core::git::{
    Commit, CommitFiles, CommitPage, CommitWalk, GitError, GitRunner, WalkStopper,
    list_commit_files,
};

use super::super::App;
use super::super::rereads::Rereads;
use super::{READ_AHEAD, REST, commit_review};
use crate::ui::status::Message;

/// The walk history mode reads on: its pages come from a worker thread, so that reading one never
/// blocks the screen (D076).
pub(super) struct Walk {
    /// The runner of the current directory, which the walk and a commit's files are read with:
    /// paths on the command line are relative to it, as for `git log`.
    runner: GitRunner,
    /// The runner of the repository's root, which a commit's loader reads the files' sides with.
    root: GitRunner,
    /// The `git log` argument the walk started with; `None` walks from `HEAD`.
    range: Option<String>,
    /// The paths that limit the walk and a commit's files.
    paths: Vec<PathBuf>,
    /// The pages of the walk the list holds.
    pages: Pages,
    /// The walk read again by `refresh`, until it replaces the list.
    refresh: Option<Refresh>,
}

/// A commit whose files a worker thread lists (D076).
pub(super) struct Listing {
    /// The commit listed.
    pub(super) commit: Commit,
    files: Receiver<Result<CommitFiles, GitError>>,
}

impl Listing {
    /// Lists the files of `commit` under `paths` with `runner` on a worker thread.
    fn spawn(runner: GitRunner, commit: Commit, paths: Vec<PathBuf>) -> Listing {
        let (sender, files) = mpsc::channel();
        let listed = commit.clone();
        thread::spawn(move || {
            // A listing no longer waited for has nobody to send to.
            let _ = sender.send(list_commit_files(&runner, &listed, &paths));
        });
        Listing { commit, files }
    }
}

/// A walk read again, its pages gathered until they hold the selected commit, or as many commits
/// as the list, or end (D076).
struct Refresh {
    pages: Pages,
    commits: Vec<Commit>,
}

/// The pages of one running walk, read by a worker thread on request. Dropping it stops the walk
/// and waits for the thread, which ends git, so that mend never leaves git running (D076).
struct Pages {
    /// Requests for the next page; `None` once dropped, which ends the worker's loop.
    requests: Option<Sender<()>>,
    pages: Receiver<Result<CommitPage, GitError>>,
    /// A page was asked for and has not arrived.
    waiting: bool,
    stopper: WalkStopper,
    worker: Option<JoinHandle<()>>,
}

impl Pages {
    /// The pages that follow those already read of `walk`, read with `runner`.
    fn spawn(mut walk: CommitWalk, runner: GitRunner) -> Pages {
        let (requests, asked) = mpsc::channel::<()>();
        let (sender, pages) = mpsc::channel();
        let stopper = walk.stopper();
        let worker = thread::spawn(move || {
            for () in asked {
                if sender.send(walk.next_page(&runner)).is_err() {
                    break;
                }
            }
        });
        Pages {
            requests: Some(requests),
            pages,
            waiting: false,
            stopper,
            worker: Some(worker),
        }
    }

    /// Asks for the next page, unless one is on its way.
    fn request(&mut self) {
        if !self.waiting {
            // A worker that has ended sends nothing more; the walk then reads no further.
            self.waiting = self
                .requests
                .as_ref()
                .is_some_and(|requests| requests.send(()).is_ok());
        }
    }

    /// The page that has arrived since the last call, if any.
    fn arrived(&mut self) -> Option<Result<CommitPage, GitError>> {
        match self.pages.try_recv() {
            Ok(page) => {
                self.waiting = false;
                Some(page)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.waiting = false;
                None
            }
        }
    }
}

impl Drop for Pages {
    fn drop(&mut self) {
        // A page being read fails at once, and the worker, asked for nothing more, drops the
        // walk with its git before it ends.
        self.stopper.stop();
        self.requests = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl App {
    /// Gives history mode what it needs to read on as the walk goes: the `walk` the first page came
    /// from, the `runner` of the current directory it was read with, the `root` runner of the
    /// repository's root, which reads a commit's files, the `range` the walk was started with
    /// (`None` walks from `HEAD`) and the `paths` that limit it. With them the next pages are
    /// read, a commit's files are listed when its selection rests, and `refresh` walks again
    /// (S086; D076).
    pub fn set_walk(
        &mut self,
        walk: CommitWalk,
        runner: GitRunner,
        root: GitRunner,
        range: Option<String>,
        paths: Vec<PathBuf>,
    ) {
        let Some(history) = self.history.as_mut() else {
            return;
        };
        history.walk = Some(Walk {
            pages: Pages::spawn(walk, runner.clone()),
            runner,
            root,
            range,
            paths,
            refresh: None,
        });
        self.read_ahead();
    }

    /// Asks for the next page of the walk when more remain and the selection is within
    /// [`READ_AHEAD`] commits of the end of what is loaded, or a filter shows fewer commits than
    /// the commit list has rows (D076, S088).
    pub(super) fn read_ahead(&mut self) {
        let height = self.commit_list_height();
        let Some(history) = self.history.as_ref() else {
            return;
        };
        let near_end = history.commits.len().saturating_sub(history.selected) <= READ_AHEAD;
        let short = !history.filter.is_empty() && history.shown().len() < height;
        if near_end || short {
            self.request_page();
        }
    }

    /// Asks for the next page of the walk, when more remain, none is on its way and the walk was
    /// not cut short (D076, S091).
    pub(super) fn request_page(&mut self) {
        let Some(history) = self.history.as_mut() else {
            return;
        };
        if let Some(walk) = history.walk.as_mut()
            && history.more
            && !history.cut
        {
            walk.pages.request();
        }
    }

    /// What the loop's poll does for history mode: takes the pages that have arrived, and shows
    /// the selected commit once it has rested (D076).
    pub(in crate::app::state) fn poll_history(&mut self) {
        self.take_pages();
        self.take_refresh();
        self.take_listing();
        let rested = self.history.as_ref().is_some_and(|history| {
            history.walk.is_some()
                && history
                    .moved_at
                    .is_some_and(|moved| self.clock.now().saturating_sub(moved) >= REST)
        });
        if rested {
            self.show_selected_commit();
        }
    }

    /// Adds the page of the walk that has arrived to the list, reading on while the selection is
    /// still near its end.
    fn take_pages(&mut self) {
        let Some(history) = self.history.as_mut() else {
            return;
        };
        let Some(page) = history.walk.as_mut().and_then(|walk| walk.pages.arrived()) else {
            return;
        };
        match page {
            Ok(page) => {
                history.commits.extend(page.commits);
                history.more = page.more;
                self.keep_selection_shown();
                self.read_ahead();
            }
            Err(error) => {
                history.page_failed(&error);
                self.status.show(Message::Error(error.to_string()));
            }
        }
    }

    /// Starts listing the selected commit's files, which the sidebar and the panes show once they
    /// have arrived ([`App::take_listing`]); nothing when that commit is shown or being listed
    /// already (D076). Listing on a worker keeps the screen answering keys meanwhile.
    pub(super) fn show_selected_commit(&mut self) {
        let Some(history) = self.history.as_mut() else {
            return;
        };
        history.moved_at = None;
        let (Some(commit), Some(walk)) = (history.commit().cloned(), history.walk.as_ref()) else {
            return;
        };
        if history.target() == Some(commit.id.as_str()) {
            return;
        }
        history.listing = Some(Listing::spawn(
            walk.runner.clone(),
            commit,
            walk.paths.clone(),
        ));
    }

    /// Shows the commit whose files have been listed: the sidebar lists them and the panes open the
    /// first on its first change, the focus staying where it is (D076).
    fn take_listing(&mut self) {
        let Some(history) = self.history.as_mut() else {
            return;
        };
        let Some(listing) = history.listing.as_ref() else {
            return;
        };
        let listed = match listing.files.try_recv() {
            Ok(listed) => listed,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                history.listing = None;
                return;
            }
        };
        let (Some(listing), Some(walk)) = (history.listing.take(), history.walk.as_ref()) else {
            return;
        };
        // On a failure the shown commit stays, its files and its names together, so that selecting
        // the failed commit again lists it again.
        let review = listed.map_err(|error| error.to_string()).and_then(|files| {
            commit_review(files.files, walk.root.clone()).map_err(|error| error.to_string())
        });
        let (model, loader) = match review {
            Ok(review) => review,
            Err(error) => {
                self.status.show(Message::Error(error));
                return;
            }
        };
        history.showing = Some(listing.commit);
        self.loader = Box::new(loader);
        self.model = model;
        self.model.select_first();
        self.files.clear();
        self.requested.clear();
        self.rereads = Rereads::default();
        self.placeholders.clear();
        self.open = None;
        self.sidebar_scroll = None;
        let focus = self.focus;
        self.open_selected();
        self.set_focus(focus);
    }

    /// `refresh` in history mode: the walk is read again from its start, and replaces the list
    /// once it holds the selected commit, or once it has been read as far as the list had been
    /// without it, which selects the first (D076). `false` when there is no walk to read again.
    pub(in crate::app::state) fn refresh_walk(&mut self) -> bool {
        let Some(walk) = self.history.as_mut().and_then(|h| h.walk.as_mut()) else {
            return false;
        };
        let mut pages = Pages::spawn(
            CommitWalk::new(walk.range.as_deref(), &walk.paths),
            walk.runner.clone(),
        );
        pages.request();
        walk.refresh = Some(Refresh {
            pages,
            commits: Vec::new(),
        });
        true
    }

    /// Takes the page of a refresh's walk that has arrived; the new walk replaces the list once
    /// it holds the selected commit, has ended, or holds as many commits as the list. Its first
    /// page clears the mark of a walk cut short, and a page of it that fails leaves the list cut
    /// short (S091).
    fn take_refresh(&mut self) {
        let Some(history) = self.history.as_mut() else {
            return;
        };
        let keep = history.commit().map(|commit| commit.id.clone());
        let Some(walk) = history.walk.as_mut() else {
            return;
        };
        let Some(refresh) = walk.refresh.as_mut() else {
            return;
        };
        let page = match refresh.pages.arrived() {
            Some(Ok(page)) => page,
            Some(Err(error)) => {
                // The list stays, cut short as a failed page of its own walk leaves it (S091).
                walk.refresh = None;
                history.page_failed(&error);
                self.status.show(Message::Error(error.to_string()));
                return;
            }
            None => return,
        };
        if history.cut {
            // The refresh reads on: the row and `!` go, and `+` comes back while more commits
            // remain, before the refresh replaces the list (S091 AC5).
            history.cut = false;
            history.more = page.more;
        }
        refresh.commits.extend(page.commits);
        let found = refresh
            .commits
            .iter()
            .position(|commit| Some(&commit.id) == keep.as_ref());
        // The new walk is read as far as the old one had been, no further.
        if found.is_none() && page.more && refresh.commits.len() < history.commits.len() {
            refresh.pages.request();
            return;
        }
        let Some(Refresh { pages, commits }) = walk.refresh.take() else {
            return;
        };
        walk.pages = pages;
        history.commits = commits;
        history.more = page.more;
        if history.commits.is_empty() {
            self.empty_view();
            return;
        }
        let index = found.unwrap_or(0);
        if found.is_none() {
            history.message_scroll = 0;
        }
        history.selected = index;
        if history.commit().map(|commit| commit.id.as_str()) != history.target() {
            history.moved_at = Some(self.clock.now());
        }
        self.keep_selection_shown();
        self.read_ahead();
    }

    /// A walk that holds no commit empties the view as a review that holds no change does: no
    /// commit is shown, the sidebar lists no file and the panes show no text (D076).
    fn empty_view(&mut self) {
        let Some(history) = self.history.as_mut() else {
            return;
        };
        history.selected = 0;
        history.list_top = 0;
        history.message_scroll = 0;
        history.moved_at = None;
        history.showing = None;
        history.listing = None;
        let Some(walk) = history.walk.as_ref() else {
            return;
        };
        let Ok((model, loader)) = commit_review(Vec::new(), walk.root.clone()) else {
            return;
        };
        self.loader = Box::new(loader);
        self.model = model;
        self.files.clear();
        self.requested.clear();
        self.rereads = Rereads::default();
        self.placeholders.clear();
        self.open = None;
        self.sidebar_scroll = None;
    }
}
