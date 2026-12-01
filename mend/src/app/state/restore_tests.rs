//! S057 tests: a deleted file shows its old content beside an empty pane, and `r` on its sidebar
//! row restores it from the comparison's left side, then refreshes the review (AC1 to AC9; D041,
//! D050, D061, D063).
//!
//! What git does is a shared [`World`] the test edits, which [`FakeLoader`] reads: the listed
//! files with their two texts, the restores asked for, and what a restore does to the list. The
//! real restore, against the left side, is tested in `loader/restore_tests.rs`. The tests read
//! back the loader's calls, the sidebar rows, the status line message and the shown texts.
//!
//! The decisions leave the level of the messages of AC6 and AC9 open (only AC8's is stated), so
//! those tests check the text only.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crossterm::event::{Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers};
use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile, ConflictVersion, ResolvedBase, UnmergedFile};
use mend_core::keymap::{Focus, KeyCode, KeyEvent, KeySequence};
use mend_core::review::ReviewModel;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{App, Look, Setup, SideNames};
use crate::app::clipboard::Clipboard;
use crate::app::clipboard::tests::{FakeSystem, FakeTerminal};
use crate::app::loader::{Loaded, Loader, Refreshed, Relisted};
use crate::ui::status::Message;

const WIDTH: u16 = 120;
const HEIGHT: u16 = 14;
const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

/// The old content of a deleted file.
const OLD: &str = "old one\nold two\nold three\n";
/// What the right pane of a modified file holds.
const NOW: &str = "now one\nnow two\n";

/// What a successful restore does to the list git gives afterwards.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    /// The restored file equals the base: it is no longer listed.
    Leaves,
    /// The restored content still differs from the base: the file is listed as modified, its
    /// right text being [`RESTORED`].
    Differs,
}

/// The right text of a restored file that still differs from the base.
const RESTORED: &str = "old one\nold two\nold 3\n";

struct World {
    entries: Vec<ChangedFile>,
    /// Each file's left and right text.
    texts: HashMap<PathBuf, (String, String)>,
    /// The paths `restore` was called with, in order.
    restores: Vec<PathBuf>,
    /// What `restore` answers when it is not `Ok`.
    failure: Option<String>,
    effect: Effect,
    relists: usize,
    pending: Vec<Loaded>,
}

type Shared = Rc<RefCell<World>>;

struct FakeLoader(Shared);

impl Loader for FakeLoader {
    fn start(&mut self, path: &Path) {
        let mut world = self.0.borrow_mut();
        let (left, right) = world.texts.get(path).cloned().expect("a known file");
        world.pending.push(Loaded {
            path: path.to_path_buf(),
            left,
            right,
            right_read_only: None,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.0.borrow_mut().pending)
    }

    fn relist(&mut self) -> Result<Refreshed, String> {
        let mut world = self.0.borrow_mut();
        world.relists += 1;
        Ok(Refreshed {
            listing: Relisted {
                base: ResolvedBase {
                    id: "head".to_string(),
                    description: "HEAD".to_string(),
                    title: "HEAD".to_string(),
                },
                entries: world.entries.clone(),
                unmerged: Vec::new(),
            },
            base_moved: false,
            held: None,
        })
    }

    fn restore(&mut self, path: &Path) -> Result<(), String> {
        let mut world = self.0.borrow_mut();
        world.restores.push(path.to_path_buf());
        if let Some(message) = world.failure.clone() {
            return Err(message);
        }
        match world.effect {
            Effect::Leaves => world.entries.retain(|entry| entry.path != path),
            Effect::Differs => {
                for entry in world.entries.iter_mut().filter(|e| e.path == path) {
                    entry.status = ChangeStatus::Modified;
                    entry.new_mode = Some(0o100644);
                }
                if let Some((_, right)) = world.texts.get_mut(path) {
                    *right = RESTORED.to_string();
                }
            }
        }
        Ok(())
    }
}

fn entry(status: ChangeStatus, path: &str) -> ChangedFile {
    let old_path = (status == ChangeStatus::Renamed).then(|| PathBuf::from("was.rs"));
    ChangedFile {
        status,
        path: PathBuf::from(path),
        old_path,
        old_mode: (status != ChangeStatus::Added).then_some(0o100644),
        new_mode: (status != ChangeStatus::Deleted).then_some(0o100644),
        old_id: None,
        binary: false,
    }
}

fn terminal_key(key: KeyEvent) -> Event {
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
        KeyCode::Enter => CtKey::Enter,
        KeyCode::Esc => CtKey::Esc,
        KeyCode::Up => CtKey::Up,
        KeyCode::Down => CtKey::Down,
        KeyCode::Left => CtKey::Left,
        KeyCode::Right => CtKey::Right,
        other => panic!("test helper has no terminal key for {other:?}"),
    };
    Event::Key(CtKeyEvent::new(code, modifiers))
}

