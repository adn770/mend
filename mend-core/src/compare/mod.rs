//! Comparing two texts: the line diff and the change list behind navigation, the counter, the
//! bands and the take and put actions (D026, D046).

mod lines;
mod sync;
mod words;

pub use lines::{Change, ChangeKind, LineDiff, Segment, Side, diff_lines};
pub use sync::{sync_line, sync_offset, sync_row};
pub use words::{WordMark, WordMarks, diff_words, diff_words_all};
