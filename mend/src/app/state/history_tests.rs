//! S086 tests: moving through the history: focus among the five regions, moving the selection
//! with the message following at once and the panes after 100 ms, `enter`, the commit keys, the
//! next page of the walk, hiding the navigator and the details, the review keys in the read-only
//! panes, the mouse, the keys overlay's History topic, the hints and `refresh` (AC1 to AC11;
//! D036, D037, D046, D050, D070, D076).
//!
//! The application is built as `mend --log` builds it, over a throwaway repository, and driven
//! with key and mouse events; time is the test's own clock. A repository holds the environment
//! lock, so a test drops one application before it starts another. A commit's files are read by a real
//! loader on a worker thread, so a test waits for them by polling again, never by sleeping.
//!
//! The standard history, newest first (the walk's order), at 120 x 40:
//!
//! | index | subject | files (git's order) | message body |
//! |-------|---------|---------------------|--------------|
//! | 0 | `last`    | `a.txt`                  | `body 01` to `body 30` |
//! | 1 | `tidy`    | `f.txt`                  | `body of tidy` |
//! | 2 | `third`   | `a.txt`, `b.txt`, `f.txt`| `body of third` |
//! | 3 | `add a`   | `a.txt`                  | |
//! | 4 | `initial` | `f.txt`                  | |
//!
//! `a.txt` has 30 lines `a line 1` to `a line 30`; commit 0 changes its lines 3 and 25 (rows 2
//! and 24 when counted from 0), so its first change is on row 2 and its second on row 24.
//!
//! At 120 x 40 the sidebar takes 30 columns, the navigator 13 rows (33% of 40) below the panes
//! from row 26 and 90 columns, the list the first 45 and the message panel the other 45. At
//! 120 x 20 the navigator takes 6 rows, 4 inside its borders, so five commits do not fit.

