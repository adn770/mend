//! The commit list's filter: its input line takes every key while it is open, and the list shows
//! the commits it matches (S088; D059, D076).

use mend_core::keymap::{Action, KeyEvent};

use super::super::App;
use super::super::filter::{FilterEdit, filter_edit};

impl App {
    /// Whether the commit list's filter input is open: it takes every key (S088).
    pub(in crate::app::state) fn commit_filter_open(&self) -> bool {
        self.history
            .as_ref()
            .is_some_and(|history| history.filter_input)
    }

    /// A key of the commit list's filter input, as the sidebar's filter takes it: every printable
    /// key edits the text and the selection moves to the first commit shown, `up` and `down`
    /// move the selection, `enter` keeps the filter and returns to the list, `esc` clears it
    /// keeping the selected commit (S088; D059, D076).
    pub(in crate::app::state) fn commit_filter_key(&mut self, event: KeyEvent) {
        let Some(history) = self.history.as_mut() else {
            return;
        };
        match filter_edit(event, &history.filter) {
            FilterEdit::Clear => {
                history.filter_input = false;
                history.filter.clear();
                history.list_follows = true;
            }
            FilterEdit::Keep => history.filter_input = false,
            FilterEdit::Up => self.commit_list_action(Action::SidebarUp),
            FilterEdit::Down => self.commit_list_action(Action::SidebarDown),
            FilterEdit::Text(text) => self.set_commit_filter(text),
            FilterEdit::Ignore => {}
        }
    }

    /// Filters the commit list by `text`: the selection moves to the first commit shown, if any,
    /// and further pages are read while the list is short (S088; D076).
    fn set_commit_filter(&mut self, text: String) {
        let Some(history) = self.history.as_mut() else {
            return;
        };
        history.filter = text;
        if let Some(&first) = history.shown().first() {
            self.select_commit(first, true);
        } else {
            self.read_ahead();
        }
    }

    /// Selects the first commit shown when a filter hides the selected one and shows another, as
    /// when a page brings the first match (S088).
    pub(in crate::app::state) fn keep_selection_shown(&mut self) {
        let Some(history) = self.history.as_ref() else {
            return;
        };
        let shown = history.shown();
        if history.position(&shown).is_none()
            && let Some(&first) = shown.first()
        {
            self.select_commit(first, true);
        }
    }
}
