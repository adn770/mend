//! S059 tests: the application over a `--no-index` review, two files or two directories (AC1 to
//! AC5, AC7, AC9, AC11, AC12, AC14 to AC18; D006, D021, D024, D044, D048, D061, D063). The
//! command line, exit codes, the empty review and the recovery store's name are tested in
//! `tests/s059_no_index.rs` and in `startup`.
//!
//! The reviews are loaded by mend-core's `load_no_index` from real files in a throwaway
//! directory, or built by hand when only titles or colours matter. [`App::for_no_index`] makes the
//! application from a review; [`App::for_no_index_run`] also takes the paths a refresh reads
//! again and the recovered copies, as `main` does. Where the design leaves a choice open the test
//! accepts both readings and says so.
//!
//! The pane titles of a review are checked on the top border of each pane, in a screen 120
//! columns wide, without a sidebar for two files.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crossterm::event::{Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers};
use mend_core::config::{Config, KeymapName};
use mend_core::keymap::{Focus, KeyCode, KeyEvent, KeySequence};
use mend_core::review::{
    EntryStatus, NoIndexEntry, NoIndexNote, NoIndexReview, RecoveryStore, decode, load_no_index,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

use super::{App, Look, NoIndexRun, RecoveryCopies};
use crate::app::loader::NoIndexPaths;
use crate::ui::colors::{Background, Depth, Styles};
use crate::ui::screen::{Placement, ScreenLayout};
use crate::ui::status::Message;

const WIDTH: u16 = 120;
const HEIGHT: u16 = 14;
const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

/// The dev null path git passes for the missing side of an added or deleted file.
const DEV_NULL: &str = "/dev/null";

/// A throwaway directory, removed on drop, with its path canonical (macOS `/var` is a link).
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("mend-s059-app-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).expect("create the temporary directory");
        Dir(path.canonicalize().expect("canonicalize the directory"))
    }

    fn path(&self) -> &Path {
        &self.0
    }

    /// Writes `bytes` to `rel`, creating its folders, and gives the full path.
    fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let full = self.0.join(rel);
        fs::create_dir_all(full.parent().expect("a parent")).expect("create the parent");
        fs::write(&full, bytes).expect("write the fixture");
        full
    }

    /// A folder that is not the temporary folder of the review, so that files under `self` are
    /// not temporary copies: `load_no_index` is given it as the system's temporary folder.
    fn not_the_temp_folder(&self) -> PathBuf {
        let folder = self.0.join("a-folder-that-is-not-the-temp-folder");
        fs::create_dir_all(&folder).expect("create the folder");
        folder
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A crossterm key event for a key of the configuration notation, as a terminal sends it.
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
        KeyCode::Up => CtKey::Up,
        KeyCode::Down => CtKey::Down,
        KeyCode::Left => CtKey::Left,
        KeyCode::Right => CtKey::Right,
        KeyCode::Enter => CtKey::Enter,
        KeyCode::Esc => CtKey::Esc,
        KeyCode::Backspace => CtKey::Backspace,
        other => panic!("test helper has no terminal key for {other:?}"),
    };
    Event::Key(CtKeyEvent::new(code, modifiers))
}

/// The look of a run with colour, for the tests that read a syntax colour.
fn coloured_look() -> Look {
    Look {
        styles: Styles::new(Depth::Truecolor, Background::Dark, false),
        depth: Depth::Truecolor,
        syntax_theme: "Monokai Extended".to_string(),
        ..Look::default()
    }
}

/// The application over a `--no-index` review.
struct Fx {
    app: App,
    keymap: KeymapName,
    sidebar: bool,
}

impl Fx {
    fn new(keymap: KeymapName, review: NoIndexReview) -> Fx {
        Fx::with_look(keymap, review, Look::default())
    }

    fn with_look(keymap: KeymapName, review: NoIndexReview, look: Look) -> Fx {
        let sidebar = review.sidebar;
        let config = Config {
            keymap,
            ..Config::default()
        };
        let mut app = App::for_no_index(config, review, (WIDTH, HEIGHT), look);
        app.poll();
        Fx {
            app,
            keymap,
            sidebar,
        }
    }

    /// The review of `left` against `right`, real paths, with `temp` as the temporary folder.
    fn load(keymap: KeymapName, left: &Path, right: &Path, temp: &Path) -> Fx {
        let review = load_no_index(left, right, temp).expect("both sources load");
        Fx::new(keymap, review)
    }

    fn event(&mut self, event: Event) {
        self.app.handle(event);
        self.app.poll();
    }

    fn keys(&mut self, notation: &str) {
        let sequence = KeySequence::parse(notation).expect("test notation is valid");
        for key in sequence.events() {
            self.event(terminal_key(*key));
        }
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.event(Event::Key(CtKeyEvent::new(
                CtKey::Char(c),
                KeyModifiers::NONE,
            )));
        }
    }

    /// Types `Z` at the start of the right pane, in the keymap's own way.
    fn edit(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.typed("Z"),
            KeymapName::Vim => {
                self.keys("i");
                self.typed("Z");
                self.keys("esc");
            }
        }
    }

    /// `save`, in the keymap's own way.
    fn save(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+s"),
            KeymapName::Vim => {
                self.typed(":w");
                self.keys("enter");
            }
        }
    }

    /// Moves the focus to the left pane, from the right pane.
    fn focus_left(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+shift+o"),
            KeymapName::Vim => self.keys("ctrl+w h"),
        }
        assert_eq!(self.app.focus(), Focus::LeftPane);
    }

    /// `next-file`, in the keymap's own way.
    fn next_file(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("alt+shift+down"),
            KeymapName::Vim => self.keys("] f"),
        }
    }

    /// Moves the sidebar selection down one row.
    fn sidebar_down(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("down"),
            KeymapName::Vim => self.keys("j"),
        }
    }

    fn left_text(&self) -> String {
        self.app
            .open_file()
            .map(|view| view.left.lines.to_string())
            .unwrap_or_default()
            .trim_end_matches('\n')
            .to_string()
    }

    fn right_text(&self) -> String {
        self.app.right_text().trim_end_matches('\n').to_string()
    }

    fn buffer(&mut self) -> Buffer {
        let mut buf = Buffer::empty(Rect::new(0, 0, WIDTH, HEIGHT));
        self.app.render(&mut buf);
        buf
    }

    fn screen(&mut self) -> Vec<String> {
        let buf = self.buffer();
        (0..HEIGHT)
            .map(|y| {
                (0..WIDTH)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect()
    }

    fn status(&mut self) -> String {
        self.screen().pop().unwrap_or_default()
    }

    /// The text of the status message, whatever its level.
    fn message_text(&self) -> Option<String> {
        self.app
            .status
            .message()
            .cloned()
            .map(|message| match message {
                Message::Info(text) | Message::Error(text) => text,
            })
    }

    /// The rows of the sidebar as `(status code, path)`.
    fn rows(&self) -> Vec<(char, String)> {
        self.app
            .model
            .rows()
            .into_iter()
            .map(|e| (e.status.code(), e.path.to_string_lossy().into_owned()))
            .collect()
    }

    /// The titles of the left and right panes: the text on the top border of each pane.
    fn titles(&mut self) -> (String, String) {
        let placement = if self.sidebar {
            self.app.sidebar_placement()
        } else {
            Placement::Hidden
        };
        let layout = ScreenLayout::compute(
            Rect::new(0, 0, WIDTH, HEIGHT),
            placement,
            Config::default().gutter_width,
            0,
        );
        let buf = self.buffer();
        let title = |pane: Rect| -> String {
            (pane.x + 1..pane.right().saturating_sub(1))
                .map(|x| buf[(x, pane.y)].symbol())
                .collect::<String>()
                .trim_matches('\u{2500}')
                .to_string()
        };
        (title(layout.left), title(layout.right))
    }

    /// The foreground colour of the first cell of the last occurrence of `text` on screen, the
    /// right pane's copy when both panes show it.
    fn colour_of(&mut self, text: &str) -> Color {
        let buf = self.buffer();
        let rows = self.screen();
        for (y, row) in rows.iter().enumerate().rev() {
            if let Some(byte) = row.rfind(text) {
                let x = row[..byte].chars().count();
                return buf[(x as u16, y as u16)].fg;
            }
        }
        panic!("{text:?} is not on screen: {rows:#?}");
    }
}

/// A hand-built entry whose right side is editable at its own path.
fn entry(
    status: EntryStatus,
    path: &str,
    left_path: &str,
    right_path: &str,
    left: &str,
    right: &str,
) -> NoIndexEntry {
    NoIndexEntry {
        status,
        path: PathBuf::from(path),
        left_path: PathBuf::from(left_path),
        right_path: PathBuf::from(right_path),
        left: left.as_bytes().to_vec(),
        right: right.as_bytes().to_vec(),
        binary: false,
        editable_path: Some(PathBuf::from(right_path)),
        note: None,
        left_note: None,
    }
}

/// The review of two files given as `left_path` and `right_path`.
fn two_files(left_path: &str, right_path: &str, left: &str, right: &str) -> NoIndexReview {
    NoIndexReview {
        entries: vec![entry(
            EntryStatus::Modified,
            right_path,
            left_path,
            right_path,
            left,
            right,
        )],
        sidebar: false,
    }
}

const OLD: &str = "old first\nsecond line here\nthird\n";
const NEW: &str = "hello world\nsecond line here\nthird\n";
const EDITED: &str = "Zhello world\nsecond line here\nthird\n";

// ---- AC1: two files open without a sidebar ----

#[test]
fn ac1_two_files_open_one_comparison_without_a_sidebar() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let new = dir.write("new.txt", NEW.as_bytes());
        let mut fx = Fx::load(keymap, &old, &new, &dir.not_the_temp_folder());
        assert_eq!(
            fx.app.sidebar_placement(),
            Placement::Hidden,
            "{keymap:?}: no sidebar at start on a wide terminal"
        );
        let screen = fx.screen();
        // A docked sidebar would start the screen with its own `files` border.
        assert!(
            screen[0].starts_with('\u{250c}') && !screen[0].contains("files"),
            "{keymap:?}: the left pane starts at the first column: {:?}",
            screen[0]
        );
        assert!(fx.left_text().starts_with("old first"), "{keymap:?}");
        assert!(fx.right_text().starts_with("hello world"), "{keymap:?}");
    }
}

