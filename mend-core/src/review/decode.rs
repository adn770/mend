//! Decoding a file's bytes into editor text plus the facts needed to write it back unchanged, and
//! the reverse (D043, D063). Writing to disk is S018.

use std::io;
use std::path::Path;

/// The line-ending style of a file (D043).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEndingStyle {
    /// Only `\n`.
    Lf,
    /// Only `\r\n`.
    Crlf,
    /// Both; the file is read-only, so it is never encoded for saving.
    Mixed,
}

/// Why a file cannot be edited; its [`note`](ReadOnlyReason::note) goes in the pane title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadOnlyReason {
    /// The bytes are not valid UTF-8.
    NotUtf8,
    /// The file mixes `\n` and `\r\n`.
    MixedLineEndings,
}

impl ReadOnlyReason {
    /// The exact note shown in the pane title.
    pub fn note(self) -> &'static str {
        todo!("S017")
    }
}

/// The facts recorded when reading a file, enough to write it back unchanged.
///
/// [`decode`] builds consistent forms: `line_ending` is `None` only for an empty body (after the
/// mark), and then `final_newline` is false. [`encode`] accepts any combination: a form with no
/// style, or a mixed one, is written with LF, so a hand-built `final_newline: true` with no style
/// ends the text with `\n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileForm {
    /// The style; `None` for an empty file, which has no line ending (written with LF).
    pub line_ending: Option<LineEndingStyle>,
    /// Whether the bytes ended with a line ending.
    pub final_newline: bool,
    /// Whether the bytes started with a UTF-8 byte-order mark.
    pub bom: bool,
}

/// A decoded file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFile {
    /// The editor text: no BOM, no `\r` of a CRLF, invalid bytes as U+FFFD.
    pub text: String,
    /// What was recorded to write the file back.
    pub form: FileForm,
    /// `None` when the file may be edited.
    pub read_only: Option<ReadOnlyReason>,
}

/// Decodes the bytes of a file, from disk or from git alike (D034).
pub fn decode(bytes: &[u8]) -> DecodedFile {
    let _ = bytes;
    todo!("S017")
}

/// Encodes editor `text` with the recorded `form`.
pub fn encode(text: &str, form: &FileForm) -> Vec<u8> {
    let _ = (text, form);
    todo!("S017")
}

/// Reads the file at `path` in the working tree rooted at `root` and decodes it.
pub fn read_working_tree_file(root: &Path, path: &Path) -> io::Result<DecodedFile> {
    let _ = (root, path);
    todo!("S017")
}
