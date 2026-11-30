//! S055 tests: search in the focused pane, the find bar and its keys, wrapping, highlights, the
//! sidebar's path filter, go to line, and their messages (AC1 to AC12; D055, D059, D063).
//!
//! The application is driven with key events as a terminal sends them, then drawn; cursors,
//! the status message, the rendered screen and the review model are read back.
//!
//! The standard right text, with the matches of the patterns the tests search (row, column):
//!
//! | row | text             | `foo` (any case)  | `Foo`  | `FOO`  |
//! |-----|------------------|-------------------|--------|--------|
//! | 0   | `foo one`        | (0, 0)            |        |        |
//! | 1   | `Foo two`        | (1, 0)            | (1, 0) |        |
//! | 2   | `plain`          |                   |        |        |
//! | 3   | `FOO three, foo` | (3, 0), (3, 11)   |        | (3, 0) |
//! | 4   | `end`            |                   |        |        |
//!
//! The standard left text is the right text with `plain old` on row 2, so that the two panes
//! differ and a search cannot be mistaken for the other pane's.
//!
//! Where the design leaves a choice open the tests accept both readings and say so: a test never
//! depends on whether typing in the find bar moves the cursor to the first match at once, only on
//! the matches visited and their order.

use std::path::{Path, PathBuf};

use crossterm::event::{Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers};
use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile};
use mend_core::keymap::Focus;
use mend_core::review::ReviewModel;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use super::{App, Look, Setup};
use crate::app::loader::{Loaded, Loader};
use crate::ui::colors::{Background, Depth, Styles};
use crate::ui::status::Message;

const WIDTH: u16 = 120;
const HEIGHT: u16 = 20;
const BOTH: [KeymapName; 2] = [KeymapName::Vim, KeymapName::Meld];

const RIGHT: &str = "foo one\nFoo two\nplain\nFOO three, foo\nend";
const LEFT: &str = "foo one\nFoo two\nplain old\nFOO three, foo\nend";

/// Every match of `foo` in [`RIGHT`], in order.
const FOO: [(usize, usize); 4] = [(0, 0), (1, 0), (3, 0), (3, 11)];

/// A loader that answers every start at once with the same two texts.
struct Instant {
    left: String,
    right: String,
    loaded: Vec<Loaded>,
}

impl Loader for Instant {
    fn start(&mut self, path: &Path) {
        self.loaded.push(Loaded {
            path: path.to_path_buf(),
            left: self.left.clone(),
            right: self.right.clone(),
            right_read_only: None,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.loaded)
    }
}

fn modified(path: &str) -> ChangedFile {
    ChangedFile {
        status: ChangeStatus::Modified,
        path: PathBuf::from(path),
        old_path: None,
        old_mode: Some(0o100644),
        new_mode: Some(0o100644),
        old_id: None,
        binary: false,
    }
}

/// The terminal event of a key named as in the configuration (`ctrl+f`, `shift+f3`, `enter`, `N`,
/// a single character); an upper-case letter arrives with shift, as terminals send it.
fn terminal_key(name: &str) -> Event {
    let mut modifiers = KeyModifiers::NONE;
    let mut rest = name;
    while let Some((prefix, tail)) = rest.split_once('+') {
        if tail.is_empty() {
            break;
        }
        modifiers |= match prefix {
            "ctrl" => KeyModifiers::CONTROL,
            "alt" => KeyModifiers::ALT,
            "shift" => KeyModifiers::SHIFT,
            other => panic!("unknown modifier {other}"),
        };
        rest = tail;
    }
    let code = match rest {
        "enter" => CtKey::Enter,
        "esc" => CtKey::Esc,
        "up" => CtKey::Up,
        "down" => CtKey::Down,
        "tab" => CtKey::Tab,
        "backspace" => CtKey::Backspace,
        "f3" => CtKey::F(3),
        single if single.chars().count() == 1 => {
            let c = single.chars().next().unwrap_or(' ');
            if c.is_uppercase() {
                modifiers |= KeyModifiers::SHIFT;
            }
            CtKey::Char(c)
        }
        other => panic!("test helper has no terminal key for {other}"),
    };
    Event::Key(CtKeyEvent::new(code, modifiers))
}

struct Harness {
    app: App,
    keymap: KeymapName,
}

impl Harness {
    /// An application on `files` (all with the same texts), in colour, right pane focused.
    fn with_files(keymap: KeymapName, files: &[&str], left: &str, right: &str) -> Harness {
        let mut model = ReviewModel::new();
        let changed: Vec<ChangedFile> = files.iter().map(|path| modified(path)).collect();
        model.refresh(&changed, &[], &[], &[]);
        let config = Config {
            keymap,
            ..Config::default()
        };
        let loader = Instant {
            left: left.to_string(),
            right: right.to_string(),
            loaded: Vec::new(),
        };
        let look = Look {
            styles: Styles::new(Depth::Truecolor, Background::Dark, false),
            depth: Depth::Truecolor,
            ..Look::default()
        };
        let mut app = App::new(Setup {
            config,
            model,
            loader: Box::new(loader),
            size: (WIDTH, HEIGHT),
            look,
        });
        app.poll();
        let mut h = Harness { app, keymap };
        h.settle();
        h
    }

    /// One file, the standard texts.
    fn new(keymap: KeymapName) -> Harness {
        Harness::with_files(keymap, &["a.rs"], LEFT, RIGHT)
    }

    /// One file, with `left` and `right`.
    fn with_texts(keymap: KeymapName, left: &str, right: &str) -> Harness {
        Harness::with_files(keymap, &["a.rs"], left, right)
    }