#[test]
fn ac1_the_sidebar_toggle_does_not_show_a_sidebar_for_two_files() {
    let dir = Dir::new();
    let old = dir.write("old.txt", OLD.as_bytes());
    let new = dir.write("new.txt", NEW.as_bytes());
    let mut fx = Fx::load(KeymapName::Meld, &old, &new, &dir.not_the_temp_folder());
    fx.keys("ctrl+b");
    assert_eq!(fx.app.sidebar_placement(), Placement::Hidden);
    assert_eq!(fx.app.focus(), Focus::RightPane);
}

#[test]
fn ac1_dev_null_on_the_right_is_an_empty_right_pane() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("a.txt", OLD.as_bytes());
        let mut fx = Fx::load(
            keymap,
            &old,
            Path::new(DEV_NULL),
            &dir.not_the_temp_folder(),
        );
        assert_eq!(fx.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        assert!(fx.left_text().starts_with("old first"), "{keymap:?}");
        assert_eq!(fx.right_text(), "", "{keymap:?}: an empty right pane");
        let (_, right_title) = fx.titles();
        assert_eq!(right_title, DEV_NULL, "{keymap:?}");
    }
}

#[test]
fn ac1_dev_null_on_the_left_is_an_empty_left_pane() {
    for keymap in BOTH {
        let dir = Dir::new();
        let new = dir.write("b.txt", NEW.as_bytes());
        let mut fx = Fx::load(
            keymap,
            Path::new(DEV_NULL),
            &new,
            &dir.not_the_temp_folder(),
        );
        assert_eq!(fx.left_text(), "", "{keymap:?}: an empty left pane");
        assert!(fx.right_text().starts_with("hello world"), "{keymap:?}");
        let (left_title, _) = fx.titles();
        assert_eq!(left_title, DEV_NULL, "{keymap:?}");
    }
}

// ---- AC2: two directories list what differs, in the usual layout ----

/// Two directories: `changed.txt` differs, `same.txt` does not, `only-left.txt` and
/// `only-right.txt` exist on one side, `ignored.txt` differs and is named by a `.gitignore` on
/// the right, and the `.git` folders differ.
fn trees(dir: &Dir) -> (PathBuf, PathBuf) {
    dir.write("left/same.txt", b"same\n");
    dir.write("right/same.txt", b"same\n");
    dir.write("left/changed.txt", b"old\n");
    dir.write("right/changed.txt", b"new\n");
    dir.write("left/only-left.txt", b"gone\n");
    dir.write("right/only-right.txt", b"fresh\n");
    dir.write("left/ignored.txt", b"left\n");
    dir.write("right/ignored.txt", b"right\n");
    dir.write("right/.gitignore", b"ignored.txt\n");
    dir.write("left/.git/config", b"left\n");
    dir.write("right/.git/config", b"right\n");
    dir.write("left/sub/.git/HEAD", b"left\n");
    dir.write("right/sub/.git/HEAD", b"right\n");
    (dir.path().join("left"), dir.path().join("right"))
}

#[test]
fn ac2_the_sidebar_lists_the_files_that_differ_with_their_status() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (left, right) = trees(&dir);
        let fx = Fx::load(keymap, &left, &right, &dir.not_the_temp_folder());
        // Sorted by path as git sorts, which puts `.gitignore` first; `.git` folders are skipped
        // and the `.gitignore` hides nothing.
        assert_eq!(
            fx.rows(),
            [
                ('A', ".gitignore".to_string()),
                ('M', "changed.txt".to_string()),
                ('M', "ignored.txt".to_string()),
                ('D', "only-left.txt".to_string()),
                ('A', "only-right.txt".to_string()),
            ],
            "{keymap:?}"
        );
    }
}

#[test]
fn ac2_the_sidebar_is_drawn_with_the_status_and_the_path_of_each_row() {
    let dir = Dir::new();
    let (left, right) = trees(&dir);
    let mut fx = Fx::load(KeymapName::Meld, &left, &right, &dir.not_the_temp_folder());
    assert_ne!(fx.app.sidebar_placement(), Placement::Hidden);
    let screen = fx.screen().join("\n");
    for row in [
        "A .gitignore",
        "M changed.txt",
        "M ignored.txt",
        "D only-left.txt",
        "A only-right.txt",
    ] {
        assert!(screen.contains(row), "{row:?} is not drawn:\n{screen}");
    }
    assert!(!screen.contains("same.txt"), "an equal file is not listed");
}

#[test]
fn ac2_next_file_goes_through_the_files_in_the_sidebar_order() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (left, right) = trees(&dir);
        let mut fx = Fx::load(keymap, &left, &right, &dir.not_the_temp_folder());
        assert_eq!(fx.app.open_path(), Some(PathBuf::from(".gitignore")));
        fx.next_file();
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("changed.txt")),
            "{keymap:?}"
        );
        assert_eq!(
            fx.left_text(),
            "old",
            "{keymap:?}: the left text of the pair"
        );
        assert_eq!(
            fx.right_text(),
            "new",
            "{keymap:?}: the right text of the pair"
        );
    }
}

#[test]
fn ac2_a_file_only_on_the_left_has_an_empty_right_pane() {
    let dir = Dir::new();
    let (left, right) = trees(&dir);
    let mut fx = Fx::load(KeymapName::Meld, &left, &right, &dir.not_the_temp_folder());
    for _ in 0..3 {
        fx.next_file();
    }
    assert_eq!(fx.app.open_path(), Some(PathBuf::from("only-left.txt")));
    assert_eq!(fx.left_text(), "gone");
    assert_eq!(fx.right_text(), "");
}

// ---- AC3: the left side is always read-only ----

#[test]
fn ac3_the_left_pane_of_two_files_is_never_edited() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let new = dir.write("new.txt", NEW.as_bytes());
        let mut fx = Fx::load(keymap, &old, &new, &dir.not_the_temp_folder());
        let before = fx.left_text();
        fx.focus_left();
        match keymap {
            KeymapName::Meld => {
                fx.typed("abc");
                fx.keys("backspace");
            }
            KeymapName::Vim => {
                fx.keys("i");
                fx.typed("abc");
                fx.keys("esc");
                fx.keys("x");
            }
        }
        assert_eq!(fx.left_text(), before, "{keymap:?}");
        assert!(fx.app.unsaved_paths().is_empty(), "{keymap:?}");
        assert_eq!(fs::read(&old).expect("read"), OLD.as_bytes(), "{keymap:?}");
    }
}

#[test]
fn ac3_saving_never_writes_the_left_file() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let new = dir.write("new.txt", NEW.as_bytes());
        let mut fx = Fx::load(keymap, &old, &new, &dir.not_the_temp_folder());
        fx.edit();
        fx.save();
        assert_eq!(fs::read(&old).expect("read"), OLD.as_bytes(), "{keymap:?}");
        assert_eq!(
            fs::read(&new).expect("read"),
            EDITED.as_bytes(),
            "{keymap:?}"
        );
    }
}

