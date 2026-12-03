//! The running application: the state at start, focus among the three regions, moving through the
//! file list, opening files, editing and quitting (S046, S047; D009, D012, D017, D034, D036, D046,
//! D051, D055, D061, D063). Tests drive [`App`] with events and read its state and its rendered
//! screen.

mod change;
mod conflict;
mod draw;
mod edit;
mod file;
mod filter;
mod hints;
mod history;
mod indent;
mod mouse;
mod no_index;
mod recovery;
mod refresh;
mod rereads;
mod restore;
mod save;
mod scroll;
mod search;
mod views;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyEvent as CtKeyEvent, KeyEventKind};
use edtui::{EditorMode, SyntaxHighlighter};
use mend_core::config::{BandStyle, Config, GutterWidth, KeymapName};
use mend_core::keymap::{
    Action, CommandLine, CommandLineOutput, Context, ContextListing, Focus, Interrupt, KeyCode,
    KeyEvent, KeyNotation, Keymap, Matcher, Modifiers, Output, Situation, VimMode,
};
use mend_core::review::{
    EntryStatus, IndentSetting, IndentSettings, LONG_LINE_CHARS, ReviewEntry, ReviewModel,
    longest_line_chars,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Block;

use super::CursorShape;
use super::clipboard::Clipboard;
use super::loader::{Loaded, Loader, Placeholder};
use crate::ui::colors::{Background, Depth, Styles};
use crate::ui::input::key_event;
use crate::ui::keys::{KeysOverlay, Outcome};
use crate::ui::pane::highlighter;
use crate::ui::screen::{Placement, ScreenLayout, SidebarState};
use crate::ui::status::{Message, StatusState};
use crate::ui::summary::is_too_small;
use conflict::ConflictView;
use edit::Editing;
use file::FileView;
use history::History;
pub use history::{HistoryRun, commit_review};
use no_index::NoIndex;
pub use no_index::NoIndexRun;
use recovery::Recovery;
pub use recovery::RecoveryCopies;
use rereads::Rereads;
use save::{Disk, DiskPrompts};
use search::FindBar;
use views::Other;
pub use views::{HistoryView, OpenedView, ReviewView, ViewOpener};

#[cfg(test)]
mod change_tests;
#[cfg(test)]
mod conflict_tests;
#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod help_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod mouse_tests;
#[cfg(test)]
mod no_index_tests;
#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod refresh_tests;
#[cfg(test)]
mod restore_tests;
#[cfg(test)]
mod save_tests;
#[cfg(test)]
mod scroll_tests;
#[cfg(test)]
mod search_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod undo_limits_tests;
#[cfg(test)]
mod wiring_tests;

/// Which of a file's rows a buffer belongs to: its review row, or its recovery row (`!`), which
/// compares the recovered copy with the current file. A file with a recovery copy is listed twice,
/// and each row has its own buffers (D044, D063).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct FileKey {
    /// The file's path relative to the working tree.
    pub(super) path: PathBuf,
    /// The key of the `!` row.
    pub(super) recovered: bool,
}

impl FileKey {
    /// The key of the review row of `path`.
    fn review(path: PathBuf) -> FileKey {
        FileKey {
            path,
            recovered: false,
        }
    }

    /// The key of the row `entry`.
    fn of(entry: &ReviewEntry) -> FileKey {
        FileKey {
            path: entry.path.clone(),
            recovered: entry.status == EntryStatus::Recovered,
        }
    }
}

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
    /// What `key_symbols = "auto"` reads of the system to choose how keys are written (D070).
    pub keyboard: KeyboardHost,
}

/// The system as D070's `auto` sees it, filled from the process at start-up so the choice of
/// key notation stays testable; the default shows none of the signs of a Mac.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyboardHost {
    /// mend runs on macOS.
    pub macos: bool,
    /// `TERM_PROGRAM`, `None` when unset.
    pub term_program: Option<String>,
    /// `LC_TERMINAL`, `None` when unset.
    pub lc_terminal: Option<String>,
}

