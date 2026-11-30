//! The running application: the state at start, focus among the three regions, moving through the
//! file list, opening files and quitting (S046; D009, D012, D017, D034, D036, D046, D051, D055,
//! D061, D063). Tests drive [`App`] with events and read its state and its rendered screen.

mod draw;
mod file;
mod hints;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crossterm::event::{Event, KeyEvent as CtKeyEvent, KeyEventKind, MouseButton, MouseEventKind};
use edtui::{EditorMode, SyntaxHighlighter};
use mend_core::config::{Config, GutterWidth, KeymapName};
use mend_core::keymap::{
    Action, CommandLine, CommandLineOutput, CommandStep, Focus, Interrupt, KeyCode, KeyEvent,
    Keymap, Matcher, Modifiers, Output, Situation, VimMode,
};
use mend_core::review::{LONG_LINE_CHARS, ReviewModel, longest_line_chars};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Block;

use super::loader::{Loaded, Loader, Placeholder};
use crate::ui::colors::{Background, Depth, Styles};
use crate::ui::input::key_event;
use crate::ui::pane::highlighter;
use crate::ui::screen::{Placement, ScreenLayout, SidebarState};
use crate::ui::sidebar;
use crate::ui::status::{Message, StatusState};
use crate::ui::summary::is_too_small;
use file::FileView;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod wiring_tests;

/// What the panes are titled with: the review's two sides (D014, D047, D063).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideNames {
    /// The resolved left side's title: `HEAD`, `main (a1b2c3d)` or `(no commits)` (S013).
    pub left: String,
    /// `working tree` or `index`.
    pub right: String,
}

impl SideNames {
    /// The names of a review whose resolved base is titled `base_title`, against the index when
    /// `staged`, else the working tree.
    pub fn new(base_title: &str, staged: bool) -> SideNames {
        todo!("S046")
    }
}

/// How the application draws: the titles, the colours and the syntax highlighting (S037, S039).
#[derive(Debug, Clone)]
pub struct Look {
    /// The panes' side names.
    pub sides: SideNames,
    /// The diff colours.
    pub styles: Styles,
    /// The colour depth, for the syntax colours.
    pub depth: Depth,
    /// The `two-face` name of the syntax theme.
    pub syntax_theme: String,
}

impl Default for Look {
    /// `HEAD` against the working tree, without colour.
    fn default() -> Look {
        todo!("S046")
    }
}

/// What the application starts from.
pub struct Setup {
    /// The configuration, for the keymap.
    pub config: Config,
    /// The files under review.
    pub model: ReviewModel,
    /// Where file contents come from.
    pub loader: Box<dyn Loader>,
    /// The terminal's width and height in cells.
    pub size: (u16, u16),
    /// The titles, colours and highlighting.
    pub look: Look,
}

/// The message of `next-file` on the last file (D063).
const LAST_FILE: &str = "last file";
/// The message of `previous-file` on the first file (D063).
const FIRST_FILE: &str = "first file";

/// The application state: the review, the open file, the focus and the prompts.
pub struct App {
    keymap: KeymapName,
    matcher: Matcher,
    command_line: CommandLine,
    model: ReviewModel,
    loader: Box<dyn Loader>,
    /// The terminal's width and height in cells.
    size: (u16, u16),
    sidebar: SidebarState,
    focus: Focus,
    /// The file shown in the panes, by path. Two rows share a path only when a file also has a
    /// recovery row (`!`, D063), which comes with S052; until then a path names one row, and
    /// clicks select by row index only because the sidebar draws rows, not paths.
    open: Option<PathBuf>,
    /// The files whose content has arrived, kept for the session (D017).
    files: HashMap<PathBuf, FileView>,
    /// The files whose reading has been started, so each is read once (D034).
    requested: HashSet<PathBuf>,
    /// The files whose reading ended without text, and what shows instead (D021, D034).
    placeholders: HashMap<PathBuf, Placeholder>,
    status: StatusState,
    /// The quit prompt is open (D017).
    quit_prompt: bool,
    exit_code: Option<i32>,
    styles: Styles,
    /// The panes' side names.
    sides: SideNames,
    /// The colour depth and the syntax theme, for each file's highlighter (S039).
    depth: Depth,
    syntax_theme: String,
    /// The quit and keys hints of the status line (D050).
    hints: String,
    gutter_width: GutterWidth,
    tab_width: usize,
}

impl App {
    /// The application at start: the first file opened with the right pane focused (D061).
    pub fn new(setup: Setup) -> App {
        todo!("S046")
    }

    /// Handles one terminal event: a key, a resize, a focus change or a mouse event.
    pub fn handle(&mut self, event: Event) {
        todo!("S046")
    }

    /// Takes the contents that finished loading; the loop calls it on every pass.
    pub fn poll(&mut self) {
        todo!("S046")
    }

    /// The syntax highlighter of both panes of `loaded`: the grammar of the right side's file
    /// name and first line, none when a line on either side is too long (D024, D052).
    fn highlighter(&self, loaded: &Loaded) -> Option<SyntaxHighlighter> {
        todo!("S046")
    }

    /// Draws the whole screen into `buf`, over `buf.area`.
    pub fn render(&mut self, buf: &mut Buffer) {
        todo!("S046")
    }

