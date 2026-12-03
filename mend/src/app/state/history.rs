//! History mode in the application: the commits of the walk and the commit navigator below the
//! panes (S085; D076).
#![allow(dead_code)] // the S085 stubs are wired by the green commit

use mend_core::git::Commit;

use super::App;

/// What history mode starts from: the first page of the walk (D076).
pub struct HistoryRun {
    /// The commits loaded, in the walk's order; the first is shown.
    pub commits: Vec<Commit>,
    /// Commits remain to load after these.
    pub more: bool,
}

impl App {
    /// Starts history mode on the first commit of `run`, whose files the review holds; both
    /// panes are read-only (D076).
    pub fn set_history(&mut self, run: HistoryRun) {
        let _ = run;
        todo!("S085")
    }
}