// ---- AC4: a symlink on the right is followed and saving writes its target ----

#[test]
fn ac4_a_right_symlink_shows_the_target_and_saving_writes_the_target_not_the_link() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let real = dir.write("work/real.txt", NEW.as_bytes());
        let link = dir.path().join("right-link.txt");
        std::os::unix::fs::symlink(&real, &link).expect("make the link");
        let mut fx = Fx::load(keymap, &old, &link, &dir.not_the_temp_folder());
        assert!(
            fx.right_text().starts_with("hello world"),
            "{keymap:?}: the target's text, not the link's own: {:?}",
            fx.right_text()
        );
        fx.edit();
        fx.save();
        assert_eq!(
            fs::read(&real).expect("read"),
            EDITED.as_bytes(),
            "{keymap:?}"
        );
        let meta = fs::symlink_metadata(&link).expect("the link is still there");
        assert!(meta.file_type().is_symlink(), "{keymap:?}: still a link");
        assert_eq!(
            fs::read_link(&link).expect("read the link"),
            real,
            "{keymap:?}"
        );
        assert!(
            !fx.status().contains("read-only"),
            "{keymap:?}: {}",
            fx.status()
        );
    }
}

#[test]
fn ac4_saving_through_a_link_leaves_no_temporary_file_behind() {
    let dir = Dir::new();
    let old = dir.write("old.txt", OLD.as_bytes());
    let real = dir.write("work/real.txt", NEW.as_bytes());
    let link = dir.path().join("right-link.txt");
    std::os::unix::fs::symlink(&real, &link).expect("make the link");
    let mut fx = Fx::load(KeymapName::Meld, &old, &link, &dir.not_the_temp_folder());
    fx.edit();
    fx.save();
    let names = |folder: &Path| -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .expect("read the folder")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&dir.path().join("work")), ["real.txt"]);
    assert_eq!(
        names(dir.path()),
        [
            "a-folder-that-is-not-the-temp-folder",
            "old.txt",
            "right-link.txt",
            "work"
        ]
    );
}

#[test]
fn ac4_a_symlink_in_a_right_directory_is_followed_too() {
    for keymap in BOTH {
        let dir = Dir::new();
        dir.write("left/a.txt", OLD.as_bytes());
        let real = dir.write("work/real.txt", NEW.as_bytes());
        fs::create_dir_all(dir.path().join("right")).expect("create right");
        let link = dir.path().join("right/a.txt");
        std::os::unix::fs::symlink(&real, &link).expect("make the link");
        let mut fx = Fx::load(
            keymap,
            &dir.path().join("left"),
            &dir.path().join("right"),
            &dir.not_the_temp_folder(),
        );
        fx.edit();
        fx.save();
        assert_eq!(
            fs::read(&real).expect("read"),
            EDITED.as_bytes(),
            "{keymap:?}"
        );
        assert!(
            fs::symlink_metadata(&link)
                .expect("the link is still there")
                .file_type()
                .is_symlink(),
            "{keymap:?}"
        );
    }
}

// ---- AC5 and AC14: a temporary copy on the right is read-only ----

/// Two files, the right one inside the folder the review takes as the temporary one.
fn temporary_copy(keymap: KeymapName) -> (Fx, Dir, PathBuf) {
    let dir = Dir::new();
    let old = dir.write("old.txt", OLD.as_bytes());
    let new = dir.write("tmp/new.txt", NEW.as_bytes());
    let fx = Fx::load(keymap, &old, &new, &dir.path().join("tmp"));
    (fx, dir, new)
}

#[test]
fn ac5_a_temporary_copy_has_the_note_in_its_title() {
    for keymap in BOTH {
        let (mut fx, _dir, _new) = temporary_copy(keymap);
        let (left, right) = fx.titles();
        assert!(right.contains("temporary copy"), "{keymap:?}: {right:?}");
        assert!(!left.contains("temporary copy"), "{keymap:?}: {left:?}");
    }
}

#[test]
fn ac5_a_temporary_copy_cannot_be_edited() {
    for keymap in BOTH {
        let (mut fx, _dir, _new) = temporary_copy(keymap);
        let before = fx.right_text();
        fx.edit();
        assert_eq!(fx.right_text(), before, "{keymap:?}");
        assert!(fx.app.unsaved_paths().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac5_another_regular_file_is_editable_and_has_no_note() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let new = dir.write("new.txt", NEW.as_bytes());
        let mut fx = Fx::load(keymap, &old, &new, &dir.not_the_temp_folder());
        let (_, right) = fx.titles();
        assert!(!right.contains("temporary copy"), "{keymap:?}: {right:?}");
        fx.edit();
        assert!(fx.right_text().starts_with("Zhello world"), "{keymap:?}");
        assert_eq!(fx.app.unsaved_paths().len(), 1, "{keymap:?}");
    }
}

#[test]
fn ac5_a_temporary_copy_in_a_right_directory_is_read_only_too() {
    for keymap in BOTH {
        let dir = Dir::new();
        dir.write("left/a.txt", OLD.as_bytes());
        dir.write("right/a.txt", NEW.as_bytes());
        let mut fx = Fx::load(
            keymap,
            &dir.path().join("left"),
            &dir.path().join("right"),
            dir.path(),
        );
        let (_, right) = fx.titles();
        assert!(right.contains("temporary copy"), "{keymap:?}: {right:?}");
        let before = fx.right_text();
        fx.edit();
        assert_eq!(fx.right_text(), before, "{keymap:?}");
    }
}

#[test]
fn ac14_save_on_a_temporary_copy_writes_nothing_and_says_why() {
    for keymap in BOTH {
        let (mut fx, _dir, new) = temporary_copy(keymap);
        fx.save();
        let status = fx.status();
        assert!(
            status.contains("read-only: temporary copy"),
            "{keymap:?}: {status:?}"
        );
        assert_eq!(fs::read(&new).expect("read"), NEW.as_bytes(), "{keymap:?}");
    }
}

#[test]
fn ac14_the_read_only_message_of_a_temporary_copy_is_not_the_one_of_other_reasons() {
    let (mut fx, _dir, _new) = temporary_copy(KeymapName::Meld);
    fx.save();
    let status = fx.status();
    assert!(!status.contains("--staged"), "{status:?}");
    assert!(!status.contains("not UTF-8"), "{status:?}");
}

#[test]
fn ac14_save_on_an_editable_file_does_not_say_read_only() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let new = dir.write("new.txt", NEW.as_bytes());
        let mut fx = Fx::load(keymap, &old, &new, &dir.not_the_temp_folder());
        fx.edit();
        fx.save();
        assert!(!fx.status().contains("read-only"), "{keymap:?}");
    }
}

// ---- AC7: a binary file shows the summary ----

#[test]
fn ac7_a_binary_file_in_two_directories_shows_the_sizes() {
    for keymap in BOTH {
        let dir = Dir::new();
        let mut left_bytes = vec![b'x'; 1_200];
        left_bytes[3] = 0;
        let mut right_bytes = vec![b'y'; 2_500];
        right_bytes[2_000] = 0;
        dir.write("left/a.bin", &left_bytes);
        dir.write("right/a.bin", &right_bytes);
        dir.write("left/b.txt", b"one\n");
        dir.write("right/b.txt", b"two\n");
        let mut fx = Fx::load(
            keymap,
            &dir.path().join("left"),
            &dir.path().join("right"),
            &dir.not_the_temp_folder(),
        );
        assert_eq!(fx.app.open_path(), Some(PathBuf::from("a.bin")));
        let screen = fx.screen().join("\n");
        assert!(
            screen.contains("binary file \u{b7} 1,200 \u{2192} 2,500 bytes"),
            "{keymap:?}:\n{screen}"
        );
        // It is still listed, and a text file after it opens as usual.
        assert_eq!(
            fx.rows(),
            [('M', "a.bin".to_string()), ('M', "b.txt".to_string())]
        );
        fx.next_file();
        assert_eq!(fx.right_text(), "two", "{keymap:?}");
    }
}

