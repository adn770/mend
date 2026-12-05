//! Drawing the application: the comparison screen, `loading…` while a file is read, and the
//! `terminal too small` notice (D012, D014, D034, D050, D051, D061, D063).

use mend_core::compare::Side;
use mend_core::config::GutterWidth;
use mend_core::keymap::Focus;
use mend_core::review::{EntryStatus, NoIndexNote, ReadOnlyReason, ReviewEntry};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::{Clear, Widget};

use super::history::History;
use super::no_index::NoIndexFile;
use super::{App, FileKey, Placeholder, SideNames, hints};
use crate::ui::gutter::Gutter;
use crate::ui::navigator::{ListRows, Navigator, pane_titles, visible_text};
use crate::ui::pane::{ConflictTint, Pane, PaneTitle, TitleHead, TitleNotes};
use crate::ui::screen::{Placement, Screen, ScreenLayout};
use crate::ui::sidebar::Sidebar;
use crate::ui::status::{Bar, CommitCount, Counted, Position, StatusLine};
use crate::ui::summary::{Notice, NoticeView, SummaryView, is_too_small, render_centred};

/// Draws the whole screen of `app` into `buf`, over `buf.area`, and the keys overlay over it
/// while it is open (D050).
pub(super) fn render(app: &mut App, buf: &mut Buffer) {
    render_screen(app, buf);
    let area = buf.area;
    if let Some(overlay) = &app.keys_overlay
        && !is_too_small(area.width, area.height)
    {
        overlay.render_styled(area, buf, &app.styles);
        // The box covers the panes, and the cursor with them.
        app.cursor = None;
    }
}

