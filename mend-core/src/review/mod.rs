//! The review: turning the files under comparison into what the panes hold, and saving edited
//! text back to the working tree (D043, D048).

mod decode;
mod save;

pub use decode::{
    DecodedFile, FileForm, LineEndingStyle, ReadOnlyReason, decode, encode, read_working_tree_file,
};
pub use save::{SaveError, SaveIo, SaveOutcome, SavedFile, SystemIo};
