//! The status line, the find bar, the vim command line and the prompts (S041; D014, D017, D018,
//! D050, D055, D059, D061, D063).

use std::borrow::Cow;

use crossterm::event::{KeyCode, KeyEvent};
use mend_core::config::KeymapName;
use mend_core::keymap::VimMode;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

use super::text::{ELLIPSIS, tail_within, text_width as width};

/// The gap after the vim mode, as in the design's figure.
const GAP: &str = "  ";

/// The space between the parts of the status line.
const SPACE: &str = " ";

/// The text that says a search wrapped (D059).
const SEARCH_WRAPPED: &str = "search wrapped";

/// What the position counts after the file number (D061).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counted {
    /// `change j/m`.
    Changes,
    /// `conflict j/k`, for an unmerged file.
    Conflicts,
}

/// Where the selected commit is in history mode's walk: `commit i/n`, with `+` after `n` while
/// more commits remain to load, or `!` once a page has failed (D076, S091).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitCount {
    /// The number of the selected commit among the commits the list shows, from 1; 0 when a
    /// filter hides it (S088).
    pub current: usize,
    /// The number of commits the list shows: every one loaded, or those a filter matches among
    /// them (S088).
    pub loaded: usize,
    /// More commits remain to load.
    pub more: bool,
    /// A page of the walk failed: `!` follows `n` instead of `+` (S091; D076).
    pub cut: bool,
}

/// The position in the review: `file i/n · change j/m` (D014, D061), after `commit i/n` in
/// history mode (D076).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// The selected commit in history mode; `None` in a review.
    pub commit: Option<CommitCount>,
    /// The number of the current file, from 1.
    pub file: usize,
    /// The number of files in the review.
    pub files: usize,
    /// What the second counter counts.
    pub counted: Counted,
    /// The number of the current change or conflict from 1; `None` before the first (`–`).
    pub current: Option<usize>,
    /// The number of changes or conflicts in the file.
    pub total: usize,
}

/// A message of the status line (D050).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Removed by the next key press.
    Info(String),
    /// Stays until the Esc key.
    Error(String),
}

/// What takes the whole status line while it is open (D055, D061, D063). `cursor` is the index in
/// characters of the cursor in `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bar {
    /// The find bar: `/` in the vim keymap, `find: ` in the meld keymap.
    Find {
        keymap: KeymapName,
        text: String,
        cursor: usize,
    },
    /// The vim command line, after `:`.
    Command { text: String, cursor: usize },
    /// The meld go-to-line prompt, after `line: `; shows the digits typed.
    GoToLine { digits: String },
    /// The quit prompt with `unsaved` unsaved files.
    QuitPrompt { unsaved: usize },
    /// The prompt for a file that changed on disk.
    DiskChanged { path: String },
    /// The prompt for a file that was deleted on disk.
    DiskDeleted { path: String },
}

/// The lifetime of the status line's message (D050).
#[derive(Debug, Default)]
pub struct StatusState {
    message: Option<Message>,
}

impl StatusState {
    /// A state without a message.
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows `message`, replacing the one shown.
    pub fn show(&mut self, message: Message) {
        self.message = Some(message);
    }

    /// Shows `search wrapped` after a search wrapped (D059).
    pub fn search_wrapped(&mut self) {
        self.show(Message::Info(SEARCH_WRAPPED.to_string()));
    }

    /// The message shown, if any.
    pub fn message(&self) -> Option<&Message> {
        self.message.as_ref()
    }

    /// Takes a key press: removes an information message, and an error on Esc (D050).
    pub fn key_pressed(&mut self, key: KeyEvent) {
        let remove = match self.message {
            Some(Message::Info(_)) => true,
            Some(Message::Error(_)) => key.code == KeyCode::Esc,
            None => false,
        };
        if remove {
            self.message = None;
        }
    }
}

