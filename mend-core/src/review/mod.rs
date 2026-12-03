//! The review: turning the files under comparison into what the panes hold, and saving edited
//! text back to the working tree (D043, D048).

mod decode;
mod digest;
mod disk;
mod indent;
mod kind;
mod load;
mod model;
mod no_index;
mod recovery;
mod save;

pub use decode::{
    DecodedFile, FileForm, LineEndingStyle, ReadOnlyReason, decode, encode, read_working_tree_file,
};
pub use digest::TextDigest;
pub use disk::{
    CheckMoment, DiskCheck, DiskDecision, DiskFile, DiskReport, DiskStamp, MessageLevel,
    ReloadPosition, StatusMessage, reload_position,
};
pub use indent::{
    DEFAULT_INDENT, DEFAULT_INDENT_WIDTH, DEFAULT_TAB_WIDTH, Indent, IndentSetting, IndentSettings,
    IndentStyle, detect_indent,
};
pub use kind::{
    ClassifiedEntry, EntryFacts, EntryKind, IMMEDIATE_REDIFF_BYTES, LONG_LINE_CHARS, ModeChange,
    REDIFF_DELAY, RediffTiming, SideFacts, VERY_LARGE_BYTES, WORD_PASS_MAX_WORDS, classify,
    longest_line_chars, rediff_timing, skip_word_pass, working_tree_size,
};
pub use load::{EntryContent, LoadError, ReviewSides, load_commit_entry, load_entry};
pub use model::{EntryStatus, ReviewEntry, ReviewModel};
pub use no_index::{
    NoIndexEntry, NoIndexError, NoIndexNote, NoIndexReview, NoIndexRight, load_no_index,
    read_no_index_right, reload_no_index,
};
pub use recovery::{
    RecoveredFile, RecoveryError, RecoveryListing, RecoveryStore, UnreadableCopy,
    recovered_message, recovery_dir_name, recovery_root,
};
pub use save::{SaveError, SaveIo, SaveOutcome, SavedFile, SystemIo};