use std::cell::Cell;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crossterm::event::{
    Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use mend_core::config::{Config, KeymapName};
use mend_core::git::{CommitWalk, GitRunner, list_commit_files};
use mend_core::keymap::{Action, Focus, KeyCode, KeySequence};
use mend_core::review::ReviewModel;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use super::{App, Clock, HistoryRun, Look, Setup, SideNames};
use crate::app::clipboard::Clipboard;
use crate::app::clipboard::tests::{FakeSystem, FakeTerminal};
use crate::app::loader::GitLoader;
use crate::app::test_repo::Repo;
use crate::ui::navigator::split_width;

mod cut_short;
mod filter;

const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

/// How long a test waits for a worker before it fails: far beyond any read, it only keeps a
/// regression from hanging the suite.
const DEADLINE: Duration = Duration::from_secs(5);

/// How many polls a test makes to be sure that something does not happen.
const QUIET_POLLS: usize = 300;

/// A clock the test moves by hand.
struct TestClock(Rc<Cell<Duration>>);

impl Clock for TestClock {
    fn now(&self) -> Duration {
        self.0.get()
    }
}

/// The keys of an action in each keymap, in the notation of S031 (D036, D055, D076).
struct Keys {
    next_commit: &'static str,
    previous_commit: &'static str,
    toggle_navigator: &'static str,
    focus_next: &'static str,
    focus_previous: &'static str,
    toggle_sidebar: &'static str,
    next_file: &'static str,
    previous_file: &'static str,
    next_change: &'static str,
}

impl Keys {
    fn of(keymap: KeymapName) -> Keys {
        match keymap {
            KeymapName::Meld => Keys {
                next_commit: "ctrl+shift+down",
                previous_commit: "ctrl+shift+up",
                toggle_navigator: "ctrl+shift+b",
                focus_next: "ctrl+o",
                focus_previous: "ctrl+shift+o",
                toggle_sidebar: "ctrl+b",
                next_file: "alt+shift+down",
                previous_file: "alt+shift+up",
                next_change: "alt+down",
            },
            KeymapName::Vim => Keys {
                next_commit: "] l",
                previous_commit: "[ l",
                toggle_navigator: "_",
                focus_next: "ctrl+w w",
                focus_previous: "ctrl+w shift+w",
                toggle_sidebar: "-",
                next_file: "] f",
                previous_file: "[ f",
                next_change: "] c",
            },
        }
    }
}

/// A crossterm key event for a key of the configuration notation, as a terminal sends it.
fn terminal_key(key: mend_core::keymap::KeyEvent) -> Event {
    let mut modifiers = KeyModifiers::NONE;
    if key.modifiers.ctrl {
        modifiers |= KeyModifiers::CONTROL;
    }
    if key.modifiers.alt {
        modifiers |= KeyModifiers::ALT;
    }
    if key.modifiers.shift {
        modifiers |= KeyModifiers::SHIFT;
    }
    let code = match key.code {
        KeyCode::Char(c) if key.modifiers.shift => CtKey::Char(c.to_ascii_uppercase()),
        KeyCode::Char(c) => CtKey::Char(c),
        KeyCode::Up => CtKey::Up,
        KeyCode::Down => CtKey::Down,
        KeyCode::Left => CtKey::Left,
        KeyCode::Right => CtKey::Right,
        KeyCode::Home => CtKey::Home,
        KeyCode::End => CtKey::End,
        KeyCode::Enter => CtKey::Enter,
        KeyCode::Esc => CtKey::Esc,
        KeyCode::Tab => CtKey::Tab,
        KeyCode::Backspace => CtKey::Backspace,
        other => panic!("test helper has no terminal key for {other:?}"),
    };
    Event::Key(CtKeyEvent::new(code, modifiers))
}

/// The standard history in `repo`, whose first commit is `initial` (see the module docs).
fn standard_history(repo: &Repo) {
    let a: String = (1..=30).map(|n| format!("a line {n}\n")).collect();
    repo.write("a.txt", &a);
    repo.git(&["add", "a.txt"]);
    repo.git(&["commit", "-q", "-m", "add a"]);

    repo.write("a.txt", &a.replace("a line 1\n", "A LINE 1\n"));
    repo.write("b.txt", "b\n");
    repo.write("f.txt", "base\nmore\n");
    repo.git(&["add", "a.txt", "b.txt", "f.txt"]);
    repo.git(&["commit", "-q", "-m", "third", "-m", "body of third"]);

    repo.write("f.txt", "base\nmore\nend\n");
    repo.git(&["add", "f.txt"]);
    repo.git(&["commit", "-q", "-m", "tidy", "-m", "body of tidy"]);

    let edited = a
        .replace("a line 1\n", "A LINE 1\n")
        .replace("a line 3\n", "a line 3 EDITED\n")
        .replace("a line 25\n", "a line 25 EDITED\n");
    repo.write("a.txt", &edited);
    let body: Vec<String> = (1..=30).map(|n| format!("body {n:02}")).collect();
    repo.git(&["add", "a.txt"]);
    repo.git(&["commit", "-q", "-m", "last", "-m", &body.join("\n")]);
}

/// `count` more commits on `main`, each changing `f.txt`, made at once with `git fast-import`;
/// their subjects are `record 1` to `record <count>`.
fn long_history(repo: &Repo, count: usize) {
    let mut stream = String::new();
    for n in 1..=count {
        let message = format!("record {n}");
        let content = format!("base\nrecord {n}\n");
        stream.push_str("commit refs/heads/main\n");
        stream.push_str(&format!(
            "committer Test Committer <committer@example.com> {} +0000\n",
            1_767_225_600 + n
        ));
        stream.push_str(&format!("data {}\n{message}\n", message.len()));
        if n == 1 {
            stream.push_str("from refs/heads/main^0\n");
        }
        stream.push_str(&format!(
            "M 100644 inline f.txt\ndata {}\n{content}\n",
            content.len()
        ));
    }
    let mut child = Command::new("git")
        .current_dir(repo.root())
        .args(["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("spawn git fast-import");
    std::io::Write::write_all(&mut child.stdin.take().expect("stdin"), stream.as_bytes())
        .expect("feed fast-import");
    assert!(child.wait().expect("fast-import ends").success());
    repo.git(&["reset", "-q", "--hard", "main"]);
}

/// History mode over a throwaway repository, as `mend --log` starts it.
struct Fx {
    /// A `git` on `PATH` that stalls or delays the walk, for the tests of S091; it is dropped
    /// before `repo`, which holds the environment lock its `PATH` change needs.
    wrap: Option<cut_short::WrapGit>,
    repo: Repo,
    app: App,
    keymap: KeymapName,
    size: (u16, u16),
    clock: Rc<Cell<Duration>>,
    /// The short ids of the standard history, newest first.
    shorts: Vec<String>,
    /// The walk the first page came from, until [`Fx::walking`] gives it to the application.
    walk: Option<(CommitWalk, GitRunner)>,
}

impl Fx {
    /// The standard history at `width` x `height`.
    fn new(keymap: KeymapName, width: u16, height: u16) -> Fx {
        let repo = Repo::new();
        standard_history(&repo);
        Fx::over(repo, keymap, width, height)
    }

    /// History mode on the repository `repo`, walking from `HEAD`.
    fn over(repo: Repo, keymap: KeymapName, width: u16, height: u16) -> Fx {
        Fx::over_with(repo, keymap, width, height, None, None)
    }

    /// As [`Fx::over`], the walk's runner with `timeout` when given, and `wrap` kept until the
    /// application is dropped.
    fn over_with(
        repo: Repo,
        keymap: KeymapName,
        width: u16,
        height: u16,
        timeout: Option<Duration>,
        wrap: Option<cut_short::WrapGit>,
    ) -> Fx {
        let shorts = repo
            .git(&["log", "--format=%h"])
            .lines()
            .map(str::to_string)
            .collect();
        let runner = match timeout {
            Some(timeout) => GitRunner::new(repo.root()).with_timeout(timeout),
            None => GitRunner::new(repo.root()),
        };
        let mut walk = CommitWalk::new(None, &[]);
        let page = walk.next_page(&runner).expect("the first page");
        let files = list_commit_files(&runner, &page.commits[0], &[]).expect("the first files");
        let entries: Vec<_> = files.files.iter().map(|file| file.file.clone()).collect();
        let mut model = ReviewModel::new();
        model.refresh(&entries, &[], &[], &[]);
        let loader = GitLoader::for_commit(files.files, GitRunner::new(repo.root()))
            .expect("the loader starts");
        let config = Config {
            keymap,
            ..Config::default()
        };
        let look = Look {
            sides: SideNames {
                left: String::new(),
                right: String::new(),
            },
            ..Look::default()
        };
        let mut app = App::new(Setup {
            config,
            model,
            loader: Box::new(loader),
            size: (width, height),
            look,
        });
        let clock = Rc::new(Cell::new(Duration::ZERO));
        app.set_clock(Box::new(TestClock(Rc::clone(&clock))));
        app.set_history(HistoryRun {
            commits: page.commits,
            more: page.more,
        });
        let mut fx = Fx {
            wrap,
            repo,
            app,
            keymap,
            size: (width, height),
            clock,
            shorts,
            walk: Some((walk, runner)),
        };
        fx.wait_panes(0);
        fx
    }

    /// The application knows its walk, as `mend --log` tells it: it reads on, lists a commit's
    /// files when its selection rests and refreshes. The tests that do not call this one check
    /// what does not depend on reading anything more.
    fn walking(mut self) -> Fx {
        let (walk, runner) = self.walk.take().expect("the walk is given once");
        let root = GitRunner::new(self.repo.root());
        self.app.set_walk(walk, runner, root, None, Vec::new());
        self
    }

    /// As [`Fx::walking`], the walk started with the `git log` argument `range`.
    fn walking_range(mut self, range: &str) -> Fx {
        let (walk, runner) = self.walk.take().expect("the walk is given once");
        let root = GitRunner::new(self.repo.root());
        self.app
            .set_walk(walk, runner, root, Some(range.to_string()), Vec::new());
        self
    }

    /// The application after one event, which the loop's `poll` follows.
    fn event(&mut self, event: Event) {
        self.app.handle(event);
        self.app.poll();
    }

    /// Presses the keys of `notation`, one after the other.
    fn keys(&mut self, notation: &str) {
        let sequence = KeySequence::parse(notation).expect("test notation is valid");
        for key in sequence.events() {
            self.event(terminal_key(*key));
        }
    }

    /// Types `text`, one printable key per character.
    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.event(Event::Key(CtKeyEvent::new(
                CtKey::Char(c),
                KeyModifiers::NONE,
            )));
        }
    }

    fn mouse(&mut self, kind: MouseEventKind, column: u16, row: u16) {
        self.event(Event::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }));
    }

    fn click(&mut self, column: u16, row: u16) {
        self.mouse(MouseEventKind::Down(MouseButton::Left), column, row);
    }

    /// Moves the test's clock on by `millis`.
    fn advance(&mut self, millis: u64) {
        self.clock
            .set(self.clock.get() + Duration::from_millis(millis));
        self.app.poll();
    }

    /// Polls until `done` holds; fails after [`DEADLINE`].
    fn wait(&mut self, what: &str, done: impl Fn(&mut Fx) -> bool) {
        let deadline = Instant::now() + DEADLINE;
        while Instant::now() < deadline {
            self.app.poll();
            if done(self) {
                return;
            }
            std::thread::yield_now();
        }
        panic!(
            "{what} did not happen within {DEADLINE:?}:\n{}",
            self.rows().join("\n")
        );
    }

    /// Polls [`QUIET_POLLS`] times, so that a read that is going to happen has happened.
    fn quiet(&mut self) {
        for _ in 0..QUIET_POLLS {
            self.app.poll();
            std::thread::yield_now();
        }
    }

    fn buffer(&mut self) -> Buffer {
        let area = Rect::new(0, 0, self.size.0, self.size.1);
        let mut buf = Buffer::empty(area);
        self.app.render(&mut buf);
        buf
    }

    /// The text of `buf` between the columns `from` and `to` of `row`, trailing blanks removed.
    fn text(buf: &Buffer, row: u16, from: u16, to: u16) -> String {
        let text: String = (from..to).map(|x| buf[(x, row)].symbol()).collect();
        text.trim_end().to_string()
    }

    /// The rendered screen, one string per row.
    fn rows(&mut self) -> Vec<String> {
        let buf = self.buffer();
        (0..self.size.1)
            .map(|y| Fx::text(&buf, y, 0, self.size.0))
            .collect()
    }

    fn status(&mut self) -> String {
        self.rows().pop().unwrap_or_default()
    }

    fn contains(&mut self, text: &str) -> bool {
        self.rows().iter().any(|row| row.contains(text))
    }

    /// The navigator's area; panics when it is hidden.
    fn nav(&self) -> Rect {
        self.app.layout().navigator.expect("the navigator is shown")
    }

    /// The commit list's rows inside its borders.
    fn list_rows(&mut self) -> Vec<String> {
        let nav = self.nav();
        let (list, _) = split_width(nav.width);
        let buf = self.buffer();
        (nav.y + 1..nav.bottom() - 1)
            .map(|y| Fx::text(&buf, y, nav.x + 1, nav.x + list - 1))
            .collect()
    }

    /// The message panel's rows inside its borders.
    fn message_rows(&mut self) -> Vec<String> {
        let nav = self.nav();
        let (list, _) = split_width(nav.width);
        let buf = self.buffer();
        (nav.y + 1..nav.bottom() - 1)
            .map(|y| Fx::text(&buf, y, nav.x + list + 1, nav.right() - 1))
            .collect()
    }

    /// The sidebar's rows inside its borders.
    fn sidebar_rows(&mut self) -> Vec<String> {
        let sidebar = self.app.layout().sidebar.expect("the sidebar is shown");
        let buf = self.buffer();
        (sidebar.y + 1..sidebar.bottom() - 1)
            .map(|y| Fx::text(&buf, y, sidebar.x + 1, sidebar.right() - 1))
            .collect()
    }

    /// The right pane's title row, from its first column.
    fn right_title(&mut self) -> String {
        let right = self.app.layout().right;
        let buf = self.buffer();
        Fx::text(&buf, 0, right.x, right.right())
    }

    /// Whether the panes show the commit at `index` of the standard history: the right pane is
    /// titled by its short id.
    fn panes_show(&mut self, index: usize) -> bool {
        let id = self.shorts[index].clone();
        self.right_title().contains(&format!("{id}:"))
    }

    /// Waits until the panes show the commit at `index` of the standard history.
    fn wait_panes(&mut self, index: usize) {
        self.wait(&format!("the panes showing commit {index}"), |fx| {
            fx.panes_show(index)
        });
    }

    /// Moves the selection to `index` of the standard history with `down` in the commit list and
    /// lets it rest, so that the panes show it.
    fn select(&mut self, index: usize) {
        self.focus_commit_list();
        for _ in 0..index {
            self.keys("down");
        }
        self.advance(100);
        self.wait_panes(index);
    }

    /// Focuses the commit list.
    fn focus_commit_list(&mut self) {
        self.focus_region(Focus::CommitList);
    }

    /// Gives the focus to `region` directly, so that a test of another criterion does not depend
    /// on the order of focus-next (AC1 tests that order with the keys).
    fn focus_region(&mut self, region: Focus) {
        self.app.set_focus(region);
    }

    /// `commit i/n` of the status line, such as `commit 2/5`.
    fn commit_counter(&mut self) -> String {
        let status = self.status();
        let start = status
            .find("commit ")
            .unwrap_or_else(|| panic!("no counter: {status:?}"));
        status[start..]
            .split(" \u{b7} ")
            .next()
            .unwrap_or_default()
            .to_string()
    }

    /// `refresh` in the keymap's own way.
    fn refresh(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+r"),
            KeymapName::Vim => {
                self.typed(":e");
                self.keys("enter");
            }
        }
    }
}