    /// What the loop does between events: draw, take what arrived, draw.
    fn settle(&mut self) {
        let _ = self.buffer();
        self.app.poll();
        let _ = self.buffer();
    }

    fn key(&mut self, name: &str) {
        self.app.handle(terminal_key(name));
        self.settle();
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.key(&c.to_string());
        }
    }

    fn event(&mut self, event: Event) {
        self.app.handle(event);
        self.settle();
    }

    fn buffer(&mut self) -> Buffer {
        let mut buf = Buffer::empty(Rect::new(0, 0, WIDTH, HEIGHT));
        self.app.render(&mut buf);
        buf
    }

    /// The screen's rows as text.
    fn screen(&mut self) -> Vec<String> {
        let buf = self.buffer();
        (0..HEIGHT)
            .map(|y| (0..WIDTH).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    /// The status line: the last row, without the space it starts with and trailing space.
    fn status_line(&mut self) -> String {
        self.screen().pop().unwrap_or_default().trim().to_string()
    }

    /// The text of the status message, whatever its kind.
    fn message(&self) -> Option<String> {
        self.app.status.message().map(|message| match message {
            Message::Info(text) | Message::Error(text) => text.clone(),
        })
    }

    fn focus(&mut self, focus: Focus) {
        self.app.set_focus(focus);
        self.settle();
    }

    /// Opens the find bar with the keymap's key.
    fn open_find(&mut self) {
        match self.keymap {
            KeymapName::Vim => self.key("/"),
            KeymapName::Meld => self.key("ctrl+f"),
        }
    }

    /// Opens the find bar and types `pattern`.
    fn find_typing(&mut self, pattern: &str) {
        self.open_find();
        self.typed(pattern);
    }

    /// Searches `pattern` and closes the bar, as a user does before `n` and `N`.
    fn search_and_close(&mut self, pattern: &str) {
        self.find_typing(pattern);
        self.key("enter");
        self.key("esc");
    }

    /// The key that goes to the next match outside the bar.
    fn next_key(&self) -> &'static str {
        match self.keymap {
            KeymapName::Vim => "n",
            KeymapName::Meld => "f3",
        }
    }

    /// The key that goes to the previous match outside the bar.
    fn previous_key(&self) -> &'static str {
        match self.keymap {
            KeymapName::Vim => "N",
            KeymapName::Meld => "shift+f3",
        }
    }

    fn view(&self) -> &super::file::FileView {
        self.app.open_file().expect("a file is open")
    }

    /// The cursor of the right (`left` false) or left pane, as (row, column).
    fn cursor(&self, left: bool) -> (usize, usize) {
        let state = if left {
            &self.view().left
        } else {
            &self.view().right
        };
        (state.cursor.row, state.cursor.col)
    }

    fn texts(&self) -> (String, String) {
        (
            self.view().left.lines.to_string(),
            self.view().right.lines.to_string(),
        )
    }

    fn unsaved(&self) -> bool {
        !self.app.unsaved_paths().is_empty()
    }

    /// The cursor of the right pane after each of `count` presses of `key`.
    fn walk(&mut self, key: &str, count: usize) -> Vec<(usize, usize)> {
        let mut seen = Vec::new();
        for _ in 0..count {
            self.key(key);
            seen.push(self.cursor(false));
        }
        seen
    }

    /// Checks that `next` and `previous` visit `matches` in order, wrapping at both ends, from
    /// the match the cursor is on, and that `search wrapped` is said exactly when they wrap.
    fn assert_cycle(&mut self, matches: &[(usize, usize)], label: &str) {
        let len = matches.len();
        let start = self.cursor(false);
        let Some(mut at) = matches.iter().position(|&m| m == start) else {
            panic!("{label}: the cursor {start:?} is not on a match of {matches:?}");
        };
        for step in 0..=len {
            let wraps = at + 1 == len;
            self.key(self.next_key());
            at = (at + 1) % len;
            assert_eq!(
                self.cursor(false),
                matches[at],
                "{label}: next, step {step}"
            );
            let expected = wraps.then(|| "search wrapped".to_string());
            assert_eq!(self.message(), expected, "{label}: next, step {step}");
        }
        for step in 0..=len {
            let wraps = at == 0;
            self.key(self.previous_key());
            at = (at + len - 1) % len;
            assert_eq!(
                self.cursor(false),
                matches[at],
                "{label}: previous, step {step}"
            );
            let expected = wraps.then(|| "search wrapped".to_string());
            assert_eq!(self.message(), expected, "{label}: previous, step {step}");
        }
    }
}

/// The distinct positions visited by pressing `enter` in the find bar `count` times, after the
/// pattern was typed, sorted.
fn visited(h: &mut Harness, count: usize) -> Vec<(usize, usize)> {
    let mut seen = h.walk("enter", count);
    seen.sort();
    seen.dedup();
    seen
}

// ---- AC1 ----

#[test]
fn ac1_lower_case_pattern_matches_regardless_of_case() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("foo");
        assert_eq!(visited(&mut h, 8), FOO.to_vec(), "{keymap:?}");
    }
}

#[test]
fn ac1_pattern_with_an_upper_case_letter_matches_exactly() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("Foo");
        assert_eq!(visited(&mut h, 4), vec![(1, 0)], "{keymap:?} Foo");
        let mut h = Harness::new(keymap);
        h.find_typing("FOO");
        assert_eq!(visited(&mut h, 4), vec![(3, 0)], "{keymap:?} FOO");
    }
}