#[test]
fn ac7_an_added_binary_file_shows_one_size() {
    let dir = Dir::new();
    let mut bytes = vec![b'z'; 1_500];
    bytes[0] = 0;
    dir.write("right/new.bin", &bytes);
    fs::create_dir_all(dir.path().join("left")).expect("create left");
    let mut fx = Fx::load(
        KeymapName::Meld,
        &dir.path().join("left"),
        &dir.path().join("right"),
        &dir.not_the_temp_folder(),
    );
    assert_eq!(fx.rows(), [('A', "new.bin".to_string())]);
    let screen = fx.screen().join("\n");
    assert!(
        screen.contains("binary file \u{b7} 1,500 bytes"),
        "{screen}"
    );
}

#[test]
fn ac7_a_deleted_binary_file_shows_one_size() {
    let dir = Dir::new();
    let mut bytes = vec![b'z'; 40];
    bytes[39] = 0;
    dir.write("left/old.bin", &bytes);
    fs::create_dir_all(dir.path().join("right")).expect("create right");
    let mut fx = Fx::load(
        KeymapName::Meld,
        &dir.path().join("left"),
        &dir.path().join("right"),
        &dir.not_the_temp_folder(),
    );
    assert_eq!(fx.rows(), [('D', "old.bin".to_string())]);
    let screen = fx.screen().join("\n");
    assert!(screen.contains("binary file \u{b7} 40 bytes"), "{screen}");
}

// ---- AC9: restore-file does not apply ----

/// Two directories holding the modified `a.txt` and, only on the left, the deleted `b.txt`, with
/// the sidebar focused and its selection `down` rows below the first row.
fn restore_fx(keymap: KeymapName, down: usize) -> (Fx, Dir) {
    let dir = Dir::new();
    dir.write("left/a.txt", OLD.as_bytes());
    dir.write("right/a.txt", NEW.as_bytes());
    dir.write("left/b.txt", OLD.as_bytes());
    let (left, right) = (dir.path().join("left"), dir.path().join("right"));
    let mut fx = Fx::load(keymap, &left, &right, &dir.not_the_temp_folder());
    fx.app.set_focus(Focus::Sidebar);
    for _ in 0..down {
        fx.sidebar_down();
    }
    (fx, dir)
}

#[test]
fn ac9_r_on_a_modified_row_says_it_is_not_available_with_no_index() {
    for keymap in BOTH {
        let (mut fx, _dir) = restore_fx(keymap, 0);
        assert_eq!(
            fx.app.model.selected().map(|e| e.status),
            Some(EntryStatus::Modified)
        );
        fx.keys("r");
        assert_eq!(
            fx.message_text().as_deref(),
            Some("not available with --no-index"),
            "{keymap:?}"
        );
    }
}

#[test]
fn ac9_r_on_a_deleted_row_restores_nothing_and_says_it_is_not_available() {
    for keymap in BOTH {
        let (mut fx, dir) = restore_fx(keymap, 1);
        assert_eq!(
            fx.app.model.selected().map(|e| e.status),
            Some(EntryStatus::Deleted)
        );
        fx.keys("r");
        assert_eq!(
            fx.message_text().as_deref(),
            Some("not available with --no-index"),
            "{keymap:?}"
        );
        assert!(
            !dir.path().join("right/b.txt").exists(),
            "{keymap:?}: nothing was restored"
        );
        assert_eq!(fx.rows().len(), 2, "{keymap:?}: the list is unchanged");
    }
}

// ---- AC11: the grammar comes from the right file's name ----

#[test]
fn ac11_the_grammar_is_chosen_from_the_right_files_name() {
    let text = "fn main() {}\n";
    let rust_right = two_files("old.txt", "new.rs", text, text);
    let plain_right = two_files("old.rs", "new.txt", text, text);
    let rust = Fx::with_look(KeymapName::Meld, rust_right, coloured_look()).colour_of("fn main");
    let plain = Fx::with_look(KeymapName::Meld, plain_right, coloured_look()).colour_of("fn main");
    assert_ne!(rust, Color::Reset, "`fn` has a syntax colour in `new.rs`");
    assert_ne!(
        rust, plain,
        "the left file's name does not decide the grammar"
    );
}

#[test]
fn ac11_in_directory_mode_the_grammar_comes_from_the_relative_path() {
    let dir = Dir::new();
    dir.write("left/lib.rs", b"fn main() {}\n// a\n");
    dir.write("right/lib.rs", b"fn main() {}\n// b\n");
    dir.write("left/lib.txt", b"fn main() {}\n// a\n");
    dir.write("right/lib.txt", b"fn main() {}\n// b\n");
    let review = load_no_index(
        &dir.path().join("left"),
        &dir.path().join("right"),
        &dir.not_the_temp_folder(),
    )
    .expect("loads");
    let mut fx = Fx::with_look(KeymapName::Meld, review, coloured_look());
    assert_eq!(fx.app.open_path(), Some(PathBuf::from("lib.rs")));
    let rust = fx.colour_of("fn main");
    fx.next_file();
    assert_eq!(fx.app.open_path(), Some(PathBuf::from("lib.txt")));
    let plain = fx.colour_of("fn main");
    assert_ne!(rust, plain);
}

// ---- AC12: pane titles are the paths ----

/// 100 columns: more than any pane of a 120-column screen can hold.
const LONG_LEFT: &str =
    "left-side/very/long/directory/names/that/keep/going/and/going/until/it/cannot/fit/file.txt";
const LONG_RIGHT: &str =
    "right-side/very/long/directory/names/that/keep/going/and/going/until/it/cannot/fit/file.txt";

#[test]
fn ac12_two_files_are_titled_with_the_paths_as_given() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, two_files("old/a.txt", "./new/b.txt", OLD, NEW));
        let (left, right) = fx.titles();
        assert_eq!(left, "old/a.txt", "{keymap:?}");
        assert_eq!(right, "./new/b.txt", "{keymap:?}");
    }
}

#[test]
fn ac12_the_titles_have_no_side_names() {
    let mut fx = Fx::new(KeymapName::Meld, two_files("old.txt", "new.txt", OLD, NEW));
    let (left, right) = fx.titles();
    for title in [left, right] {
        assert!(!title.contains("HEAD"), "{title:?}");
        assert!(!title.contains("working tree"), "{title:?}");
        assert!(!title.contains("index"), "{title:?}");
    }
}

#[test]
fn ac12_two_directories_are_titled_with_each_directory_joined_to_the_relative_path() {
    for keymap in BOTH {
        let review = NoIndexReview {
            entries: vec![entry(
                EntryStatus::Modified,
                "src/lib.rs",
                "old/src/lib.rs",
                "new/src/lib.rs",
                OLD,
                NEW,
            )],
            sidebar: true,
        };
        let mut fx = Fx::new(keymap, review);
        let (left, right) = fx.titles();
        assert_eq!(left, "old/src/lib.rs", "{keymap:?}");
        assert_eq!(right, "new/src/lib.rs", "{keymap:?}");
    }
}

#[test]
fn ac12_real_directories_are_titled_with_their_paths_not_the_side_names() {
    let dir = Dir::new();
    dir.write("left/a.txt", OLD.as_bytes());
    dir.write("right/a.txt", NEW.as_bytes());
    let mut fx = Fx::load(
        KeymapName::Meld,
        &dir.path().join("left"),
        &dir.path().join("right"),
        &dir.not_the_temp_folder(),
    );
    let (left, right) = fx.titles();
    // The temporary directory's own path may be shortened; the file name is always kept.
    assert!(left.ends_with("a.txt"), "{left:?}");
    assert!(right.ends_with("a.txt"), "{right:?}");
    assert!(!left.contains("HEAD"), "{left:?}");
    assert!(!right.contains("working tree"), "{right:?}");
}

#[test]
fn ac12_a_title_longer_than_its_pane_is_shortened_in_the_middle() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap, two_files(LONG_LEFT, LONG_RIGHT, OLD, NEW));
        let (left, right) = fx.titles();
        // As a sidebar path is: the first component, `…` and the file name.
        assert_eq!(left, "left-side/\u{2026}/file.txt", "{keymap:?}");
        assert_eq!(right, "right-side/\u{2026}/file.txt", "{keymap:?}");
    }
}

#[test]
fn ac12_a_path_with_one_directory_too_long_keeps_the_end_of_its_name() {
    // No first component to keep when the path has none to leave out: `…` and the name's end.
    let long_name = format!("{}.txt", "n".repeat(100));
    let mut fx = Fx::new(
        KeymapName::Meld,
        two_files(&long_name, &long_name, OLD, NEW),
    );
    let (left, _) = fx.titles();
    assert!(left.starts_with('\u{2026}'), "{left:?}");
    assert!(left.ends_with("nnn.txt"), "{left:?}");
    assert!(left.chars().count() < 60, "{left:?}");
}

