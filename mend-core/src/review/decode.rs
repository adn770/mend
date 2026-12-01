//! Decoding a file's bytes into editor text plus the facts needed to write it back unchanged, and
//! the reverse (D043, D063). Writing to disk is S018.

use std::borrow::Cow;
use std::io;
use std::path::Path;

use super::NoIndexNote;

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
    /// A `--no-index` right side that saving cannot write: a temporary copy, or a link that is
    /// not followed, or a special file (D048, D063).
    NoIndex(NoIndexNote),
}

impl ReadOnlyReason {
    /// The exact note shown in the pane title.
    pub fn note(self) -> &'static str {
        match self {
            ReadOnlyReason::NotUtf8 => "not UTF-8",
            ReadOnlyReason::MixedLineEndings => "mixed line endings",
            ReadOnlyReason::NoIndex(note) => note.text(),
        }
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
///
/// Only `\r\n` and `\n` are line endings; a lone `\r` stays in the text as a character (D063).
/// A file that is not valid UTF-8 gets only the `NotUtf8` reason, whatever its endings (D063).
pub fn decode(bytes: &[u8]) -> DecodedFile {
    let (bom, body) = match bytes.strip_prefix(UTF8_BOM) {
        Some(rest) => (true, rest),
        None => (false, bytes),
    };
    let form = FileForm {
        line_ending: line_ending_style(body),
        final_newline: body.ends_with(b"\n"),
        bom,
    };
    // `from_utf8_lossy` borrows exactly when the bytes are valid UTF-8.
    let lossy = String::from_utf8_lossy(body);
    let valid = matches!(lossy, Cow::Borrowed(_));
    let read_only = if !valid {
        Some(ReadOnlyReason::NotUtf8)
    } else if form.line_ending == Some(LineEndingStyle::Mixed) {
        Some(ReadOnlyReason::MixedLineEndings)
    } else {
        None
    };
    DecodedFile {
        text: lossy.replace("\r\n", "\n"),
        form,
        read_only,
    }
}

/// The UTF-8 byte-order mark.
const UTF8_BOM: &[u8] = b"\xef\xbb\xbf";

/// The style of `body`: `None` when empty, LF when it has no line break at all.
fn line_ending_style(body: &[u8]) -> Option<LineEndingStyle> {
    if body.is_empty() {
        return None;
    }
    let lf_breaks = body.iter().filter(|&&byte| byte == b'\n').count();
    let crlf_breaks = body.windows(2).filter(|pair| pair == b"\r\n").count();
    let (has_lone_lf, has_crlf) = (lf_breaks > crlf_breaks, crlf_breaks > 0);
    Some(match (has_lone_lf, has_crlf) {
        (true, true) => LineEndingStyle::Mixed,
        (false, true) => LineEndingStyle::Crlf,
        // Only lone `\n`, or no line break at all, which counts as LF (AC1).
        _ => LineEndingStyle::Lf,
    })
}

/// Encodes editor `text` with the recorded `form`: every line break of the text becomes the
/// recorded style, and the final newline and mark are restored.
///
/// `text` has the shape [`decode`] produces, which the editor buffer (edtui's `Lines`) gives back
/// unchanged: lines separated by `\n`, where one trailing `\n` ends the last line rather than
/// starting an empty one. So `a\n\n` is the line `a` followed by one blank line. That trailing
/// `\n` may be missing; either way the recorded final newline decides whether the bytes end with
/// a line ending, so a `\n` typed at the end of a file read without one is not written (D063).
/// Text in the shape of `str::lines()` joined with `\n` is not accepted: it cannot tell a file's
/// trailing blank line from its final newline.
///
/// Only `\n` in `text` is a line break, so a `\r` is a character and is written back as it is,
/// even right before a `\n` (D063). A file without a style (empty when read) is written with LF.
///
/// Callers save only a file whose [`DecodedFile::read_only`] is `None`: encoding a read-only file
/// would lose data, the invalid bytes of a `NotUtf8` file being U+FFFD in the text and a mixed
/// file's endings all becoming LF.
pub fn encode(text: &str, form: &FileForm) -> Vec<u8> {
    let ending: &str = match form.line_ending {
        Some(LineEndingStyle::Crlf) => "\r\n",
        _ => "\n",
    };
    let body = text.strip_suffix('\n').unwrap_or(text);
    let mut out = Vec::with_capacity(text.len() + UTF8_BOM.len());
    if form.bom {
        out.extend_from_slice(UTF8_BOM);
    }
    out.extend_from_slice(body.replace('\n', ending).as_bytes());
    if form.final_newline {
        out.extend_from_slice(ending.as_bytes());
    }
    out
}

/// Reads the file at `path` in the working tree rooted at `root` and decodes it.
///
/// It only reads and decodes. It does not check that `path` stays inside `root`, that the file is
/// regular (a FIFO would block, a symlink is followed), its size, or whether it is binary: callers
/// pass paths from the review listing and leave those checks to S024.
pub fn read_working_tree_file(root: &Path, path: &Path) -> io::Result<DecodedFile> {
    Ok(decode(&std::fs::read(root.join(path))?))
}