impl Default for Look {
    /// `HEAD` against the working tree, without colour.
    fn default() -> Look {
        Look {
            sides: SideNames::new("HEAD", false),
            styles: Styles::new(Depth::None, Background::Dark, false),
            depth: Depth::None,
            syntax_theme: String::new(),
            keyboard: KeyboardHost::default(),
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
    /// The row shown in the panes.
    open: Option<FileKey>,
    /// The rows whose content has arrived, kept for the session (D017).
    files: HashMap<FileKey, FileView>,
    /// The files whose reading has been started, so each is read once (D034). A recovery row is
    /// not read by the loader: its left side is the copy and its right side the file on disk.
    requested: HashSet<PathBuf>,
    /// The kept files whose next reading replaces a side: the left one once it moved (D047), the
    /// right one once it changed in the loader, a read-only side of a `--no-index` review (S059
    /// AC15); any other reading of a kept file is ignored (D017).
    rereads: Rereads,
    /// The files whose reading ended without text, and what shows instead (D021, D034).
    placeholders: HashMap<FileKey, Placeholder>,
    status: StatusState,
    /// The quit prompt is open (D017).
    quit_prompt: bool,
    /// The digits typed in the meld go-to-line prompt, while it is open (D055).
    go_to_line_prompt: Option<String>,
    /// The find bar, while it is open (D055).
    find_bar: Option<FindBar>,
    /// The last pattern searched, which `find-next` and `find-previous` look for (D055).
    last_search: Option<String>,
    /// The sidebar's filter input is open and takes every key (D059, D063).
    filter_input: bool,
    exit_code: Option<i32>,
    styles: Styles,
    /// The panes' side names.
    sides: SideNames,
    /// The colour depth and the syntax theme, for each file's highlighter (S039).
    depth: Depth,
    syntax_theme: String,
    /// The quit and keys hints of the status line (D050).
    quit_and_keys: String,
    /// The bindings of the active table, which the context hints are taken from (D050, D063);
    /// listed once, as the tables do not change while mend runs.
    hint_listing: Vec<ContextListing>,
    /// The key tables with the user's overrides, which the keys overlay lists (D050). A copy of
    /// purpose: the matcher and the editing state hold the tables only in the forms they match
    /// keys with, and the overlay is built from the tables each time it opens.
    tables: Keymap,
    /// The kitty keyboard protocol is active, so the overlay lists the bindings that need it
    /// (D055).
    kitty: bool,
    /// How keys are written on screen: the overlay and the hints (D070).
    notation: KeyNotation,
    /// The keys overlay, while it is open (D050).
    keys_overlay: Option<KeysOverlay>,
    gutter_width: GutterWidth,
    /// The `band_style` setting, with `--band-style` applied (D069).
    band_style: BandStyle,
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
    /// Each row's working-tree file as mend last read or wrote it, or why it could not be
    /// recorded (D018, D043).
    disks: HashMap<FileKey, Result<Disk, String>>,
    /// The prompts for files changed or deleted on disk (D017, D018, D055).
    disk_prompts: DiskPrompts,
    /// The recovery copies: this session's and those offered back (D044).
    recovery: Recovery,
    /// The clipboard both panes of every file share, once installed (D049).
    clipboard: Option<Clipboard>,
    /// Mouse events are handled; `false` with `mouse = false` (D037).
    mouse: bool,
    /// The first row of the sidebar's list since the wheel scrolled it, until the next keyboard
    /// move of the selection (D063).
    sidebar_scroll: Option<usize>,
    /// The press on a pane's text a drag selects from (D037).
    drag: Option<mouse::DragStart>,
    /// The paths of a `--no-index` review; `None` in a review of a repository (D048).
    no_index: Option<NoIndex>,
    /// History mode: the commits and the navigator; `None` in a review (D076).
    history: Option<History>,
    /// The `navigator_height` setting: the navigator's share of the rows, in percent (D076).
    navigator_height: u8,
    /// The view `toggle-history` switches to: not read yet, or left as it was (D076).
    other: Other,
}

impl App {
    /// The application at start: the first file opened with the right pane focused (D061).
    pub fn new(setup: Setup) -> App {
        App::start(setup, true, None)
    }

    /// The application at start over `setup`, with a sidebar when `sidebar` (D009, D048), and
    /// the paths of a `--no-index` review when `no_index` is given.
    fn start(setup: Setup, sidebar: bool, no_index: Option<NoIndex>) -> App {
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
        let hint_listing = hints::listing(&keymap, config.keymap);
        let keyboard = &look.keyboard;
        let notation = KeyNotation::resolve(
            config.key_symbols,
            keyboard.macos,
            keyboard.term_program.as_deref(),
            keyboard.lc_terminal.as_deref(),
        );
        let quit_and_keys = hints::quit_and_keys(&hint_listing, notation);
        let mut app = App {
            keymap: config.keymap,
            matcher: Matcher::new(&keymap),
            command_line: CommandLine::new(),
            model,
            loader,
            size,
            sidebar: SidebarState::new(size.0, sidebar),
            focus: Focus::RightPane,
            open: None,
            files: HashMap::new(),
            requested: HashSet::new(),
            rereads: Rereads::default(),
            placeholders: HashMap::new(),
            status: StatusState::new(),
            quit_prompt: false,
            go_to_line_prompt: None,
            find_bar: None,
            last_search: None,
            filter_input: false,
            exit_code: None,
            styles: look.styles,
            sides: look.sides,
            depth: look.depth,
            syntax_theme: look.syntax_theme,
            quit_and_keys,
            hint_listing,
            tables: keymap.clone(),
            kitty: false,
            notation,
            keys_overlay: None,
            gutter_width: config.gutter_width,
            band_style: config.band_style,
            tab_width: usize::from(config.tab_width),
            indent: indent_settings(&config),
            cursor: None,
            staged: false,
            clock: Box::new(SystemClock(Instant::now())),
            editing: Editing::new(&keymap),
            root: None,
            disks: HashMap::new(),
            disk_prompts: DiskPrompts::default(),
            recovery: Recovery::new(),
            clipboard: None,
            mouse: config.mouse,
            sidebar_scroll: None,
            drag: None,
            no_index,
            history: None,
            navigator_height: config.navigator_height,
            other: Other::None,
        };
        app.model.select_first();
        app.open_selected();
        app
    }

    /// Handles one terminal event: a key, a paste, a resize, a focus change or a mouse event.
    pub fn handle(&mut self, event: Event) {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => self.key(key),
            // mend inserts a terminal paste itself; edtui would also overwrite its clipboard
            // (D033, D049).
            Event::Paste(text) => self.terminal_paste(&text),
            Event::Mouse(mouse) => self.mouse(mouse),
            Event::Resize(width, height) => {
                self.size = (width, height);
                self.sidebar.resize(width);
                self.keep_focus_visible();
            }
            // In every mode, as the refresh command (D058, D063).
            Event::FocusGained => self.refresh(),
            _ => {}
        }
        self.publish_recovery();
    }

    /// Replaces the clock that times undo steps and the delayed re-diff of large buffers (S047).
    /// Only tests replace the real clock.
    #[cfg(test)]
    pub fn set_clock(&mut self, clock: Box<dyn Clock>) {
        self.clock = clock;
    }

    /// Installs `clipboard` as the one both panes of every file share, with `set_clipboard` of
    /// each editor (S054; D049).
    pub fn set_clipboard(&mut self, clipboard: Clipboard) {
        for view in self.files.values_mut() {
            view.share_clipboard(&clipboard);
        }
        self.clipboard = Some(clipboard);
    }

    /// Tells the application whether the kitty keyboard protocol is active, which decides whether
    /// `ctrl+i` is bound (S055; D055).
    pub fn set_kitty(&mut self, active: bool) {
        self.kitty = active;
        self.matcher.set_kitty(active);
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
        for loaded in self.loader.finished() {
            let key = FileKey::review(loaded.path.clone());
            if let Some(view) = self.files.get_mut(&key) {
                // A kept right buffer is never replaced (D017); the left side is, once it moved
                // (D047), unless it shows a version of an unmerged file, which no base changes.
                let sides = self.rereads.take(&loaded.path);
                let left = sides.left && view.conflict.is_none();
                // A right side the loader holds changed since it was read (S059 AC15).
                let right = sides.right;
                if right {
                    view.reload_right(
                        &loaded.right,
                        loaded.right_read_only,
                        self.clipboard.as_ref(),
                    );
                }
                if left {
                    view.reload_left(loaded.left, self.clipboard.as_ref());
                }
                if left || right {
                    self.buffers_replaced(&key);
                }
                continue;
            }
            self.insert_view(key, loaded);
        }
        for unshown in self.loader.unshown() {
            self.rereads.forget_left(&unshown.path);
            let key = FileKey::review(unshown.path);
            self.placeholders.insert(key, unshown.placeholder);
        }
        self.rediff_due();
        self.publish_recovery();
        self.recovery_timer();
        self.poll_history();
    }

    /// Keeps the buffers of the row `key`, whose content `loaded` has arrived, recorded as the
    /// file is on disk.
    fn insert_view(&mut self, key: FileKey, mut loaded: Loaded) {
        self.record_on_disk(&key, &mut loaded);
        // The left pane of an unmerged file shows one of its versions, ours first (D042).
        let conflict = if key.recovered {
            None
        } else {
            self.loader
                .conflict_versions(&key.path)
                .map(ConflictView::new)
        };
        if let Some(conflict) = &conflict {
            loaded.left = conflict.left_text();
        }
        // A version git failed to read is reported as it comes on screen (D063).
        let read_error = conflict
            .as_ref()
            .and_then(ConflictView::read_error)
            .filter(|_| self.open.as_ref() == Some(&key));
        if let Some(message) = read_error {
            self.status.show(message);
        }
        let markers = conflict.is_some() || self.is_unmerged(&key.path);
        let highlighter = self.highlighter(&loaded);
        let modeless = self.keymap == KeymapName::Meld;
        let mut view = FileView::new(loaded, highlighter, modeless, &self.indent);
        view.conflict = conflict;
        if markers {
            view.recognise_markers();
        }
        if let Some(clipboard) = &self.clipboard {
            view.share_clipboard(clipboard);
        }
        if self.open.as_ref() == Some(&key) {
            view.place_at_start(self.text_rows());
        }
        self.files.insert(key, view);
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
        self.mark_matches();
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
        if self.pane_focused() && self.vim_mode() == Some(VimMode::Insert) {
            CursorShape::Bar
        } else {
            CursorShape::User
        }
    }

    /// The exit code once the run has ended, `None` while it goes on.
    pub fn exit_code(&self) -> Option<i32> {
        self.exit_code
    }

    /// The row selected in the sidebar.
    fn selected_key(&self) -> Option<FileKey> {
        self.model.selected().map(FileKey::of)
    }

    /// The index of the row `key` among the rows shown.
    fn row_index(&self, key: &FileKey) -> Option<usize> {
        self.model
            .rows()
            .into_iter()
            .position(|entry| FileKey::of(entry) == *key)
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
        ScreenLayout::compute(
            area,
            self.sidebar.placement(),
            self.gutter_width,
            self.navigator_rows(),
        )
    }

    /// The rows of text a pane shows: the pane's area inside its border.
    fn text_rows(&self) -> usize {
        usize::from(Block::bordered().inner(self.layout().right).height)
    }

    /// The rows whose buffers have unsaved edits, by path.
    fn unsaved_keys(&self) -> Vec<FileKey> {
        let mut keys: Vec<FileKey> = self
            .files
            .iter()
            .filter(|(_, view)| view.unsaved)
            .map(|(key, _)| key.clone())
            .collect();
        keys.sort();
        keys
    }

    /// How many files have unsaved edits, in both views (D017, D076).
    fn unsaved_count(&self) -> usize {
        self.unsaved_keys().len() + self.parked_unsaved()
    }

    /// The paths of the files with unsaved edits.
    fn unsaved_paths(&self) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = self.unsaved_keys().into_iter().map(|k| k.path).collect();
        paths.dedup();
        paths
    }

