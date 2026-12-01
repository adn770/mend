//! The loader of a `--no-index` review (S059; D021, D048, D063).

// Signatures only until the green commit (S059).
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use mend_core::review::NoIndexEntry;

use super::{Loaded, Loader, Refreshed, Unshown};

/// The two paths of a `--no-index` run as given on the command line and the system temporary
/// folder: a refresh reads them again as at start-up (S059 AC15; D048).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoIndexPaths {
    /// The left side's path.
    pub old: PathBuf,
    /// The right side's path.
    pub new: PathBuf,
    /// The folder a right file inside of is a temporary copy.
    pub temp: PathBuf,
}

/// The entries of a `--no-index` review by path as read at start-up or at the last refresh.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoIndexEntries(Vec<NoIndexEntry>);

impl NoIndexEntries {
    /// The snapshot of `entries`.
    pub fn new(entries: Vec<NoIndexEntry>) -> NoIndexEntries {
        NoIndexEntries(entries)
    }
}

/// Hands over the entries of a `--no-index` review, read beforehand by mend-core.
pub struct NoIndexLoader {
    entries: NoIndexEntries,
    paths: Option<NoIndexPaths>,
}

impl NoIndexLoader {
    /// A loader for the review's `entries`, read from `paths`, which a refresh reads again.
    pub fn new(entries: NoIndexEntries, paths: Option<NoIndexPaths>) -> NoIndexLoader {
        NoIndexLoader { entries, paths }
    }
}

impl Loader for NoIndexLoader {
    fn start(&mut self, _path: &Path) {
        todo!("S059")
    }

    fn finished(&mut self) -> Vec<Loaded> {
        todo!("S059")
    }

    fn unshown(&mut self) -> Vec<Unshown> {
        todo!("S059")
    }

    fn relist(&mut self) -> Result<Refreshed, String> {
        todo!("S059")
    }
}