// ---- AC1: focus among the five regions ----

#[test]
fn ac1_focus_moves_sidebar_commit_list_message_left_right_and_wraps() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        let keys = Keys::of(keymap);
        assert_eq!(fx.app.focus(), Focus::RightPane, "{keymap:?}");
        let order = [
            Focus::Sidebar,
            Focus::CommitList,
            Focus::MessagePanel,
            Focus::LeftPane,
            Focus::RightPane,
        ];
        for region in order {
            fx.keys(keys.focus_next);
            assert_eq!(fx.app.focus(), region, "{keymap:?} forward");
        }
        for region in [
            Focus::LeftPane,
            Focus::MessagePanel,
            Focus::CommitList,
            Focus::Sidebar,
            Focus::RightPane,
        ] {
            fx.keys(keys.focus_previous);
            assert_eq!(fx.app.focus(), region, "{keymap:?} backward");
        }
    }
}

#[test]
fn ac1_a_hidden_sidebar_is_skipped() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        let keys = Keys::of(keymap);
        fx.keys(keys.toggle_sidebar);
        fx.keys(keys.focus_next);
        assert_eq!(fx.app.focus(), Focus::CommitList, "{keymap:?}");
        fx.keys(keys.focus_previous);
        assert_eq!(fx.app.focus(), Focus::RightPane, "{keymap:?}");
        fx.keys(keys.focus_next);
        fx.keys(keys.focus_next);
        fx.keys(keys.focus_next);
        fx.keys(keys.focus_next);
        assert_eq!(fx.app.focus(), Focus::RightPane, "{keymap:?} wraps");
    }
}

#[test]
fn ac1_a_hidden_navigator_is_skipped() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        let keys = Keys::of(keymap);
        fx.keys(keys.toggle_navigator);
        assert!(fx.app.layout().navigator.is_none(), "{keymap:?}");
        fx.keys(keys.focus_next);
        assert_eq!(fx.app.focus(), Focus::Sidebar, "{keymap:?}");
        fx.keys(keys.focus_next);
        assert_eq!(fx.app.focus(), Focus::LeftPane, "{keymap:?}");
        fx.keys(keys.focus_previous);
        fx.keys(keys.focus_previous);
        assert_eq!(fx.app.focus(), Focus::RightPane, "{keymap:?}");
    }
}

/// The style of the border's top left corner at `column`, `row`.
fn corner(buf: &Buffer, column: u16, row: u16) -> (Modifier, ratatui::style::Color) {
    let cell = &buf[(column, row)];
    (cell.modifier, cell.fg)
}

#[test]
fn ac1_a_focused_panel_has_a_focused_pane_border() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        let nav = fx.nav();
        let (list_width, _) = split_width(nav.width);
        let left = fx.app.layout().left;
        // A focused pane's border, and an unfocused one's.
        fx.focus_region(Focus::LeftPane);
        let buf = fx.buffer();
        let focused = corner(&buf, left.x, left.y);
        fx.focus_region(Focus::RightPane);
        let buf = fx.buffer();
        let unfocused = corner(&buf, left.x, left.y);
        assert_ne!(focused, unfocused, "{keymap:?}: panes differ with focus");
        for (region, column) in [
            (Focus::CommitList, nav.x),
            (Focus::MessagePanel, nav.x + list_width),
        ] {
            fx.focus_region(region);
            let buf = fx.buffer();
            assert_eq!(
                corner(&buf, column, nav.y),
                focused,
                "{keymap:?} {region:?}"
            );
            let other = if region == Focus::CommitList {
                nav.x + list_width
            } else {
                nav.x
            };
            assert_eq!(
                corner(&buf, other, nav.y),
                unfocused,
                "{keymap:?} {region:?}: the other panel is not focused"
            );
        }
        fx.focus_region(Focus::RightPane);
        let buf = fx.buffer();
        assert_eq!(corner(&buf, nav.x, nav.y), unfocused, "{keymap:?}");
        assert_eq!(
            corner(&buf, nav.x + list_width, nav.y),
            unfocused,
            "{keymap:?}"
        );
    }
}

// ---- AC2: the commit list and the message panel ----

#[test]
fn ac2_the_sidebar_keys_move_the_selection_of_the_commit_list() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        fx.focus_commit_list();
        assert_eq!(fx.commit_counter(), "commit 1/5", "{keymap:?}");
        fx.keys("down");
        assert_eq!(fx.commit_counter(), "commit 2/5", "{keymap:?}");
        fx.keys("down");
        fx.keys("up");
        assert_eq!(fx.commit_counter(), "commit 2/5", "{keymap:?}");
        fx.keys("end");
        assert_eq!(fx.commit_counter(), "commit 5/5", "{keymap:?}");
        fx.keys("down");
        assert_eq!(
            fx.commit_counter(),
            "commit 5/5",
            "{keymap:?} stops at the end"
        );
        fx.keys("home");
        assert_eq!(fx.commit_counter(), "commit 1/5", "{keymap:?}");
        fx.keys("up");
        assert_eq!(
            fx.commit_counter(),
            "commit 1/5",
            "{keymap:?} stops at the start"
        );
        fx.keys("j");
        fx.keys("j");
        fx.keys("k");
        assert_eq!(fx.commit_counter(), "commit 2/5", "{keymap:?} j and k");
        fx.keys("G");
        assert_eq!(fx.commit_counter(), "commit 5/5", "{keymap:?} G");
    }
}

