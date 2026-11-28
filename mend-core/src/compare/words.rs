//! The changed-word pass (S026, D026, D052, D063).

use std::ops::Range;

use imara_diff::{Algorithm, Diff, InternedInput};

use super::Change;
use super::lines::split_lines;

/// The most words a side of a change may have for the word pass to run (D052).
const MAX_WORDS: usize = 2000;

/// One changed word or token: the line it lies in and its column range inside that line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordMark {
    /// The line of the pane the mark lies in, counted from the start of the text.
    pub line: usize,
    /// The half-open column range inside that line, counted in characters (not bytes).
    pub columns: Range<usize>,
}

/// The changed words of one change on each side, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WordMarks {
    /// The marks on the left side.
    pub left: Vec<WordMark>,
    /// The marks on the right side.
    pub right: Vec<WordMark>,
}

/// Diffs the words of the two sides of `change` and returns the changed ones (D026).
///
/// Each side's lines are one token sequence with a line break between lines, so reflowed words
/// pair across lines (D063). Changes with lines on one side only, and changes with more than
/// 2,000 words on either side (D052), get no marks. Consecutive changed tokens on one
/// line make one mark; a changed line break has no width in its line and makes no mark.
///
/// `change` must come from [`diff_lines`](super::diff_lines) of the same `left` and `right`
/// texts: its line ranges are read from them as they are, and lines outside a text give no
/// tokens, so a change of other texts gives wrong or missing marks.
pub fn diff_words(left: &str, right: &str, change: &Change) -> WordMarks {
    words_of(&mut cursor(left), &mut cursor(right), change)
}

/// Diffs the words of every change in `changes`, giving for each, in order, exactly what
/// [`diff_words`] gives for it alone: the marks, or nothing for a one-sided or skipped change.
///
/// It walks each text once, from the top, reading the lines of each change as it reaches them,
/// rather than rescanning from the top for every change (D052, D063). `changes` are the changes
/// of [`diff_lines`](super::diff_lines) of the same texts, in their order; a change that starts
/// above lines already passed is still answered right, by reading its text again from the top.
pub fn diff_words_all(left: &str, right: &str, changes: &[Change]) -> Vec<WordMarks> {
    let (mut before, mut after) = (cursor(left), cursor(right));
    changes
        .iter()
        .map(|change| {
            if before.passed(change.left.start) || after.passed(change.right.start) {
                diff_words(left, right, change)
            } else {
                words_of(&mut before, &mut after, change)
            }
        })
        .collect()
}

/// The word pass of one change, reading its lines from the cursors, which must not have passed
/// the change's first lines.
fn words_of<'a, L, R>(
    before: &mut Cursor<'a, L>,
    after: &mut Cursor<'a, R>,
    change: &Change,
) -> WordMarks
where
    L: Iterator<Item = &'a str>,
    R: Iterator<Item = &'a str>,
{
    if change.left.is_empty() || change.right.is_empty() {
        return WordMarks::default();
    }
    let (Some(before), Some(after)) = (
        tokenize(before, &change.left),
        tokenize(after, &change.right),
    ) else {
        return WordMarks::default();
    };
    let mut input = InternedInput::default();
    input.update_before(before.iter().map(|token| token.text));
    input.update_after(after.iter().map(|token| token.text));
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_no_heuristic(&input);
    let mut marks = WordMarks::default();
    for hunk in diff.hunks() {
        marks.left.extend(marks_of(&before, hunk.before));
        marks.right.extend(marks_of(&after, hunk.after));
    }
    marks
}

/// A position in the lines of a text, which only moves forward.
struct Cursor<'a, I: Iterator<Item = &'a str>> {
    lines: I,
    /// The number of the line `lines` yields next.
    next: usize,
}

/// A cursor at the first line of `text`, split as the line pass splits it.
fn cursor(text: &str) -> Cursor<'_, impl Iterator<Item = &str>> {
    Cursor {
        lines: split_lines(text),
        next: 0,
    }
}

