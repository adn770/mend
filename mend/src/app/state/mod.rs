//! The running application: the state at start, focus among the three regions, moving through the
//! file list, opening files, editing and quitting (S046, S047; D009, D012, D017, D034, D036, D046,
//! D051, D055, D061, D063). Tests drive [`App`] with events and read its state and its rendered
//! screen.

mod change;
mod draw;
mod edit;
mod file;
mod hints;
mod indent;
mod recovery;
mod save;
mod scroll;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyEvent as CtKeyEvent, KeyEventKind, MouseButton, MouseEventKind};
use edtui::{EditorMode, SyntaxHighlighter};
use mend_core::config::{Config, GutterWidth, KeymapName};
use mend_core::keymap::{
    Action, CommandLine, CommandLineOutput, Focus, Interrupt, KeyCode, KeyEvent, Keymap, Matcher,
    Modifiers, Output, Situation, VimMode,
};
use mend_core::review::{
    IndentSetting, IndentSettings, LONG_LINE_CHARS, ReviewModel, longest_line_chars,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Block;

use super::CursorShape;
use super::loader::{Loaded, Loader, Placeholder};
use crate::ui::colors::{Background, Depth, Styles};
use crate::ui::input::key_event;
use crate::ui::pane::highlighter;
use crate::ui::screen::{Placement, ScreenLayout, SidebarState};
use crate::ui::sidebar;
use crate::ui::status::{Message, StatusState};
use crate::ui::summary::is_too_small;
use edit::Editing;
use file::FileView;
use save::{Disk, DiskPrompts};

#[cfg(test)]
mod change_tests;
#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod save_tests;
#[cfg(test)]
mod scroll_tests;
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
        SideNames {
            left: base_title.to_string(),
            right: if staged { "index" } else { "working tree" }.to_string(),
        }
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
        Look {
            sides: SideNames::new("HEAD", false),
            styles: Styles::new(Depth::None, Background::Dark, false),
            depth: Depth::None,
            syntax_theme: String::new(),
        }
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

/// The indentation settings of `config` (D057).
fn indent_settings(config: &Config) -> IndentSettings {
    IndentSettings {
        indent: IndentSetting::from(config.indent),
        indent_width: usize::from(config.indent_width),
        tab_width: usize::from(config.tab_width),
    }
}

/// Time since an arbitrary start, injected so the pause of one second between typed characters
/// and the 100 ms re-diff delay of large buffers are never measured with a real clock in tests
/// (S047; D052, D056).
pub trait Clock {
    /// How long since the clock's start.
    fn now(&self) -> Duration;
}

/// The real clock: the time since the application started.
struct SystemClock(Instant);

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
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
    /// The digits typed in the meld go-to-line prompt, while it is open (D055).
    go_to_line_prompt: Option<String>,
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
    /// The indentation settings each file's style is detected under (D057).
    indent: IndentSettings,
    /// Where the last drawing put the terminal cursor (D063).
    cursor: Option<(u16, u16)>,
    /// The right side is the index (`--staged`), so both panes are read-only (D006).
    staged: bool,
    /// The clock of undo steps and delayed comparisons (D052, D056).
    clock: Box<dyn Clock>,
    /// The editor tables and the typing in progress (D033, D054, D056).
    editing: Editing,
    /// The working tree the files are read from and saved to; `None` until it is set (S051).
    root: Option<PathBuf>,
    /// Each working-tree file as mend last read or wrote it, or why it could not be recorded
    /// (D018, D043).
    disks: HashMap<PathBuf, Result<Disk, String>>,
    /// The prompts for files changed or deleted on disk (D017, D018, D055).
    disk_prompts: DiskPrompts,
}

impl App {
    /// The application at start: the first file opened with the right pane focused (D061).
    pub fn new(setup: Setup) -> App {
        let Setup {
            config,
            model,
            loader,
            size,
            look,
        } = setup;
        // The overrides were validated when the configuration was loaded (S036); defaults stand
        // in should they still fail here.
        let keymap = Keymap::with_overrides(config.keymap, &config.key_overrides)
            .unwrap_or_else(|_| Keymap::defaults(config.keymap));
        let hints = hints::quit_and_keys(&keymap, config.keymap);
        let mut app = App {
            keymap: config.keymap,
            matcher: Matcher::new(&keymap),
            command_line: CommandLine::new(),
            model,
            loader,
            size,
            sidebar: SidebarState::new(size.0, true),
            focus: Focus::RightPane,
            open: None,
            files: HashMap::new(),
            requested: HashSet::new(),
            placeholders: HashMap::new(),
            status: StatusState::new(),
            quit_prompt: false,
            go_to_line_prompt: None,
            exit_code: None,
            styles: look.styles,
            sides: look.sides,
            depth: look.depth,
            syntax_theme: look.syntax_theme,
            hints,
            gutter_width: config.gutter_width,
            tab_width: usize::from(config.tab_width),
            indent: indent_settings(&config),
            cursor: None,
            staged: false,
            clock: Box::new(SystemClock(Instant::now())),
            editing: Editing::new(&keymap),
            root: None,
            disks: HashMap::new(),
            disk_prompts: DiskPrompts::default(),
        };
        app.model.select_first();
        app.open_selected();
        app
    }