#[test]
fn ac2_the_message_panel_shows_the_selected_commit_at_once() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        fx.focus_commit_list();
        fx.keys("down");
        // No time has passed: the panes still show the first commit, the message the second.
        let message = fx.message_rows();
        assert_eq!(message[0], "tidy", "{keymap:?}: {message:?}");
        assert!(
            message.iter().any(|row| row == "body of tidy"),
            "{keymap:?}: {message:?}"
        );
        assert!(fx.panes_show(0), "{keymap:?}: the panes wait");
        fx.keys("down");
        let message = fx.message_rows();
        assert_eq!(message[0], "third", "{keymap:?}: {message:?}");
        assert!(
            message.iter().any(|row| row == "body of third"),
            "{keymap:?}"
        );
    }
}

#[test]
fn ac2_the_message_panel_shows_the_details_of_the_selected_commit() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40);
    fx.focus_commit_list();
    fx.keys("down");
    let message = fx.message_rows().join("\n");
    assert!(message.contains("author Test Author"), "{message}");
    // The details are of the second commit: its parent is the third.
    let parent = fx.repo.git(&["rev-parse", "--short", "HEAD~2"]);
    assert!(message.contains(&format!("parent {parent}")), "{message}");
}

#[test]
fn ac2_the_selection_stays_in_view() {
    for keymap in BOTH {
        // 120 x 20: the list has four rows for five commits.
        let mut fx = Fx::new(keymap, 120, 20);
        fx.focus_commit_list();
        assert_eq!(
            fx.list_rows(),
            ["last", "tidy", "third", "add a"],
            "{keymap:?}"
        );
        fx.keys("end");
        assert_eq!(
            fx.list_rows(),
            ["tidy", "third", "add a", "initial"],
            "{keymap:?}: the last commit is in view"
        );
        fx.keys("home");
        assert_eq!(
            fx.list_rows(),
            ["last", "tidy", "third", "add a"],
            "{keymap:?}"
        );
        for _ in 0..4 {
            fx.keys("down");
        }
        assert_eq!(
            fx.list_rows(),
            ["tidy", "third", "add a", "initial"],
            "{keymap:?}: moving down one row at a time"
        );
        fx.keys("up");
        fx.keys("up");
        fx.keys("up");
        assert_eq!(
            fx.list_rows(),
            ["tidy", "third", "add a", "initial"],
            "{keymap:?}: the selection is still in view"
        );
        fx.keys("up");
        assert_eq!(
            fx.list_rows(),
            ["last", "tidy", "third", "add a"],
            "{keymap:?}: moving up past the first row"
        );
    }
}

#[test]
fn ac2_the_same_keys_scroll_the_message_in_the_message_panel() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        fx.focus_region(Focus::MessagePanel);
        assert_eq!(fx.message_rows()[0], "last", "{keymap:?}");
        fx.keys("down");
        assert_eq!(fx.message_rows()[0], "", "{keymap:?}");
        fx.keys("down");
        assert_eq!(fx.message_rows()[0], "body 01", "{keymap:?}");
        fx.keys("up");
        assert_eq!(fx.message_rows()[0], "", "{keymap:?}");
        fx.keys("end");
        let rows = fx.message_rows();
        // The details keep their rows at the bottom, the rule right above them (S098); the
        // message fills the rest, its last line (`body 30`, the 32nd row of the message) on the
        // last of them.
        let details = rows
            .iter()
            .position(|row| row.starts_with("commit "))
            .expect("the details are shown");
        let visible = details - 1;
        assert!(
            rows[visible].chars().all(|c| c == '─'),
            "{keymap:?}: {rows:?}"
        );
        assert_eq!(
            rows[0],
            format!("body {:02}", 31 - visible),
            "{keymap:?}: {rows:?}"
        );
        assert!(
            rows.iter().any(|row| row == "body 30"),
            "{keymap:?}: {rows:?}"
        );
        fx.keys("home");
        assert_eq!(fx.message_rows()[0], "last", "{keymap:?}");
        // The selection did not move.
        assert_eq!(fx.commit_counter(), "commit 1/5", "{keymap:?}");
    }
}

#[test]
fn ac2_scrolling_the_message_leaves_the_details_at_the_bottom() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40);
    fx.focus_region(Focus::MessagePanel);
    let before = fx.message_rows();
    let details_at = before
        .iter()
        .position(|row| row.starts_with("commit "))
        .expect("the details are shown");
    fx.keys("end");
    let after = fx.message_rows();
    assert_ne!(after[0], before[0], "the message scrolled: {after:?}");
    assert_eq!(after[details_at..], before[details_at..]);
}

// ---- AC3: the panes follow once the selection rests ----

#[test]
fn ac3_the_panes_show_the_commit_once_the_selection_rested_for_100_ms() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40).walking();
        fx.focus_commit_list();
        // Three quick moves: the message shows the fourth commit, the panes the first.
        fx.keys("down");
        fx.advance(10);
        fx.keys("down");
        fx.advance(10);
        fx.keys("down");
        assert_eq!(fx.message_rows()[0], "add a", "{keymap:?}");
        fx.advance(99);
        fx.quiet();
        assert!(fx.panes_show(0), "{keymap:?}: 99 ms after the last move");
        assert!(!fx.panes_show(3), "{keymap:?}");
        assert!(
            !fx.sidebar_rows().iter().any(|row| row.contains("b.txt")),
            "{keymap:?}: the sidebar waits too"
        );
        fx.advance(2);
        fx.wait_panes(3);
        // Nothing of the commits passed on the way was ever shown.
        assert!(!fx.panes_show(1) && !fx.panes_show(2), "{keymap:?}");
    }
}

#[test]
fn ac3_the_sidebar_shows_the_files_of_the_commit_once_it_rested() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40).walking();
    fx.focus_commit_list();
    fx.keys("down");
    fx.keys("down");
    assert_eq!(
        fx.sidebar_rows()
            .iter()
            .filter(|r| r.contains(".txt"))
            .count(),
        1
    );
    fx.advance(100);
    fx.wait("the files of the third commit", |fx| {
        fx.sidebar_rows().iter().any(|row| row.contains("b.txt"))
    });
    let rows = fx.sidebar_rows();
    for file in ["a.txt", "b.txt", "f.txt"] {
        assert!(
            rows.iter().any(|row| row.contains(file)),
            "{file} in {rows:?}"
        );
    }
}

#[test]
fn ac3_each_move_restarts_the_wait() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40).walking();
    fx.focus_commit_list();
    fx.keys("down");
    fx.advance(60);
    fx.keys("down");
    fx.advance(60);
    // 120 ms after the first move, 60 after the second.
    fx.quiet();
    assert!(fx.panes_show(0), "60 ms after the last move");
    fx.advance(41);
    fx.wait_panes(2);
}

#[test]
fn ac3_the_panes_show_the_first_file_on_its_first_change() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40).walking();
    fx.select(2);
    assert!(fx.right_title().contains(":a.txt"), "{}", fx.right_title());
    assert_eq!(fx.app.open_path(), Some(PathBuf::from("a.txt")));
    assert!(fx.status().contains("file 1/3"), "{}", fx.status());
    assert!(fx.status().contains("change 1/"), "{}", fx.status());
}