/// Draws the screen under the keys overlay.
fn render_screen(app: &mut App, buf: &mut Buffer) {
    let area = buf.area;
    Clear.render(area, buf);
    app.cursor = None;
    // The navigator's scroll positions are settled for the screen before anything reads them.
    // The commits the list shows, found once for the frame (S088).
    let shown = app.history.as_ref().map(History::shown).unwrap_or_default();
    let navigator_view = app.navigator_view(&shown);
    let bar = app.bar();
    let position = app.position(&shown);
    let context_hints = app.context_hints();
    let status = StatusLine {
        mode: app.vim_mode(),
        position,
        message: app.status.message(),
        context_hints: &context_hints,
        quit_and_keys: &app.quit_and_keys,
        bar: bar.as_ref(),
    };
    if is_too_small(area.width, area.height) {
        render_too_small(status, area, buf);
        return;
    }

    let navigator_rows = app.navigator_rows();
    if let Some((navigator, view)) = navigator_view
        && let Some(history) = &app.history
    {
        let list = ListRows {
            rows: &shown,
            filter: &history.filter,
            more: history.more,
            cut: history.cut,
        };
        Navigator {
            commits: &history.commits,
            selected: history.selected,
            zone: &history.zone,
            tab_width: u8::try_from(app.tab_width).unwrap_or(u8::MAX),
            styles: &app.styles,
        }
        .render_as(view, list, navigator, buf);
    }
    let unsaved = app.unsaved_paths();
    let placement = app.sidebar.placement();
    let sidebar = Sidebar::new(
        &app.model,
        &unsaved,
        &app.styles,
        app.focus == Focus::Sidebar,
    )
    .scrolled(app.sidebar_scroll);
    let entry = app.open.as_ref().and_then(|open| {
        app.model
            .rows()
            .into_iter()
            .find(|e| FileKey::of(e) == *open)
    });
    let recovered = app
        .open
        .as_ref()
        .filter(|open| open.recovered)
        .map(|open| app.recovered_left_title(&open.path));
    let Some(view) = app.open.as_ref().and_then(|open| app.files.get_mut(open)) else {
        let placeholder = app
            .open
            .as_ref()
            .and_then(|open| app.placeholders.get(open));
        let instead = Instead {
            sidebar,
            placement,
            gutter_width: app.gutter_width,
            navigator_rows,
            empty: app.model.rows().is_empty(),
            no_commits: app
                .history
                .as_ref()
                .is_some_and(|history| history.commits.is_empty()),
            status,
        };
        instead.render(placeholder, area, buf);
        return;
    };
    let path = app
        .open
        .as_ref()
        .map(|open| open.path.to_string_lossy().into_owned());
    let layout = ScreenLayout::compute(area, placement, app.gutter_width, navigator_rows);
    let no_index = app.open.as_ref().and_then(|open| {
        app.no_index.as_ref()?.with_file(&open.path, |file| {
            no_index_titles(file, view.right_read_only, view.unsaved, &layout)
        })
    });
    let history = app
        .history
        .as_ref()
        .and_then(|history| commit_titles(history, entry, path.as_deref().unwrap_or("")));
    let (left_title, right_title) = no_index.or(history).unwrap_or_else(|| {
        titles(
            &app.sides,
            entry,
            path.as_deref().unwrap_or(""),
            view.unsaved,
        )
    });
    // A recovery row compares the recovered copy, titled by its time, with the file (D063); an
    // unmerged file's left pane is titled by the version it shows (D042).
    let version_title = view.conflict.as_ref().map(|conflict| conflict.title());
    let left_title = recovered.or(version_title).unwrap_or(left_title);
    let gutter = Gutter {
        changes: &view.diff.changes,
        left_offset: view.left.viewport_offset().1,
        right_offset: view.right.viewport_offset().1,
        styles: &app.styles,
        style: app.band_style,
    };
    let screen = Screen {
        sidebar: Some(sidebar),
        placement,
        left: Pane {
            state: &mut view.left,
            side: Side::Left,
            diff: &view.diff,
            words: &view.words,
            styles: &app.styles,
            title: &left_title,
            highlighter: view.highlighter.clone(),
            tab_width: app.tab_width,
            focused: app.focus == Focus::LeftPane,
        },
        gutter,
        right: Pane {
            state: &mut view.right,
            side: Side::Right,
            diff: &view.diff,
            words: &view.words,
            styles: &app.styles,
            title: &right_title,
            highlighter: view.highlighter.clone(),
            tab_width: app.tab_width,
            focused: app.focus == Focus::RightPane,
        },
        gutter_width: app.gutter_width,
        navigator_rows,
        status,
    };
    let prompt_open = screen.status.bar.is_some();
    screen.render(area, buf);
    // A floating sidebar is drawn over the panes (D063).
    let floating = layout.sidebar.filter(|_| placement == Placement::Floating);
    if !view.blocks.is_empty() {
        ConflictTint {
            diff: &view.diff,
            words: &view.words,
            blocks: &view.blocks,
            styles: &app.styles,
            offset: view.right.viewport_offset().1,
            covered: floating,
        }
        .render(layout.right, buf);
    }

    // The terminal cursor shows the focused pane's cursor, unless the status line has a prompt
    // with its own cursor or a floating sidebar covers the cell (D063).
    let focused = match app.focus {
        Focus::LeftPane => Some(&view.left),
        Focus::RightPane => Some(&view.right),
        Focus::Sidebar | Focus::CommitList | Focus::MessagePanel => None,
    };
    let cursor = focused
        .filter(|_| !prompt_open)
        .and_then(|state| state.cursor_screen_position())
        .filter(|&position| floating.is_none_or(|sidebar| !sidebar.contains(position)))
        .map(|position| (position.x, position.y));
    app.cursor = cursor;
}

/// Only `terminal too small`, and the quit prompt on the last row while it is open (D051, D063).
fn render_too_small(status: StatusLine<'_>, area: Rect, buf: &mut Buffer) {
    if status.bar.is_none() {
        NoticeView(Notice::TerminalTooSmall).render(area, buf);
        return;
    }
    let above = Rect {
        height: area.height.saturating_sub(1),
        ..area
    };
    NoticeView(Notice::TerminalTooSmall).render(above, buf);
    let last = Rect {
        y: above.bottom(),
        height: area.height.min(1),
        ..area
    };
    status.render(last, buf);
}

