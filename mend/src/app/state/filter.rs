//! The sidebar's path filter: its input line takes every key while it is open (S055; D059,
//! D063). The commit list's filter takes its keys the same way ([`filter_edit`], S088).

use mend_core::keymap::{KeyCode, KeyEvent, Modifiers};

use super::App;

/// What a key does in a filter's input line (D059): the sidebar's and the commit list's filters
/// take keys alike (S055, S088).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum FilterEdit {
    /// `esc`: the input closes and the filter is cleared.
    Clear,
    /// `enter`: the input closes, keeping the filter.
    Keep,
    /// `up`: the selection moves up among the rows shown.
    Up,
    /// `down`: the selection moves down among the rows shown.
    Down,
    /// The filter's new text: a character typed or one removed.
    Text(String),
    /// Any other key does nothing.
    Ignore,
}

/// What `event` does in a filter input holding `text` (D059).
pub(super) fn filter_edit(event: KeyEvent, text: &str) -> FilterEdit {
    let plain = event.modifiers == Modifiers::default();
    match event.code {
        KeyCode::Esc if plain => FilterEdit::Clear,
        KeyCode::Enter if plain => FilterEdit::Keep,
        KeyCode::Up if plain => FilterEdit::Up,
        KeyCode::Down if plain => FilterEdit::Down,
        KeyCode::Backspace if plain => {
            let mut text = text.to_string();
            text.pop();
            FilterEdit::Text(text)
        }
        _ => event.typed_char().map_or(FilterEdit::Ignore, |c| {
            FilterEdit::Text(format!("{text}{c}"))
        }),
    }
}

impl App {
    /// A key of the sidebar's filter input: every printable key edits the filter text and the
    /// selection moves to the first file shown, `up` and `down` move the selection, `enter`
    /// keeps the filter and returns to the list, `esc` clears it (D059, D063).
    pub(super) fn filter_key(&mut self, event: KeyEvent) {
        match filter_edit(event, self.model.filter()) {
            FilterEdit::Clear => {
                self.filter_input = false;
                self.model.clear_filter();
            }
            FilterEdit::Keep => self.filter_input = false,
            FilterEdit::Up => self.model.previous_file(),
            FilterEdit::Down => self.model.next_file(),
            FilterEdit::Text(text) => self.model.set_filter(&text),
            FilterEdit::Ignore => {}
        }
    }
}
