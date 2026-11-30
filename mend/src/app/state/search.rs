//! Search in the focused pane with the find bar, `find-next` and `find-previous` (S055; D055,
//! D059, D063).

use edtui::actions::search::{AppendCharToSearch, FindFirst, FindNext, StartSearch};
use edtui::{EditorState, Highlight, Index2};
use mend_core::compare::Side;
use mend_core::keymap::{KeyCode, KeyEvent, Modifiers};
use ratatui::style::{Modifier, Style};

use super::{App, FileKey};
use crate::ui::status::{Bar, Message};

/// The find bar while it is open: the pattern typed, the file and pane it searches, where the
/// cursor was when it opened and the matches of the pattern there. It closes when that file's
/// buffers are replaced or another file is shown, so it never points into text it did not search.
#[derive(Debug)]
pub(super) struct FindBar {
    text: String,
    key: FileKey,
    side: Side,
    start: Index2,
    matches: Vec<Index2>,
}

/// Every match of `pattern` in the text of `state`, in text order, found by edtui's search with
/// its smartcase matching (D059). The search runs on a copy of the text, so `state` keeps its
/// cursor and its own search; the copy costs one clone of the text per call, made once per key
/// typed in the find bar and per `find-next` or `find-previous`, which a person's typing speed
/// keeps cheap enough.
fn matches_of(state: &EditorState, pattern: &str) -> Vec<Index2> {
    if pattern.is_empty() {
        return Vec::new();
    }
    // Searched from past the end of the text, where no match can begin, edtui puts the cursor
    // on the first match, or leaves it there when there is none.
    let nowhere = Index2::new(usize::MAX, usize::MAX);
    let mut copy = EditorState::new(state.lines.clone());
    copy.cursor = nowhere;
    copy.execute(StartSearch);
    for c in pattern.chars() {
        copy.execute(AppendCharToSearch(c));
    }
    // Each character typed moved the cursor to the first match of the pattern so far.
    copy.cursor = nowhere;
    copy.execute(FindFirst);
    let first = copy.cursor;
    let mut matches = Vec::new();
    if first == nowhere {
        return matches;
    }
    // Walking `next` from the first match visits every match once before coming back to it.
    loop {
        matches.push(copy.cursor);
        copy.execute(FindNext);
        if copy.cursor == first {
            return matches;
        }
    }
}

/// The match after (`forward`) or before the cursor `at` among `matches`, wrapping around the
/// end and the start of the file; the flag says whether it wrapped (D059).
fn step(matches: &[Index2], at: Index2, forward: bool) -> Option<(Index2, bool)> {
    let found = if forward {
        matches.iter().find(|&&m| m > at)
    } else {
        matches.iter().rev().find(|&&m| m < at)
    };
    match found {
        Some(&m) => Some((m, false)),
        None if forward => matches.first().map(|&m| (m, true)),
        None => matches.last().map(|&m| (m, true)),
    }
}

/// The style of a match while the find bar is open: reversed, so it shows in every colour depth.
fn match_style() -> Style {
    Style::new().add_modifier(Modifier::REVERSED)
}

impl App {
    /// `find`: opens the find bar on the focused pane (D055).
    pub(super) fn open_find(&mut self) {
        let Some(side) = self.focused_side() else {
            return;
        };
        let Some(key) = self.open.clone() else {
            return;
        };
        let Some(view) = self.files.get(&key) else {
            return;
        };
        self.find_bar = Some(FindBar {
            text: String::new(),
            key,
            side,
            start: view.pane(side).cursor,
            matches: Vec::new(),
        });
    }

    /// Closes the find bar, if open, and clears the highlights of its matches (D059).
    pub(super) fn close_find(&mut self) {
        let Some(bar) = self.find_bar.take() else {
            return;
        };
        if let Some(view) = self.files.get_mut(&bar.key) {
            view.pane_mut(bar.side).clear_highlights();
        }
    }

    /// The buffers of the row `key` were replaced: a find bar searching them closes, since its
    /// matches and the place it opened at named the old text.
    pub(super) fn buffers_replaced(&mut self, key: &FileKey) {
        if self.find_bar.as_ref().is_some_and(|bar| bar.key == *key) {
            self.close_find();
        }
    }