#[test]
fn ac1_search_works_in_the_focused_pane_left_or_right() {
    let left = "a\nthe needle\nb\nc\nd";
    let right = "a\nb\nc\nd\nanother needle";
    for keymap in BOTH {
        let mut h = Harness::with_texts(keymap, left, right);
        h.focus(Focus::LeftPane);
        h.find_typing("needle");
        h.key("enter");
        assert_eq!(h.cursor(true), (1, 4), "{keymap:?} left");

        let mut h = Harness::with_texts(keymap, left, right);
        h.focus(Focus::RightPane);
        h.find_typing("needle");
        h.key("enter");
        assert_eq!(h.cursor(false), (4, 8), "{keymap:?} right");
    }
}

// ---- AC2 ----

#[test]
fn ac2_the_find_bar_opens_with_the_keymaps_key_and_shows_the_pattern() {
    for (keymap, prefix) in [(KeymapName::Vim, "/"), (KeymapName::Meld, "find: ")] {
        let mut h = Harness::new(keymap);
        h.open_find();
        assert!(
            h.status_line().starts_with(prefix.trim_end()),
            "{keymap:?} open: {}",
            h.status_line()
        );
        h.typed("foo");
        assert!(
            h.status_line().starts_with(&format!("{prefix}foo")),
            "{keymap:?} typed: {}",
            h.status_line()
        );
        h.key("backspace");
        let line = h.status_line();
        assert!(
            line.starts_with(&format!("{prefix}fo")) && !line.starts_with(&format!("{prefix}foo")),
            "{keymap:?} backspace: {line}"
        );
    }
}

#[test]
fn ac2_the_other_keymaps_find_key_does_not_open_the_bar() {
    let mut h = Harness::new(KeymapName::Vim);
    h.key("ctrl+f");
    assert!(!h.status_line().contains("find: "));
    let mut h = Harness::new(KeymapName::Meld);
    h.key("/");
    assert!(!h.status_line().starts_with('/'));
}

#[test]
fn ac2_typed_letters_edit_the_pattern_instead_of_running_commands() {
    // `n` and `N` are commands outside the bar only; in the bar they are text.
    let right = "annex\nbanner\nfoo";
    for keymap in BOTH {
        let mut h = Harness::with_texts(keymap, right, right);
        h.find_typing("ann");
        assert!(h.status_line().contains("ann"), "{keymap:?}");
        h.key("enter");
        let cursor = h.cursor(false);
        assert!([(0, 0), (1, 1)].contains(&cursor), "{keymap:?} {cursor:?}");
        assert_eq!(h.texts().1, right, "{keymap:?}");
    }
}

#[test]
fn ac2_a_capital_n_typed_in_the_bar_is_text() {
    // `N` finds backwards outside the bar; in it, it is part of the pattern, which then has an
    // upper-case letter and matches nothing in this text.
    let right = "annex\nbanner\nfoo";
    for keymap in BOTH {
        let mut h = Harness::with_texts(keymap, right, right);
        h.find_typing("aN");
        assert!(h.status_line().contains("aN"), "{keymap:?}");
        h.key("enter");
        assert_eq!(
            h.message().as_deref(),
            Some("no match for aN"),
            "{keymap:?}"
        );
        assert_eq!(h.texts().1, right, "{keymap:?}");
    }
}

#[test]
fn ac2_enter_goes_to_the_next_match_wrapping() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("foo");
        h.key("enter");
        let first = h.cursor(false);
        let at = FOO.iter().position(|&m| m == first);
        let Some(mut at) = at else {
            panic!("{keymap:?}: {first:?} is not a match");
        };
        for _ in 0..FOO.len() + 1 {
            h.key("enter");
            at = (at + 1) % FOO.len();
            assert_eq!(h.cursor(false), FOO[at], "{keymap:?}");
        }
    }
}

#[test]
fn ac2_down_goes_to_the_next_match_and_up_to_the_previous() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("foo");
        h.key("enter");
        let Some(start) = FOO.iter().position(|&m| m == h.cursor(false)) else {
            panic!("{keymap:?}: the cursor is not on a match");
        };
        h.key("down");
        assert_eq!(h.cursor(false), FOO[(start + 1) % 4], "{keymap:?} down");
        h.key("down");
        assert_eq!(h.cursor(false), FOO[(start + 2) % 4], "{keymap:?} down 2");
        h.key("up");
        assert_eq!(h.cursor(false), FOO[(start + 1) % 4], "{keymap:?} up");
        h.key("up");
        h.key("up");
        assert_eq!(h.cursor(false), FOO[(start + 3) % 4], "{keymap:?} up wraps");
    }
}

#[test]
fn ac2_down_and_up_in_the_bar_say_when_they_wrap() {
    let wrapped = Some("search wrapped".to_string());
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("foo");
        // Down to the last match, saying nothing on the way.
        while h.cursor(false) != FOO[3] {
            h.key("down");
            if h.cursor(false) != FOO[0] {
                assert_eq!(h.message(), None, "{keymap:?} down {:?}", h.cursor(false));
            }
        }
        h.key("down");
        assert_eq!(h.cursor(false), FOO[0], "{keymap:?} down past the last");
        assert_eq!(h.message(), wrapped, "{keymap:?} down past the last");
        h.key("down");
        assert_eq!(h.message(), None, "{keymap:?} down without wrapping");
        h.key("up");
        assert_eq!(h.cursor(false), FOO[0], "{keymap:?} up to the first");
        assert_eq!(h.message(), None, "{keymap:?} up without wrapping");
        h.key("up");
        assert_eq!(h.cursor(false), FOO[3], "{keymap:?} up past the first");
        assert_eq!(h.message(), wrapped, "{keymap:?} up past the first");
    }
}