    /// The exit code once the run has ended, `None` while it goes on.
    pub fn exit_code(&self) -> Option<i32> {
        todo!("S046")
    }

    /// The path of the file selected in the sidebar.
    fn selected_path(&self) -> Option<PathBuf> {
        todo!("S046")
    }

    fn open_file(&self) -> Option<&FileView> {
        todo!("S046")
    }

    /// The screen's layout at the terminal's size.
    fn layout(&self) -> ScreenLayout {
        todo!("S046")
    }

    /// The rows of text a pane shows: the pane's area inside its border.
    fn text_rows(&self) -> usize {
        todo!("S046")
    }

    /// The paths of the files with unsaved edits.
    fn unsaved_paths(&self) -> Vec<PathBuf> {
        todo!("S046")
    }

    /// One key press: the open prompt or command line takes it first, then mend's bindings.
    fn key(&mut self, key: CtKeyEvent) {
        todo!("S046")
    }

    /// Whether `event` is the vim keymap's `:` in normal mode or the sidebar, with no key held
    /// (D055): mend opens its command line and edtui is never given `:`.
    fn opens_command_line(&self, event: KeyEvent, situation: Situation) -> bool {
        todo!("S046")
    }

    /// The answers of the quit prompt: `d` discards and quits, `c` or `esc` cancels; `enter` and
    /// every other key do nothing (D017, D055). `s` is S051's.
    fn quit_prompt_key(&mut self, event: KeyEvent) {
        todo!("S046")
    }

    /// A key of the vim command line; a command run carries out its steps (D055).
    fn command_line_key(&mut self, event: KeyEvent) {
        todo!("S046")
    }

    /// The vim mode of the focused pane; `None` in the meld keymap.
    fn vim_mode(&self) -> Option<VimMode> {
        todo!("S046")
    }

    /// Runs one of mend's actions; those of later stories do nothing yet.
    fn run(&mut self, action: Action) {
        todo!("S046")
    }

    /// The regions in screen order, the sidebar only while it is shown (D046).
    fn regions(&self) -> Vec<Focus> {
        todo!("S046")
    }

    /// The shown regions in screen order and the focused one's index among them.
    fn regions_and_focus(&self) -> (Vec<Focus>, usize) {
        todo!("S046")
    }

    /// `focus-next` (`delta` 1) and `focus-previous` (-1), wrapping around (D046).
    fn cycle_focus(&mut self, delta: isize) {
        todo!("S046")
    }

    /// `focus-left` (`delta` -1) and `focus-right` (1): the region beside, if any (D046).
    fn step_focus(&mut self, delta: isize) {
        todo!("S046")
    }

    fn set_focus(&mut self, focus: Focus) {
        todo!("S046")
    }

    /// Shows or hides the sidebar as S044 defines (D012).
    fn toggle_sidebar(&mut self) {
        todo!("S046")
    }

    /// A hidden sidebar cannot keep the focus: it goes to the right pane (D063).
    fn keep_focus_visible(&mut self) {
        todo!("S046")
    }

    /// `next-file` (`delta` 1) and `previous-file` (-1): the file beside the open one, opened in
    /// the start-up state; at the ends the file stays and the status line says so (D046, D063).
    fn next_file(&mut self, delta: isize) {
        todo!("S046")
    }

    /// `enter` in the sidebar, or a click on one of its rows: opens the selected file, focuses
    /// the right pane and hides a floating sidebar (D012, D055).
    fn open_from_sidebar(&mut self) {
        todo!("S046")
    }

    /// Opens the selected file in the start-up state of D061 with the right pane focused; its
    /// content is read the first time it is shown (D034), and a kept buffer stays (D017).
    fn open_selected(&mut self) {
        todo!("S046")
    }

    /// A left click: on a row of the sidebar it opens that file (D012). While the quit prompt or
    /// the command line is open it takes every key, and a click changes nothing behind it.
    fn click(&mut self, column: u16, row: u16) {
        todo!("S046")
    }
}

/// What the tests read and set, through the state the later stories reach by events: editing and
/// the unsaved-edits state come with S047.
#[cfg(test)]
impl App {
    /// The focused region.
    pub fn focus(&self) -> Focus {
        todo!("S046")
    }

    /// The path of the file shown in the panes.
    pub fn open_path(&self) -> Option<PathBuf> {
        todo!("S046")
    }

    /// Where the sidebar is.
    pub fn sidebar_placement(&self) -> Placement {
        todo!("S046")
    }

    /// The right pane's cursor row, from 0.
    pub fn right_cursor_row(&self) -> usize {
        todo!("S046")
    }

    /// The right pane's vertical offset: the first text line it shows, from 0.
    pub fn right_view_offset(&self) -> usize {
        todo!("S046")
    }

    /// The right pane's text.
    pub fn right_text(&self) -> String {
        todo!("S046")
    }

    /// Edits the right pane's buffer directly, as S047's editing will.
    pub fn edit_right(&mut self, edit: impl FnOnce(&mut edtui::EditorState)) {
        todo!("S046")
    }

    /// Marks the open file as having unsaved edits, or not (S047 provides the real state).
    pub fn set_unsaved(&mut self, unsaved: bool) {
        todo!("S046")
    }

    fn open_file_mut(&mut self) -> Option<&mut FileView> {
        todo!("S046")
    }
}