#[test]
fn ac3_a_commit_whose_files_cannot_be_listed_leaves_the_shown_one_and_is_tried_again() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40);
    let (walk, _) = fx.walk.take().expect("the walk is given once");
    // Runners in a folder that does not exist yet: every git command fails until it does.
    let later = fx.repo.root().with_file_name("later");
    let runner = GitRunner::new(&later);
    fx.app
        .set_walk(walk, runner.clone(), runner, None, Vec::new());
    fx.focus_commit_list();
    fx.keys("down");
    fx.advance(100);
    fx.wait("the listing to fail", |fx| fx.status().contains("os error"));
    // The sidebar and the panes still show the first commit, under its own names.
    assert!(fx.panes_show(0), "{}", fx.right_title());
    let sidebar = fx.sidebar_rows();
    assert!(
        sidebar.iter().any(|row| row.contains("a.txt")),
        "{sidebar:?}"
    );
    assert!(
        !sidebar.iter().any(|row| row.contains("f.txt")),
        "{sidebar:?}"
    );
    // Once git can run, the same commit selected again is listed again.
    std::os::unix::fs::symlink(fx.repo.root(), &later).expect("link the repository");
    fx.keys("up");
    fx.keys("down");
    fx.advance(100);
    fx.wait_panes(1);
}

// ---- AC4: enter ----

#[test]
fn ac4_enter_in_the_commit_list_moves_the_focus_to_the_right_pane() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        fx.focus_commit_list();
        fx.keys("down");
        fx.keys("enter");
        assert_eq!(fx.app.focus(), Focus::RightPane, "{keymap:?}");
        // The selection is kept.
        assert_eq!(fx.commit_counter(), "commit 2/5", "{keymap:?}");
    }
}

// ---- AC5: next-commit and previous-commit ----

#[test]
fn ac5_next_commit_shows_the_next_commit_with_its_first_file_at_once() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40).walking();
        let keys = Keys::of(keymap);
        assert_eq!(fx.app.focus(), Focus::RightPane);
        fx.keys(keys.next_commit);
        // At once: no time passed, and the message and the counter follow.
        assert_eq!(fx.commit_counter(), "commit 2/5", "{keymap:?}");
        assert_eq!(fx.message_rows()[0], "tidy", "{keymap:?}");
        fx.wait_panes(1);
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("f.txt")),
            "{keymap:?}"
        );
        fx.keys(keys.next_commit);
        fx.wait_panes(2);
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("a.txt")),
            "{keymap:?}"
        );
        fx.keys(keys.previous_commit);
        fx.wait_panes(1);
        assert_eq!(fx.commit_counter(), "commit 2/5", "{keymap:?}");
    }
}

#[test]
fn ac5_the_commit_keys_work_from_every_region() {
    for keymap in BOTH {
        let keys = Keys::of(keymap);
        for region in [
            Focus::Sidebar,
            Focus::CommitList,
            Focus::MessagePanel,
            Focus::LeftPane,
            Focus::RightPane,
        ] {
            let mut fx = Fx::new(keymap, 120, 40);
            fx.focus_region(region);
            fx.keys(keys.next_commit);
            assert_eq!(fx.commit_counter(), "commit 2/5", "{keymap:?} {region:?}");
            assert_eq!(fx.message_rows()[0], "tidy", "{keymap:?} {region:?}");
            fx.keys(keys.previous_commit);
            assert_eq!(fx.commit_counter(), "commit 1/5", "{keymap:?} {region:?}");
            assert_eq!(fx.message_rows()[0], "last", "{keymap:?} {region:?}");
        }
    }
}

#[test]
fn ac5_the_status_line_says_where_the_commits_end() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        let keys = Keys::of(keymap);
        fx.keys(keys.previous_commit);
        assert!(
            fx.status().contains("first commit"),
            "{keymap:?}: {}",
            fx.status()
        );
        assert_eq!(fx.commit_counter(), "commit 1/5", "{keymap:?}");
        for _ in 0..4 {
            fx.keys(keys.next_commit);
        }
        assert_eq!(fx.commit_counter(), "commit 5/5", "{keymap:?}");
        fx.keys(keys.next_commit);
        assert!(
            fx.status().contains("last commit"),
            "{keymap:?}: {}",
            fx.status()
        );
        assert_eq!(fx.commit_counter(), "commit 5/5", "{keymap:?}");
    }
}

#[test]
fn ac5_next_commit_at_the_end_of_a_loaded_page_with_more_says_nothing() {
    // The walk is not given: the next page never comes, the loaded page's end stays where it is.
    let mut fx = long_repo_fx(KeymapName::Meld);
    fx.focus_commit_list();
    fx.keys("end");
    assert_eq!(fx.commit_counter(), "commit 500/500+");
    fx.keys("ctrl+shift+down");
    assert_eq!(fx.commit_counter(), "commit 500/500+");
    assert!(!fx.status().contains("last commit"), "{}", fx.status());
}

// ---- AC6: the next page of the walk ----

/// The long history: 560 `record` commits over the initial one, so 561 commits in two pages of
/// 500 and 61.
fn long_fx(keymap: KeymapName) -> Fx {
    long_repo_fx(keymap).walking()
}

/// The long history, the application not knowing its walk.
fn long_repo_fx(keymap: KeymapName) -> Fx {
    let repo = Repo::new();
    long_history(&repo, 560);
    Fx::over(repo, keymap, 120, 40)
}

#[test]
fn ac6_the_first_page_leaves_more_to_load() {
    let mut fx = long_repo_fx(KeymapName::Meld);
    assert_eq!(fx.commit_counter(), "commit 1/500+");
}

#[test]
fn ac6_the_next_page_is_read_when_the_selection_nears_the_end_without_blocking() {
    for keymap in BOTH {
        let mut fx = long_fx(keymap);
        fx.focus_commit_list();
        fx.keys("end");
        // The key returned before the page was read: the screen shows what is loaded.
        assert_eq!(fx.commit_counter(), "commit 500/500+", "{keymap:?}");
        fx.wait("the next page", |fx| {
            fx.commit_counter() == "commit 500/561"
        });
        // The walk is read to its end: no `+`.
        assert!(!fx.status().contains("561+"), "{keymap:?}: {}", fx.status());
        fx.keys("end");
        assert_eq!(fx.commit_counter(), "commit 561/561", "{keymap:?}");
        assert_eq!(
            fx.list_rows().last().map(String::as_str),
            Some("initial"),
            "{keymap:?}"
        );
    }
}

#[test]
fn ac6_the_page_is_read_as_the_selection_comes_within_50_commits_of_the_end() {
    let mut fx = long_fx(KeymapName::Meld);
    fx.focus_commit_list();
    for _ in 0..399 {
        fx.keys("down");
    }
    fx.quiet();
    assert_eq!(fx.commit_counter(), "commit 400/500+", "100 from the end");
    for _ in 0..80 {
        fx.keys("down");
    }
    fx.wait("the next page", |fx| {
        fx.commit_counter() == "commit 480/561"
    });
}

#[test]
fn ac6_far_from_the_end_nothing_more_is_read() {
    let mut fx = long_fx(KeymapName::Meld);
    fx.focus_commit_list();
    for _ in 0..300 {
        fx.keys("down");
    }
    fx.quiet();
    assert_eq!(fx.commit_counter(), "commit 301/500+");
}

#[test]
fn ac6_next_commit_reads_the_next_page_too() {
    let mut fx = long_fx(KeymapName::Meld);
    fx.focus_commit_list();
    fx.keys("end");
    fx.wait("the next page", |fx| {
        fx.commit_counter() == "commit 500/561"
    });
    fx.keys("ctrl+shift+down");
    assert_eq!(fx.commit_counter(), "commit 501/561");
}