#[test]
fn ac12_a_temporary_copy_note_follows_the_path_in_the_title() {
    let mut review = two_files("old.txt", "tmp/new.txt", OLD, NEW);
    review.entries[0].editable_path = None;
    review.entries[0].note = Some(NoIndexNote::TemporaryCopy);
    let mut fx = Fx::new(KeymapName::Meld, review);
    let (_, right) = fx.titles();
    assert!(right.starts_with("tmp/new.txt"), "{right:?}");
    assert!(right.contains("temporary copy"), "{right:?}");
}

// ---- AC15: refresh reads both paths again ----

impl Fx {
    /// The run of `left` against `right` with `temp` as the temporary folder, as `main` starts
    /// it: with the paths a refresh reads again and the `recovered` copies' paths.
    fn run(
        keymap: KeymapName,
        left: &Path,
        right: &Path,
        temp: &Path,
        recovered: Vec<PathBuf>,
    ) -> Fx {
        let review = load_no_index(left, right, temp).expect("both sources load");
        let sidebar = review.sidebar;
        let config = Config {
            keymap,
            ..Config::default()
        };
        let mut app = App::for_no_index_run(NoIndexRun {
            config,
            review,
            paths: NoIndexPaths {
                old: left.to_path_buf(),
                new: right.to_path_buf(),
                temp: temp.to_path_buf(),
            },
            recovered,
            size: (WIDTH, HEIGHT),
            look: Look::default(),
        });
        app.poll();
        Fx {
            app,
            keymap,
            sidebar,
        }
    }

    /// `refresh`, in the keymap's own way.
    fn refresh(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+r"),
            KeymapName::Vim => {
                self.typed(":e");
                self.keys("enter");
            }
        }
    }

    /// The terminal reports that its window regained focus.
    fn focus_gained(&mut self) {
        self.event(Event::FocusGained);
    }
}

/// Two directories in `dir`: `changed.txt` differs and `same.txt` does not.
fn refresh_trees(dir: &Dir) -> (PathBuf, PathBuf) {
    dir.write("left/changed.txt", OLD.as_bytes());
    dir.write("right/changed.txt", NEW.as_bytes());
    dir.write("left/same.txt", b"same\n");
    dir.write("right/same.txt", b"same\n");
    (dir.path().join("left"), dir.path().join("right"))
}

/// The run over the two directories of [`refresh_trees`].
fn refresh_fx(keymap: KeymapName, dir: &Dir) -> Fx {
    let (left, right) = refresh_trees(dir);
    Fx::run(
        keymap,
        &left,
        &right,
        &dir.not_the_temp_folder(),
        Vec::new(),
    )
}

#[test]
fn ac15_refresh_lists_a_file_added_on_the_right_since_start() {
    for keymap in BOTH {
        let dir = Dir::new();
        let mut fx = refresh_fx(keymap, &dir);
        assert_eq!(fx.rows(), vec![('M', "changed.txt".to_string())]);
        dir.write("right/fresh.txt", b"fresh\n");
        fx.refresh();
        assert_eq!(
            fx.rows(),
            vec![
                ('M', "changed.txt".to_string()),
                ('A', "fresh.txt".to_string())
            ],
            "{keymap:?}"
        );
    }
}

#[test]
fn ac15_refresh_lists_a_file_that_started_to_differ() {
    for keymap in BOTH {
        let dir = Dir::new();
        let mut fx = refresh_fx(keymap, &dir);
        dir.write("right/same.txt", b"no longer the same\n");
        fx.refresh();
        assert_eq!(
            fx.rows(),
            vec![
                ('M', "changed.txt".to_string()),
                ('M', "same.txt".to_string())
            ],
            "{keymap:?}"
        );
    }
}

#[test]
fn ac15_refresh_drops_a_file_that_no_longer_differs() {
    for keymap in BOTH {
        let dir = Dir::new();
        let mut fx = refresh_fx(keymap, &dir);
        dir.write("right/same.txt", b"no longer the same\n");
        fx.refresh();
        assert_eq!(fx.rows().len(), 2, "{keymap:?}: listed once it differs");
        dir.write("right/same.txt", b"same\n");
        fx.refresh();
        assert_eq!(
            fx.rows(),
            vec![('M', "changed.txt".to_string())],
            "{keymap:?}"
        );
    }
}

#[test]
fn ac15_refresh_drops_a_file_removed_on_the_right_and_lists_it_as_deleted() {
    for keymap in BOTH {
        let dir = Dir::new();
        let mut fx = refresh_fx(keymap, &dir);
        fs::remove_file(dir.path().join("right/same.txt")).expect("remove");
        fx.refresh();
        assert_eq!(
            fx.rows(),
            vec![
                ('M', "changed.txt".to_string()),
                ('D', "same.txt".to_string())
            ],
            "{keymap:?}"
        );
    }
}

#[test]
fn ac15_refresh_shows_an_outside_change_of_the_right_file() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let new = dir.write("new.txt", NEW.as_bytes());
        let mut fx = Fx::run(keymap, &old, &new, &dir.not_the_temp_folder(), Vec::new());
        assert!(fx.right_text().starts_with("hello world"), "{keymap:?}");
        fs::write(&new, "changed outside mend\nsecond line here\nthird\n").expect("write");
        fx.refresh();
        assert!(
            fx.right_text().starts_with("changed outside mend"),
            "{keymap:?}: {:?}",
            fx.right_text()
        );
    }
}

#[test]
fn ac15_refresh_shows_an_outside_change_of_the_left_file() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let new = dir.write("new.txt", NEW.as_bytes());
        let mut fx = Fx::run(keymap, &old, &new, &dir.not_the_temp_folder(), Vec::new());
        assert!(fx.left_text().starts_with("old first"), "{keymap:?}");
        fs::write(&old, "the left changed outside\nsecond line here\nthird\n").expect("write");
        fx.refresh();
        assert!(
            fx.left_text().starts_with("the left changed outside"),
            "{keymap:?}: {:?}",
            fx.left_text()
        );
    }
}

#[test]
fn ac15_refresh_shows_an_outside_change_of_a_left_file_in_a_directory() {
    for keymap in BOTH {
        let dir = Dir::new();
        let mut fx = refresh_fx(keymap, &dir);
        assert!(fx.left_text().starts_with("old first"), "{keymap:?}");
        dir.write("left/changed.txt", b"the left changed outside\n");
        fx.refresh();
        assert_eq!(fx.left_text(), "the left changed outside", "{keymap:?}");
    }
}

#[test]
fn ac15_refresh_shows_an_outside_change_of_a_temporary_copy() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let new = dir.write("tmp/new.txt", NEW.as_bytes());
        let mut fx = Fx::run(keymap, &old, &new, &dir.path().join("tmp"), Vec::new());
        fs::write(&new, "the copy changed outside\n").expect("write");
        fx.refresh();
        assert_eq!(fx.right_text(), "the copy changed outside", "{keymap:?}");
        let (_, right) = fx.titles();
        assert!(right.contains("temporary copy"), "{keymap:?}: {right:?}");
    }
}

#[test]
fn ac15_focus_regained_reads_both_paths_again() {
    for keymap in BOTH {
        let dir = Dir::new();
        let mut fx = refresh_fx(keymap, &dir);
        dir.write("right/fresh.txt", b"fresh\n");
        dir.write("right/changed.txt", b"changed outside mend\n");
        fx.focus_gained();
        assert_eq!(
            fx.rows(),
            vec![
                ('M', "changed.txt".to_string()),
                ('A', "fresh.txt".to_string())
            ],
            "{keymap:?}"
        );
        assert_eq!(fx.right_text(), "changed outside mend", "{keymap:?}");
    }
}

#[test]
fn ac15_refresh_does_not_say_the_review_cannot_be_refreshed() {
    for keymap in BOTH {
        let dir = Dir::new();
        let mut fx = refresh_fx(keymap, &dir);
        fx.refresh();
        let message = fx.message_text().unwrap_or_default();
        assert!(
            !message.contains("cannot refresh"),
            "{keymap:?}: {message:?}"
        );
    }
}

#[test]
fn ac15_a_file_with_unsaved_edits_keeps_them_when_it_changes_outside() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let new = dir.write("new.txt", NEW.as_bytes());
        let mut fx = Fx::run(keymap, &old, &new, &dir.not_the_temp_folder(), Vec::new());
        fx.edit();
        fs::write(&new, "changed outside mend\nsecond line here\nthird\n").expect("write");
        fx.refresh();
        assert_eq!(fx.right_text(), EDITED.trim_end_matches('\n'), "{keymap:?}");
        assert_eq!(fx.app.unsaved_paths().len(), 1, "{keymap:?}");
    }
}

