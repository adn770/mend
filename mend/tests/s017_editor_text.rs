//! S017 (D043): the text `mend_core::review::decode` produces goes through the editor buffer
//! (edtui's `Lines`) and back to `encode` without losing a byte, so the shape `encode` accepts is
//! the shape the editor gives back.

use edtui::{EditorState, Lines};
use mend_core::review::{decode, encode};

/// Decodes `bytes`, loads the text into an editor buffer, reads it back and encodes it.
fn through_editor(bytes: &[u8]) -> Vec<u8> {
    let d = decode(bytes);
    let state = EditorState::new(Lines::from(d.text.as_str()));
    encode(&state.lines.to_string(), &d.form)
}

#[test]
fn ac5_round_trips_through_the_editor_buffer() {
    let cases: [&[u8]; 12] = [
        b"one\ntwo\n",
        b"one\r\ntwo\r\n",
        b"one\ntwo",
        b"\xef\xbb\xbfone\ntwo\n",
        b"\xef\xbb\xbfone\r\ntwo",
        b"",
        b"\n",
        b"\r\n",
        b"a\n\n",
        b"a\r\n\r\n\r\n",
        b"a\n\n\nb",
        b"\xef\xbb\xbf",
    ];
    for bytes in cases {
        assert_eq!(through_editor(bytes), bytes, "{bytes:?}");
    }
}

#[test]
fn ac6_edited_line_through_the_editor_buffer_keeps_crlf_and_blank_lines() {
    let d = decode(b"one\r\ntwo\r\n\r\n");
    let mut state = EditorState::new(Lines::from(d.text.as_str()));
    state.lines = Lines::from(state.lines.to_string().replacen("two", "TWO", 1).as_str());
    assert_eq!(
        encode(&state.lines.to_string(), &d.form),
        b"one\r\nTWO\r\n\r\n"
    );
}
