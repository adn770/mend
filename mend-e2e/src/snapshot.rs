//! Screen snapshots with a style grid and a legend (S072, D072).

use std::fmt;

use crate::screen::Cell;

/// A snapshot parsed back into a grid of cells (S072 AC7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    _todo: (),
}

/// Why a text is not a snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotError(String);

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SnapshotError {}

impl Snapshot {
    /// Parses the text of a snapshot.
    pub fn parse(_text: &str) -> Result<Snapshot, SnapshotError> {
        todo!("S072")
    }

    /// The size in columns and rows.
    pub fn size(&self) -> (u16, u16) {
        todo!("S072")
    }

    /// The cell at `col`, `row`, if inside the grid.
    pub fn cell(&self, _col: u16, _row: u16) -> Option<Cell> {
        todo!("S072")
    }
}

impl fmt::Display for Snapshot {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("S072")
    }
}