#[test]
fn ac15_a_file_with_unsaved_edits_stays_listed_when_it_no_longer_differs() {
    for keymap in BOTH {
        let dir = Dir::new();
        let mut fx = refresh_fx(keymap, &dir);
        fx.edit();
        dir.write("right/changed.txt", OLD.as_bytes());
        fx.refresh();
        let rows = fx.rows();
        assert!(
            rows.iter().any(|(_, path)| path == "changed.txt"),
            "{keymap:?}: {rows:?}"
        );
        assert!(fx.right_text().starts_with("Zhello world"), "{keymap:?}");
    }
}

// ---- AC16: recovery copies under --no-index ----

/// A recovery root in `dir`, outside the compared trees.
fn recovery_root_in(dir: &Dir) -> PathBuf {
    dir.path().join("state/mend/recovery")
}

/// The text of a recovered copy of `changed.txt`.
const COPY: &str = "recovered words\nsecond line here\nthird\n";

/// Writes the copy of `rel` holding `text` into `store`, as a previous run left it.
fn leave_copy(store: &RecoveryStore, rel: &str, text: &str) {
    let form = decode(text.as_bytes()).form;
    store
        .write(Path::new(rel), &decode(text.as_bytes()).text, &form)
        .expect("write the copy");
}

/// The run over the trees of [`refresh_trees`] with the store of the right directory, offering
/// what the store lists, as `main` starts it.
fn recovery_fx(keymap: KeymapName, dir: &Dir) -> (Fx, RecoveryStore) {
    let (left, right) = refresh_trees(dir);
    let store = RecoveryStore::for_no_index(&recovery_root_in(dir), &right);
    let copies = store.list().expect("list the store").copies;
    let recovered = copies.iter().map(|copy| copy.path.clone()).collect();
    let mut fx = Fx::run(keymap, &left, &right, &dir.not_the_temp_folder(), recovered);
    fx.app
        .set_recovery(store.clone(), copies, RecoveryCopies::default());
    fx.app.poll();
    (fx, store)
}

#[test]
fn ac16_a_copy_in_the_right_sides_store_is_offered_as_a_bang_row_first() {
    for keymap in BOTH {
        let dir = Dir::new();
        let right = dir.path().join("right");
        let store = RecoveryStore::for_no_index(&recovery_root_in(&dir), &right);
        leave_copy(&store, "changed.txt", COPY);
        let (mut fx, _store) = recovery_fx(keymap, &dir);
        assert_eq!(
            fx.rows(),
            vec![
                ('!', "changed.txt".to_string()),
                ('M', "changed.txt".to_string())
            ],
            "{keymap:?}"
        );
        assert!(
            fx.status().contains("1 recovered file"),
            "{keymap:?}: {:?}",
            fx.status()
        );
    }
}

#[test]
fn ac16_the_bang_row_compares_the_copy_with_the_current_right_file() {
    for keymap in BOTH {
        let dir = Dir::new();
        let right = dir.path().join("right");
        let store = RecoveryStore::for_no_index(&recovery_root_in(&dir), &right);
        leave_copy(&store, "changed.txt", COPY);
        let (fx, _store) = recovery_fx(keymap, &dir);
        assert_eq!(fx.left_text(), COPY.trim_end_matches('\n'), "{keymap:?}");
        assert_eq!(fx.right_text(), NEW.trim_end_matches('\n'), "{keymap:?}");
    }
}

#[test]
fn ac16_the_hook_writes_an_edited_file_into_the_right_sides_store() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (mut fx, store) = recovery_fx(keymap, &dir);
        fx.edit();
        (fx.app.recovery_hook())();
        let copies = store.list().expect("list the store").copies;
        assert_eq!(copies.len(), 1, "{keymap:?}");
        assert_eq!(copies[0].path, PathBuf::from("changed.txt"), "{keymap:?}");
        assert_eq!(copies[0].content, EDITED.as_bytes(), "{keymap:?}");
    }
}

#[test]
fn ac16_the_next_run_with_the_same_right_path_offers_the_copy_the_hook_wrote() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (mut first, _store) = recovery_fx(keymap, &dir);
        first.edit();
        (first.app.recovery_hook())();
        drop(first);
        let (mut next, _store) = recovery_fx(keymap, &dir);
        assert_eq!(
            next.rows()[0],
            ('!', "changed.txt".to_string()),
            "{keymap:?}"
        );
        assert!(next.status().contains("1 recovered file"), "{keymap:?}");
        assert_eq!(
            next.left_text(),
            EDITED.trim_end_matches('\n'),
            "{keymap:?}"
        );
    }
}

// ---- AC15: a binary file read again ----

#[test]
fn ac15_refresh_shows_the_new_sizes_of_a_binary_file() {
    for keymap in BOTH {
        let dir = Dir::new();
        dir.write("left/data.bin", b"\0\x01");
        dir.write("right/data.bin", b"\0\x01\x02");
        let (left, right) = (dir.path().join("left"), dir.path().join("right"));
        let mut fx = Fx::run(
            keymap,
            &left,
            &right,
            &dir.not_the_temp_folder(),
            Vec::new(),
        );
        let before = fx.screen().join("\n");
        assert!(before.contains("3 bytes"), "{keymap:?}: {before}");
        dir.write("right/data.bin", b"\0\x01\x02\x03\x04\x05\x06");
        fx.refresh();
        let after = fx.screen().join("\n");
        assert!(after.contains("7 bytes"), "{keymap:?}: {after}");
    }
}

// ---- AC17: two files with a recovered copy show the sidebar ----

impl Fx {
    /// Moves the focus to the sidebar.
    fn focus_sidebar(&mut self) {
        for _ in 0..3 {
            if self.app.focus() == Focus::Sidebar {
                return;
            }
            match self.keymap {
                KeymapName::Meld => self.keys("ctrl+o"),
                KeymapName::Vim => self.keys("ctrl+w w"),
            }
        }
        assert_eq!(self.app.focus(), Focus::Sidebar, "{:?}", self.keymap);
    }
}

/// The run of `left` against `right` as `main` starts it with recovery: the store named from the
/// right side's path, its copies offered, written by the session's hook.
fn run_with_store(
    keymap: KeymapName,
    dir: &Dir,
    left: &Path,
    right: &Path,
    temp: &Path,
) -> (Fx, RecoveryStore) {
    let store = RecoveryStore::for_no_index(&recovery_root_in(dir), right);
    let copies = store.list().expect("list the store").copies;
    let recovered = copies.iter().map(|copy| copy.path.clone()).collect();
    let mut fx = Fx::run(keymap, left, right, temp, recovered);
    fx.app
        .set_recovery(store.clone(), copies, RecoveryCopies::default());
    fx.app.poll();
    (fx, store)
}

/// Two files, `old.txt` against `new.txt`, with a copy of `new.txt` left in the right file's
/// store when `copy` is given.
fn two_files_with_store(
    keymap: KeymapName,
    dir: &Dir,
    new_text: &str,
    copy: Option<&str>,
) -> (Fx, RecoveryStore, PathBuf) {
    let old = dir.write("old.txt", OLD.as_bytes());
    let new = dir.write("new.txt", new_text.as_bytes());
    if let Some(copy) = copy {
        let store = RecoveryStore::for_no_index(&recovery_root_in(dir), &new);
        leave_copy(&store, "new.txt", copy);
    }
    let (fx, store) = run_with_store(keymap, dir, &old, &new, &dir.not_the_temp_folder());
    (fx, store, new)
}

#[test]
fn ac17_two_files_with_a_copy_show_the_sidebar_with_the_bang_row_and_the_files_row() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (fx, _store, new) = two_files_with_store(keymap, &dir, NEW, Some(COPY));
        let path = new.to_string_lossy().into_owned();
        assert_eq!(
            fx.rows(),
            vec![('!', path.clone()), ('M', path)],
            "{keymap:?}"
        );
        assert_ne!(fx.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
    }
}

#[test]
fn ac17_the_bang_row_of_two_files_compares_the_copy_with_the_right_file() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (mut fx, _store, _new) = two_files_with_store(keymap, &dir, NEW, Some(COPY));
        assert_eq!(fx.left_text(), COPY.trim_end_matches('\n'), "{keymap:?}");
        assert_eq!(fx.right_text(), NEW.trim_end_matches('\n'), "{keymap:?}");
        assert!(fx.status().contains("1 recovered file"), "{keymap:?}");
    }
}

