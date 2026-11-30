//! S047 tests: the digest of a buffer's text that tells a clean buffer from an edited one (AC13;
//! D017, D063). The digest is SHA-256 from the `sha2` crate, as D063 asks for mend's hashes.

use mend_core::review::TextDigest;

fn rows(text: &str) -> Vec<Vec<char>> {
    text.split('\n').map(|row| row.chars().collect()).collect()
}

fn digest(text: &str) -> TextDigest {
    TextDigest::of_rows(rows(text).iter().map(|row| row.iter().copied()))
}

#[test]
fn ac13_the_same_text_has_the_same_digest() {
    assert_eq!(digest("hello world\nsecond"), digest("hello world\nsecond"));
}

#[test]
fn ac13_a_different_text_has_a_different_digest() {
    assert_ne!(
        digest("hello world\nsecond"),
        digest("hello world\nsecond!")
    );
    assert_ne!(digest("héllo"), digest("hello"));
}

#[test]
fn ac13_where_the_lines_break_changes_the_digest() {
    assert_ne!(digest("ab\nc"), digest("a\nbc"));
    assert_ne!(digest("abc"), digest("abc\n"));
}

#[test]
fn ac13_the_digest_is_the_sha256_of_the_rows_joined_by_line_breaks() {
    // SHA-256 of the UTF-8 bytes "abc", the FIPS 180-2 example.
    let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let hex: String = digest("abc")
        .bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(hex, expected);
    assert_eq!(digest("a\nb"), TextDigest::of_rows([['a'], ['b']]));
}