/// The screen of a file without panes: the sidebar and the status line as usual, and in the
/// comparison area `loading…` while it is read (D034), or what shows instead of its text.
struct Instead<'a> {
    sidebar: Sidebar<'a>,
    placement: Placement,
    gutter_width: GutterWidth,
    /// The rows of the navigator below the comparison, drawn already (D076).
    navigator_rows: u16,
    /// The list has no file, as a commit that changes none: the comparison area says `no
    /// changes` (D051).
    empty: bool,
    /// History mode's walk holds no commit: the comparison area says `no commits` (D076).
    no_commits: bool,
    status: StatusLine<'a>,
}

impl Instead<'_> {
    fn render(self, placeholder: Option<&Placeholder>, area: Rect, buf: &mut Buffer) {
        let layout =
            ScreenLayout::compute(area, self.placement, self.gutter_width, self.navigator_rows);
        let comparison = Rect {
            width: layout.right.right().saturating_sub(layout.left.x),
            ..layout.left
        };
        match placeholder {
            None if self.no_commits => NoticeView(Notice::NoCommits).render(comparison, buf),
            None if self.empty => NoticeView(Notice::NoChanges).render(comparison, buf),
            None => NoticeView(Notice::Loading).render(comparison, buf),
            Some(Placeholder::Notice(notice)) => NoticeView(*notice).render(comparison, buf),
            Some(Placeholder::Summary(summary)) => SummaryView(summary).render(comparison, buf),
            Some(Placeholder::Error(text)) => render_centred(text, comparison, buf),
        }
        self.status.render(layout.status, buf);
        if let Some(sidebar_area) = layout.sidebar {
            // A floating sidebar covers the comparison, as on the full screen (D063).
            Clear.render(sidebar_area, buf);
            self.sidebar.render(sidebar_area, buf);
        }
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
    let renamed = entry.filter(|e| matches!(e.status, EntryStatus::Renamed | EntryStatus::Copied));
    let old_path = renamed
        .and_then(|e| e.old_path.as_ref())
        .map(|p| p.to_string_lossy().into_owned());
    let left = PaneTitle {
        head: TitleHead::Left {
            revision: &sides.left,
            path: old_path.as_deref().unwrap_or(path),
        },
        notes: TitleNotes::default(),
        unsaved: false,
    };
    let right = PaneTitle {
        head: TitleHead::Right {
            side_name: &sides.right,
            new_path: renamed.map(|_| path),
        },
        notes: TitleNotes::default(),
        unsaved,
    };
    (left.text(), right.text())
}

/// The titles of the left and right panes of the file `entry`, whose path is `path`, in the
/// commit `history` shows: the first parent's short id and the old path of a rename on the
/// left, as a review's left title names it (D020), `empty` for a root commit, the commit's short
/// id on the right (D076).
fn commit_titles(
    history: &History,
    entry: Option<&ReviewEntry>,
    path: &str,
) -> Option<(String, String)> {
    let commit = history.showing.as_ref()?;
    let renamed = entry.filter(|e| matches!(e.status, EntryStatus::Renamed | EntryStatus::Copied));
    let old_path = renamed
        .and_then(|e| e.old_path.as_ref())
        .map(|p| p.to_string_lossy().into_owned());
    let (left, right) = pane_titles(
        history.short_parent(),
        &commit.short_id,
        old_path.as_deref().unwrap_or(path),
        path,
    );
    Some((visible_text(&left), visible_text(&right)))
}

/// The titles of the left and right panes of a `--no-index` file: each side's path as given,
/// shortened in the middle to fit its pane, with the note of a read-only side (D048, D063).
fn no_index_titles(
    file: &NoIndexFile<'_>,
    right_read_only: Option<ReadOnlyReason>,
    unsaved: bool,
    layout: &ScreenLayout,
) -> (String, String) {
    // The title runs along the top border, between its corners.
    let room = |pane: Rect| usize::from(pane.width.saturating_sub(2));
    let left_path = file.left_path.to_string_lossy();
    let right_path = file.right_path.to_string_lossy();
    let left = PaneTitle {
        head: TitleHead::Path(&left_path),
        notes: TitleNotes {
            read_only: file.left_note.map(NoIndexNote::text),
            ..TitleNotes::default()
        },
        unsaved: false,
    };
    let right = PaneTitle {
        head: TitleHead::Path(&right_path),
        notes: TitleNotes {
            read_only: right_read_only.map(ReadOnlyReason::note),
            ..TitleNotes::default()
        },
        unsaved,
    };
    (
        left.text_within(room(layout.left)),
        right.text_within(room(layout.right)),
    )
}