    /// One key press: the keys overlay takes it first while open, then the open prompt or
    /// command line, then mend's bindings.
    fn key(&mut self, key: CtKeyEvent) {
        let Some(event) = key_event(key) else {
            return;
        };
        // While the keys overlay is open it takes every key, and none reaches the panes (D063)
        // nor the message: the esc that closes the overlay leaves an error in place (D050).
        if self.keys_overlay.is_some() && is_too_small(self.size.0, self.size.1) {
            self.small_overlay_key(event);
            return;
        }
        if let Some(overlay) = self.keys_overlay.as_mut() {
            let screen = Rect::new(0, 0, self.size.0, self.size.1);
            if overlay.key(key, screen) == Outcome::Closed {
                self.keys_overlay = None;
            }
            return;
        }
        // An information message lasts until the next key press (D050).
        self.status.key_pressed(key);
        self.editing.begin_key();
        let selected = self.selected_key();
        self.key_event(event);
        // A keyboard move of the selection brings it back into view (D063).
        if self.selected_key() != selected {
            self.sidebar_scroll = None;
        }
        self.note_edits();
    }

    /// A key press while the keys overlay is open on a too-small screen: the too-small rule wins,
    /// so only quitting works and the overlay stays open until the window grows. The quit key
    /// quits; in the vim keymap `:` opens the command line unseen and it takes `q`, `!`, `a`,
    /// `enter` and `esc`. The quit prompt answers as usual; every other key is ignored (D050,
    /// D063; Q243, Q244).
    fn small_overlay_key(&mut self, event: KeyEvent) {
        if self.quit_prompt {
            self.quit_prompt_key(event);
            return;
        }
        let plain = event.modifiers == Modifiers::default();
        if self.command_line.is_open() {
            let takes = match event.code {
                KeyCode::Char(c) => plain && matches!(c, 'q' | '!' | 'a'),
                KeyCode::Enter | KeyCode::Esc => plain,
                _ => false,
            };
            if takes {
                self.command_line_key(event);
            }
            return;
        }
        if self.keymap == KeymapName::Vim {
            if event == KeyEvent::new(KeyCode::Char(':'), Modifiers::default()) {
                self.command_line.open();
            }
            return;
        }
        let quit = hints::listing(&self.tables, self.keymap)
            .iter()
            .filter(|l| l.context == Context::Comparison)
            .flat_map(|l| &l.bindings)
            .any(|b| b.action == Some(Action::Quit) && b.keys.events() == [event]);
        if quit {
            self.run(Action::Quit);
        }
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
        if self.find_bar.is_some() {
            self.find_bar_key(event);
            return;
        }
        if self.commit_filter_open() {
            self.commit_filter_key(event);
            return;
        }
        if self.filter_input {
            self.filter_key(event);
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
            && (!self.pane_focused() || situation.mode == VimMode::Normal)
            && self.matcher.state() == Default::default()
    }

    /// The answers of the quit prompt: `s` saves all and quits, `d` discards and quits, `c` or
    /// `esc` cancels; `enter` and every other key do nothing (D017, D055).
    fn quit_prompt_key(&mut self, event: KeyEvent) {
        let plain = event.modifiers == Modifiers::default();
        match event.code {
            KeyCode::Char('s') if plain => {
                self.quit_prompt = false;
                self.show_unsaved_view();
                self.save_all_and_quit();
            }
            KeyCode::Char('d') if plain => self.quit(),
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
            Focus::RightPane | Focus::Sidebar | Focus::CommitList | Focus::MessagePanel => {
                view.map(|view| &view.right)
            }
        };
        Some(match state.map(|state| state.mode) {
            Some(EditorMode::Insert) => VimMode::Insert,
            Some(EditorMode::Visual) => VimMode::Visual,
            _ => VimMode::Normal,
        })
    }

    /// Whether a pane has the focus, rather than the sidebar or a panel of the navigator.
    fn pane_focused(&self) -> bool {
        matches!(self.focus, Focus::LeftPane | Focus::RightPane)
    }

    /// Runs one of mend's actions; those of later stories do nothing yet.
    fn run(&mut self, action: Action) {
        if self.run_history(action) {
            return;
        }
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
            Action::ToggleHistory => self.toggle_history(),
            Action::Quit => {
                if self.unsaved_count() == 0 {
                    self.quit();
                } else {
                    self.quit_prompt = true;
                }
            }
            Action::QuitDiscard => self.quit(),
            Action::GoToLine => self.go_to_line_prompt = Some(String::new()),
            Action::Find => self.open_find(),
            Action::FindNext => self.find_step(true),
            Action::FindPrevious => self.find_step(false),
            Action::FilterFiles => self.filter_input = true,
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
            Action::NextConflict => self.step_conflict(true),
            Action::PreviousConflict => self.step_conflict(false),
            Action::TakeBoth => self.take_both(),
            Action::CycleConflictSide => self.cycle_conflict_side(),
            Action::DiscardRecovery => self.discard_recovery(),
            Action::Refresh => self.refresh(),
            Action::RestoreFile => self.restore_file(),
            Action::ShowKeys => {
                self.keys_overlay = Some(KeysOverlay::new(
                    &self.tables,
                    self.keymap,
                    self.kitty,
                    self.notation,
                ));
            }
            _ => {}
        }
    }

