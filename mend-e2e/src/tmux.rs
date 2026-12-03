//! A real tmux between the harness and mend (S077, D074); signatures only.

use std::path::Path;
use std::time::Duration;

/// The tmux server of one run, on a socket inside the run's folder.
pub(crate) struct Tmux;

impl Tmux {
    /// The tmux of a run whose folder is `root`.
    pub(crate) fn new(_command: &str, _root: &Path) -> Tmux {
        todo!("S077")
    }

    /// The socket the server listens on.
    pub(crate) fn socket(&self) -> &Path {
        todo!("S077")
    }

    /// Ends the server and waits for its process to be gone.
    pub(crate) fn end(&self, _timeout: Duration) {
        todo!("S077")
    }
}

/// Whether the process `pid` exists.
pub(crate) fn alive(_pid: u32) -> bool {
    todo!("S077")
}
