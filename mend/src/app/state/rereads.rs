//! The sides of kept files that their next reading replaces: a kept file is otherwise never
//! replaced (D017), but its left side is once the left side moved (D047), and its right side is
//! once the loader that holds it read it again at a refresh (S059 AC15).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Which sides of a kept file its next reading replaces.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Sides {
    /// The left side moved (D047).
    pub(super) left: bool,
    /// The right side, held by the loader, changed (S059 AC15).
    pub(super) right: bool,
}

/// The kept files whose next reading replaces one side or both, by path.
#[derive(Debug, Default)]
pub(super) struct Rereads(HashMap<PathBuf, Sides>);

impl Rereads {
    /// The next reading of `path` replaces its left side.
    pub(super) fn left(&mut self, path: PathBuf) {
        self.0.entry(path).or_default().left = true;
    }

    /// The next reading of `path` replaces its right side.
    pub(super) fn right(&mut self, path: PathBuf) {
        self.0.entry(path).or_default().right = true;
    }

    /// The left sides of exactly `paths` are read again, those of any other file no longer.
    pub(super) fn only_left(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        self.forget_left_where(|_| true);
        for path in paths {
            self.left(path);
        }
    }

    /// The sides the reading of `path` that has arrived replaces, which it no longer waits for.
    pub(super) fn take(&mut self, path: &Path) -> Sides {
        self.0.remove(path).unwrap_or_default()
    }

    /// The reading of `path` ended without text, so it replaces no left side.
    pub(super) fn forget_left(&mut self, path: &Path) {
        self.forget_left_where(|candidate| candidate == path);
    }

    /// Clears the left side of the files `which` picks, dropping files left with no side.
    fn forget_left_where(&mut self, which: impl Fn(&Path) -> bool) {
        self.0.retain(|path, sides| {
            if which(path) {
                sides.left = false;
            }
            sides.left || sides.right
        });
    }
}
