//! The review: turning the files under comparison into what the panes hold (D043).

mod decode;

pub use decode::{
    DecodedFile, FileForm, LineEndingStyle, ReadOnlyReason, decode, encode, read_working_tree_file,
};
