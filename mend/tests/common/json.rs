//! A minimal JSON reader for the output of `cargo metadata`.
//!
//! The tests may not add a JSON dependency (`AGENTS.md` §8), but matching raw substrings of the
//! metadata depends on cargo's field order. This parser reads the document structurally, so the
//! tests only depend on field names, which cargo keeps stable (`--format-version 1`).

/// A parsed JSON value. Numbers are kept as their source text; the tests never compute with them.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    /// The member `key` of an object, `None` for a missing key or a value that is not an object.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The text of a string value.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// The elements of an array value; empty for any other value.
    pub fn items(&self) -> &[Value] {
        match self {
            Value::Array(items) => items,
            _ => &[],
        }
    }
}

/// Parses a whole JSON document, panicking with the byte offset when it is malformed.
pub fn parse(text: &str) -> Value {
    let mut parser = Parser {
        chars: text.char_indices().peekable(),
    };
    let value = parser.value();
    parser.skip_whitespace();
    if let Some((at, c)) = parser.chars.next() {
        panic!("trailing {c:?} at byte {at} after the JSON document");
    }
    value
}

struct Parser<'a> {
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
}

impl Parser<'_> {
    fn skip_whitespace(&mut self) {
        while self
            .chars
            .next_if(|(_, c)| c.is_ascii_whitespace())
            .is_some()
        {}
    }

    fn next(&mut self) -> char {
        self.chars
            .next()
            .map(|(_, c)| c)
            .unwrap_or_else(|| panic!("JSON ends early"))
    }

    fn expect(&mut self, expected: char) {
        let found = self.next();
        assert_eq!(found, expected, "malformed JSON");
    }

    fn literal(&mut self, word: &str, value: Value) -> Value {
        for c in word.chars() {
            self.expect(c);
        }
        value
    }

    fn value(&mut self) -> Value {
        self.skip_whitespace();
        match self.chars.peek().map(|&(_, c)| c) {
            Some('{') => self.object(),
            Some('[') => self.array(),
            Some('"') => Value::String(self.string()),
            Some('t') => self.literal("true", Value::Bool(true)),
            Some('f') => self.literal("false", Value::Bool(false)),
            Some('n') => self.literal("null", Value::Null),
            Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
            other => panic!("unexpected {other:?} in JSON"),
        }
    }

    fn object(&mut self) -> Value {
        self.expect('{');
        let mut members = Vec::new();
        self.skip_whitespace();
        if self.chars.next_if(|&(_, c)| c == '}').is_some() {
            return Value::Object(members);
        }
        loop {
            self.skip_whitespace();
            let key = self.string();
            self.skip_whitespace();
            self.expect(':');
            members.push((key, self.value()));
            self.skip_whitespace();
            match self.next() {
                ',' => continue,
                '}' => return Value::Object(members),
                c => panic!("expected ',' or '}}' in JSON object, found {c:?}"),
            }
        }
    }

    fn array(&mut self) -> Value {
        self.expect('[');
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.chars.next_if(|&(_, c)| c == ']').is_some() {
            return Value::Array(items);
        }
        loop {
            items.push(self.value());
            self.skip_whitespace();
            match self.next() {
                ',' => continue,
                ']' => return Value::Array(items),
                c => panic!("expected ',' or ']' in JSON array, found {c:?}"),
            }
        }
    }

    fn string(&mut self) -> String {
        self.expect('"');
        let mut out = String::new();
        loop {
            match self.next() {
                '"' => return out,
                '\\' => match self.next() {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'u' => out.push(self.unicode_escape()),
                    c => out.push(c), // `"`, `\` and `/` stand for themselves
                },
                c => out.push(c),
            }
        }
    }

    /// Reads the digits after `\u`, joining a surrogate pair into one character.
    fn unicode_escape(&mut self) -> char {
        let high = self.hex4();
        let code = if (0xD800..0xDC00).contains(&high) {
            self.expect('\\');
            self.expect('u');
            let low = self.hex4();
            0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00)
        } else {
            high
        };
        char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
    }

    fn hex4(&mut self) -> u32 {
        (0..4).fold(0, |acc, _| {
            let c = self.next();
            let digit = c
                .to_digit(16)
                .unwrap_or_else(|| panic!("bad hex digit {c:?} in JSON escape"));
            acc * 16 + digit
        })
    }

    fn number(&mut self) -> Value {
        let mut text = String::new();
        while let Some((_, c)) = self
            .chars
            .next_if(|&(_, c)| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E'))
        {
            text.push(c);
        }
        Value::Number(text)
    }
}
