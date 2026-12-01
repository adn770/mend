//! Comparing two texts: the line diff and the change list behind navigation, the counter, the
//! bands and the take and put actions (D026, D046).

mod bands;
mod conflicts;
mod lines;
mod navigate;
mod shape;
mod sync;
mod words;

pub use bands::{BandCell, BandGeometry, CellFill, band_geometry};
pub use conflicts::{
    ConflictBlock, ConflictCounter, ConflictNavigation, ConflictStay, LineRole, Section,
    conflict_counter, conflict_line_roles, conflicts_remain_message, find_conflicts, is_resolved,
    next_conflict, previous_conflict, take_both,
};
pub use lines::{Change, ChangeKind, LineDiff, Segment, Side, diff_lines};
pub use navigate::{
    ChangeCounter, Navigation, Refusal, Replacement, RightSide, Stay, change_counter, next_change,
    previous_change, take_change, take_conflict_block,
};
pub use shape::{BandOwner, ShapedCell, band_shape};
pub use sync::{sync_line, sync_offset, sync_row};
pub use words::{WordMark, WordMarks, diff_words, diff_words_all};