struct Fx {
    app: App,
    keymap: KeymapName,
    world: Shared,
    system: FakeSystem,
    clipboard: Clipboard,
}

impl Fx {
    /// A review of `entries`, each deleted file holding [`OLD`] on the left and nothing on the
    /// right, any other [`NOW`] on the right. The right pane is focused, as at start (D061).
    fn new(keymap: KeymapName, entries: Vec<ChangedFile>) -> Fx {
        Fx::with_unmerged(keymap, entries, Vec::new())
    }

    /// As [`Fx::new`], with `unmerged` files listed too, each holding [`OLD`] on the left and
    /// [`NOW`] on the right.
    fn with_unmerged(
        keymap: KeymapName,
        entries: Vec<ChangedFile>,
        unmerged: Vec<UnmergedFile>,
    ) -> Fx {
        let mut texts: HashMap<PathBuf, (String, String)> = entries
            .iter()
            .map(|e| {
                let right = if e.status == ChangeStatus::Deleted {
                    ""
                } else {
                    NOW
                };
                let left = if e.status == ChangeStatus::Added {
                    ""
                } else {
                    OLD
                };
                (e.path.clone(), (left.to_string(), right.to_string()))
            })
            .collect();
        for file in &unmerged {
            texts.insert(file.path.clone(), (OLD.to_string(), NOW.to_string()));
        }
        let mut model = ReviewModel::new();
        model.refresh(&entries, &unmerged, &[], &[]);
        let world = Rc::new(RefCell::new(World {
            entries,
            texts,
            restores: Vec::new(),
            failure: None,
            effect: Effect::Leaves,
            relists: 0,
            pending: Vec::new(),
        }));
        let config = Config {
            keymap,
            ..Config::default()
        };
        let mut app = App::new(Setup {
            config,
            model,
            loader: Box::new(FakeLoader(Rc::clone(&world))),
            size: (WIDTH, HEIGHT),
            look: Look {
                sides: SideNames::new("HEAD", false),
                ..Look::default()
            },
        });
        let system = FakeSystem::new(true);
        let clipboard = Clipboard::new(Box::new(system.clone()), Box::new(FakeTerminal::default()));
        app.set_clipboard(clipboard.clone());
        app.poll();
        Fx {
            app,
            keymap,
            world,
            system,
            clipboard,
        }
    }

    /// One deleted file `a.rs`.
    fn deleted(keymap: KeymapName) -> Fx {
        Fx::new(keymap, vec![entry(ChangeStatus::Deleted, "a.rs")])
    }

    /// The application with the sidebar focused.
    fn in_sidebar(keymap: KeymapName, entries: Vec<ChangedFile>) -> Fx {
        let mut fx = Fx::new(keymap, entries);
        fx.app.set_focus(Focus::Sidebar);
        fx
    }