    /// Handles one terminal event: a key, a resize, a focus change or a mouse event.
    pub fn handle(&mut self, event: Event) {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => self.key(key),
            Event::Mouse(mouse) if mouse.kind == MouseEventKind::Down(MouseButton::Left) => {
                self.click(mouse.column, mouse.row)
            }
            Event::Resize(width, height) => {
                self.size = (width, height);
                self.sidebar.resize(width);
                self.keep_focus_visible();
            }
            _ => {}
        }
    }

    /// Replaces the clock that times undo steps and the delayed re-diff of large buffers (S047).
    /// Only tests replace the real clock.
    #[cfg(test)]
    pub fn set_clock(&mut self, clock: Box<dyn Clock>) {
        self.clock = clock;
    }

    /// Tells the application that the right side is the index (`--staged`), so both panes are
    /// read-only (D006, S047).
    pub fn set_staged(&mut self, staged: bool) {
        self.staged = staged;
    }

    /// Tells the application where the working tree is, so that the files it reads from there are
    /// checked on disk and saved there (S051; D017, D018, D043). Files that arrive before it is
    /// set are not recorded: they are never checked, and saving one fails with `not a
    /// working-tree file`.
    pub fn set_root(&mut self, root: PathBuf) {
        self.root = Some(root);
    }

    /// Takes the contents that finished loading; the loop calls it on every pass.
    pub fn poll(&mut self) {
        for mut loaded in self.loader.finished() {
            let path = loaded.path.clone();
            if self.files.contains_key(&path) {
                // A kept buffer is never replaced (D017).
                continue;
            }
            self.record_on_disk(&mut loaded);
            let highlighter = self.highlighter(&loaded);
            let modeless = self.keymap == KeymapName::Meld;
            let mut view = FileView::new(loaded, highlighter, modeless, &self.indent);
            if self.open.as_ref() == Some(&path) {
                view.place_at_start(self.text_rows());
            }
            self.files.insert(path, view);
        }
        for unshown in self.loader.unshown() {
            self.placeholders.insert(unshown.path, unshown.placeholder);
        }
        self.rediff_due();
    }

    /// The syntax highlighter of both panes of `loaded`: the grammar of the right side's file
    /// name and first line, none when a line on either side is too long (D024, D052).
    fn highlighter(&self, loaded: &Loaded) -> Option<SyntaxHighlighter> {
        let long = |text: &str| longest_line_chars(text) > LONG_LINE_CHARS;
        if long(&loaded.left) || long(&loaded.right) {
            return None;
        }
        let file_name = loaded
            .path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        let first_line = loaded.right.lines().next().unwrap_or_default();
        highlighter(&self.syntax_theme, self.depth, &file_name, first_line)
    }

    /// Draws the whole screen into `buf`, over `buf.area`.
    pub fn render(&mut self, buf: &mut Buffer) {
        self.link_panes();
        draw::render(self, buf);
    }

    /// Where the terminal shows its cursor after the last drawing: the focused pane's cursor,
    /// or `None` when nothing shows it (D063).
    pub fn cursor_position(&self) -> Option<(u16, u16)> {
        self.cursor
    }

    /// The shape the terminal cursor should have: a bar while the focused pane is in the vim
    /// keymap's insert mode, the user's own shape otherwise (S047 AC17, D063).
    pub fn cursor_shape(&self) -> CursorShape {
        if self.focus != Focus::Sidebar && self.vim_mode() == Some(VimMode::Insert) {
            CursorShape::Bar
        } else {
            CursorShape::User
        }
    }

    /// The exit code once the run has ended, `None` while it goes on.
    pub fn exit_code(&self) -> Option<i32> {
        self.exit_code
    }

    /// The path of the file selected in the sidebar.
    fn selected_path(&self) -> Option<PathBuf> {
        self.model.selected().map(|entry| entry.path.clone())
    }

    fn open_file(&self) -> Option<&FileView> {
        self.files.get(self.open.as_ref()?)
    }

    fn open_file_mut(&mut self) -> Option<&mut FileView> {
        self.files.get_mut(self.open.as_ref()?)
    }

    /// The screen's layout at the terminal's size.
    fn layout(&self) -> ScreenLayout {
        let area = Rect::new(0, 0, self.size.0, self.size.1);
        ScreenLayout::compute(area, self.sidebar.placement(), self.gutter_width)
    }

    /// The rows of text a pane shows: the pane's area inside its border.
    fn text_rows(&self) -> usize {
        usize::from(Block::bordered().inner(self.layout().right).height)
    }

    /// The paths of the files with unsaved edits.
    fn unsaved_paths(&self) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = self
            .files
            .iter()
            .filter(|(_, view)| view.unsaved)
            .map(|(path, _)| path.clone())
            .collect();
        paths.sort();
        paths
    }

    /// One key press: the open prompt or command line takes it first, then mend's bindings.
    fn key(&mut self, key: CtKeyEvent) {
        let Some(event) = key_event(key) else {
            return;
        };
        // An information message lasts until the next key press (D050).
        self.status.key_pressed(key);
        self.editing.begin_key();
        self.key_event(event);
        self.note_edits();
    }

    /// One key press in the notation of the tables.
    fn key_event(&mut self, event: KeyEvent) {
        if self.disk_prompt_open() {
            self.disk_prompt_key(event);
            return;
        }
        if self.quit_prompt {
            self.quit_prompt_key(event);
            return;
        }
        if self.command_line.is_open() {
            self.command_line_key(event);
            return;
        }
        if self.go_to_line_prompt.is_some() {
            self.go_to_line_key(event);
            return;
        }
        let situation = Situation {
            focus: self.focus,
            mode: self.vim_mode().unwrap_or(VimMode::Normal),
        };
        if self.opens_command_line(event, situation) {
            self.command_line.open();
            return;
        }
        for output in self.matcher.key(event, situation) {
            match output {
                Output::Action(action) => self.run(action),
                Output::Editor(event) => {
                    if !self.scroll_key(event, situation.mode) {
                        self.edit_key(event);
                    }
                }
            }
        }
    }

    /// Whether `event` is the vim keymap's `:` in normal mode or the sidebar, with no key held
    /// (D055): mend opens its command line and edtui is never given `:`.
    fn opens_command_line(&self, event: KeyEvent, situation: Situation) -> bool {
        self.keymap == KeymapName::Vim
            && event == KeyEvent::new(KeyCode::Char(':'), Modifiers::default())
            && (situation.focus == Focus::Sidebar || situation.mode == VimMode::Normal)
            && self.matcher.state() == Default::default()
    }

    /// The answers of the quit prompt: `s` saves all and quits, `d` discards and quits, `c` or
    /// `esc` cancels; `enter` and every other key do nothing (D017, D055).
    fn quit_prompt_key(&mut self, event: KeyEvent) {
        let plain = event.modifiers == Modifiers::default();
        match event.code {
            KeyCode::Char('s') if plain => {
                self.quit_prompt = false;
                self.save_all_and_quit();
            }
            KeyCode::Char('d') if plain => self.exit_code = Some(0),
            KeyCode::Char('c') | KeyCode::Esc if plain => self.quit_prompt = false,
            _ => {}
        }
    }

    /// A key of the meld go-to-line prompt: digits are typed, `enter` goes, `esc` cancels;
    /// other keys do nothing (D055).
    fn go_to_line_key(&mut self, event: KeyEvent) {
        if event.modifiers != Modifiers::default() {
            return;
        }
        match event.code {
            KeyCode::Char(digit) if digit.is_ascii_digit() => {
                if let Some(digits) = self.go_to_line_prompt.as_mut() {
                    digits.push(digit);
                }
            }
            KeyCode::Enter => {
                let digits = self.go_to_line_prompt.take().unwrap_or_default();
                if !digits.is_empty() {
                    // Only digits are typed, so parsing fails only on overflow: the last line.
                    self.go_to_line(digits.parse().unwrap_or(usize::MAX));
                }
            }
            KeyCode::Esc => self.go_to_line_prompt = None,
            _ => {}
        }
    }

    /// A key of the vim command line; a command run carries out its steps (D055).
    fn command_line_key(&mut self, event: KeyEvent) {
        match self.command_line.key(event) {
            CommandLineOutput::Run(Ok(steps)) => self.run_steps(steps),
            CommandLineOutput::Run(Err(error)) => {
                self.status.show(Message::Error(error.to_string()));
            }
            CommandLineOutput::Editing | CommandLineOutput::Cancelled => {}
        }
    }

    /// The vim mode of the focused pane; `None` in the meld keymap.
    fn vim_mode(&self) -> Option<VimMode> {
        if self.keymap != KeymapName::Vim {
            return None;
        }
        let view = self.open_file();
        let state = match self.focus {
            Focus::LeftPane => view.map(|view| &view.left),
            Focus::RightPane | Focus::Sidebar => view.map(|view| &view.right),
        };
        Some(match state.map(|state| state.mode) {
            Some(EditorMode::Insert) => VimMode::Insert,
            Some(EditorMode::Visual) => VimMode::Visual,
            _ => VimMode::Normal,
        })
    }

    /// Runs one of mend's actions; those of later stories do nothing yet.
    fn run(&mut self, action: Action) {
        match action {
            Action::FocusNext => self.cycle_focus(1),
            Action::FocusPrevious => self.cycle_focus(-1),
            Action::FocusLeft => self.step_focus(-1),
            Action::FocusRight => self.step_focus(1),
            Action::NextFile => self.next_file(1),
            Action::PreviousFile => self.next_file(-1),
            Action::ToggleSidebar => self.toggle_sidebar(),
            Action::SidebarUp => self.model.previous_file(),
            Action::SidebarDown => self.model.next_file(),
            Action::SidebarFirst => self.model.select_first(),
            Action::SidebarLast => self.model.select_last(),
            Action::OpenFile => self.open_from_sidebar(),
            // `esc` closes only a floating sidebar (D055).
            Action::CloseSidebar if self.sidebar.placement() == Placement::Floating => {
                self.toggle_sidebar()
            }
            Action::Quit => {
                if self.unsaved_paths().is_empty() {
                    self.exit_code = Some(0);
                } else {
                    self.quit_prompt = true;
                }
            }
            Action::QuitDiscard => self.exit_code = Some(0),
            Action::GoToLine => self.go_to_line_prompt = Some(String::new()),
            Action::Undo => self.undo_redo(false),
            Action::Redo => self.undo_redo(true),
            Action::NextChange => self.step_change(true),
            Action::PreviousChange => self.step_change(false),
            Action::TakeChange | Action::PutChange => self.take_or_put(),
            Action::Save => {
                self.save_current();
            }
            Action::SaveAll => {
                self.save_all();
            }
            _ => {}
        }
    }

    /// The regions in screen order, the sidebar only while it is shown (D046).
    fn regions(&self) -> Vec<Focus> {
        let mut regions = Vec::with_capacity(3);
        if self.sidebar.placement() != Placement::Hidden {
            regions.push(Focus::Sidebar);
        }
        regions.extend([Focus::LeftPane, Focus::RightPane]);
        regions
    }

    /// The shown regions in screen order and the focused one's index among them.
    fn regions_and_focus(&self) -> (Vec<Focus>, usize) {
        let regions = self.regions();
        let index = regions.iter().position(|&r| r == self.focus).unwrap_or(0);
        (regions, index)
    }

    /// `focus-next` (`delta` 1) and `focus-previous` (-1), wrapping around (D046).
    fn cycle_focus(&mut self, delta: isize) {
        let (regions, index) = self.regions_and_focus();
        let next = (index as isize + delta).rem_euclid(regions.len() as isize);
        self.set_focus(regions[next as usize]);
    }

    /// `focus-left` (`delta` -1) and `focus-right` (1): the region beside, if any (D046).
    fn step_focus(&mut self, delta: isize) {
        let (regions, index) = self.regions_and_focus();
        if let Some(&region) = index
            .checked_add_signed(delta)
            .and_then(|next| regions.get(next))
        {
            self.set_focus(region);
        }
    }

    fn set_focus(&mut self, focus: Focus) {
        if focus != self.focus {
            self.matcher.interrupt(Interrupt::FocusChange);
            self.focus = focus;
        }
    }

    /// Shows or hides the sidebar as S044 defines (D012).
    fn toggle_sidebar(&mut self) {
        self.sidebar.toggle();
        self.keep_focus_visible();
    }

    /// A hidden sidebar cannot keep the focus: it goes to the right pane (D063).
    fn keep_focus_visible(&mut self) {
        if self.focus == Focus::Sidebar && self.sidebar.placement() == Placement::Hidden {
            self.set_focus(Focus::RightPane);
        }
    }

    /// `next-file` (`delta` 1) and `previous-file` (-1): the file beside the open one, opened in
    /// the start-up state; at the ends the file stays and the status line says so (D046, D063).
    fn next_file(&mut self, delta: isize) {
        if let Some(open) = self.open.clone() {
            self.model.select_path(&open);
        }
        let before = self.selected_path();
        if delta > 0 {
            self.model.next_file();
        } else {
            self.model.previous_file();
        }
        if self.selected_path() == before {
            let message = if delta > 0 { LAST_FILE } else { FIRST_FILE };
            self.status.show(Message::Info(message.to_string()));
            return;
        }
        self.open_selected();
    }

    /// `enter` in the sidebar, or a click on one of its rows: opens the selected file, focuses
    /// the right pane and hides a floating sidebar (D012, D055).
    fn open_from_sidebar(&mut self) {
        self.open_selected();
        self.sidebar.file_selected();
    }

    /// Opens the selected file in the start-up state of D061 with the right pane focused; its
    /// content is read the first time it is shown (D034), and a kept buffer stays (D017). A kept
    /// file that changed on disk is reloaded instead, keeping its place (D018, D058, D063).
    fn open_selected(&mut self) {
        let Some(path) = self.selected_path() else {
            return;
        };
        self.matcher.interrupt(Interrupt::FileSwitch);
        self.set_focus(Focus::RightPane);
        let text_rows = self.text_rows();
        // A file reloaded when shown keeps its cursor and scroll lines (D058, D063).
        let reloaded = self.files.contains_key(&path) && self.check_shown(&path);
        if let Some(view) = self.files.get_mut(&path) {
            if !reloaded {
                view.place_at_start(text_rows);
            }
        } else if self.requested.insert(path.clone()) {
            self.loader.start(&path);
        }
        self.open = Some(path);
    }

    /// A left click: on a row of the sidebar it opens that file (D012). While the quit prompt, the
    /// command line or the go-to-line prompt is open it takes every key, and a click changes
    /// nothing behind it.
    fn click(&mut self, column: u16, row: u16) {
        self.matcher.interrupt(Interrupt::MouseClick);
        if self.quit_prompt
            || self.disk_prompt_open()
            || self.command_line.is_open()
            || self.go_to_line_prompt.is_some()
        {
            return;
        }
        if is_too_small(self.size.0, self.size.1) {
            // Only the notice is drawn: there is no row to click (D051).
            return;
        }
        let Some(sidebar_area) = self.layout().sidebar else {
            return;
        };
        if let Some(index) = sidebar::row_at(&self.model, sidebar_area, column, row)
            && self.model.select_row(index)
        {
            self.open_from_sidebar();
        }
    }
}