// ---- AC7: hiding the navigator and the details ----

#[test]
fn ac7_toggle_navigator_hides_and_shows_the_navigator() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        let keys = Keys::of(keymap);
        let panes = fx.app.layout().right.height;
        assert_eq!(panes, 26, "{keymap:?}");
        fx.keys(keys.toggle_navigator);
        assert!(fx.app.layout().navigator.is_none(), "{keymap:?}");
        assert_eq!(
            fx.app.layout().right.height,
            39,
            "{keymap:?}: the panes take its rows"
        );
        assert!(!fx.contains("body of"), "{keymap:?}");
        fx.keys(keys.toggle_navigator);
        assert!(fx.app.layout().navigator.is_some(), "{keymap:?}");
        assert_eq!(fx.app.layout().right.height, panes, "{keymap:?}");
    }
}

#[test]
fn ac7_toggle_navigator_works_from_every_region() {
    for keymap in BOTH {
        let keys = Keys::of(keymap);
        for region in [
            Focus::Sidebar,
            Focus::CommitList,
            Focus::MessagePanel,
            Focus::LeftPane,
            Focus::RightPane,
        ] {
            let mut fx = Fx::new(keymap, 120, 40);
            fx.focus_region(region);
            fx.keys(keys.toggle_navigator);
            assert!(fx.app.layout().navigator.is_none(), "{keymap:?} {region:?}");
        }
    }
}

#[test]
fn ac7_focus_in_a_hidden_panel_moves_to_the_right_pane() {
    for keymap in BOTH {
        let keys = Keys::of(keymap);
        for region in [Focus::CommitList, Focus::MessagePanel] {
            let mut fx = Fx::new(keymap, 120, 40);
            fx.focus_region(region);
            fx.keys(keys.toggle_navigator);
            assert_eq!(fx.app.focus(), Focus::RightPane, "{keymap:?} {region:?}");
        }
        // Focus elsewhere stays where it is.
        let mut fx = Fx::new(keymap, 120, 40);
        fx.focus_region(Focus::Sidebar);
        fx.keys(keys.toggle_navigator);
        assert_eq!(fx.app.focus(), Focus::Sidebar, "{keymap:?}");
    }
}

#[test]
fn ac7_toggle_navigator_keeps_the_selection_and_the_scrolling() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 20);
        let keys = Keys::of(keymap);
        fx.focus_commit_list();
        fx.keys("end");
        let list = fx.list_rows();
        let counter = fx.commit_counter();
        fx.keys(keys.toggle_navigator);
        assert!(fx.app.layout().navigator.is_none(), "{keymap:?}");
        fx.keys(keys.toggle_navigator);
        assert_eq!(fx.list_rows(), list, "{keymap:?}");
        assert_eq!(fx.commit_counter(), counter, "{keymap:?}");
        // The message's scrolling too.
        drop(fx);
        let mut fx = Fx::new(keymap, 120, 40);
        fx.focus_region(Focus::MessagePanel);
        fx.keys("down");
        fx.keys("down");
        let message = fx.message_rows();
        assert_eq!(message[0], "body 01", "{keymap:?}: scrolled by two rows");
        fx.keys(keys.toggle_navigator);
        fx.keys(keys.toggle_navigator);
        assert_eq!(fx.message_rows(), message, "{keymap:?}");
    }
}

#[test]
fn ac7_toggle_details_hides_and_shows_the_details_subpanel() {
    for keymap in BOTH {
        for region in [Focus::CommitList, Focus::MessagePanel] {
            let mut fx = Fx::new(keymap, 120, 40);
            fx.focus_region(region);
            assert!(fx.contains("author Test Author"), "{keymap:?} {region:?}");
            fx.keys("i");
            assert!(!fx.contains("author Test Author"), "{keymap:?} {region:?}");
            assert!(!fx.contains("parent "), "{keymap:?} {region:?}");
            // The message takes the rows: it starts at the top and fills the panel.
            let rows = fx.message_rows();
            assert_eq!(rows[0], "last", "{keymap:?} {region:?}");
            assert_eq!(
                rows.last().map(String::as_str),
                Some("body 09"),
                "{keymap:?}"
            );
            fx.keys("i");
            assert!(fx.contains("author Test Author"), "{keymap:?} {region:?}");
        }
    }
}

#[test]
fn ac7_toggle_details_acts_only_with_the_navigator_focused() {
    for keymap in BOTH {
        for region in [Focus::Sidebar, Focus::LeftPane, Focus::RightPane] {
            let mut fx = Fx::new(keymap, 120, 40);
            fx.focus_region(region);
            fx.keys("i");
            assert!(fx.contains("author Test Author"), "{keymap:?} {region:?}");
        }
    }
}

#[test]
fn ac7_toggle_details_keeps_the_selection_and_the_scrolling() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        fx.focus_commit_list();
        fx.keys("down");
        fx.focus_region(Focus::MessagePanel);
        fx.keys("i");
        fx.keys("i");
        assert_eq!(fx.commit_counter(), "commit 2/5", "{keymap:?}");
        assert_eq!(fx.message_rows()[0], "tidy", "{keymap:?}");
        drop(fx);
        let mut fx = Fx::new(keymap, 120, 40);
        fx.focus_region(Focus::MessagePanel);
        fx.keys("down");
        fx.keys("down");
        fx.keys("i");
        fx.keys("i");
        assert_eq!(fx.message_rows()[0], "body 01", "{keymap:?}");
    }
}

// ---- AC8: the review keys in history mode ----

#[test]
fn ac8_next_file_and_previous_file_move_through_the_files_of_the_commit() {
    for keymap in BOTH {
        let keys = Keys::of(keymap);
        let mut fx = Fx::new(keymap, 120, 40).walking();
        fx.select(2);
        fx.focus_region(Focus::RightPane);
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("a.txt")),
            "{keymap:?}"
        );
        fx.keys(keys.next_file);
        fx.wait("b.txt", |fx| fx.right_title().contains(":b.txt"));
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("b.txt")),
            "{keymap:?}"
        );
        fx.keys(keys.next_file);
        fx.wait("f.txt", |fx| fx.right_title().contains(":f.txt"));
        fx.keys(keys.next_file);
        assert!(
            fx.status().contains("last file"),
            "{keymap:?}: {}",
            fx.status()
        );
        fx.keys(keys.previous_file);
        fx.wait("b.txt again", |fx| fx.right_title().contains(":b.txt"));
        // The commit stays the same.
        assert_eq!(fx.commit_counter(), "commit 3/5", "{keymap:?}");
    }
}

#[test]
fn ac8_next_change_moves_to_the_next_change_of_the_file() {
    for keymap in BOTH {
        let keys = Keys::of(keymap);
        let mut fx = Fx::new(keymap, 120, 40);
        assert_eq!(fx.app.right_cursor_row(), 2, "{keymap:?}: the first change");
        fx.keys(keys.next_change);
        assert_eq!(
            fx.app.right_cursor_row(),
            24,
            "{keymap:?}: the second change"
        );
        fx.keys(keys.next_change);
        assert!(
            fx.status().contains("last change"),
            "{keymap:?}: {}",
            fx.status()
        );
    }
}

#[test]
fn ac8_the_sidebar_keys_work_in_the_sidebar_of_history_mode() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40).walking();
        fx.select(2);
        fx.focus_region(Focus::Sidebar);
        fx.keys("down");
        fx.keys("enter");
        fx.wait("b.txt", |fx| fx.right_title().contains(":b.txt"));
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("b.txt")),
            "{keymap:?}"
        );
        assert_eq!(fx.commit_counter(), "commit 3/5", "{keymap:?}");
    }
}

