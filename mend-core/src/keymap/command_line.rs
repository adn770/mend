//! The vim `:` command line as a pure state machine (S035, D017, D055, D063).

use std::fmt;

use super::{Action, KeyEvent};

/// One step of a parsed command line command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandStep {
    /// Run a mend action.
    Action(Action),
    /// Go to this line, 1-based; the viewer clamps it to the last line.
    GoToLine(usize),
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

/// Parses the text typed after `:` into the steps it runs, in order.
pub fn parse_command(_text: &str) -> Result<Vec<CommandStep>, CommandLineError> {
    todo!("S035")
}

/// What the command line reports for one key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandLineOutput {
    /// The line is still open.
    Editing,
    /// The line was cancelled and is closed.
    Cancelled,
    /// The line was run and is closed: the parsed command or the error to show.
    Run(Result<Vec<CommandStep>, CommandLineError>),
}

/// The command line and the history of the session.
#[derive(Clone, Debug, Default)]
pub struct CommandLine {}

impl CommandLine {
    /// A command line with no history, closed.
    pub fn new() -> CommandLine {
        todo!("S035")
    }

    /// Opens the line, empty; the history stays.
    pub fn open(&mut self) {
        todo!("S035")
    }

    /// Whether the line is open.
    pub fn is_open(&self) -> bool {
        todo!("S035")
    }

    /// The text of the line, without the colon.
    pub fn text(&self) -> &str {
        todo!("S035")
    }

    /// The cursor, in characters from the start of the text.
    pub fn cursor(&self) -> usize {
        todo!("S035")
    }

    /// Feeds one key to the open line.
    pub fn key(&mut self, _event: KeyEvent) -> CommandLineOutput {
        todo!("S035")
    }
}
