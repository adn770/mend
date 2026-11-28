//! Which kind of view an entry gets, and the fixed size limits (D021, D038, D042, D052, D063).

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::git::{ChangedFile, SideKind, is_submodule_mode};

use super::model::EntryStatus;

/// A line longer than this many characters turns syntax highlighting off (D052).
pub const LONG_LINE_CHARS: usize = 10_000;
/// A change with more words than this on either side skips the word pass (D052).
pub const WORD_PASS_MAX_WORDS: usize = 2_000;
/// A file larger than this many bytes on either side is only summarised (D052); decimal MB.
pub const VERY_LARGE_BYTES: u64 = 20_000_000;
/// Files up to this many bytes are re-diffed after every edit (D052); decimal MB.
pub const IMMEDIATE_REDIFF_BYTES: u64 = 1_000_000;
/// The quiet time before a larger file is re-diffed (D052).
pub const REDIFF_DELAY: Duration = Duration::from_millis(100);

/// What is known about one side of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SideFacts {
    /// The size in bytes; `None` when the side does not exist.
    pub size: Option<u64>,
    /// The longest line in characters, without its line ending (see [`longest_line_chars`]).
    pub longest_line: usize,
}

/// The facts [`classify`] decides from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryFacts {
    /// The status code the sidebar shows.
    pub status: EntryStatus,
    /// The path relative to the repository root.
    pub path: PathBuf,
    /// The mode on the left side; `None` when there is no left side.
    pub old_mode: Option<u32>,
    /// The mode on the right side; `None` when there is no right side.
    pub new_mode: Option<u32>,
    /// Whether git treats the file as binary.
    pub binary: bool,
    /// Whether the entry is unmerged.
    pub unmerged: bool,
    /// Whether the right side is the index (`--staged`).
    pub staged: bool,
    /// The left side.
    pub old: SideFacts,
    /// The right side.
    pub new: SideFacts,
}

impl EntryFacts {
    /// The facts a listed entry already carries; both sides' sizes and longest lines start
    /// empty, and the entry is not unmerged.
    pub fn from_change(change: &ChangedFile, staged: bool) -> Self {
        EntryFacts {
            status: change.status.into(),
            path: change.path.clone(),
            old_mode: change.old_mode,
            new_mode: change.new_mode,
            binary: change.binary,
            unmerged: false,
            staged,
            old: SideFacts::default(),
            new: SideFacts::default(),
        }
    }

    /// The modes of the sides that exist.
    fn modes(&self) -> impl Iterator<Item = u32> {
        self.old_mode.into_iter().chain(self.new_mode)
    }

    /// The size compared with the limits: the larger of the two sides (D063).
    fn larger_size(&self) -> u64 {
        self.old.size.max(self.new.size).unwrap_or(0)
    }

    /// The mode change, when both sides exist with the same object type and different
    /// permissions; a type change is not one (owner ruling on S024).
    fn mode_change(&self) -> Option<ModeChange> {
        let (old, new) = (self.old_mode?, self.new_mode?);
        let object_type = |mode| (SideKind::from_mode(mode), is_submodule_mode(mode));
        let change = ModeChange {
            old: permissions(old),
            new: permissions(new),
        };
        (object_type(old) == object_type(new) && change.old != change.new).then_some(change)
    }
}

/// The last three octal digits of a git file mode.
fn permissions(mode: u32) -> u16 {
    // Masked to nine bits, so the value always fits.
    (mode & 0o777) as u16
}

/// A change of file permissions between two sides of the same object type (D038, D063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeChange {
    /// The last three octal digits of the old mode (`0o644`).
    pub old: u16,
    /// The last three octal digits of the new mode (`0o755`).
    pub new: u16,
}

impl ModeChange {
    /// `644 → 755`.
    pub fn label(&self) -> String {
        format!("{:03o} → {:03o}", self.old, self.new)
    }

    /// `mode 644 → 755`, as appended to a summary or a title.
    pub fn note(&self) -> String {
        format!("mode {}", self.label())
    }
}

