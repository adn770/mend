//! The vim `:` command line as a pure state machine (S035, D017, D055, D063).

use std::fmt;

use super::{Action, KeyCode, KeyEvent};

/// One step of a parsed command line command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandStep {
    /// Run a mend action.
    Action(Action),
    /// Go to this line, 1-based; the viewer clamps it to the last line.
    GoToLine(usize),
    /// `:x`: save the current file only if it has unsaved edits; a buffer that cannot be edited
    /// has none, so it is passed over without a word (D063).
    SaveIfEdited,
    /// `:xa`: save every file that has unsaved edits (D063).
    SaveAllIfEdited,
}

/// Why a command line could not be parsed; its text is the message for the status line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandLineError(String);

impl fmt::Display for CommandLineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CommandLineError {}

/// The most commands the history keeps per session (D063).
const HISTORY_LIMIT: usize = 100;

/// Parses the text typed after `:` into the steps it runs, in order.
///
/// On success the steps are never empty: one, or two for the commands that save and quit.
/// Surrounding spaces are ignored and commands are case-sensitive; an empty or blank line is
/// not a command and reports `not a mend command: ` with nothing after it. A line number is passed on
/// as typed, 0 meaning line 1, saturating when it does not fit; clamping it to the last line is
/// the viewer's task, since the line count is not known here (D063).
pub fn parse_command(text: &str) -> Result<Vec<CommandStep>, CommandLineError> {
    use Action::{Quit, QuitDiscard, Refresh, Save, SaveAll, ShowKeys};
    let command = text.trim();
    if command.split_whitespace().nth(1).is_some() {
        return Err(CommandLineError(format!(
            "arguments not supported: {command}"
        )));
    }
    let quit = CommandStep::Action(Quit);
    let steps = match command {
        "w" => vec![CommandStep::Action(Save)],
        "wa" => vec![CommandStep::Action(SaveAll)],
        "e" => vec![CommandStep::Action(Refresh)],
        "help" => vec![CommandStep::Action(ShowKeys)],
        "q" | "qa" => vec![quit],
        "q!" | "qa!" => vec![CommandStep::Action(QuitDiscard)],
        "wq" => vec![CommandStep::Action(Save), quit],
        "wqa" => vec![CommandStep::Action(SaveAll), quit],
        "x" => vec![CommandStep::SaveIfEdited, quit],
        "xa" => vec![CommandStep::SaveAllIfEdited, quit],
        _ => {
            return parse_line_number(command)
                .map(|line| vec![CommandStep::GoToLine(line)])
                .ok_or_else(|| CommandLineError(format!("not a mend command: {command}")));
        }
    };
    Ok(steps)
}

/// A command made only of ASCII digits, as a 1-based line number.
fn parse_line_number(command: &str) -> Option<usize> {
    if command.is_empty() || !command.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let line = command.parse::<usize>().unwrap_or(usize::MAX);
    Some(line.max(1))
}

/// What the command line reports for one key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandLineOutput {
    /// The line is still open.
    Editing,
    /// The line was cancelled and is closed. A key fed to a line that is already closed also
    /// reports this, since it has nothing to run.
    Cancelled,
    /// The line was run and is closed: the parsed command or the error to show.
    Run(Result<Vec<CommandStep>, CommandLineError>),
}

/// The command line and the history of the session.
#[derive(Clone, Debug, Default)]
pub struct CommandLine {
    open: bool,
    text: String,
    /// The cursor, in characters.
    cursor: usize,
    /// Commands run in this session, oldest first, at most [`HISTORY_LIMIT`].
    history: Vec<String>,
    /// The history entry shown while browsing with `up` and `down`.
    browsing: Option<usize>,
    /// The text being typed before browsing started, restored by `down` past the newest.
    typed: String,
}

impl CommandLine {
    /// A command line with no history, closed.
    pub fn new() -> CommandLine {
        CommandLine::default()
    }

