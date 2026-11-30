//! The digest of a buffer's text, which tells a buffer edited back to its last read or saved text
//! from one that differs (S047; D017, D063). SHA-256 comes from the `sha2` crate, as D063 asks.

use sha2::{Digest, Sha256};

/// The SHA-256 of a text given as rows, hashed as the rows joined by line breaks in UTF-8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextDigest([u8; 32]);

impl TextDigest {
    /// The digest of the text whose rows are `rows`, each a sequence of characters. It reads the
    /// whole text, so callers compute it only when the text has changed.
    pub fn of_rows<R, C>(rows: R) -> TextDigest
    where
        R: IntoIterator<Item = C>,
        C: IntoIterator<Item = char>,
    {
        let mut hasher = Sha256::new();
        // Each row is encoded into one reused buffer, so the hasher is fed a row at a time.
        let mut row_text = String::new();
        for (index, row) in rows.into_iter().enumerate() {
            row_text.clear();
            if index > 0 {
                row_text.push('\n');
            }
            row_text.extend(row);
            hasher.update(row_text.as_bytes());
        }
        TextDigest(hasher.finalize().into())
    }

    /// The 32 bytes of the digest.
    pub fn bytes(&self) -> [u8; 32] {
        self.0
    }
}