    fn keys(&mut self, notation: &str) {
        let sequence = KeySequence::parse(notation).expect("test notation is valid");
        for key in sequence.events() {
            self.app.handle(terminal_key(*key));
            self.app.poll();
        }
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.app.handle(Event::Key(CtKeyEvent::new(
                CtKey::Char(c),
                KeyModifiers::NONE,
            )));
            self.app.poll();
        }
    }

    /// Moves the sidebar selection down one row, with the keymap's own key.
    fn sidebar_down(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("down"),
            KeymapName::Vim => self.keys("j"),
        }
    }

    fn restores(&self) -> Vec<String> {
        self.world
            .borrow()
            .restores
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }

    fn relists(&self) -> usize {
        self.world.borrow().relists
    }

    fn rows(&self) -> Vec<(char, String)> {
        self.app
            .model
            .rows()
            .into_iter()
            .map(|e| (e.status.code(), e.path.to_string_lossy().into_owned()))
            .collect()
    }

    fn selected(&self) -> Option<String> {
        self.app
            .model
            .selected()
            .map(|e| e.path.to_string_lossy().into_owned())
    }

    fn message(&self) -> Option<Message> {
        self.app.status.message().cloned()
    }

    /// The text of the status message, whatever its level.
    fn message_text(&self) -> Option<String> {
        self.message().map(|message| match message {
            Message::Info(text) | Message::Error(text) => text,
        })
    }

    fn left_text(&self) -> String {
        self.app
            .open_file()
            .expect("a file is open")
            .left_text()
            .to_string()
    }

    fn screen(&mut self) -> Vec<String> {
        let area = Rect::new(0, 0, WIDTH, HEIGHT);
        let mut buf = Buffer::empty(area);
        self.app.render(&mut buf);
        (0..HEIGHT)
            .map(|y| {
                let row: String = (0..WIDTH).map(|x| buf[(x, y)].symbol()).collect();
                row.trim_end().to_string()
            })
            .collect()
    }

    fn screen_contains(&mut self, text: &str) -> bool {
        self.screen().iter().any(|row| row.contains(text))
    }
}

// ---- AC1: a deleted file shows its old content beside an empty pane ----

#[test]
fn ac1_a_deleted_file_shows_its_old_content_left_and_nothing_right() {
    for keymap in BOTH {
        let mut fx = Fx::deleted(keymap);
        assert_eq!(fx.left_text(), OLD, "{keymap:?}");
        assert_eq!(fx.app.right_text(), "", "{keymap:?}");
        assert!(fx.screen_contains("old one"), "{keymap:?}");
        assert!(fx.screen_contains("old three"), "{keymap:?}");
    }
}

#[test]
fn ac1_the_whole_left_side_is_one_change_joined_to_the_empty_pane() {
    for keymap in BOTH {
        let fx = Fx::deleted(keymap);
        let changes = &fx.app.open_file().expect("a file is open").diff.changes;
        assert_eq!(changes.len(), 1, "{keymap:?}");
        assert_eq!(changes[0].left, 0..3, "{keymap:?}: every left line");
        assert!(
            changes[0].right.is_empty(),
            "{keymap:?}: nothing on the right"
        );
    }
}

/// Types `Z` into the focused pane, in insert mode in the vim keymap.
fn type_z(fx: &mut Fx) {
    match fx.keymap {
        KeymapName::Meld => fx.typed("Z"),
        KeymapName::Vim => {
            fx.keys("i");
            fx.typed("Z");
            fx.keys("esc");
        }
    }
}