/// The status line: one row, drawn into the first row of the area it renders in.
pub struct StatusLine<'a> {
    /// The vim mode; `None` in the meld keymap.
    pub mode: Option<VimMode>,
    /// The position in the review.
    pub position: Position,
    /// The message, which replaces the context hints.
    pub message: Option<&'a Message>,
    /// The hints of the current context, such as `r restore`; empty for none. They are drawn as
    /// given, followed by one space and the quit and keys hints, so a caller that wants a
    /// separator between the two ends this text with it.
    pub context_hints: &'a str,
    /// How to quit and list the keys, from the active keymap, such as `:q quit · ? keys`.
    pub quit_and_keys: &'a str,
    /// The find bar, command line or prompt, when one is open; it takes the whole line.
    pub bar: Option<&'a Bar>,
}

/// The word shown for a vim mode (D014).
fn mode_word(mode: VimMode) -> &'static str {
    match mode {
        VimMode::Normal => "NORMAL",
        VimMode::Insert => "INSERT",
        VimMode::Visual => "VISUAL",
    }
}

impl Position {
    /// `file i/n · change j/m`, or `conflict j/k`, with `–` before the first (D061); in history
    /// mode after `commit i/n`, `+` following `n` while more commits remain to load and `!` once a
    /// page has failed (D076, S091).
    fn text(&self) -> String {
        let counted = match self.counted {
            Counted::Changes => "change",
            Counted::Conflicts => "conflict",
        };
        let current = self
            .current
            .map_or_else(|| "\u{2013}".to_string(), |n| n.to_string());
        let commit = self.commit.map_or_else(String::new, |commit| {
            let more = if commit.cut {
                "!"
            } else if commit.more {
                "+"
            } else {
                ""
            };
            format!("commit {}/{}{more} \u{b7} ", commit.current, commit.loaded)
        });
        format!(
            "{commit}file {}/{} \u{b7} {counted} {current}/{}",
            self.file, self.files, self.total
        )
    }
}

impl Message {
    /// The text of the message, whatever its kind.
    fn text(&self) -> &str {
        match self {
            Message::Info(text) | Message::Error(text) => text,
        }
    }
}

/// The answers of the disk prompts (D018, D063).
const DISK_CHOICES: &str = "o overwrite \u{b7} r reload \u{b7} c cancel";

impl Bar {
    /// The prefix and the text drawn after it, and the cursor's index in characters in the text
    /// when the bar takes typing (D055, D063).
    fn content(&self) -> (&'static str, Cow<'_, str>, Option<usize>) {
        match self {
            Bar::Find {
                keymap,
                text,
                cursor,
            } => {
                let prefix = match keymap {
                    KeymapName::Vim => "/",
                    KeymapName::Meld => "find: ",
                };
                (prefix, Cow::Borrowed(text), Some(*cursor))
            }
            Bar::Command { text, cursor } => (":", Cow::Borrowed(text), Some(*cursor)),
            Bar::GoToLine { digits } => (
                "line: ",
                Cow::Borrowed(digits),
                Some(digits.chars().count()),
            ),
            Bar::QuitPrompt { unsaved } => {
                let files = if *unsaved == 1 { "file" } else { "files" };
                let text = format!(
                    "{unsaved} unsaved {files}: s save all \u{b7} d discard \u{b7} c cancel"
                );
                ("", Cow::Owned(text), None)
            }
            Bar::DiskChanged { path } => (
                "",
                Cow::Owned(format!("{path} changed on disk: {DISK_CHOICES}")),
                None,
            ),
            Bar::DiskDeleted { path } => (
                "",
                Cow::Owned(format!("{path} was deleted on disk: {DISK_CHOICES}")),
                None,
            ),
        }
    }
}

/// `text` without control characters, which the buffer does not draw: measuring them would
/// shift the layout.
fn printable(text: &str) -> Cow<'_, str> {
    if text.contains(char::is_control) {
        Cow::Owned(text.chars().filter(|c| !c.is_control()).collect())
    } else {
        Cow::Borrowed(text)
    }
}

/// `text` fitted into `room` columns: unchanged when it fits, otherwise cut (D063).
fn cut_start(text: &str, room: usize) -> Cow<'_, str> {
    if width(text) <= room {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(cut(text, room))
    }
}