#[test]
fn ac8_find_searches_the_commits_file() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+f"),
            KeymapName::Vim => fx.keys("/"),
        }
        fx.typed("line 20");
        fx.keys("enter");
        assert_eq!(fx.app.right_cursor_row(), 19, "{keymap:?}");
    }
}

#[test]
fn ac8_copy_copies_the_selected_text_of_a_commits_pane() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40);
    let system = FakeSystem::new(true);
    let clipboard = Clipboard::new(Box::new(system), Box::new(FakeTerminal::default()));
    fx.app.set_clipboard(clipboard.clone());
    fx.keys("ctrl+a");
    fx.keys("ctrl+c");
    assert_eq!(clipboard.register(), fx.app.right_text());
    assert!(clipboard.register().contains("a line 25 EDITED"));
}

#[test]
fn ac8_show_keys_opens_the_overlay_from_the_commit_list() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        fx.focus_commit_list();
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+p"),
            KeymapName::Vim => fx.keys("?"),
        }
        assert!(fx.contains("Changes"), "{keymap:?}: {:?}", fx.rows());
        fx.keys("esc");
        assert!(!fx.contains("Changes"), "{keymap:?}");
    }
}

#[test]
fn ac8_the_panes_are_read_only() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        let before = fx.app.right_text();
        match keymap {
            KeymapName::Meld => {
                fx.typed("xyz");
                fx.keys("backspace");
                fx.keys("enter");
                fx.keys("ctrl+x");
                fx.keys("ctrl+v");
            }
            KeymapName::Vim => {
                fx.typed("ixyz");
                fx.keys("esc");
                fx.typed("ddx");
                fx.typed("o");
                fx.keys("esc");
            }
        }
        assert_eq!(fx.app.right_text(), before, "{keymap:?}");
        assert!(!fx.contains("●"), "{keymap:?}: nothing is unsaved");
        let take = match keymap {
            KeymapName::Meld => "alt+shift+right",
            KeymapName::Vim => "d o",
        };
        fx.keys(take);
        assert_eq!(fx.app.right_text(), before, "{keymap:?} take-change");
        fx.focus_region(Focus::LeftPane);
        let put = match keymap {
            KeymapName::Meld => "alt+right",
            KeymapName::Vim => "d p",
        };
        fx.keys(put);
        assert_eq!(fx.app.right_text(), before, "{keymap:?} put-change");
    }
}

#[test]
fn ac8_save_does_nothing_and_says_the_commit_is_read_only() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40);
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+s"),
            KeymapName::Vim => {
                fx.typed(":w");
                fx.keys("enter");
            }
        }
        assert!(
            fx.status().contains("read-only: commit"),
            "{keymap:?}: {}",
            fx.status()
        );
        let on_disk = std::fs::read_to_string(fx.repo.root().join("a.txt")).expect("a.txt");
        assert!(on_disk.contains("a line 25 EDITED"), "{keymap:?}");
    }
}

// ---- AC9: the mouse ----

#[test]
fn ac9_a_click_on_a_commit_row_selects_it() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40);
    let nav = fx.nav();
    // The third row of the list inside its borders is the third commit.
    fx.click(nav.x + 3, nav.y + 3);
    assert_eq!(fx.commit_counter(), "commit 3/5");
    assert_eq!(fx.message_rows()[0], "third");
    assert_eq!(fx.app.focus(), Focus::CommitList);
}

#[test]
fn ac9_the_panes_follow_a_clicked_commit_once_it_rests() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40).walking();
    let nav = fx.nav();
    fx.click(nav.x + 3, nav.y + 3);
    assert!(fx.panes_show(0));
    fx.advance(100);
    fx.wait_panes(2);
}

#[test]
fn ac9_a_click_in_a_panel_focuses_it() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40);
    let nav = fx.nav();
    let (list, _) = split_width(nav.width);
    fx.click(nav.x + list + 3, nav.y + 2);
    assert_eq!(fx.app.focus(), Focus::MessagePanel);
    fx.click(nav.x + 3, nav.bottom() - 2);
    assert_eq!(fx.app.focus(), Focus::CommitList);
    // A click below the last commit selects nothing.
    assert_eq!(fx.commit_counter(), "commit 1/5");
}

#[test]
fn ac9_the_wheel_scrolls_the_commit_list_under_the_pointer() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 20);
    let nav = fx.nav();
    assert_eq!(fx.list_rows(), ["last", "tidy", "third", "add a"]);
    fx.mouse(MouseEventKind::ScrollDown, nav.x + 3, nav.y + 2);
    assert_eq!(fx.list_rows(), ["tidy", "third", "add a", "initial"]);
    // The selection stays where it is.
    assert_eq!(fx.commit_counter(), "commit 1/5");
    fx.mouse(MouseEventKind::ScrollUp, nav.x + 3, nav.y + 2);
    assert_eq!(fx.list_rows(), ["last", "tidy", "third", "add a"]);
}

#[test]
fn ac9_the_wheel_scrolls_the_message_under_the_pointer() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40);
    let nav = fx.nav();
    let (list, _) = split_width(nav.width);
    let top = fx.message_rows();
    fx.mouse(MouseEventKind::ScrollDown, nav.x + list + 3, nav.y + 2);
    let scrolled = fx.message_rows();
    assert_ne!(scrolled, top);
    assert!(scrolled[0] != "last", "{scrolled:?}");
    // The list did not move, and the panes did not scroll.
    assert_eq!(fx.list_rows()[0], "last");
    fx.mouse(MouseEventKind::ScrollUp, nav.x + list + 3, nav.y + 2);
    assert_eq!(fx.message_rows(), top);
}

// ---- AC10: the keys overlay and the hints ----

#[test]
fn ac10_the_keys_overlay_has_a_history_topic_listing_its_actions_with_their_keys() {
    for (keymap, keys) in [
        (
            KeymapName::Meld,
            [
                (Action::ToggleHistory, Some("ctrl+n")),
                (Action::NextCommit, Some("ctrl+shift+down")),
                (Action::PreviousCommit, Some("ctrl+shift+up")),
                (Action::ToggleNavigator, Some("ctrl+shift+b")),
                (Action::ToggleDetails, None),
            ],
        ),
        (
            KeymapName::Vim,
            [
                (Action::ToggleHistory, Some("g l")),
                (Action::NextCommit, Some("] l")),
                (Action::PreviousCommit, Some("[ l")),
                (Action::ToggleNavigator, Some("_")),
                (Action::ToggleDetails, None),
            ],
        ),
    ] {
        let mut fx = Fx::new(keymap, 200, 50);
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+p"),
            KeymapName::Vim => fx.keys("?"),
        }
        let rows = fx.rows();
        let heading = rows
            .iter()
            .position(|row| row.contains("History"))
            .unwrap_or_else(|| panic!("{keymap:?}: a History topic in\n{}", rows.join("\n")));
        for (action, key) in keys {
            let row = rows[heading + 1..]
                .iter()
                .take(8)
                .find(|row| row.contains(action.label()))
                .unwrap_or_else(|| {
                    panic!(
                        "{keymap:?}: {} under History in\n{}",
                        action.label(),
                        rows.join("\n")
                    )
                });
            if let Some(key) = key {
                assert!(row.contains(key), "{keymap:?}: {key} in {row:?}");
            }
        }
    }
}