#[test]
fn ac1_the_left_pane_of_a_deleted_file_is_read_only() {
    for keymap in BOTH {
        let mut fx = Fx::deleted(keymap);
        fx.app.set_focus(Focus::LeftPane);
        type_z(&mut fx);
        assert_eq!(fx.left_text(), OLD, "{keymap:?}");
        assert!(fx.app.unsaved_paths().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac1_the_empty_right_pane_of_a_deleted_file_is_read_only() {
    for keymap in BOTH {
        let mut fx = Fx::deleted(keymap);
        assert_eq!(fx.app.focus(), Focus::RightPane, "{keymap:?}");
        type_z(&mut fx);
        assert_eq!(fx.app.right_text(), "", "{keymap:?}");
        assert!(fx.app.unsaved_paths().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac1_search_works_in_the_left_pane_of_a_deleted_file() {
    for keymap in BOTH {
        let mut fx = Fx::deleted(keymap);
        fx.app.set_focus(Focus::LeftPane);
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+f"),
            KeymapName::Vim => fx.typed("/"),
        }
        fx.typed("three");
        fx.keys("enter");
        let (row, _) = fx.left_cursor();
        assert_eq!(row, 2, "{keymap:?}: the match is on `old three`");
    }
}

#[test]
fn ac1_copy_works_in_the_left_pane_of_a_deleted_file() {
    for keymap in BOTH {
        let mut fx = Fx::deleted(keymap);
        fx.app.set_focus(Focus::LeftPane);
        match keymap {
            KeymapName::Meld => {
                for _ in 0..3 {
                    fx.keys("shift+right");
                }
                fx.keys("ctrl+c");
                assert_eq!(fx.clipboard.register(), "old", "{keymap:?}");
            }
            KeymapName::Vim => {
                fx.keys("v l y");
                assert_eq!(fx.clipboard.register(), "ol", "{keymap:?}");
            }
        }
        assert!(!fx.system.0.borrow().text.is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac1_navigation_moves_the_cursor_of_the_left_pane() {
    for keymap in BOTH {
        let mut fx = Fx::deleted(keymap);
        fx.app.set_focus(Focus::LeftPane);
        let before = fx.left_cursor();
        fx.keys(match keymap {
            KeymapName::Meld => "down",
            KeymapName::Vim => "j",
        });
        assert_eq!(fx.left_cursor(), (before.0 + 1, before.1), "{keymap:?}");
    }
}

impl Fx {
    /// The cursor of the left pane, row and column.
    fn left_cursor(&self) -> (usize, usize) {
        let cursor = self.app.open_file().expect("a file is open").left.cursor;
        (cursor.row, cursor.col)
    }
}

// ---- AC2 and AC3: `r` on the row restores at once, in both keymaps ----

#[test]
fn ac2_r_on_the_row_of_a_deleted_file_restores_it_in_both_keymaps() {
    for keymap in BOTH {
        let mut fx = Fx::in_sidebar(keymap, vec![entry(ChangeStatus::Deleted, "dir/a.rs")]);
        fx.keys("r");
        assert_eq!(fx.restores(), ["dir/a.rs"], "{keymap:?}");
    }
}

#[test]
fn ac2_the_row_that_is_selected_is_the_one_restored() {
    for keymap in BOTH {
        let entries = vec![
            entry(ChangeStatus::Modified, "a.rs"),
            entry(ChangeStatus::Deleted, "b.rs"),
            entry(ChangeStatus::Deleted, "c.rs"),
        ];
        let mut fx = Fx::in_sidebar(keymap, entries);
        fx.sidebar_down();
        fx.sidebar_down();
        assert_eq!(fx.selected().as_deref(), Some("c.rs"), "{keymap:?}");
        fx.keys("r");
        assert_eq!(fx.restores(), ["c.rs"], "{keymap:?}");
        assert!(
            fx.rows().iter().any(|(_, path)| path == "b.rs"),
            "{keymap:?}: b.rs is still listed"
        );
    }
}

#[test]
fn ac3_the_restore_runs_on_the_one_key_press_without_a_prompt() {
    for keymap in BOTH {
        let mut fx = Fx::in_sidebar(keymap, vec![entry(ChangeStatus::Deleted, "a.rs")]);
        fx.keys("r");
        assert_eq!(
            fx.restores(),
            ["a.rs"],
            "{keymap:?}: no second key was needed"
        );
        assert!(
            !fx.screen_contains("confirm") && !fx.screen_contains("(y/n)"),
            "{keymap:?}: {:?}",
            fx.screen()
        );
    }
}

// ---- AC4: afterwards the review is refreshed ----

#[test]
fn ac4_the_restored_file_leaves_the_list() {
    for keymap in BOTH {
        let entries = vec![
            entry(ChangeStatus::Deleted, "a.rs"),
            entry(ChangeStatus::Modified, "b.rs"),
        ];
        let mut fx = Fx::in_sidebar(keymap, entries);
        fx.keys("r");
        assert_eq!(fx.relists(), 1, "{keymap:?}: the review was listed again");
        assert_eq!(fx.rows(), [('M', "b.rs".to_string())], "{keymap:?}");
        assert!(!fx.screen_contains("a.rs"), "{keymap:?}");
    }
}

#[test]
fn ac4_a_restored_file_that_still_differs_shows_as_modified() {
    for keymap in BOTH {
        let mut fx = Fx::in_sidebar(keymap, vec![entry(ChangeStatus::Deleted, "a.rs")]);
        fx.world.borrow_mut().effect = Effect::Differs;
        fx.keys("r");
        assert_eq!(fx.rows(), [('M', "a.rs".to_string())], "{keymap:?}");
        assert_eq!(fx.relists(), 1, "{keymap:?}");
        assert_eq!(
            fx.app.right_text(),
            RESTORED,
            "{keymap:?}: the file is read again"
        );
    }
}

// ---- AC5 and AC9: not under --staged ----

#[test]
fn ac5_ac9_under_staged_r_restores_nothing_and_says_so() {
    for keymap in BOTH {
        let mut fx = Fx::in_sidebar(keymap, vec![entry(ChangeStatus::Deleted, "a.rs")]);
        fx.app.set_staged(true);
        fx.keys("r");
        assert!(fx.restores().is_empty(), "{keymap:?}");
        assert_eq!(
            fx.message_text().as_deref(),
            Some("not available with --staged"),
            "{keymap:?}"
        );
        assert_eq!(fx.rows(), [('D', "a.rs".to_string())], "{keymap:?}");
        assert!(
            fx.screen_contains("not available with --staged"),
            "{keymap:?}"
        );
    }
}

// ---- AC6: only deleted files ----

#[test]
fn ac6_r_on_a_file_that_is_not_deleted_does_nothing_and_says_why() {
    for keymap in BOTH {
        for status in [
            ChangeStatus::Modified,
            ChangeStatus::Added,
            ChangeStatus::Renamed,
            ChangeStatus::Untracked,
        ] {
            let mut fx = Fx::in_sidebar(keymap, vec![entry(status, "a.rs")]);
            let rows = fx.rows();
            fx.keys("r");
            assert!(fx.restores().is_empty(), "{keymap:?} {status:?}");
            assert_eq!(
                fx.message_text().as_deref(),
                Some("only deleted files can be restored"),
                "{keymap:?} {status:?}"
            );
            assert_eq!(fx.rows(), rows, "{keymap:?} {status:?}");
            assert!(
                fx.screen_contains("only deleted files can be restored"),
                "{keymap:?} {status:?}"
            );
        }
    }
}

fn version(id: &str) -> Option<ConflictVersion> {
    Some(ConflictVersion {
        mode: 0o100644,
        id: id.repeat(40),
    })
}

#[test]
fn ac6_r_on_an_unmerged_file_does_nothing_and_says_why() {
    for keymap in BOTH {
        let unmerged = UnmergedFile {
            path: PathBuf::from("a.rs"),
            xy: "UU".to_string(),
            ancestor: version("1"),
            ours: version("2"),
            theirs: version("3"),
        };
        let mut fx = Fx::with_unmerged(keymap, Vec::new(), vec![unmerged]);
        fx.app.set_focus(Focus::Sidebar);
        let rows = fx.rows();
        assert_eq!(rows, [('U', "a.rs".to_string())], "{keymap:?}");
        fx.keys("r");
        assert!(fx.restores().is_empty(), "{keymap:?}");
        assert_eq!(
            fx.message_text().as_deref(),
            Some("only deleted files can be restored"),
            "{keymap:?}"
        );
        assert_eq!(fx.rows(), rows, "{keymap:?}");
    }
}

// ---- AC7: `r` is bound only on the sidebar ----

#[test]
fn ac7_typing_r_in_a_pane_reaches_the_editor() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, vec![entry(ChangeStatus::Modified, "a.rs")]);
        assert_eq!(fx.app.focus(), Focus::RightPane);
        match keymap {
            KeymapName::Meld => fx.typed("r"),
            KeymapName::Vim => {
                fx.keys("i");
                fx.typed("r");
                fx.keys("esc");
            }
        }
        assert_eq!(fx.app.right_text(), format!("r{NOW}"), "{keymap:?}");
        assert!(fx.restores().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac7_r_in_a_pane_of_a_deleted_file_restores_nothing() {
    for keymap in BOTH {
        for focus in [Focus::LeftPane, Focus::RightPane] {
            let mut fx = Fx::deleted(keymap);
            fx.app.set_focus(focus);
            fx.typed("r");
            assert!(fx.restores().is_empty(), "{keymap:?} {focus:?}");
            assert_eq!(
                fx.rows(),
                [('D', "a.rs".to_string())],
                "{keymap:?} {focus:?}"
            );
            assert_eq!(fx.relists(), 0, "{keymap:?} {focus:?}");
        }
    }
}

// ---- AC8: a failing restore ----

const GIT_MESSAGE: &str = "error: unable to create file dir/a.rs: Permission denied";

#[test]
fn ac8_a_failing_restore_shows_the_error_with_git_s_message() {
    for keymap in BOTH {
        let mut fx = Fx::in_sidebar(keymap, vec![entry(ChangeStatus::Deleted, "dir/a.rs")]);
        fx.world.borrow_mut().failure = Some(GIT_MESSAGE.to_string());
        fx.keys("r");
        assert_eq!(
            fx.message(),
            Some(Message::Error(format!(
                "cannot restore dir/a.rs: {GIT_MESSAGE}"
            ))),
            "{keymap:?}"
        );
        // D061 shortens a message that does not fit from the left, so its end is what shows.
        assert!(fx.screen_contains("a.rs: Permission denied"), "{keymap:?}");
    }
}

#[test]
fn ac8_the_error_stays_until_esc() {
    for keymap in BOTH {
        let entries = vec![
            entry(ChangeStatus::Deleted, "dir/a.rs"),
            entry(ChangeStatus::Modified, "dir/b.rs"),
        ];
        let mut fx = Fx::in_sidebar(keymap, entries);
        fx.world.borrow_mut().failure = Some(GIT_MESSAGE.to_string());
        fx.keys("r");
        let shown = fx.message();
        assert!(matches!(shown, Some(Message::Error(_))), "{keymap:?}");
        fx.sidebar_down();
        fx.sidebar_down();
        assert_eq!(fx.message(), shown, "{keymap:?}: other keys leave it");
        fx.keys("esc");
        assert_eq!(fx.message(), None, "{keymap:?}: esc removes it");
    }
}

#[test]
fn ac8_the_file_stays_listed_as_deleted_after_a_failure() {
    for keymap in BOTH {
        let mut fx = Fx::in_sidebar(keymap, vec![entry(ChangeStatus::Deleted, "dir/a.rs")]);
        fx.world.borrow_mut().failure = Some(GIT_MESSAGE.to_string());
        fx.keys("r");
        assert_eq!(fx.restores(), ["dir/a.rs"], "{keymap:?}");
        assert_eq!(fx.rows(), [('D', "dir/a.rs".to_string())], "{keymap:?}");
        assert_eq!(fx.relists(), 0, "{keymap:?}: no refresh after a failure");
    }
}
