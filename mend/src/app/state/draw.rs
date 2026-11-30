//! Drawing the application: the comparison screen, `loading…` while a file is read, and the
//! `terminal too small` notice (D012, D014, D034, D050, D051, D061, D063).

use mend_core::compare::Side;
use mend_core::config::GutterWidth;
use mend_core::keymap::Focus;
use mend_core::review::{EntryStatus, ReviewEntry};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::{Clear, Widget};

use super::{App, Placeholder, SideNames};
use crate::ui::gutter::Gutter;
use crate::ui::pane::{Pane, PaneTitle, TitleHead, TitleNotes};
use crate::ui::screen::{Placement, Screen, ScreenLayout};
use crate::ui::sidebar::Sidebar;
use crate::ui::status::{Bar, Counted, Position, StatusLine};
use crate::ui::summary::{Notice, NoticeView, SummaryView, is_too_small, render_centred};

/// Draws the whole screen of `app` into `buf`, over `buf.area`.
pub(super) fn render(app: &mut App, buf: &mut Buffer) {
    todo!("S046")
}

/// Only `terminal too small`, and the quit prompt on the last row while it is open (D051, D063).
fn render_too_small(status: StatusLine<'_>, area: Rect, buf: &mut Buffer) {
    todo!("S046")
}

/// The screen of a file without panes: the sidebar and the status line as usual, and in the
/// comparison area `loading…` while it is read (D034), or what shows instead of its text.
struct Instead<'a> {
    sidebar: Sidebar<'a>,
    placement: Placement,
    gutter_width: GutterWidth,
    status: StatusLine<'a>,
}

impl Instead<'_> {
    fn render(self, placeholder: Option<&Placeholder>, area: Rect, buf: &mut Buffer) {
        todo!("S046")
    }
}

/// The titles of the left and right panes of `entry`, whose path is `path`, in a review whose
/// sides are named `sides` (D014, D017, D047, D063).
fn titles(
    sides: &SideNames,
    entry: Option<&ReviewEntry>,
    path: &str,
    unsaved: bool,
) -> (String, String) {
    todo!("S046")
}

impl App {
    /// The quit prompt or the vim command line, whichever is open (D017, D055).
    fn bar(&self) -> Option<Bar> {
        todo!("S046")
    }

    /// `file i/n · change j/m`, the counter from the focused pane's cursor (D046, D061).
    fn position(&self) -> Position {
        todo!("S046")
    }
}