#[test]
fn ac2_esc_closes_the_bar_and_stays_at_the_current_match() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("foo");
        h.key("enter");
        h.key("enter");
        let at = h.cursor(false);
        assert!(FOO.contains(&at), "{keymap:?}");
        h.key("esc");
        assert_eq!(h.cursor(false), at, "{keymap:?}");
        let line = h.status_line();
        assert!(
            !line.starts_with('/') && !line.contains("find: "),
            "{keymap:?} the bar is closed: {line}"
        );
    }
}

// ---- AC3 ----

#[test]
fn ac3_vim_n_and_capital_n_go_to_the_next_and_previous_match() {
    let mut h = Harness::new(KeymapName::Vim);
    h.search_and_close("foo");
    let start = h.cursor(false);
    let Some(at) = FOO.iter().position(|&m| m == start) else {
        panic!("not on a match: {start:?}");
    };
    h.key("n");
    assert_eq!(h.cursor(false), FOO[(at + 1) % 4]);
    h.key("N");
    assert_eq!(h.cursor(false), FOO[at]);
}

#[test]
fn ac3_meld_ctrl_g_and_f3_go_to_the_next_match_shift_f3_to_the_previous() {
    for next in ["ctrl+g", "f3"] {
        let mut h = Harness::new(KeymapName::Meld);
        h.search_and_close("foo");
        let Some(at) = FOO.iter().position(|&m| m == h.cursor(false)) else {
            panic!("not on a match");
        };
        h.key(next);
        assert_eq!(h.cursor(false), FOO[(at + 1) % 4], "{next}");
        h.key("shift+f3");
        assert_eq!(h.cursor(false), FOO[at], "shift+f3 after {next}");
    }
}

#[test]
fn ac3_ctrl_shift_g_goes_to_the_previous_match() {
    // As a terminal with the kitty protocol sends it, with the letter either way.
    for code in ['g', 'G'] {
        let mut h = Harness::new(KeymapName::Meld);
        h.search_and_close("foo");
        let Some(at) = FOO.iter().position(|&m| m == h.cursor(false)) else {
            panic!("not on a match");
        };
        h.event(Event::Key(CtKeyEvent::new(
            CtKey::Char(code),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        )));
        assert_eq!(h.cursor(false), FOO[(at + 3) % 4], "{code}");
    }
}

#[test]
fn ac3_finding_backwards_in_the_bar_uses_up() {
    // Where ctrl+shift+g arrives as ctrl+g (no kitty protocol), `up` in the bar goes back.
    let mut h = Harness::new(KeymapName::Meld);
    h.find_typing("foo");
    h.key("enter");
    let Some(at) = FOO.iter().position(|&m| m == h.cursor(false)) else {
        panic!("not on a match");
    };
    h.key("up");
    assert_eq!(h.cursor(false), FOO[(at + 3) % 4]);
}

#[test]
fn ac3_the_find_keys_work_in_the_left_pane_too() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.focus(Focus::LeftPane);
        h.search_and_close("foo");
        let Some(at) = FOO.iter().position(|&m| m == h.cursor(true)) else {
            panic!("{keymap:?}: not on a match");
        };
        h.key(h.next_key());
        assert_eq!(h.cursor(true), FOO[(at + 1) % 4], "{keymap:?}");
    }
}

// ---- AC4 ----

#[test]
fn ac4_next_and_previous_wrap_and_the_status_line_says_so() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.search_and_close("foo");
        h.assert_cycle(&FOO, &format!("{keymap:?}"));
    }
}

#[test]
fn ac4_next_after_the_last_match_goes_to_the_first() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.search_and_close("foo");
        // Walk to the last match without relying on where the search started.
        for _ in 0..FOO.len() {
            if h.cursor(false) == FOO[3] {
                break;
            }
            h.key(h.next_key());
        }
        assert_eq!(h.cursor(false), FOO[3], "{keymap:?} at the last match");
        h.key(h.next_key());
        assert_eq!(h.cursor(false), FOO[0], "{keymap:?} wrapped to the first");
        assert_eq!(h.message().as_deref(), Some("search wrapped"), "{keymap:?}");
        assert!(h.status_line_has("search wrapped"), "{keymap:?} drawn");
    }
}

#[test]
fn ac4_going_back_from_the_first_match_wraps_to_the_last() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.search_and_close("foo");
        for _ in 0..FOO.len() {
            if h.cursor(false) == FOO[0] {
                break;
            }
            h.key(h.next_key());
        }
        assert_eq!(h.cursor(false), FOO[0], "{keymap:?} at the first match");
        h.key(h.previous_key());
        assert_eq!(h.cursor(false), FOO[3], "{keymap:?}");
        assert_eq!(h.message().as_deref(), Some("search wrapped"), "{keymap:?}");
    }
}

#[test]
fn ac4_enter_in_the_bar_wraps_and_says_so() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("foo");
        let mut wrapped = false;
        for _ in 0..FOO.len() + 1 {
            h.key("enter");
            if h.cursor(false) == FOO[0] && h.message().is_some() {
                assert_eq!(h.message().as_deref(), Some("search wrapped"), "{keymap:?}");
                wrapped = true;
                break;
            }
        }
        assert!(wrapped, "{keymap:?}: enter never wrapped with a message");
    }
}

