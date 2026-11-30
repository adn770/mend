//! Change navigation and taking changes: `next-change` and `previous-change` move the focused
//! pane to a change on the sync row, `take-change` and `put-change` copy a change from the left
//! pane to the right one as one undo step (S050; D006, D021, D043, D045, D046, D063).

use super::App;

impl App {
    /// `next-change` (`forward`) or `previous-change` in the focused pane (D046).
    pub(super) fn step_change(&mut self, _forward: bool) {
        todo!("S050")
    }

    /// `take-change` from the right pane or `put-change` from the left one (D046).
    pub(super) fn take_or_put(&mut self) {
        todo!("S050")
    }
}