/// `text` cut at the start into `room` columns, begun with `…` and keeping its end (D063).
fn cut(text: &str, room: usize) -> String {
    let tail = tail_within(text, room.saturating_sub(width(ELLIPSIS)));
    format!("{ELLIPSIS}{tail}")
}

/// Blanks the first row of `area`, so nothing drawn before shows through.
fn clear_row(area: Rect, buf: &mut Buffer) {
    for x in area.left()..area.right() {
        buf[(x, area.y)].reset();
    }
}

impl Widget for StatusLine<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        clear_row(area, buf);
        match self.bar {
            Some(bar) => render_bar(bar, area, buf),
            None => self.render_normal(area, buf),
        }
    }
}

impl StatusLine<'_> {
    /// The normal layout (D014, D050, D061): mode and position on the left; on the right the
    /// message or the context hints, then the quit and keys hints. When space runs short the
    /// context hints go first, then the message is cut from the left, then the quit and keys
    /// hints go.
    fn render_normal(&self, area: Rect, buf: &mut Buffer) {
        let total = usize::from(area.width);
        let mode = self
            .mode
            .map(|mode| format!("{}{GAP}", mode_word(mode)))
            .unwrap_or_default();
        let left = format!("{SPACE}{mode}{}", self.position.text());
        buf.set_stringn(area.x, area.y, &left, total, Style::new());

        let mut free = total.saturating_sub(width(&left));
        let hints =
            (width(SPACE) + width(self.quit_and_keys) <= free).then_some(self.quit_and_keys);
        if let Some(hints) = hints {
            free -= width(hints);
        }
        // A space parts the middle from the position and, when they are drawn, from the hints.
        let after = if hints.is_some() { width(SPACE) } else { 0 };
        let fits = |text: &str| width(SPACE) + width(text) + after <= free;
        let middle = match self.message.map(|message| printable(message.text())) {
            Some(text) if fits(&text) => Some(text.into_owned()),
            // A cut message's `…` takes the place of the space after the position.
            Some(text) => {
                let room = free.saturating_sub(after);
                (room > width(ELLIPSIS)).then(|| cut(&text, room))
            }
            None => (!self.context_hints.is_empty() && fits(self.context_hints))
                .then(|| self.context_hints.to_string()),
        };
        let right = match (middle, hints) {
            (Some(middle), Some(hints)) => format!("{middle}{SPACE}{hints}"),
            (Some(middle), None) => middle,
            (None, Some(hints)) => hints.to_string(),
            (None, None) => String::new(),
        };
        let right_width = width(&right);
        if right_width > 0 {
            let x = area.x + u16::try_from(total.saturating_sub(right_width)).unwrap_or(0);
            buf.set_stringn(x, area.y, &right, right_width, Style::new());
        }
    }
}

/// A find bar, command line or prompt over the whole line (D055, D061). A prompt too long for
/// the line is cut at the start, keeping its answers (D063). A bar that takes typing shows a
/// reversed cell at the cursor and, when the text is longer than the line, the part of the text
/// that ends at the cursor.
fn render_bar(bar: &Bar, area: Rect, buf: &mut Buffer) {
    let total = usize::from(area.width);
    let (prefix, text, cursor) = bar.content();
    let head = format!("{SPACE}{prefix}");
    let room = total.saturating_sub(width(&head));
    let Some(cursor) = cursor else {
        let text = printable(&text);
        let line = format!("{SPACE}{}", cut_start(&text, room));
        buf.set_stringn(area.x, area.y, &line, total, Style::new());
        return;
    };
    let before: String = text.chars().take(cursor).collect();
    let before = printable(&before);
    let after: String = text.chars().skip(cursor).collect();
    let after = printable(&after);
    // The cursor takes one column after the text before it.
    let shown = tail_within(&before, room.saturating_sub(1));
    let line = format!("{head}{shown}{after}");
    buf.set_stringn(area.x, area.y, &line, total, Style::new());
    let column = width(&head) + width(shown);
    if let Ok(column) = u16::try_from(column)
        && column < area.width
    {
        buf[(area.x + column, area.y)]
            .modifier
            .insert(Modifier::REVERSED);
    }
}

#[cfg(test)]
mod tests;