impl Harness {
    /// Whether the status line shows `text`.
    fn status_line_has(&mut self, text: &str) -> bool {
        self.status_line().contains(text)
    }
}

// ---- AC5 ----

/// The screen cell of column `col` of line `row` of `text`, in the pane on `left`'s side: the
/// line is found on screen inside the pane's area.
fn cell_of(h: &mut Harness, left: bool, text: &str, row: usize, col: usize) -> (u16, u16) {
    let layout = h.app.layout();
    let pane = if left { layout.left } else { layout.right };
    let line: Vec<char> = text.lines().nth(row).unwrap_or_default().chars().collect();
    let screen = h.screen();
    for (y, screen_row) in screen.iter().enumerate() {
        let cells: Vec<char> = screen_row
            .chars()
            .skip(usize::from(pane.x))
            .take(usize::from(pane.width))
            .collect();
        if let Some(x) = cells.windows(line.len()).position(|w| w == line.as_slice()) {
            return (pane.x + (x + col) as u16, y as u16);
        }
    }
    panic!("line {row} {line:?} is not on the screen");
}

/// The style of every cell above the status line.
fn styles(buf: &Buffer) -> Vec<Style> {
    (0..HEIGHT - 1)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .map(|position| buf[position].style())
        .collect()
}

#[test]
fn ac5_matches_are_highlighted_while_the_bar_is_open_and_esc_clears_them() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("foo");
        h.key("enter");
        let open = h.buffer();
        let open_styles = styles(&open);
        let cells: Vec<(u16, u16)> = FOO
            .iter()
            .map(|&(row, col)| cell_of(&mut h, false, RIGHT, row, col))
            .collect();

        h.key("esc");
        let closed = h.buffer();
        let at = h.cursor(false);

        // The same screen, reached without searching: the cursor set to the same place.
        let mut reference = Harness::new(keymap);
        if let Some(view) = reference.app.open_file_mut() {
            view.right.cursor = edtui::Index2::new(at.0, at.1);
        }
        reference.settle();
        let plain = reference.buffer();

        for &(x, y) in &cells {
            assert_ne!(
                open[(x, y)].style(),
                closed[(x, y)].style(),
                "{keymap:?}: the match at ({x}, {y}) is highlighted while the bar is open"
            );
        }
        assert_ne!(open_styles, styles(&closed), "{keymap:?}");
        // Text that does not match keeps its own look while the bar is open: `one` after the
        // first match, and the line without any match.
        for (row, col) in [(0, 4), (2, 0), (4, 0)] {
            let (x, y) = cell_of(&mut h, false, RIGHT, row, col);
            assert_eq!(
                open[(x, y)].style(),
                plain[(x, y)].style(),
                "{keymap:?}: ({row}, {col}) is not a match and is not highlighted"
            );
        }
        assert_eq!(
            styles(&closed),
            styles(&plain),
            "{keymap:?}: esc leaves no highlight"
        );
    }
}

// ---- AC6 ----

const FILES: [&str; 6] = [
    "README.md",
    "docs/Module.md",
    "src/lib.rs",
    "src/modes/a.rs",
    "tests/mod_test.rs",
    "zeta.txt",
];

/// The paths of the rows shown, in list order.
fn shown(h: &Harness) -> Vec<String> {
    h.app
        .model
        .rows()
        .iter()
        .map(|entry| entry.path.to_string_lossy().into_owned())
        .collect()
}

fn selected(h: &Harness) -> Option<String> {
    h.app
        .model
        .selected()
        .map(|entry| entry.path.to_string_lossy().into_owned())
}

/// The rows of `all` whose path contains `needle`, compared without case, in order.
fn containing(all: &[String], needle: &str) -> Vec<String> {
    all.iter()
        .filter(|path| path.to_lowercase().contains(&needle.to_lowercase()))
        .cloned()
        .collect()
}

/// A sidebar-focused application over [`FILES`] with the last file selected.
fn sidebar(keymap: KeymapName) -> Harness {
    let mut h = Harness::with_files(keymap, &FILES, LEFT, RIGHT);
    h.app.model.select_last();
    h.focus(Focus::Sidebar);
    h
}

fn title_shows(h: &mut Harness, text: &str) -> bool {
    h.screen().iter().any(|row| row.contains(text))
}

#[test]
fn ac6_the_filter_keeps_only_paths_containing_the_text_and_selects_the_first() {
    for keymap in BOTH {
        let mut h = sidebar(keymap);
        let all = shown(&h);
        assert_eq!(all.len(), FILES.len(), "{keymap:?}");
        h.key("/");
        for (n, c) in "mod".chars().enumerate() {
            h.key(&c.to_string());
            let prefix: String = "mod".chars().take(n + 1).collect();
            let rows = containing(&all, &prefix);
            assert_eq!(shown(&h), rows, "{keymap:?} after {prefix:?}");
            assert_eq!(selected(&h), rows.first().cloned(), "{keymap:?} {prefix:?}");
        }
        let mut now = shown(&h);
        now.sort();
        assert_eq!(
            now,
            ["docs/Module.md", "src/modes/a.rs", "tests/mod_test.rs"],
            "{keymap:?}"
        );
    }
}

#[test]
fn ac6_the_filter_compares_without_case() {
    for keymap in BOTH {
        let mut h = sidebar(keymap);
        let all = shown(&h);
        h.key("/");
        h.typed("MOD");
        assert_eq!(shown(&h), containing(&all, "mod"), "{keymap:?}");
        assert!(
            shown(&h).contains(&"docs/Module.md".to_string()),
            "{keymap:?}"
        );
        assert_eq!(selected(&h), shown(&h).first().cloned(), "{keymap:?}");
    }
}