    /// Opens the line, empty; the history stays.
    pub fn open(&mut self) {
        self.open = true;
        self.set_text(String::new());
        self.browsing = None;
        self.typed.clear();
    }

    /// Whether the line is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The text of the line, without the colon.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The cursor, in characters from the start of the text.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Feeds one key to the open line. A closed line ignores keys and reports
    /// [`CommandLineOutput::Cancelled`], since it has no command to run.
    pub fn key(&mut self, event: KeyEvent) -> CommandLineOutput {
        if !self.open {
            return CommandLineOutput::Cancelled;
        }
        let m = event.modifiers;
        match event.code {
            KeyCode::Esc => return self.close(),
            KeyCode::Enter => return self.run(),
            KeyCode::Backspace if self.text.is_empty() => return self.close(),
            KeyCode::Backspace => self.delete_before_cursor(),
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.char_count()),
            KeyCode::Up => self.recall_older(),
            KeyCode::Down => self.recall_newer(),
            KeyCode::Char(c) if !m.ctrl && !m.alt && !c.is_control() => {
                self.insert(typed_char(c, m.shift))
            }
            _ => {}
        }
        CommandLineOutput::Editing
    }

    fn close(&mut self) -> CommandLineOutput {
        self.open = false;
        CommandLineOutput::Cancelled
    }

    fn run(&mut self) -> CommandLineOutput {
        self.open = false;
        let text = std::mem::take(&mut self.text);
        self.cursor = 0;
        let result = parse_command(&text);
        self.remember(text.trim());
        CommandLineOutput::Run(result)
    }

    /// Adds a run command, without its surrounding spaces, to the history: once if it repeats
    /// the newest, dropping the oldest past the limit. Failed commands are kept too, so a typo
    /// can be recalled and corrected.
    fn remember(&mut self, command: &str) {
        if command.is_empty() || self.history.last().map(String::as_str) == Some(command) {
            return;
        }
        self.history.push(command.to_string());
        if self.history.len() > HISTORY_LIMIT {
            self.history.remove(0);
        }
    }

    fn char_count(&self) -> usize {
        self.text.chars().count()
    }

    /// The byte offset of character `index` of the text.
    fn byte_offset(&self, index: usize) -> usize {
        self.text
            .char_indices()
            .nth(index)
            .map_or(self.text.len(), |(offset, _)| offset)
    }

    fn insert(&mut self, c: char) {
        let at = self.byte_offset(self.cursor);
        self.text.insert(at, c);
        self.cursor += 1;
        self.browsing = None;
    }

    fn delete_before_cursor(&mut self) {
        if self.cursor == 0 {
            return;
        }
        self.cursor -= 1;
        let at = self.byte_offset(self.cursor);
        self.text.remove(at);
        self.browsing = None;
    }

    /// Replaces the text and puts the cursor at its end.
    fn set_text(&mut self, text: String) {
        self.text = text;
        self.cursor = self.char_count();
    }

    fn recall_older(&mut self) {
        let index = match self.browsing {
            _ if self.history.is_empty() => return,
            None => {
                self.typed = self.text.clone();
                self.history.len() - 1
            }
            Some(index) => index.saturating_sub(1),
        };
        self.show_entry(index);
    }

    fn recall_newer(&mut self) {
        let Some(index) = self.browsing else {
            return;
        };
        if index + 1 < self.history.len() {
            self.show_entry(index + 1);
        } else {
            self.browsing = None;
            let typed = std::mem::take(&mut self.typed);
            self.set_text(typed);
        }
    }

    fn show_entry(&mut self, index: usize) {
        if let Some(entry) = self.history.get(index) {
            self.browsing = Some(index);
            self.set_text(entry.clone());
        }
    }
}

/// The character a key types: a letter arrives normalized as lower case with shift (D063).
fn typed_char(c: char, shift: bool) -> char {
    if !shift {
        return c;
    }
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}
