"""A small project with several kinds of change, filmed by the demo scenes (S096, S097, D078)."""

from __future__ import annotations

from lib import FIRST_DATE, Fixture

DESCRIPTION = "a small Python, JavaScript and Rust project: modified, added and deleted files"

APP = b'''"""A tiny greeter."""


def greet(name):
    # say hi
    return "hi, " + name


print(greet("world"))
'''

APP_CHANGED = b'''"""A tiny greeter."""


def greet(name):
    # say hello
    return "hello, " + name + "!"


print(greet("everyone"))
'''

LEGACY = b'''"""Kept for old callers."""


def old():
    return 1
'''

SITE = b"""const title = "Welcome";

function show(name) {
  return title + ", " + name;
}
"""

SITE_CHANGED = b"""const title = "Welcome back";

function show(name) {
  return title + ", " + name + "!";
}
"""

EXTRA = b'''"""Added, not committed yet."""


def extra():
    return 2
'''

# The Rust file the bands scene scrolls (S097 AC1): about 150 lines with six to eight changes
# spread through it, the first within its first 19 lines so that the pane opens at the top.
CONFIG = b'''//! A small parser for `key = value` configuration files.

use std::collections::BTreeMap;
use std::fmt;

/// A value in a configuration file.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Number(i64),
    Text(String),
}

/// What can go wrong while reading a configuration.
#[derive(Debug, PartialEq)]
pub enum ParseError {
    MissingEquals(usize),
    EmptyKey(usize),
    BadNumber(usize),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ParseError::MissingEquals(n) => write!(f, "line {n}: no equals sign"),
            ParseError::EmptyKey(n) => write!(f, "line {n}: empty key"),
            ParseError::BadNumber(n) => write!(f, "line {n}: bad number"),
        }
    }
}

/// The parsed settings, kept in key order.
#[derive(Debug, Default)]
pub struct Config {
    values: BTreeMap<String, Value>,
}

impl Config {
    /// An empty configuration.
    pub fn new() -> Config {
        Config::default()
    }

    /// Reads a whole file's text.
    pub fn parse(text: &str) -> Result<Config, ParseError> {
        let mut config = Config::new();
        for (index, raw) in text.lines().enumerate() {
            let number = index + 1;
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = split(line, number)?;
            config.values.insert(key, parse_value(value, number)?);
        }
        Ok(config)
    }

    /// The value of `key`, if it is set.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    /// The text of `key`, if it is set to text.
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// The number of `key`, if it is set to a number.
    pub fn number(&self, key: &str) -> Option<i64> {
        match self.get(key) {
            Some(Value::Number(n)) => Some(*n),
            _ => None,
        }
    }

    /// The flag `key`, or `default` when it is missing.
    pub fn flag(&self, key: &str, default: bool) -> bool {
        match self.get(key) {
            Some(Value::Bool(b)) => *b,
            _ => default,
        }
    }

    /// Whether there are no settings.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

fn split(line: &str, number: usize) -> Result<(String, &str), ParseError> {
    let (key, value) = line
        .split_once('=')
        .ok_or(ParseError::MissingEquals(number))?;
    let key = key.trim();
    if key.is_empty() {
        return Err(ParseError::EmptyKey(number));
    }
    Ok((key.to_string(), value.trim()))
}

fn parse_value(value: &str, number: usize) -> Result<Value, ParseError> {
    if value == "true" {
        return Ok(Value::Bool(true));
    }
    if value == "false" {
        return Ok(Value::Bool(false));
    }
    if value.starts_with('"') {
        return Ok(Value::Text(value.trim_matches('"').to_string()));
    }
    value
        .parse::<i64>()
        .map(Value::Number)
        .map_err(|_| ParseError::BadNumber(number))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_text() {
        let config = Config::parse("name = \\"mend\\"").unwrap();
        assert_eq!(config.text("name"), Some("mend"));
    }

    #[test]
    fn reads_numbers() {
        let config = Config::parse("width = 80").unwrap();
        assert_eq!(config.number("width"), Some(80));
    }

    #[test]
    fn reports_a_missing_equals() {
        assert_eq!(Config::parse("oops").unwrap_err(), ParseError::MissingEquals(1));
    }
}
'''

# The working-tree changes to CONFIG, each replacing text found exactly once.
CONFIG_EDITS = (
    # Reworded lines.
    (b"/// A value in a configuration file.", b"/// A value in a settings file."),
    (b"/// An empty configuration.", b"/// A new, empty configuration."),
    # An added block.
    (
        b"    /// The value of `key`, if it is set.\n",
        b"    /// Reads a whole file, or the default when it cannot be read.\n"
        b"    pub fn load(path: &str) -> Config {\n"
        b"        std::fs::read_to_string(path)\n"
        b"            .ok()\n"
        b"            .and_then(|text| Config::parse(&text).ok())\n"
        b"            .unwrap_or_default()\n"
        b"    }\n"
        b"\n"
        b"    /// The value of `key`, if it is set.\n",
    ),
    # Three lines become seven.
    (
        b"        match self.get(key) {\n"
        b"            Some(Value::Bool(b)) => *b,\n"
        b"            _ => default,\n",
        b"        let Some(value) = self.get(key) else {\n"
        b"            return default;\n"
        b"        };\n"
        b"        match value {\n"
        b"            Value::Bool(b) => *b,\n"
        b"            Value::Text(text) => matches!(text.as_str(), \"yes\" | \"on\"),\n"
        b"            Value::Number(n) => *n != 0,\n",
    ),
    # A deleted block.
    (
        b"\n"
        b"    /// Whether there are no settings.\n"
        b"    pub fn is_empty(&self) -> bool {\n"
        b"        self.values.is_empty()\n"
        b"    }\n",
        b"",
    ),
    # More reworded lines.
    (b"    let key = key.trim();\n", b"    let key = key.trim_end();\n"),
    (b".to_string()));", b".to_owned()));"),
    (b'parse("width = 80")', b'parse("width = 100")'),
    (b'Some(80));', b'Some(100));'),
)


def edited(text: bytes, edits: tuple[tuple[bytes, bytes], ...]) -> bytes:
    """`text` with each `(old, new)` of `edits` applied; each `old` must occur exactly once."""
    for old, new in edits:
        if text.count(old) != 1:
            raise ValueError(f"{old!r} occurs {text.count(old)} times")
        text = text.replace(old, new)
    return text


def make(fx: Fixture) -> None:
    """Build in `fx`: three modified files, one staged addition and one deleted file."""
    fx.init()
    fx.write("src/app.py", APP)
    fx.write("src/legacy.py", LEGACY)
    fx.write("web/site.js", SITE)
    fx.write("src/config.rs", CONFIG)
    fx.commit("add the greeter, the site and the legacy module", FIRST_DATE)
    # The edit scene rewords the comment on app.py's first change.
    fx.write("src/app.py", APP_CHANGED)
    fx.write("web/site.js", SITE_CHANGED)
    fx.write("src/config.rs", edited(CONFIG, CONFIG_EDITS))
    fx.write("src/extra.py", EXTRA)
    fx.git("add", "src/extra.py")
    fx.remove("src/legacy.py")