impl<'a, I: Iterator<Item = &'a str>> Cursor<'a, I> {
    /// Whether line `line` lies above the cursor, so it can no longer be read.
    fn passed(&self, line: usize) -> bool {
        line < self.next
    }

    /// Moves to line `line`, which must not have been passed.
    fn seek(&mut self, line: usize) {
        if let Some(skip) = line.checked_sub(self.next).and_then(|n| n.checked_sub(1)) {
            self.lines.nth(skip);
        }
        self.next = self.next.max(line);
    }

    /// The next line and its number, if the text has one.
    fn next_line(&mut self) -> Option<(usize, &'a str)> {
        let content = self.lines.next()?;
        let line = self.next;
        self.next += 1;
        Some((line, content))
    }
}

/// The kind of a token (D063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// A run of Unicode letters, digits and `_`: the only kind counted as a word (D052).
    Word,
    /// A run of whitespace within a line.
    Space,
    /// A single punctuation or other character.
    Punctuation,
    /// The break between two lines of the change.
    LineBreak,
}

/// A token of one side of a change, with where it lies.
#[derive(Debug, Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    class: Class,
    line: usize,
    /// The character columns of the token in its line; empty for a line break.
    start: usize,
    end: usize,
}

/// The tokens of `lines`, read from `cursor`, with a line break token between consecutive lines,
/// or `None` once they hold more than [`MAX_WORDS`] words (D052), so a huge change is not
/// tokenized to its end.
fn tokenize<'a, I: Iterator<Item = &'a str>>(
    cursor: &mut Cursor<'a, I>,
    lines: &Range<usize>,
) -> Option<Vec<Token<'a>>> {
    let mut tokens = Vec::new();
    let mut words = 0;
    cursor.seek(lines.start);
    while cursor.next < lines.end {
        let Some((line, content)) = cursor.next_line() else {
            break;
        };
        if line > lines.start {
            tokens.push(Token {
                text: "\n",
                class: Class::LineBreak,
                line,
                start: 0,
                end: 0,
            });
        }
        words += tokenize_line(content, line, &mut tokens);
        if words > MAX_WORDS {
            return None;
        }
    }
    Some(tokens)
}

/// Appends the tokens of one line, which holds no line break, and returns how many are words.
fn tokenize_line<'a>(content: &'a str, line: usize, tokens: &mut Vec<Token<'a>>) -> usize {
    let mut column = 0;
    let mut words = 0;
    let mut chars = content.char_indices().peekable();
    while let Some((start, first)) = chars.next() {
        let class = class_of(first);
        let mut end = start + first.len_utf8();
        let mut width = 1;
        if class != Class::Punctuation {
            while let Some(&(at, next)) = chars.peek() {
                if class_of(next) != class {
                    break;
                }
                end = at + next.len_utf8();
                width += 1;
                chars.next();
            }
        }
        tokens.push(Token {
            text: &content[start..end],
            class,
            line,
            start: column,
            end: column + width,
        });
        column += width;
        words += usize::from(class == Class::Word);
    }
    words
}

/// The class of a character inside a line.
fn class_of(c: char) -> Class {
    if c.is_alphanumeric() || c == '_' {
        Class::Word
    } else if c.is_whitespace() {
        Class::Space
    } else {
        Class::Punctuation
    }
}

/// The marks of the changed tokens `range`: one per line they touch, skipping line breaks.
fn marks_of(tokens: &[Token], range: Range<u32>) -> Vec<WordMark> {
    let range = range.start as usize..range.end as usize;
    debug_assert!(
        range.end <= tokens.len(),
        "hunk {range:?} beyond {} tokens",
        tokens.len()
    );
    let changed = tokens.get(range).unwrap_or_default();
    let mut marks: Vec<WordMark> = Vec::new();
    for token in changed.iter().filter(|t| t.class != Class::LineBreak) {
        match marks.last_mut() {
            Some(mark) if mark.line == token.line => mark.columns.end = token.end,
            _ => marks.push(WordMark {
                line: token.line,
                columns: token.start..token.end,
            }),
        }
    }
    marks
}