impl App {
    /// The prompt for a file changed on disk, the quit prompt, the vim command line, the find bar
    /// or the go-to-line prompt, whichever is open (D017, D018, D055).
    fn bar(&self) -> Option<Bar> {
        if let Some(bar) = self.disk_prompt_bar() {
            Some(bar)
        } else if self.quit_prompt {
            Some(Bar::QuitPrompt {
                unsaved: self.unsaved_count(),
            })
        } else if self.command_line.is_open() && self.keys_overlay.is_none() {
            // Open under the overlay only on a too-small screen, where it stays unseen (Q244).
            Some(Bar::Command {
                text: self.command_line.text().to_string(),
                cursor: self.command_line.cursor(),
            })
        } else if let Some(bar) = self.find_bar_line() {
            Some(bar)
        } else {
            self.go_to_line_prompt.as_ref().map(|digits| Bar::GoToLine {
                digits: digits.clone(),
            })
        }
    }

    /// The hints of the focused region (D050, D063, D076): the sidebar's open and filter, with
    /// restore on a deleted file's row and discard on a recovered one; the commit list's diff and
    /// next commit; a conflict file's side and both; else next with take in the right pane, put in
    /// the left one.
    fn context_hints(&self) -> String {
        let mut wanted = Vec::new();
        match self.focus {
            Focus::CommitList => wanted.extend(hints::COMMIT_LIST),
            // The story gives the message panel no hints of its own.
            Focus::MessagePanel => {}
            Focus::Sidebar => {
                wanted.extend(hints::SIDEBAR);
                match self.model.selected().map(|entry| entry.status) {
                    Some(EntryStatus::Deleted) => wanted.push(hints::RESTORE),
                    Some(EntryStatus::Recovered) => wanted.push(hints::DISCARD),
                    _ => {}
                }
            }
            _ if self.open_file().is_some_and(|view| view.markers) => {
                wanted.extend(hints::CONFLICT);
            }
            Focus::RightPane => wanted.extend(hints::RIGHT_PANE),
            Focus::LeftPane => wanted.extend(hints::LEFT_PANE),
        }
        hints::context_hints(&self.hint_listing, &wanted, self.notation)
    }

    /// `file i/n · change j/m`, the counter from the focused pane's cursor (D046, D061), after
    /// `commit i/n` over `shown`, the commits the list shows, in history mode (D076, S088).
    fn position(&self, shown: &[usize]) -> Position {
        let rows = self.model.rows();
        let file = self
            .open
            .as_ref()
            .and_then(|open| rows.iter().position(|e| FileKey::of(e) == *open))
            .map_or(0, |index| index + 1);
        let side = match self.focus {
            Focus::LeftPane => Side::Left,
            Focus::RightPane | Focus::Sidebar | Focus::CommitList | Focus::MessagePanel => {
                Side::Right
            }
        };
        // An unmerged file counts its conflict blocks instead of its changes (D061).
        let (counted, (current, total)) = match self.conflict_position() {
            Some(counter) => (Counted::Conflicts, counter),
            None => (
                Counted::Changes,
                self.open_file()
                    .map_or((None, 0), |view| view.counter(side)),
            ),
        };
        Position {
            commit: self
                .history
                .as_ref()
                .filter(|history| !history.commits.is_empty() && !shown.is_empty())
                .map(|history| CommitCount {
                    // A filter counts the commits it shows; with none shown, the counter is
                    // left out (S088, Q305).
                    current: history.position(shown).map_or(0, |at| at + 1),
                    loaded: shown.len(),
                    more: history.more,
                    cut: history.cut,
                }),
            file,
            files: rows.len(),
            counted,
            current,
            total,
        }
    }
}