#[test]
fn ac6_the_filter_opens_in_the_sidebar_only() {
    // In a pane `/` is the find bar (vim) and typing goes to the pane, not to a filter.
    let mut h = Harness::with_files(KeymapName::Vim, &FILES, LEFT, RIGHT);
    h.key("/");
    h.typed("mod");
    assert_eq!(h.app.model.filter(), "");
}

// ---- AC7 ----

#[test]
fn ac7_the_sidebar_title_shows_the_active_filter() {
    for keymap in BOTH {
        let mut h = sidebar(keymap);
        assert!(!title_shows(&mut h, "files /"), "{keymap:?} before");
        h.key("/");
        h.typed("mod");
        assert!(title_shows(&mut h, "files /mod"), "{keymap:?} typing");
        h.key("enter");
        assert!(title_shows(&mut h, "files /mod"), "{keymap:?} kept");
    }
}

#[test]
fn ac7_enter_keeps_the_filter_and_returns_to_the_list() {
    for keymap in BOTH {
        let mut h = sidebar(keymap);
        let all = shown(&h);
        h.key("/");
        h.typed("mod");
        let rows = containing(&all, "mod");
        h.key("enter");
        assert_eq!(h.app.model.filter(), "mod", "{keymap:?}");
        assert_eq!(shown(&h), rows, "{keymap:?}");
        assert_eq!(h.app.focus(), Focus::Sidebar, "{keymap:?}");
        // Back in the list, `j` moves the selection instead of typing.
        h.key("j");
        assert_eq!(h.app.model.filter(), "mod", "{keymap:?} j is not text");
        assert_eq!(selected(&h), Some(rows[1].clone()), "{keymap:?}");
        h.key("k");
        assert_eq!(selected(&h), Some(rows[0].clone()), "{keymap:?}");
    }
}

#[test]
fn ac7_esc_clears_the_filter_and_the_full_list_returns() {
    for keymap in BOTH {
        let mut h = sidebar(keymap);
        let all = shown(&h);
        h.key("/");
        h.typed("mod");
        assert_ne!(shown(&h), all, "{keymap:?} filtered");
        h.key("esc");
        assert_eq!(h.app.model.filter(), "", "{keymap:?}");
        assert_eq!(shown(&h), all, "{keymap:?}");
        assert!(!title_shows(&mut h, "files /"), "{keymap:?} title");
    }
}

#[test]
fn ac7_next_and_previous_file_move_only_among_the_files_shown() {
    for keymap in BOTH {
        let (next, previous): (&[&str], &[&str]) = match keymap {
            KeymapName::Vim => (&["]", "f"], &["[", "f"]),
            KeymapName::Meld => (&["alt+shift+down"], &["alt+shift+up"]),
        };
        let mut h = sidebar(keymap);
        let all = shown(&h);
        h.key("/");
        h.typed("mod");
        h.key("enter");
        let rows = containing(&all, "mod");
        h.focus(Focus::RightPane);
        let open = |h: &Harness| h.app.open_path().map(|p| p.to_string_lossy().into_owned());
        let press = |h: &mut Harness, keys: &[&str]| {
            for key in keys {
                h.key(key);
            }
        };

        press(&mut h, next);
        assert_eq!(open(&h), Some(rows[1].clone()), "{keymap:?} next");
        press(&mut h, next);
        assert_eq!(open(&h), Some(rows[2].clone()), "{keymap:?} next 2");
        press(&mut h, next);
        assert_eq!(
            open(&h),
            Some(rows[2].clone()),
            "{keymap:?} stays on the last shown"
        );
        assert_eq!(h.message().as_deref(), Some("last file"), "{keymap:?}");
        press(&mut h, previous);
        assert_eq!(open(&h), Some(rows[1].clone()), "{keymap:?} previous");
        press(&mut h, previous);
        assert_eq!(open(&h), Some(rows[0].clone()), "{keymap:?} previous 2");
        press(&mut h, previous);
        assert_eq!(
            open(&h),
            Some(rows[0].clone()),
            "{keymap:?} stays on the first shown"
        );
        assert_eq!(h.message().as_deref(), Some("first file"), "{keymap:?}");
    }
}

// ---- AC12 ----

#[test]
fn ac12_every_printable_key_edits_the_filter_including_j_and_k() {
    for keymap in BOTH {
        let mut h =
            Harness::with_files(keymap, &["a/jk.rs", "b/other.rs", "c/jam.rs"], LEFT, RIGHT);
        h.focus(Focus::Sidebar);
        h.key("/");
        h.key("j");
        assert_eq!(h.app.model.filter(), "j", "{keymap:?}");
        h.key("k");
        assert_eq!(h.app.model.filter(), "jk", "{keymap:?}");
        assert_eq!(shown(&h), ["a/jk.rs"], "{keymap:?}");
        assert!(title_shows(&mut h, "files /jk"), "{keymap:?}");
        // Backspace widens the filter again: the list grows back and the first file shown is
        // selected.
        h.key("backspace");
        assert_eq!(shown(&h), ["a/jk.rs", "c/jam.rs"], "{keymap:?} backspace");
        assert_eq!(selected(&h).as_deref(), Some("a/jk.rs"), "{keymap:?}");
        h.key("down");
        assert_eq!(selected(&h).as_deref(), Some("c/jam.rs"), "{keymap:?}");
        h.key("backspace");
        assert_eq!(
            shown(&h),
            ["a/jk.rs", "b/other.rs", "c/jam.rs"],
            "{keymap:?} empty filter"
        );
        assert_eq!(selected(&h).as_deref(), Some("a/jk.rs"), "{keymap:?}");
        // Other keys that are commands in the list are text here.
        h.typed("gxr");
        assert_eq!(
            h.app.model.filter(),
            "gxr",
            "{keymap:?} g, x and r are text"
        );
        assert_eq!(h.app.focus(), Focus::Sidebar, "{keymap:?}");
    }
}

