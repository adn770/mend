//! The application over a `--no-index` review (S059; D006, D044, D048, D061, D063).

// Signatures only until the green commit (S059).
#![allow(dead_code)]

use std::path::PathBuf;

use mend_core::config::Config;
use mend_core::review::NoIndexReview;

use super::{App, Look};
use crate::app::loader::NoIndexPaths;

/// What a `--no-index` run starts the application from (S059).
pub struct NoIndexRun {
    /// The configuration.
    pub config: Config,
    /// The review as read at start-up.
    pub review: NoIndexReview,
    /// The paths the review was read from, read again by a refresh (AC15).
    pub paths: NoIndexPaths,
    /// The paths of the recovery copies a previous run left, listed as `!` rows (AC16; D044).
    pub recovered: Vec<PathBuf>,
    /// The terminal size.
    pub size: (u16, u16),
    /// The look the application draws with.
    pub look: Look,
}

impl App {
    /// The application at start over `run`, with the review's paths and the `!` rows of the
    /// recovered copies (S059 AC15, AC16).
    pub fn for_no_index_run(_run: NoIndexRun) -> App {
        todo!("S059")
    }

    /// The application at start over `review`, the two files or directories of a `--no-index`
    /// run, at terminal `size` (S059); only tests start without the paths.
    #[cfg(test)]
    pub fn for_no_index(
        _config: Config,
        _review: NoIndexReview,
        _size: (u16, u16),
        _look: Look,
    ) -> App {
        todo!("S059")
    }
}