    /// A key of the open find bar: typing edits the pattern and moves to its first match from
    /// where the bar opened, `enter` and `down` go to the next match, `up` to the previous one,
    /// `esc` closes the bar where the cursor is and keeps the pattern for `find-next` (D055).
    pub(super) fn find_bar_key(&mut self, event: KeyEvent) {
        let Some(bar) = self.find_bar.as_mut() else {
            return;
        };
        let plain = event.modifiers == Modifiers::default();
        match event.code {
            // Typing already kept the pattern for `find-next`.
            KeyCode::Esc if plain => self.close_find(),
            KeyCode::Enter | KeyCode::Down if plain => self.find_step(true),
            KeyCode::Up if plain => self.find_step(false),
            KeyCode::Backspace if plain => {
                bar.text.pop();
                self.find_typed();
            }
            _ => {
                if let Some(c) = event.typed_char() {
                    bar.text.push(c);
                    self.find_typed();
                }
            }
        }
    }

    /// After the pattern changed: finds its matches and puts the cursor on the first one from
    /// where the bar opened, or back there with `no match for <pattern>` when there is none
    /// (D059, D063).
    fn find_typed(&mut self) {
        let Some(bar) = self.find_bar.as_mut() else {
            return;
        };
        let Some(view) = self.files.get_mut(&bar.key) else {
            return;
        };
        let state = view.pane_mut(bar.side);
        bar.matches = matches_of(state, &bar.text);
        let first = bar.matches.iter().find(|&&m| m >= bar.start);
        state.cursor = first
            .or_else(|| bar.matches.first())
            .copied()
            .unwrap_or(bar.start);
        if bar.text.is_empty() {
            return;
        }
        self.last_search = Some(bar.text.clone());
        if bar.matches.is_empty() {
            self.status
                .show(Message::Info(format!("no match for {}", bar.text)));
        }
    }

    /// `find-next` (`forward`) and `find-previous`: the next or previous match of the last
    /// pattern in the focused pane, wrapping with `search wrapped`, or `no match for <pattern>`
    /// (D059, D063). Nothing happens before a first search.
    pub(super) fn find_step(&mut self, forward: bool) {
        let Some(pattern) = self.last_search.clone() else {
            return;
        };
        // The find bar takes every key, so the focus stays on the pane it searches.
        let Some(side) = self.focused_side() else {
            return;
        };
        let Some(view) = self.open_file_mut() else {
            return;
        };
        let state = view.pane_mut(side);
        // Searched again each time, so the matches follow edits made since the pattern was typed.
        let matches = matches_of(state, &pattern);
        let found = step(&matches, state.cursor, forward);
        if let Some((to, _)) = found {
            state.cursor = to;
        }
        match found {
            Some((_, true)) => self.status.search_wrapped(),
            Some((_, false)) => {}
            None => self
                .status
                .show(Message::Info(format!("no match for {pattern}"))),
        }
        if let Some(bar) = self.find_bar.as_mut() {
            bar.matches = matches;
        }
    }

    /// The find bar of the status line, while it is open (D055).
    pub(super) fn find_bar_line(&self) -> Option<Bar> {
        self.find_bar.as_ref().map(|bar| Bar::Find {
            keymap: self.keymap,
            text: bar.text.clone(),
            cursor: bar.text.chars().count(),
        })
    }

    /// Puts the highlights of the matches on the pane the find bar searches while it is open
    /// (D059); closing the bar clears them ([`App::close_find`]). The pane draws them over its
    /// own.
    pub(super) fn mark_matches(&mut self) {
        let Some(bar) = self.find_bar.as_ref() else {
            return;
        };
        let Some(view) = self.files.get_mut(&bar.key) else {
            return;
        };
        let length = bar.text.chars().count();
        let highlights = bar
            .matches
            .iter()
            .map(|&m| {
                let end = Index2::new(m.row, m.col + length.saturating_sub(1));
                Highlight::new(m, end, match_style())
            })
            .collect();
        view.pane_mut(bar.side).set_highlights(highlights);
    }
}