#[test]
fn ac12_up_and_down_move_the_selection_while_the_filter_is_open() {
    for keymap in BOTH {
        let mut h = sidebar(keymap);
        let all = shown(&h);
        h.key("/");
        h.typed("mod");
        let rows = containing(&all, "mod");
        assert_eq!(selected(&h), Some(rows[0].clone()), "{keymap:?}");
        h.key("down");
        assert_eq!(selected(&h), Some(rows[1].clone()), "{keymap:?} down");
        h.key("down");
        assert_eq!(selected(&h), Some(rows[2].clone()), "{keymap:?} down 2");
        h.key("up");
        assert_eq!(selected(&h), Some(rows[1].clone()), "{keymap:?} up");
        assert_eq!(
            h.app.model.filter(),
            "mod",
            "{keymap:?} the text is unchanged"
        );
    }
}

#[test]
fn ac12_enter_keeps_the_filter_and_esc_clears_it() {
    for keymap in BOTH {
        let mut h = sidebar(keymap);
        h.key("/");
        h.typed("mod");
        h.key("enter");
        assert_eq!(h.app.model.filter(), "mod", "{keymap:?} enter");
        h.key("/");
        h.typed("e");
        h.key("esc");
        assert_eq!(h.app.model.filter(), "", "{keymap:?} esc");
    }
}

// ---- AC8 ----