/// What the tests read and set, through the state the later stories reach by events: editing and
/// the unsaved-edits state come with S047.
#[cfg(test)]
impl App {
    /// The focused region.
    pub fn focus(&self) -> Focus {
        self.focus
    }

    /// The path of the file shown in the panes.
    pub fn open_path(&self) -> Option<PathBuf> {
        self.open.clone()
    }

    /// Where the sidebar is.
    pub fn sidebar_placement(&self) -> Placement {
        self.sidebar.placement()
    }

    /// The right pane's cursor row, from 0.
    pub fn right_cursor_row(&self) -> usize {
        self.open_file().map_or(0, |view| view.right.cursor.row)
    }

    /// The right pane's vertical offset: the first text line it shows, from 0.
    pub fn right_view_offset(&self) -> usize {
        self.open_file()
            .map_or(0, |view| view.right.viewport_offset().1)
    }

    /// The right pane's text.
    pub fn right_text(&self) -> String {
        self.open_file()
            .map(|view| view.right.lines.to_string())
            .unwrap_or_default()
    }

    /// Edits the right pane's buffer directly, as S047's editing will.
    pub fn edit_right(&mut self, edit: impl FnOnce(&mut edtui::EditorState)) {
        if let Some(view) = self.open_file_mut() {
            edit(&mut view.right);
            view.rediff();
        }
    }

    /// Marks the open file as having unsaved edits, or not (S047 provides the real state).
    pub fn set_unsaved(&mut self, unsaved: bool) {
        if let Some(view) = self.open_file_mut() {
            view.unsaved = unsaved;
        }
    }
}