#[test]
fn ac17_moving_to_the_files_row_opens_the_comparison_of_the_two_files() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (mut fx, _store, _new) = two_files_with_store(keymap, &dir, NEW, Some(COPY));
        fx.next_file();
        assert_eq!(fx.left_text(), OLD.trim_end_matches('\n'), "{keymap:?}");
        assert_eq!(fx.right_text(), NEW.trim_end_matches('\n'), "{keymap:?}");
    }
}

#[test]
fn ac17_x_discards_the_copy_and_the_sidebar_follows_ac1_again() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (mut fx, store, new) = two_files_with_store(keymap, &dir, NEW, Some(COPY));
        fx.focus_sidebar();
        fx.keys("x");
        assert!(
            store.list().expect("list").copies.is_empty(),
            "{keymap:?}: the copy is deleted"
        );
        let path = new.to_string_lossy().into_owned();
        assert_eq!(fx.rows(), vec![('M', path)], "{keymap:?}");
        assert_eq!(fx.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        assert_ne!(fx.app.focus(), Focus::Sidebar, "{keymap:?}");
        if keymap == KeymapName::Meld {
            // As AC1 says, the toggle shows no sidebar for two files.
            fx.keys("ctrl+b");
            assert_eq!(fx.app.sidebar_placement(), Placement::Hidden);
        }
    }
}

#[test]
fn ac17_saving_the_bang_row_settles_it_and_the_sidebar_follows_ac1_again() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (mut fx, store, new) = two_files_with_store(keymap, &dir, NEW, Some(COPY));
        fx.save();
        assert!(store.list().expect("list").copies.is_empty(), "{keymap:?}");
        let path = new.to_string_lossy().into_owned();
        assert_eq!(fx.rows(), vec![('M', path)], "{keymap:?}");
        assert_eq!(fx.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
    }
}

#[test]
fn ac17_the_hook_writes_the_copy_of_two_files_under_the_right_files_name() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (mut fx, store, _new) = two_files_with_store(keymap, &dir, NEW, None);
        assert_eq!(fx.app.sidebar_placement(), Placement::Hidden, "{keymap:?}");
        fx.edit();
        (fx.app.recovery_hook())();
        let copies = store.list().expect("list the store").copies;
        assert_eq!(copies.len(), 1, "{keymap:?}");
        assert_eq!(copies[0].path, PathBuf::from("new.txt"), "{keymap:?}");
        assert_eq!(copies[0].content, EDITED.as_bytes(), "{keymap:?}");
    }
}

#[test]
fn ac17_the_next_run_of_two_files_offers_the_copy_the_hook_wrote() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (mut first, _store, _new) = two_files_with_store(keymap, &dir, NEW, None);
        first.edit();
        (first.app.recovery_hook())();
        drop(first);
        let old = dir.path().join("old.txt");
        let new = dir.path().join("new.txt");
        let (next, _store) = run_with_store(keymap, &dir, &old, &new, &dir.not_the_temp_folder());
        let path = new.to_string_lossy().into_owned();
        assert_eq!(
            next.rows(),
            vec![('!', path.clone()), ('M', path)],
            "{keymap:?}"
        );
        assert_eq!(
            next.left_text(),
            EDITED.trim_end_matches('\n'),
            "{keymap:?}"
        );
    }
}

// ---- AC18: copies keep a review open; an unlisted copy compares with its place ----

#[test]
fn ac18_two_identical_files_with_a_copy_offer_it() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (fx, _store, new) = two_files_with_store(keymap, &dir, OLD, Some(COPY));
        let path = new.to_string_lossy().into_owned();
        assert_eq!(fx.rows()[0], ('!', path), "{keymap:?}");
        assert_eq!(fx.left_text(), COPY.trim_end_matches('\n'), "{keymap:?}");
        assert_eq!(fx.right_text(), OLD.trim_end_matches('\n'), "{keymap:?}");
    }
}

/// Two directories without a differing file, with a copy of `rel` in the right directory's
/// store.
fn unlisted_fx(keymap: KeymapName, dir: &Dir, rel: &str) -> (Fx, RecoveryStore) {
    dir.write("left/same.txt", b"same\n");
    dir.write("right/same.txt", b"same\n");
    let (left, right) = (dir.path().join("left"), dir.path().join("right"));
    let store = RecoveryStore::for_no_index(&recovery_root_in(dir), &right);
    leave_copy(&store, rel, COPY);
    run_with_store(keymap, dir, &left, &right, &dir.not_the_temp_folder())
}

#[test]
fn ac18_an_unlisted_copy_compares_with_the_file_at_its_place_under_the_right_directory() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (fx, _store) = unlisted_fx(keymap, &dir, "same.txt");
        assert_eq!(fx.rows(), vec![('!', "same.txt".to_string())], "{keymap:?}");
        assert_eq!(fx.left_text(), COPY.trim_end_matches('\n'), "{keymap:?}");
        assert_eq!(fx.right_text(), "same", "{keymap:?}");
    }
}

#[test]
fn ac18_an_unlisted_copy_taken_across_and_saved_writes_the_right_file() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (mut fx, store) = unlisted_fx(keymap, &dir, "same.txt");
        fx.edit();
        fx.save();
        assert_eq!(
            fs::read(dir.path().join("right/same.txt")).expect("read"),
            b"Zsame\n",
            "{keymap:?}"
        );
        assert!(store.list().expect("list").copies.is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac18_an_unlisted_copy_of_a_link_saves_through_to_the_target() {
    for keymap in BOTH {
        let dir = Dir::new();
        let real = dir.write("work/real.txt", b"real\n");
        dir.write("left/same.txt", b"same\n");
        dir.write("right/same.txt", b"same\n");
        std::os::unix::fs::symlink(&real, dir.path().join("right/linked.txt")).expect("link");
        // The left file holds the target's text, so the review does not list the link.
        dir.write("left/linked.txt", b"real\n");
        let (left, right) = (dir.path().join("left"), dir.path().join("right"));
        let store = RecoveryStore::for_no_index(&recovery_root_in(&dir), &right);
        leave_copy(&store, "linked.txt", COPY);
        let (mut fx, _store) =
            run_with_store(keymap, &dir, &left, &right, &dir.not_the_temp_folder());
        assert_eq!(fx.rows()[0], ('!', "linked.txt".to_string()), "{keymap:?}");
        assert_eq!(fx.right_text(), "real", "{keymap:?}");
        fx.edit();
        fx.save();
        assert_eq!(fs::read(&real).expect("read"), b"Zreal\n", "{keymap:?}");
        let meta = fs::symlink_metadata(dir.path().join("right/linked.txt")).expect("link");
        assert!(meta.file_type().is_symlink(), "{keymap:?}: still a link");
    }
}

#[test]
fn ac18_an_unlisted_copy_in_the_temporary_folder_is_read_only() {
    for keymap in BOTH {
        let dir = Dir::new();
        dir.write("left/same.txt", b"same\n");
        dir.write("right/same.txt", b"same\n");
        let (left, right) = (dir.path().join("left"), dir.path().join("right"));
        let store = RecoveryStore::for_no_index(&recovery_root_in(&dir), &right);
        leave_copy(&store, "same.txt", COPY);
        let (mut fx, _store) = run_with_store(keymap, &dir, &left, &right, dir.path());
        assert_eq!(fx.right_text(), "same", "{keymap:?}");
        let (_, title) = fx.titles();
        assert!(title.contains("temporary copy"), "{keymap:?}: {title:?}");
        fx.edit();
        assert_eq!(fx.right_text(), "same", "{keymap:?}");
    }
}

#[test]
fn ac18_a_copy_whose_file_no_longer_exists_compares_with_an_empty_pane() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (fx, _store) = unlisted_fx(keymap, &dir, "gone/file.txt");
        assert_eq!(
            fx.rows(),
            vec![('!', "gone/file.txt".to_string())],
            "{keymap:?}"
        );
        assert_eq!(fx.left_text(), COPY.trim_end_matches('\n'), "{keymap:?}");
        assert_eq!(fx.right_text(), "", "{keymap:?}");
    }
}

#[test]
fn ac18_saving_a_copy_whose_file_no_longer_exists_creates_the_file() {
    for keymap in BOTH {
        let dir = Dir::new();
        let (mut fx, store) = unlisted_fx(keymap, &dir, "gone.txt");
        fx.typed_into_empty("new words");
        fx.save();
        let created = dir.path().join("right/gone.txt");
        assert_eq!(
            fs::read_to_string(&created).expect("the file is created"),
            "new words",
            "{keymap:?}"
        );
        assert!(store.list().expect("list").copies.is_empty(), "{keymap:?}");
        assert!(
            !fx.status().contains("deleted on disk"),
            "{keymap:?}: {}",
            fx.status()
        );
    }
}