/// The view an entry gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    /// Unmerged while the right side is the index.
    UnmergedSummary,
    /// A submodule (`160000`).
    SubmoduleSummary,
    /// A symlink on every existing side.
    Symlink {
        /// Both panes are read-only. Always `true`: the kind data states it so the UI need not
        /// know the rule (AC5); a symlink is never edited in a pane (D038).
        read_only: bool,
    },
    /// Larger than [`VERY_LARGE_BYTES`] on either side.
    TooLarge {
        /// The left size in bytes.
        old_size: Option<u64>,
        /// The right size in bytes.
        new_size: Option<u64>,
    },
    /// Binary according to git.
    BinarySummary {
        /// The left size in bytes.
        old_size: Option<u64>,
        /// The right size in bytes.
        new_size: Option<u64>,
    },
    /// A text comparison.
    Text {
        /// A line is longer than [`LONG_LINE_CHARS`]: no syntax highlighting.
        no_highlighting: bool,
    },
}

impl EntryKind {
    /// The note a text comparison's titles carry, `long lines: no highlighting`, if any.
    pub fn title_note(&self) -> Option<&'static str> {
        match self {
            EntryKind::Text {
                no_highlighting: true,
            } => Some("long lines: no highlighting"),
            _ => None,
        }
    }
}

/// An entry with its kind; keeps the status and path it came with (D021, D038).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassifiedEntry {
    /// The status code.
    pub status: EntryStatus,
    /// The path relative to the repository root.
    pub path: PathBuf,
    /// The view.
    pub kind: EntryKind,
    /// The mode change, when both sides have the same object type and different modes.
    pub mode_change: Option<ModeChange>,
}

/// Decides the kind of an entry, taking the first that applies: unmerged under `--staged`,
/// submodule, symlink, too large, binary, text (D063).
pub fn classify(facts: &EntryFacts) -> ClassifiedEntry {
    ClassifiedEntry {
        status: facts.status,
        path: facts.path.clone(),
        kind: kind_of(facts),
        mode_change: facts.mode_change(),
    }
}

/// The first kind that applies, in the order of [`classify`].
fn kind_of(facts: &EntryFacts) -> EntryKind {
    let is_symlink = |mode| SideKind::from_mode(mode) == Some(SideKind::Symlink);
    if facts.unmerged && facts.staged {
        EntryKind::UnmergedSummary
    } else if facts.modes().any(is_submodule_mode) {
        EntryKind::SubmoduleSummary
    } else if facts.modes().next().is_some() && facts.modes().all(is_symlink) {
        EntryKind::Symlink { read_only: true }
    } else if facts.larger_size() > VERY_LARGE_BYTES {
        EntryKind::TooLarge {
            old_size: facts.old.size,
            new_size: facts.new.size,
        }
    } else if facts.binary {
        EntryKind::BinarySummary {
            old_size: facts.old.size,
            new_size: facts.new.size,
        }
    } else {
        EntryKind::Text {
            no_highlighting: facts.old.longest_line.max(facts.new.longest_line) > LONG_LINE_CHARS,
        }
    }
}

/// The longest line of `text` in Unicode scalar values, not counting its line ending.
pub fn longest_line_chars(text: &str) -> usize {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).chars().count())
        .max()
        .unwrap_or(0)
}

/// Whether the word pass is skipped for a change with these word counts (D052).
pub fn skip_word_pass(old_words: usize, new_words: usize) -> bool {
    old_words.max(new_words) > WORD_PASS_MAX_WORDS
}

/// When the comparison is recomputed after an edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RediffTiming {
    /// After every edit.
    AfterEveryEdit,
    /// Once no edit has happened for this long.
    After(Duration),
}

/// The re-diff timing for a file of `size` bytes (the larger side).
pub fn rediff_timing(size: u64) -> RediffTiming {
    if size <= IMMEDIATE_REDIFF_BYTES {
        RediffTiming::AfterEveryEdit
    } else {
        RediffTiming::After(REDIFF_DELAY)
    }
}

/// The size in bytes of a working-tree side, read from the file system without reading its
/// content; a symlink is not followed (D063). `root` is the working tree's root and `path` is
/// relative to it. A git side's size comes from [`crate::git::read_size`]. An error keeps its
/// kind and names the file.
pub fn working_tree_size(root: &Path, path: &Path) -> io::Result<u64> {
    let file = root.join(path);
    std::fs::symlink_metadata(&file)
        .map(|meta| meta.len())
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", file.display())))
}