#[test]
fn ac10_the_hints_in_the_commit_list_are_enter_diff_and_the_next_commit_key() {
    for (keymap, next) in [
        (KeymapName::Meld, "ctrl+shift+down"),
        (KeymapName::Vim, "]l"),
    ] {
        let mut fx = Fx::new(keymap, 120, 40);
        fx.focus_commit_list();
        let status = fx.status();
        assert!(status.contains("enter diff"), "{keymap:?}: {status:?}");
        assert!(status.contains(next), "{keymap:?}: {status:?}");
        // They are the commit list's hints: the sidebar's are not shown.
        assert!(!status.contains("enter open"), "{keymap:?}: {status:?}");
    }
}

// ---- AC11: refresh ----

#[test]
fn ac11_refresh_reads_the_walk_again_keeping_the_selected_commit() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40).walking();
        fx.select(2);
        // A commit made elsewhere: the selected commit is now the fourth.
        fx.repo.write("f.txt", "base\nmore\nend\nnewer\n");
        fx.repo.git(&["add", "f.txt"]);
        fx.repo.git(&["commit", "-q", "-m", "newer"]);
        fx.refresh();
        fx.wait("the new walk", |fx| fx.commit_counter() == "commit 4/6");
        assert_eq!(fx.list_rows()[0], "newer", "{keymap:?}");
        // The selected commit is still `third`.
        fx.advance(100);
        fx.wait("the files of the third commit", |fx| {
            fx.right_title().contains(&format!(
                "{}:",
                fx.repo.git(&["rev-parse", "--short", "HEAD~3"])
            ))
        });
    }
}

#[test]
fn ac11_refresh_selects_the_first_commit_when_the_selected_one_is_gone() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, 120, 40).walking();
        fx.select(1);
        // `tidy` and `last` leave the walk.
        fx.repo.git(&["reset", "-q", "--hard", "HEAD~2"]);
        fx.refresh();
        fx.wait("the new walk", |fx| fx.commit_counter() == "commit 1/3");
        assert_eq!(fx.list_rows()[0], "third", "{keymap:?}");
        fx.advance(100);
        fx.wait("the panes of the first commit", |fx| {
            let id = fx.repo.git(&["rev-parse", "--short", "HEAD"]);
            fx.right_title().contains(&format!("{id}:"))
        });
    }
}

#[test]
fn ac11_refresh_keeps_the_selection_when_nothing_changed() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40).walking();
    fx.select(3);
    fx.refresh();
    fx.quiet();
    assert_eq!(fx.commit_counter(), "commit 4/5");
}

#[test]
fn ac11_a_refreshed_walk_with_no_commit_empties_the_view_and_says_no_commits() {
    for keymap in BOTH {
        let fx = Fx::new(keymap, 120, 40);
        fx.repo.git(&["tag", "base", "HEAD~2"]);
        let mut fx = fx.walking_range("base..HEAD");
        // The range holds nothing any more.
        fx.repo.git(&["reset", "-q", "--hard", "base"]);
        fx.refresh();
        fx.wait("the empty walk", |fx| fx.contains("no commits"));
        assert!(
            fx.list_rows().iter().all(|row| row.is_empty()),
            "{keymap:?}: {:?}",
            fx.list_rows()
        );
        assert!(
            fx.sidebar_rows().iter().all(|row| row.is_empty()),
            "{keymap:?}: {:?}",
            fx.sidebar_rows()
        );
        assert!(!fx.contains("f.txt"), "{keymap:?}: no file is shown");
        assert!(!fx.contains("base"), "{keymap:?}: no pane text");
        assert!(!fx.contains("commit 1/0"), "{keymap:?}");
        assert!(!fx.status().contains("commit "), "{keymap:?}");
    }
}

#[test]
fn ac11_a_walk_emptied_by_refresh_fills_again_on_the_next_refresh() {
    let fx = Fx::new(KeymapName::Meld, 120, 40);
    fx.repo.git(&["tag", "base", "HEAD~2"]);
    let mut fx = fx.walking_range("base..HEAD");
    fx.repo.git(&["reset", "-q", "--hard", "base"]);
    fx.refresh();
    fx.wait("the empty walk", |fx| fx.contains("no commits"));
    fx.repo.write("f.txt", "base\nagain\n");
    fx.repo.git(&["add", "f.txt"]);
    fx.repo.git(&["commit", "-q", "-m", "again"]);
    fx.refresh();
    fx.wait("the new walk", |fx| fx.status().contains("commit 1/1"));
    assert_eq!(fx.list_rows()[0], "again");
    fx.advance(100);
    fx.wait("the files of the new commit", |fx| {
        let id = fx.repo.git(&["rev-parse", "--short", "HEAD"]);
        fx.right_title().contains(&format!("{id}:"))
    });
    assert!(!fx.contains("no commits"));
}

/// A `git` first on `PATH` while it lives: a `git log` writes its pid to `pid` in the wrapper's
/// folder, then waits 30 seconds before it runs the real git, as a path-limited walk of a long
/// history can before it finds its first commit. Other commands run the real git at once. The
/// caller holds the repository's environment lock.
struct SlowLog {
    dir: PathBuf,
    path: Option<std::ffi::OsString>,
}

impl SlowLog {
    /// The wrapper, in a folder beside `repo`.
    fn install(repo: &std::path::Path) -> SlowLog {
        let path = std::env::var_os("PATH");
        let real = path
            .iter()
            .flat_map(std::env::split_paths)
            .map(|dir| dir.join("git"))
            .find(|git| git.is_file())
            .expect("git on PATH");
        let dir = repo.with_file_name("slow-git");
        std::fs::create_dir_all(&dir).expect("the wrapper's folder");
        let script = format!(
            "#!/bin/sh\ncase \" $* \" in *\" log \"*) echo $$ > \"{dir}/pid\"; /bin/sleep 30;; esac\n\
             exec \"{real}\" \"$@\"\n",
            dir = dir.display(),
            real = real.display()
        );
        let git = dir.join("git");
        std::fs::write(&git, script).expect("write the wrapper");
        let mut permissions = std::fs::metadata(&git).expect("the wrapper").permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
        std::fs::set_permissions(&git, permissions).expect("chmod the wrapper");
        let mut paths = vec![dir.clone()];
        paths.extend(path.iter().flat_map(std::env::split_paths));
        let joined = std::env::join_paths(paths).expect("join PATH");
        // SAFETY: the caller holds the environment lock of the repository for its whole run.
        unsafe { std::env::set_var("PATH", joined) };
        SlowLog { dir, path }
    }

    /// The pid of the `git log` started, once it has started.
    fn pid(&self) -> Option<String> {
        let pid = std::fs::read_to_string(self.dir.join("pid")).ok()?;
        let pid = pid.trim();
        (!pid.is_empty()).then(|| pid.to_string())
    }
}

impl Drop for SlowLog {
    fn drop(&mut self) {
        // SAFETY: as in `install`.
        match self.path.take() {
            Some(path) => unsafe { std::env::set_var("PATH", path) },
            None => unsafe { std::env::remove_var("PATH") },
        }
    }
}

/// Whether the process `pid` still runs.
fn process_exists(pid: &str) -> bool {
    Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("kill -0 {pid} 2>/dev/null"))
        .status()
        .is_ok_and(|status| status.success())
}

#[test]
fn ac11_quitting_while_the_walk_is_read_again_leaves_no_git_running() {
    let mut fx = Fx::new(KeymapName::Meld, 120, 40).walking();
    let slow = SlowLog::install(fx.repo.root());
    fx.refresh();
    fx.wait("the new walk's git to start", |_| slow.pid().is_some());
    let pid = slow.pid().expect("the pid of git");
    assert!(process_exists(&pid), "git {pid} is gone before mend quits");
    let Fx { app, repo, .. } = fx;
    drop(app);
    let running = process_exists(&pid);
    drop(slow);
    drop(repo);
    assert!(
        !running,
        "git {pid} still runs after mend's application is gone"
    );
}