impl Fx {
    /// Types `text` into the empty right pane, in the keymap's own way.
    fn typed_into_empty(&mut self, text: &str) {
        match self.keymap {
            KeymapName::Meld => self.typed(text),
            KeymapName::Vim => {
                self.keys("i");
                self.typed(text);
                self.keys("esc");
            }
        }
    }
}

// ---- AC15: a side read from a pipe is read once ----

/// A pipe holding `text`, its write end closed, named by its `/dev/fd` path as the shell's
/// process substitution `<(cmd)` names it; it can be read while the returned end is held.
fn pipe_holding(text: &str) -> (std::io::PipeReader, PathBuf) {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    let (reader, mut writer) = std::io::pipe().expect("make a pipe");
    writer.write_all(text.as_bytes()).expect("fill the pipe");
    drop(writer);
    let path = PathBuf::from(format!("/dev/fd/{}", reader.as_raw_fd()));
    (reader, path)
}

#[test]
fn ac15_refresh_keeps_the_text_of_a_left_side_read_from_a_pipe() {
    for keymap in BOTH {
        let dir = Dir::new();
        let new = dir.write("new.txt", NEW.as_bytes());
        let (_pipe, old) = pipe_holding(OLD);
        let mut fx = Fx::run(keymap, &old, &new, &dir.not_the_temp_folder(), Vec::new());
        assert_eq!(fx.left_text(), OLD.trim_end_matches('\n'), "{keymap:?}");
        fx.refresh();
        // A pipe gives its text once: reading it again would give nothing.
        assert_eq!(fx.left_text(), OLD.trim_end_matches('\n'), "{keymap:?}");
        assert_eq!(fx.right_text(), NEW.trim_end_matches('\n'), "{keymap:?}");
    }
}

#[test]
fn ac15_refresh_keeps_the_text_of_a_right_side_read_from_a_pipe() {
    for keymap in BOTH {
        let dir = Dir::new();
        let old = dir.write("old.txt", OLD.as_bytes());
        let (_pipe, new) = pipe_holding(NEW);
        let mut fx = Fx::run(keymap, &old, &new, &dir.not_the_temp_folder(), Vec::new());
        // What a pipe on the right shows at start-up depends on how the system names it.
        let before = fx.right_text();
        fx.refresh();
        assert_eq!(fx.right_text(), before, "{keymap:?}");
        assert_eq!(fx.left_text(), OLD.trim_end_matches('\n'), "{keymap:?}");
    }
}

// ---- AC18: only an unlisted copy's missing file is created by saving ----

#[test]
fn ac18_a_listed_right_file_removed_before_it_is_shown_is_not_created_again_by_saving() {
    for keymap in BOTH {
        let dir = Dir::new();
        dir.write("left/a.txt", OLD.as_bytes());
        dir.write("right/a.txt", NEW.as_bytes());
        dir.write("left/b.txt", OLD.as_bytes());
        let removed = dir.write("right/b.txt", NEW.as_bytes());
        let (left, right) = (dir.path().join("left"), dir.path().join("right"));
        let mut fx = Fx::run(
            keymap,
            &left,
            &right,
            &dir.not_the_temp_folder(),
            Vec::new(),
        );
        assert_eq!(fx.app.open_path(), Some(PathBuf::from("a.txt")));
        fs::remove_file(&removed).expect("remove the right file");
        fx.next_file();
        assert_eq!(fx.app.open_path(), Some(PathBuf::from("b.txt")));
        // The listed file keeps the text the review read, as in a git review.
        assert_eq!(fx.right_text(), NEW.trim_end_matches('\n'), "{keymap:?}");
        fx.edit();
        fx.save();
        assert!(
            !removed.exists(),
            "{keymap:?}: a listed file removed outside is not taken for a missing unlisted one"
        );
    }
}

// ---- AC16: SIGHUP, SIGTERM and a panic write the copies under --no-index ----

/// A terminal that accepts every command, for the session whose hook is under test.
struct Quiet;

impl crate::app::TerminalOps for Quiet {
    fn apply(&mut self, _command: crate::app::Command) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn ac16_sighup_sigterm_and_a_panic_write_the_copy_into_the_store_named_from_the_right_path() {
    use crate::app::startup::no_index_store;
    use crate::app::{Capabilities, Ending, Session};
    for (ending, writes) in [
        (Ending::Sighup, true),
        (Ending::Sigterm, true),
        (Ending::Panic, true),
        (Ending::Normal, false),
    ] {
        for keymap in BOTH {
            let dir = Dir::new();
            let (left, right) = refresh_trees(&dir);
            // As `main` does: the store is named from the right path as given, relative to the
            // current directory, and the session holds the hook of the copies the app publishes.
            let store = no_index_store(&recovery_root_in(&dir), dir.path(), Path::new("right"));
            let copies = RecoveryCopies::default();
            let mut session = Session::start(Quiet, &Capabilities::default(), false, copies.hook())
                .expect("the quiet terminal accepts every command");
            let mut fx = Fx::run(
                keymap,
                &left,
                &right,
                &dir.not_the_temp_folder(),
                Vec::new(),
            );
            fx.app.set_recovery(store.clone(), Vec::new(), copies);
            fx.app.poll();
            fx.edit();
            session.finish(ending);
            let listed = store.list().expect("list the store").copies;
            let written: Vec<(PathBuf, Vec<u8>)> = listed
                .into_iter()
                .map(|copy| (copy.path, copy.content))
                .collect();
            let expected = if writes {
                vec![(PathBuf::from("changed.txt"), EDITED.as_bytes().to_vec())]
            } else {
                Vec::new()
            };
            assert_eq!(written, expected, "{keymap:?}: ending {ending:?}");
        }
    }
}

// ---- AC9: conflict actions do not apply ----

#[test]
fn ac9_conflict_actions_do_not_apply_to_a_file_with_conflict_markers() {
    const MARKED: &str = "<<<<<<< ours\nmine\n=======\ntheirs\n>>>>>>> theirs\ntail\n";
    for keymap in BOTH {
        let dir = Dir::new();
        dir.write("left/a.txt", b"base\ntail\n");
        dir.write("right/a.txt", MARKED.as_bytes());
        let (left, right) = (dir.path().join("left"), dir.path().join("right"));
        let mut fx = Fx::load(keymap, &left, &right, &dir.not_the_temp_folder());
        // Outside git nothing is unmerged: the file is a modified one, not a conflict.
        assert_eq!(fx.rows(), vec![('M', "a.txt".to_string())], "{keymap:?}");
        // `take-both` with the cursor on the markers leaves them.
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+u"),
            KeymapName::Vim => fx.keys("g b"),
        }
        assert_eq!(fx.right_text(), MARKED.trim_end_matches('\n'), "{keymap:?}");
        // `cycle-conflict-side` leaves the left pane.
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+t"),
            KeymapName::Vim => fx.keys("g s"),
        }
        assert_eq!(fx.left_text(), "base\ntail", "{keymap:?}");
        // `next-conflict` finds no block.
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+k"),
            KeymapName::Vim => fx.keys("] n"),
        }
        let status = fx.status();
        assert!(status.contains("no conflicts"), "{keymap:?}: {status:?}");
    }
}

// ---- AC7: the 8000-byte probe ----

#[test]
fn ac7_a_nul_at_byte_7999_is_binary_and_one_at_byte_8000_is_not() {
    let dir = Dir::new();
    let with_nul = |at: usize| {
        let mut bytes = vec![b'x'; 9_000];
        bytes[at] = 0;
        bytes
    };
    dir.write("left/a.bin", b"old\n");
    dir.write("right/a.bin", &with_nul(7_999));
    dir.write("left/b.txt", b"old\n");
    dir.write("right/b.txt", &with_nul(8_000));
    let mut fx = Fx::load(
        KeymapName::Meld,
        &dir.path().join("left"),
        &dir.path().join("right"),
        &dir.not_the_temp_folder(),
    );
    assert_eq!(fx.app.open_path(), Some(PathBuf::from("a.bin")));
    let screen = fx.screen().join("\n");
    assert!(screen.contains("binary file"), "{screen}");
    fx.next_file();
    assert_eq!(fx.app.open_path(), Some(PathBuf::from("b.txt")));
    let screen = fx.screen().join("\n");
    assert!(!screen.contains("binary file"), "{screen}");
    assert!(fx.right_text().starts_with("xxx"));
}
