//! Change navigation and taking changes: `next-change` and `previous-change` move the focused
//! pane to a change on the sync row, `take-change` and `put-change` copy a change from the left
//! pane to the right one as one undo step (S050; D006, D021, D043, D045, D046, D063).

use mend_core::compare::{Navigation, RightSide, Side, Stay};
use mend_core::review::EntryStatus;

use super::conflict::BlockTake;
use super::{App, FileKey};
use crate::ui::status::Message;

impl App {
    /// `next-change` (`forward`) or `previous-change` in the focused pane; at an end of the file
    /// the status line says why nothing moved. An entry shown without panes (binary, too large,
    /// a submodule) has no changes (D021, D046, D063).
    pub(super) fn step_change(&mut self, forward: bool) {
        let rows = self.text_rows();
        let side = self.driving_side();
        let stay = match self.open_file_mut() {
            Some(view) => match view.move_to_change(side, forward, rows) {
                Navigation::Moved { .. } => None,
                Navigation::Stayed(stay) => Some(stay),
            },
            None => self
                .open
                .as_ref()
                .is_some_and(|open| self.placeholders.contains_key(open))
                .then_some(Stay::NoChanges),
        };
        if let Some(stay) = stay {
            self.status.show(Message::Info(stay.message().to_string()));
        }
    }

    /// `take-change` from the right pane or `put-change` from the left one: the change under the
    /// cursor is copied to the right side; the focused pane keeps its offset and the other one is
    /// mapped again. When nothing can be taken the status line says why (D046, D063).
    pub(super) fn take_or_put(&mut self) {
        let Some(side) = self.focused_side() else {
            return;
        };
        let right = if self.right_writable() {
            RightSide::Editable
        } else {
            RightSide::ReadOnly
        };
        // Inside a conflict block `take-change` takes the whole block (D042).
        if side == Side::Right && self.take_conflict(right) == BlockTake::Handled {
            return;
        }
        let Some(view) = self.open_file_mut() else {
            return;
        };
        if let Err(refusal) = view.take_change(side, right) {
            self.status
                .show(Message::Info(refusal.message().to_string()));
            return;
        }
        self.relink_panes();
    }

    /// Whether the open file is deleted, so its right pane is empty and cannot be written to
    /// (D046).
    pub(super) fn open_deleted(&self) -> bool {
        let Some(open) = self.open.as_ref() else {
            return false;
        };
        self.model
            .rows()
            .into_iter()
            .any(|entry| FileKey::of(entry) == *open && entry.status == EntryStatus::Deleted)
    }
}
