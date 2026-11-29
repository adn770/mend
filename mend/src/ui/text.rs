//! Measuring and cutting text by terminal columns, shared by the widgets (D010, D063).

use ratatui::text::Span;

/// What stands for the part of a text left out (D010, D063).
pub(crate) const ELLIPSIS: &str = "…";

/// The width of `text` in terminal columns.
pub(crate) fn text_width(text: &str) -> usize {
    Span::raw(text).width()
}

/// The width of one character in terminal columns.
pub(crate) fn char_width(c: char) -> usize {
    text_width(c.encode_utf8(&mut [0; 4]))
}

/// The longest end of `text` at most `room` columns wide. It never starts with a zero-width
/// character, such as a combining mark whose base character did not fit (D063).
pub(crate) fn tail_within(text: &str, room: usize) -> &str {
    let mut room = room;
    let mut start = text.len();
    for (i, c) in text.char_indices().rev() {
        let w = char_width(c);
        if w > room {
            break;
        }
        room -= w;
        start = i;
    }
    text[start..].trim_start_matches(|c| char_width(c) == 0)
}
