//! The sidebar's path filter: its input line takes every key while it is open (S055; D059,
//! D063).

use mend_core::keymap::{KeyCode, KeyEvent, Modifiers};

use super::App;

impl App {
    /// A key of the sidebar's filter input: every printable key edits the filter text and the
    /// selection moves to the first file shown, `up` and `down` move the selection, `enter`
    /// keeps the filter and returns to the list, `esc` clears it (D059, D063).
    pub(super) fn filter_key(&mut self, event: KeyEvent) {
        let plain = event.modifiers == Modifiers::default();
        match event.code {
            KeyCode::Esc if plain => {
                self.filter_input = false;
                self.model.clear_filter();
            }
            KeyCode::Enter if plain => self.filter_input = false,
            KeyCode::Up if plain => self.model.previous_file(),
            KeyCode::Down if plain => self.model.next_file(),
            KeyCode::Backspace if plain => {
                let mut text = self.model.filter().to_string();
                text.pop();
                self.model.set_filter(&text);
            }
            _ => {
                if let Some(c) = event.typed_char() {
                    let text = format!("{}{c}", self.model.filter());
                    self.model.set_filter(&text);
                }
            }
        }
    }
}