/// 30 lines `line 0` .. `line 29`, no trailing newline, on both sides.
fn thirty() -> String {
    (0..30)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn ac8_meld_ctrl_l_opens_a_prompt_that_takes_digits_and_enter_goes() {
    let text = thirty();
    let mut h = Harness::with_texts(KeymapName::Meld, &text, &text);
    h.key("ctrl+l");
    assert!(h.status_line().starts_with("line:"), "{}", h.status_line());
    h.typed("12");
    assert!(h.status_line().starts_with("line: 12"));
    h.key("enter");
    assert_eq!(h.cursor(false), (11, 0));
    assert!(!h.status_line().starts_with("line: "));
}

#[test]
fn ac8_esc_cancels_the_go_to_line_prompt() {
    let text = thirty();
    let mut h = Harness::with_texts(KeymapName::Meld, &text, &text);
    let before = h.cursor(false);
    h.key("ctrl+l");
    h.typed("12");
    h.key("esc");
    assert_eq!(h.cursor(false), before);
    assert!(!h.status_line().starts_with("line: "));
}

#[test]
fn ac8_ctrl_i_opens_the_prompt_only_while_the_kitty_protocol_is_active() {
    let text = thirty();
    let mut h = Harness::with_texts(KeymapName::Meld, &text, &text);
    h.app.set_kitty(true);
    h.event(Event::Key(CtKeyEvent::new(
        CtKey::Char('i'),
        KeyModifiers::CONTROL,
    )));
    assert!(h.status_line().starts_with("line:"), "{}", h.status_line());
    h.typed("5");
    h.key("enter");
    assert_eq!(h.cursor(false), (4, 0));
}

#[test]
fn ac8_without_the_kitty_protocol_ctrl_i_is_tab_and_opens_nothing() {
    let text = thirty();
    let mut h = Harness::with_texts(KeymapName::Meld, &text, &text);
    // A terminal without the protocol sends Tab for ctrl+i.
    h.key("tab");
    assert!(
        !h.status_line().starts_with("line: "),
        "{}",
        h.status_line()
    );
    // Even a ctrl+i that did arrive as such opens nothing while the protocol is off.
    h.event(Event::Key(CtKeyEvent::new(
        CtKey::Char('i'),
        KeyModifiers::CONTROL,
    )));
    assert!(
        !h.status_line().starts_with("line: "),
        "{}",
        h.status_line()
    );
}

#[test]
fn ac8_with_the_kitty_protocol_tab_stays_tab() {
    let text = thirty();
    let mut plain = Harness::with_texts(KeymapName::Meld, &text, &text);
    plain.key("tab");
    let mut h = Harness::with_texts(KeymapName::Meld, &text, &text);
    h.app.set_kitty(true);
    h.key("tab");
    assert!(!h.status_line().starts_with("line:"), "{}", h.status_line());
    assert_eq!(
        h.texts(),
        plain.texts(),
        "tab does what it does without kitty"
    );
    assert_eq!(h.cursor(false), plain.cursor(false));
}

#[test]
fn ac8_the_vim_keymap_has_no_go_to_line_prompt() {
    let text = thirty();
    for kitty in [false, true] {
        let mut h = Harness::with_texts(KeymapName::Vim, &text, &text);
        h.app.set_kitty(kitty);
        for key in ["ctrl+l", "ctrl+i"] {
            h.key(key);
            assert!(
                !h.status_line().starts_with("line:"),
                "kitty {kitty} {key}: {}",
                h.status_line()
            );
        }
    }
}

#[test]
fn ac8_vim_colon_number_goes_to_that_line() {
    let text = thirty();
    let mut h = Harness::with_texts(KeymapName::Vim, &text, &text);
    h.typed(":12");
    h.key("enter");
    assert_eq!(h.cursor(false), (11, 0));
}

#[test]
fn ac8_go_to_line_acts_on_the_focused_pane() {
    let text = thirty();
    for keymap in BOTH {
        let mut h = Harness::with_texts(keymap, &text, &text);
        h.focus(Focus::LeftPane);
        match keymap {
            KeymapName::Vim => h.typed(":7"),
            KeymapName::Meld => {
                h.key("ctrl+l");
                h.typed("7");
            }
        }
        h.key("enter");
        assert_eq!(h.cursor(true), (6, 0), "{keymap:?}");
    }
}

// ---- AC9 ----

#[test]
fn ac9_search_and_go_to_line_change_no_text() {
    let text = thirty();
    for keymap in BOTH {
        for focus in [Focus::LeftPane, Focus::RightPane] {
            let mut h = Harness::new(keymap);
            let before = h.texts();
            h.focus(focus);
            h.find_typing("foo");
            h.key("enter");
            h.key("down");
            h.key("up");
            h.key("esc");
            h.key(h.next_key());
            h.key(h.previous_key());
            assert_eq!(h.texts(), before, "{keymap:?} {focus:?} search");
            assert!(
                !h.unsaved(),
                "{keymap:?} {focus:?} search leaves no unsaved edit"
            );

            let mut h = Harness::with_texts(keymap, &text, &text);
            let before = h.texts();
            h.focus(focus);
            match keymap {
                KeymapName::Vim => h.typed(":9"),
                KeymapName::Meld => {
                    h.key("ctrl+l");
                    h.typed("9");
                }
            }
            h.key("enter");
            assert_eq!(h.texts(), before, "{keymap:?} {focus:?} go to line");
            assert!(!h.unsaved(), "{keymap:?} {focus:?} go to line");
        }
    }
}

// ---- AC10 ----

/// Opens go to line in `keymap`, types `number` and confirms.
fn go_to(h: &mut Harness, number: &str) {
    match h.keymap {
        KeymapName::Vim => h.typed(&format!(":{number}")),
        KeymapName::Meld => {
            h.key("ctrl+l");
            h.typed(number);
        }
    }
    h.key("enter");
}

#[test]
fn ac10_line_zero_goes_to_line_one() {
    let text = thirty();
    for keymap in BOTH {
        let mut h = Harness::with_texts(keymap, &text, &text);
        go_to(&mut h, "10");
        assert_eq!(h.cursor(false), (9, 0), "{keymap:?} away from the top");
        go_to(&mut h, "0");
        assert_eq!(h.cursor(false), (0, 0), "{keymap:?}");
    }
}

#[test]
fn ac10_a_line_past_the_end_goes_to_the_last_line() {
    let text = thirty();
    for keymap in BOTH {
        let mut h = Harness::with_texts(keymap, &text, &text);
        go_to(&mut h, "31");
        assert_eq!(h.cursor(false), (29, 0), "{keymap:?} one past");
        go_to(&mut h, "5");
        go_to(&mut h, "99999999999999999999999999");
        assert_eq!(h.cursor(false), (29, 0), "{keymap:?} beyond a machine word");
    }
}

#[test]
fn ac10_the_meld_prompt_accepts_digits_only() {
    let text = thirty();
    let mut h = Harness::with_texts(KeymapName::Meld, &text, &text);
    h.key("ctrl+l");
    h.typed("1a-2 x");
    assert!(
        h.status_line().starts_with("line: 12"),
        "{}",
        h.status_line()
    );
    assert!(!h.status_line().starts_with("line: 12a"));
    h.key("enter");
    assert_eq!(h.cursor(false), (11, 0));
    assert_eq!(
        h.texts().1,
        text,
        "the letters were not typed into the pane"
    );
}

// ---- AC11 ----

#[test]
fn ac11_a_search_without_matches_says_so() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("zzz");
        h.key("enter");
        assert_eq!(
            h.message().as_deref(),
            Some("no match for zzz"),
            "{keymap:?} in the bar"
        );
    }
}

#[test]
fn ac11_typing_a_pattern_without_matches_says_so() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("fox");
        assert_eq!(
            h.message().as_deref(),
            Some("no match for fox"),
            "{keymap:?} while typing"
        );
        h.key("backspace");
        assert_eq!(h.message(), None, "{keymap:?} `fo` matches again");
        h.key("backspace");
        h.key("backspace");
        assert_eq!(
            h.message(),
            None,
            "{keymap:?} an empty pattern searches nothing"
        );
    }
}

#[test]
fn ac11_next_outside_the_bar_without_matches_says_so() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        let before = h.cursor(false);
        h.search_and_close("zzz");
        h.key(h.next_key());
        assert_eq!(
            h.message().as_deref(),
            Some("no match for zzz"),
            "{keymap:?} next"
        );
        assert!(h.status_line_has("no match for zzz"), "{keymap:?} drawn");
        h.key(h.previous_key());
        assert_eq!(
            h.message().as_deref(),
            Some("no match for zzz"),
            "{keymap:?} previous"
        );
        assert_eq!(h.cursor(false), before, "{keymap:?} the cursor stays");
    }
}

#[test]
fn ac11_the_message_names_the_pattern_typed() {
    for keymap in BOTH {
        let mut h = Harness::new(keymap);
        h.find_typing("Foo!");
        h.key("enter");
        assert_eq!(
            h.message().as_deref(),
            Some("no match for Foo!"),
            "{keymap:?}"
        );
    }
}