    /// The regions in screen order, the sidebar only while it is shown and the navigator's panels
    /// only in history mode while it is shown (D046, D076).
    fn regions(&self) -> Vec<Focus> {
        let mut regions = Vec::with_capacity(5);
        if self.sidebar.placement() != Placement::Hidden {
            regions.push(Focus::Sidebar);
        }
        if self.navigator_rows() > 0 {
            regions.extend([Focus::CommitList, Focus::MessagePanel]);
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
        // Showing the sidebar again opens it with the selection in view (D063).
        self.sidebar_scroll = None;
        self.keep_focus_visible();
    }

    /// A hidden sidebar or navigator cannot keep the focus: it goes to the right pane (D063,
    /// D076).
    fn keep_focus_visible(&mut self) {
        let sidebar_hidden =
            self.focus == Focus::Sidebar && self.sidebar.placement() == Placement::Hidden;
        if sidebar_hidden || self.focus_in_hidden_navigator() {
            self.set_focus(Focus::RightPane);
        }
    }

    /// `next-file` (`delta` 1) and `previous-file` (-1): the file beside the open one, opened in
    /// the start-up state; at the ends the file stays and the status line says so (D046, D063).
    fn next_file(&mut self, delta: isize) {
        if let Some(index) = self.open.as_ref().and_then(|open| self.row_index(open)) {
            self.model.select_row(index);
        }
        let before = self.selected_key();
        if delta > 0 {
            self.model.next_file();
        } else {
            self.model.previous_file();
        }
        if self.selected_key() == before {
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
        let Some(key) = self.selected_key() else {
            return;
        };
        // The find bar searched the file shown until now (D055).
        self.close_find();
        // A drag selects from a press on the text shown until now (D037).
        self.drag = None;
        self.matcher.interrupt(Interrupt::FileSwitch);
        self.set_focus(Focus::RightPane);
        let text_rows = self.text_rows();
        // A file reloaded when shown keeps its cursor and scroll lines (D058, D063).
        let reloaded = self.files.contains_key(&key) && self.check_shown(&key);
        if let Some(view) = self.files.get_mut(&key) {
            if !reloaded {
                view.place_at_start(text_rows);
            }
            // A kept file whose left side moved is read again for it (D047).
            self.request(&key);
            self.open = Some(key);
        } else if key.recovered {
            self.open = Some(key.clone());
            self.open_recovered(key);
        } else {
            self.request(&key);
            self.open = Some(key);
        }
    }

    /// Starts reading the row `key` unless its reading has been started already, so each file is
    /// read once (D034); a recovery row is never read by the loader.
    fn request(&mut self, key: &FileKey) {
        if !key.recovered && self.requested.insert(key.path.clone()) {
            self.loader.start(&key.path);
        }
    }

    /// Whether a prompt, the command line, the find bar, a filter input or the keys overlay is
    /// open: it takes every key, and neither a click nor a paste changes anything behind it.
    fn input_open(&self) -> bool {
        self.keys_overlay.is_some()
            || self.quit_prompt
            || self.disk_prompt_open()
            || self.command_line.is_open()
            || self.go_to_line_prompt.is_some()
            || self.find_bar.is_some()
            || self.filter_input
            || self.commit_filter_open()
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
        self.open.as_ref().map(|open| open.path.clone())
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
