//! S051 tests: saving, the disk checks and their prompts (AC1 to AC17; D006, D017, D018, D043,
//! D055, D058, D063).
//!
//! The application works on real files in a throwaway directory: a loader reads them the way
//! mend-core does (decoding the bytes), [`App::set_root`] says where they are, and the tests read
//! the disk back. Modification times are set explicitly with `File::set_modified`, so no test
//! depends on the clock, on timestamp granularity or on sleeping. Every file starts at [`at`]`(0)`,
//! so a file mend wrote shows by its new time and a file it did not write keeps `at(0)`.
//!
//! The files hold `hello world`, `second line here` and `third`, each line ended, so the right
//! cursor starts on row 0, column 0 (the left side's first line differs, D061). Both keymaps edit
//! the same way: typing `Z` at the start of the file (meld), or `i`, `Z`, `esc` (vim), so an
//! edited file reads `Zhello world` on its first line.
//!
//! Where the design leaves a choice open the test accepts both readings and says so.

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use crossterm::event::{
    Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile};
use mend_core::keymap::{KeyCode, KeyEvent, KeySequence};
use mend_core::review::{ReviewModel, decode};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{App, Look, Setup, SideNames};
use crate::app::loader::{Loaded, Loader};
use crate::ui::status::Message;

const WIDTH: u16 = 120;
const HEIGHT: u16 = 14;
const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

const LEFT: &str = "old first\nsecond line here\nthird";
const DISK: &str = "hello world\nsecond line here\nthird\n";
/// What [`DISK`] reads after [`Fx::edit`].
const EDITED: &str = "Zhello world\nsecond line here\nthird\n";
/// [`DISK`] with `hello` spelled `jello`: the same size, other bytes.
const FORMATTED: &str = "jello world\nsecond line here\nthird\n";

const OVERWRITE_PROMPT: &str = "changed on disk: o overwrite \u{b7} r reload \u{b7} c cancel";
const DELETED_PROMPT: &str = "was deleted on disk: o overwrite \u{b7} r reload \u{b7} c cancel";

/// A fixed modification time, `secs` seconds after a base date, with a nanosecond part.
fn at(secs: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::new(1_700_000_000 + secs, 123_456_789)
}

fn set_mtime(path: &Path, when: SystemTime) {
    File::options()
        .write(true)
        .open(path)
        .expect("open for set_modified")
        .set_modified(when)
        .expect("set_modified");
}

/// A throwaway directory that is removable again even after a test made parts of it read-only.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("mend-s051-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).expect("create temp dir");
        Dir(path.canonicalize().expect("canonicalize temp dir"))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        fn open_up(dir: &Path) {
            let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o755));
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    open_up(&entry.path());
                }
            }
        }
        open_up(&self.0);
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Whether permissions stop this process from creating a file in `dir`. A process running as
/// root ignores them, so a test that relies on them returns early there instead of failing.
fn creating_is_refused(dir: &Path) -> bool {
    let probe = dir.join(".mend-s051-probe");
    match File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            eprintln!("permissions are not enforced (root?): skipping the test");
            false
        }
        Err(_) => true,
    }
}

/// Whether permissions stop this process from reading `file`; see [`creating_is_refused`].
fn reading_is_refused(file: &Path) -> bool {
    if fs::read(file).is_ok() {
        eprintln!("permissions are not enforced (root?): skipping the test");
        return false;
    }
    true
}

/// A loader that reads each file from the directory at once, decoding it as mend-core does.
struct DiskLoader {
    root: PathBuf,
    pending: Vec<Loaded>,
}

impl Loader for DiskLoader {
    fn start(&mut self, path: &Path) {
        let bytes = fs::read(self.root.join(path)).expect("the fixture file exists");
        let decoded = decode(&bytes);
        self.pending.push(Loaded {
            path: path.to_path_buf(),
            left: LEFT.to_string(),
            right: decoded.text,
            right_read_only: decoded.read_only,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.pending)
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
        other => panic!("test helper has no terminal key for {other:?}"),
    };
    Event::Key(CtKeyEvent::new(code, modifiers))
}

/// The application over a directory of files.
struct Fx {
    app: App,
    dir: Dir,
    keymap: KeymapName,
}

impl Fx {
    /// A review of `a.rs` holding [`DISK`], in `keymap`.
    fn new(keymap: KeymapName) -> Fx {
        Fx::files(keymap, &[("a.rs", DISK.as_bytes())], false)
    }

    /// A review of `a.rs` and `b.rs` holding [`DISK`].
    fn two(keymap: KeymapName) -> Fx {
        Fx::files(
            keymap,
            &[("a.rs", DISK.as_bytes()), ("b.rs", DISK.as_bytes())],
            false,
        )
    }

    /// A review of `files`, each written with the time `at(0)`; under `--staged` when `staged`.
    fn files(keymap: KeymapName, files: &[(&str, &[u8])], staged: bool) -> Fx {
        let dir = Dir::new();
        let mut model = ReviewModel::new();
        let changes: Vec<ChangedFile> = files.iter().map(|(path, _)| modified(path)).collect();
        model.refresh(&changes, &[], &[], &[]);
        for (path, bytes) in files {
            let full = dir.path().join(path);
            fs::create_dir_all(full.parent().expect("a parent")).expect("create parent");
            fs::write(&full, bytes).expect("write fixture");
            set_mtime(&full, at(0));
        }
        let loader = DiskLoader {
            root: dir.path().to_path_buf(),
            pending: Vec::new(),
        };
        let look = Look {
            sides: SideNames::new("HEAD", staged),
            ..Look::default()
        };
        let config = Config {
            keymap,
            ..Config::default()
        };
        let mut app = App::new(Setup {
            config,
            model,
            loader: Box::new(loader),
            size: (WIDTH, HEIGHT),
            look,
        });
        app.set_root(dir.path().to_path_buf());
        if staged {
            app.set_staged(true);
        }
        app.poll();
        Fx { app, dir, keymap }
    }

    fn event(&mut self, event: Event) {
        self.app.handle(event);
        self.app.poll();
    }

    /// Presses the keys of `notation`, such as `ctrl+s` or `alt+shift+down`.
    fn keys(&mut self, notation: &str) {
        let sequence = KeySequence::parse(notation).expect("test notation is valid");
        for key in sequence.events() {
            self.event(terminal_key(*key));
        }
    }

    /// Types `text` one printable character at a time.
    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.event(Event::Key(CtKeyEvent::new(
                CtKey::Char(c),
                KeyModifiers::NONE,
            )));
        }
    }

    /// Runs the vim command line `command`, such as `:wq`.
    fn command(&mut self, command: &str) {
        self.typed(command);
        self.keys("enter");
    }

    /// A key that changes nothing but the cursor: it does not remove an error message.
    fn idle(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("right"),
            KeymapName::Vim => self.keys("l"),
        }
    }

    /// Moves the cursor down `rows` lines.
    fn down(&mut self, rows: usize) {
        for _ in 0..rows {
            match self.keymap {
                KeymapName::Meld => self.keys("down"),
                KeymapName::Vim => self.keys("j"),
            }
        }
    }

    /// Clicks the sidebar row of `rel`, which opens it (D012).
    fn click_row(&mut self, rel: &str) {
        let screen = self.screen();
        let row = screen
            .iter()
            .position(|row| row.trim_start().starts_with(rel) || row.contains(&format!(" {rel}")))
            .expect("the sidebar row is drawn");
        self.event(Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 2,
            row: u16::try_from(row).expect("a screen row"),
            modifiers: KeyModifiers::NONE,
        }));
    }

    /// Undoes with the keymap's own key.
    fn undo(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+z"),
            KeymapName::Vim => self.keys("u"),
        }
    }

    /// Types `Z` at the start of the open file's right pane.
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

    /// `save` with the keymap's own way.
    fn save(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+s"),
            KeymapName::Vim => self.command(":w"),
        }
    }

    /// `save-all` with the keymap's own way.
    fn save_all(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+shift+l"),
            KeymapName::Vim => self.command(":wa"),
        }
    }

    /// `quit` with the keymap's own way.
    fn quit(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+q"),
            KeymapName::Vim => self.command(":q"),
        }
    }

    /// `next-file` (`forward`) or `previous-file`.
    fn step(&mut self, forward: bool) {
        match (self.keymap, forward) {
            (KeymapName::Meld, true) => self.keys("alt+shift+down"),
            (KeymapName::Meld, false) => self.keys("alt+shift+up"),
            (KeymapName::Vim, true) => self.keys("] f"),
            (KeymapName::Vim, false) => self.keys("[ f"),
        }
    }

    /// Opens another file and then the open one again, so that it is shown anew (D018).
    fn away_and_back(&mut self) {
        let start = self.app.open_path();
        self.step(true);
        if self.app.open_path() == start {
            // The last file: go to the one before and return.
            self.step(false);
            self.step(true);
        } else {
            self.step(false);
        }
        assert_eq!(self.app.open_path(), start, "the file is shown again");
    }

    /// Moves to the next file and edits it, for tests with several files.
    fn edit_next(&mut self) {
        self.step(true);
        self.edit();
    }

    /// Writes `bytes` over `rel` as another program would, with the modification time `at(secs)`.
    fn outside(&self, rel: &str, bytes: &[u8], secs: u64) {
        let full = self.dir.path().join(rel);
        fs::write(&full, bytes).expect("write outside");
        set_mtime(&full, at(secs));
    }

    /// The file's text, or `<missing>` when there is no such file.
    fn disk(&self, rel: &str) -> String {
        match fs::read(self.dir.path().join(rel)) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(_) => "<missing>".to_string(),
        }
    }

    fn mtime(&self, rel: &str) -> SystemTime {
        fs::metadata(self.dir.path().join(rel))
            .and_then(|meta| meta.modified())
            .expect("modification time")
    }

    /// The names in the directory, to see that no temporary file stays.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.dir.path())
            .expect("read the directory")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn unsaved(&self) -> Vec<String> {
        self.app
            .unsaved_paths()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }

    fn right_text(&self) -> String {
        self.app.right_text()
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

    /// The status line, the last row of the screen.
    fn status(&mut self) -> String {
        self.screen().pop().unwrap_or_default()
    }

    /// Whether the sidebar row of `a.rs` and the right pane's title carry the `●` mark.
    fn marks(&mut self) -> (bool, bool) {
        let screen = self.screen();
        let title = screen
            .iter()
            .find(|row| row.contains("working tree") || row.contains("index"))
            .expect("the right pane's title is drawn");
        let sidebar = screen
            .iter()
            .find(|row| row.contains("a.rs") && row != &title)
            .expect("the sidebar row of a.rs is drawn");
        (sidebar.contains('\u{25cf}'), title.contains('\u{25cf}'))
    }

    /// Whether the status line carries an error message, which stays until `esc`.
    fn has_error(&self) -> bool {
        matches!(self.app.status.message(), Some(Message::Error(_)))
    }
}

// ---- AC1: save and save-all write what has changed, and only then ----

#[test]
fn ac1_save_writes_the_current_file() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}: nothing written yet");
        fx.save();
        assert_eq!(fx.disk("a.rs"), EDITED, "{keymap:?}");
        assert_eq!(fx.names(), ["a.rs"], "{keymap:?}: no temporary file stays");
    }
}

#[test]
fn ac1_save_writes_only_the_current_file() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        fx.edit_next();
        // Back on a.rs, whose edit is kept: only the open file is saved.
        fx.step(false);
        fx.save();
        assert_eq!(fx.disk("a.rs"), EDITED, "{keymap:?}");
        assert_eq!(fx.disk("b.rs"), DISK, "{keymap:?}: b.rs is not written");
        assert_eq!(fx.mtime("b.rs"), at(0), "{keymap:?}");
        assert_eq!(fx.unsaved(), ["b.rs"], "{keymap:?}");
    }
}

#[test]
fn ac1_save_all_writes_every_file_with_unsaved_edits_and_no_other() {
    for keymap in BOTH {
        let mut fx = Fx::files(
            keymap,
            &[
                ("a.rs", DISK.as_bytes()),
                ("b.rs", DISK.as_bytes()),
                ("c.rs", DISK.as_bytes()),
            ],
            false,
        );
        fx.edit();
        fx.edit_next();
        assert_eq!(fx.unsaved(), ["a.rs", "b.rs"], "{keymap:?}");
        fx.save_all();
        assert_eq!(fx.disk("a.rs"), EDITED, "{keymap:?}");
        assert_eq!(fx.disk("b.rs"), EDITED, "{keymap:?}");
        assert_eq!(fx.disk("c.rs"), DISK, "{keymap:?}");
        assert_eq!(
            fx.mtime("c.rs"),
            at(0),
            "{keymap:?}: c.rs was never written"
        );
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac1_a_buffer_that_has_not_changed_is_never_written() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.save();
        fx.save_all();
        assert_eq!(fx.mtime("a.rs"), at(0), "{keymap:?}: an unedited file");
        // Edited and undone back to the text that was read: clean again (S047 AC13).
        fx.edit();
        fx.undo();
        assert!(fx.unsaved().is_empty(), "{keymap:?}: undone back to clean");
        fx.save();
        fx.save_all();
        assert_eq!(fx.mtime("a.rs"), at(0), "{keymap:?}: an edit undone");
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}");
    }
}

#[test]
fn ac1_a_saved_buffer_is_not_written_again() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.save();
        assert_ne!(fx.mtime("a.rs"), at(0), "{keymap:?}: the first save wrote");
        set_mtime(&fx.dir.path().join("a.rs"), at(5));
        fx.save();
        fx.save_all();
        assert_eq!(
            fx.mtime("a.rs"),
            at(5),
            "{keymap:?}: nothing to write again"
        );
    }
}

#[test]
fn ac1_files_are_written_only_by_the_save_actions() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        // Moving between files, and quitting by discarding, write nothing.
        fx.away_and_back();
        fx.quit();
        fx.keys("d");
        assert_eq!(fx.app.exit_code(), Some(0), "{keymap:?}");
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}");
        assert_eq!(fx.mtime("a.rs"), at(0), "{keymap:?}");
    }
}

// ---- AC2: after a save the mark is gone and the status line says so ----

#[test]
fn ac2_after_a_save_the_marks_are_gone_and_the_status_line_says_saved() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        assert_eq!(fx.marks(), (true, true), "{keymap:?}: edited");
        fx.save();
        assert_eq!(fx.marks(), (false, false), "{keymap:?}: saved");
        let status = fx.status();
        assert!(status.contains("saved a.rs"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac2_save_all_clears_the_marks_too() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.save_all();
        assert_eq!(fx.marks(), (false, false), "{keymap:?}");
    }
}

// ---- AC3: a failed save keeps the buffer unsaved and the error until esc ----

/// A review of `sub/b.rs` whose directory cannot be written, so that the temporary file of the
/// atomic write cannot be created (D043).
/// `None` where permissions are not enforced.
fn unwritable(keymap: KeymapName) -> Option<Fx> {
    let fx = Fx::files(keymap, &[("sub/b.rs", DISK.as_bytes())], false);
    let sub = fx.dir.path().join("sub");
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o555))
        .expect("make the directory read-only");
    creating_is_refused(&sub).then_some(fx)
}

#[test]
fn ac3_a_failed_save_keeps_the_buffer_unsaved_and_the_error_until_esc() {
    for keymap in BOTH {
        let Some(mut fx) = unwritable(keymap) else {
            return;
        };
        let quiet = fx.status();
        fx.edit();
        fx.save();
        assert_eq!(fx.unsaved(), ["sub/b.rs"], "{keymap:?}: still unsaved");
        assert_eq!(
            fx.disk("sub/b.rs"),
            DISK,
            "{keymap:?}: the file is as it was"
        );
        assert!(fx.has_error(), "{keymap:?}: an error is shown");
        let error = fx.status();
        assert_ne!(error, quiet, "{keymap:?}: the status line shows it");
        assert!(
            error.contains("cannot save sub/b.rs: "),
            "{keymap:?}: it names the file: {error:?}"
        );
        // Other keys leave the error in place.
        fx.idle();
        fx.idle();
        assert!(fx.has_error(), "{keymap:?}: still there after other keys");
        assert_eq!(fx.status(), error, "{keymap:?}");
        fx.keys("esc");
        assert!(!fx.has_error(), "{keymap:?}: esc removes it");
        assert_eq!(
            fx.unsaved(),
            ["sub/b.rs"],
            "{keymap:?}: the edit is still unsaved"
        );
    }
}

#[test]
fn ac3_a_failed_save_shows_the_unsaved_mark() {
    for keymap in BOTH {
        let Some(mut fx) = unwritable(keymap) else {
            return;
        };
        fx.edit();
        fx.save();
        let screen = fx.screen();
        let marked = screen.iter().filter(|row| row.contains('\u{25cf}')).count();
        assert_eq!(
            marked, 2,
            "{keymap:?}: the sidebar row and the title\n{screen:#?}"
        );
    }
}

// ---- AC4: a file shown is checked; one without edits is reloaded silently ----

#[test]
fn ac4_a_changed_file_without_edits_is_reloaded_silently_when_shown() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        // The same size, a new modification time.
        fx.outside("a.rs", FORMATTED.as_bytes(), 10);
        fx.away_and_back();
        assert!(fx.right_text().starts_with("jello world"), "{keymap:?}");
        assert!(fx.unsaved().is_empty(), "{keymap:?}: the buffer is clean");
        assert_eq!(fx.marks(), (false, false), "{keymap:?}");
        let status = fx.status();
        assert!(status.contains("reloaded a.rs"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac4_a_change_of_size_alone_is_detected_too() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        // The old modification time is restored, only the size differs.
        fx.outside("a.rs", b"hello world\nsecond line here\nthird\nfourth\n", 0);
        fx.away_and_back();
        assert!(fx.right_text().contains("fourth"), "{keymap:?}");
        let status = fx.status();
        assert!(status.contains("reloaded a.rs"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac4_a_change_of_time_alone_with_identical_content_is_ignored() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.outside("a.rs", DISK.as_bytes(), 10);
        fx.away_and_back();
        assert!(fx.right_text().starts_with("hello world"), "{keymap:?}");
        let status = fx.status();
        assert!(!status.contains("reloaded"), "{keymap:?}: {status:?}");
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
        // The change of time was recorded: touching again is as quiet.
        fx.outside("a.rs", DISK.as_bytes(), 20);
        fx.away_and_back();
        assert!(!fx.status().contains("reloaded"), "{keymap:?}");
    }
}

#[test]
fn ac4_a_file_that_did_not_change_is_not_reloaded() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.away_and_back();
        let status = fx.status();
        assert!(!status.contains("reloaded"), "{keymap:?}: {status:?}");
    }
}

/// `n` numbered lines `line 0`, `line 1`, ... each ended.
fn numbered(n: usize) -> String {
    (0..n).map(|i| format!("line {i}\n")).collect()
}

/// A review of `a.rs`, holding [`numbered`]`(60)`, and `b.rs`, with the right cursor of `a.rs`
/// moved down to row 40 and the pane drawn, so that it is scrolled.
fn scrolled(keymap: KeymapName) -> Fx {
    let long = numbered(60);
    let mut fx = Fx::files(
        keymap,
        &[("a.rs", long.as_bytes()), ("b.rs", DISK.as_bytes())],
        false,
    );
    fx.down(40);
    fx.screen();
    assert_eq!(
        fx.app.right_cursor_row(),
        40,
        "{keymap:?}: the cursor moved"
    );
    assert!(
        fx.app.right_view_offset() > 0,
        "{keymap:?}: the pane is scrolled"
    );
    fx
}

#[test]
fn ac4_a_reload_keeps_the_cursor_and_scroll_lines() {
    for keymap in BOTH {
        let mut fx = scrolled(keymap);
        let offset = fx.app.right_view_offset();
        // The new text has the same number of lines, one of them changed, far from the cursor.
        let same = numbered(60).replace("line 55\n", "LINE 55\n");
        fx.outside("a.rs", same.as_bytes(), 10);
        fx.away_and_back();
        assert!(fx.right_text().contains("LINE 55"), "{keymap:?}: reloaded");
        assert_eq!(fx.app.right_cursor_row(), 40, "{keymap:?}: the cursor line");
        assert_eq!(fx.app.right_view_offset(), offset, "{keymap:?}: the scroll");
    }
}

#[test]
fn ac4_a_reload_clamps_the_cursor_and_scroll_lines_to_the_new_length() {
    for keymap in BOTH {
        let mut fx = scrolled(keymap);
        // The file shrinks to five lines, the last one unended so that it is the buffer's last
        // row too: both are clamped to it.
        let short = numbered(5);
        fx.outside("a.rs", short.trim_end().as_bytes(), 20);
        fx.away_and_back();
        assert!(fx.right_text().contains("line 4"), "{keymap:?}: reloaded");
        assert!(!fx.right_text().contains("line 5"), "{keymap:?}");
        assert_eq!(fx.app.right_cursor_row(), 4, "{keymap:?}: the cursor line");
        assert_eq!(fx.app.right_view_offset(), 4, "{keymap:?}: the scroll");
    }
}

#[test]
fn ac4_a_reload_clears_the_undo_history() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        // An edit and its save leave an undo step behind.
        fx.edit();
        fx.save();
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
        fx.outside("a.rs", FORMATTED.as_bytes(), 10);
        fx.away_and_back();
        assert!(
            fx.right_text().starts_with("jello world"),
            "{keymap:?}: reloaded"
        );
        fx.undo();
        assert!(
            fx.right_text().starts_with("jello world"),
            "{keymap:?}: nothing to undo, got {:?}",
            fx.right_text()
        );
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
    }
}

// ---- AC5 and AC10: a file with unsaved edits warns instead of reloading ----

#[test]
fn ac5_a_changed_file_with_edits_warns_and_keeps_the_edits() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        fx.outside("a.rs", FORMATTED.as_bytes(), 10);
        fx.away_and_back();
        assert!(
            fx.right_text().starts_with("Zhello world"),
            "{keymap:?}: edits stay"
        );
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
        assert!(
            fx.has_error(),
            "{keymap:?}: the warning is an error message"
        );
        assert_eq!(fx.disk("a.rs"), FORMATTED, "{keymap:?}: nothing is written");
    }
}

#[test]
fn ac10_the_warning_names_the_path_and_that_it_changed_on_disk() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        fx.outside("a.rs", FORMATTED.as_bytes(), 10);
        fx.away_and_back();
        let status = fx.status();
        assert!(
            status.contains("a.rs changed on disk"),
            "{keymap:?}: {status:?}"
        );
        // It is the warning, not the prompt: the prompt comes with saving (AC6).
        assert!(!status.contains("o overwrite"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac10_a_file_with_edits_that_did_not_change_gives_no_warning() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        fx.away_and_back();
        let status = fx.status();
        assert!(
            !status.contains("changed on disk"),
            "{keymap:?}: {status:?}"
        );
        assert!(!fx.has_error(), "{keymap:?}");
    }
}

// ---- AC6: saving a file changed on disk asks ----

/// A review whose `a.rs` was edited in mend and then changed by another program, then saved.
fn conflicting(keymap: KeymapName) -> Fx {
    let mut fx = Fx::new(keymap);
    fx.edit();
    fx.outside("a.rs", FORMATTED.as_bytes(), 10);
    fx.save();
    fx
}

#[test]
fn ac6_saving_a_file_changed_on_disk_opens_the_prompt_and_writes_nothing() {
    for keymap in BOTH {
        let mut fx = conflicting(keymap);
        let status = fx.status();
        assert!(
            status.contains(&format!("a.rs {OVERWRITE_PROMPT}")),
            "{keymap:?}: {status:?}"
        );
        assert_eq!(
            fx.disk("a.rs"),
            FORMATTED,
            "{keymap:?}: nothing written yet"
        );
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
    }
}

#[test]
fn ac6_o_overwrites_with_mends_edits() {
    for keymap in BOTH {
        let mut fx = conflicting(keymap);
        fx.keys("o");
        assert_eq!(fx.disk("a.rs"), EDITED, "{keymap:?}");
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
        assert_eq!(fx.marks(), (false, false), "{keymap:?}");
        let status = fx.status();
        assert!(
            !status.contains("o overwrite"),
            "{keymap:?}: the prompt closed"
        );
    }
}

#[test]
fn ac6_r_reloads_from_disk_dropping_the_edits_and_the_undo_history() {
    for keymap in BOTH {
        let mut fx = conflicting(keymap);
        fx.keys("r");
        assert_eq!(fx.disk("a.rs"), FORMATTED, "{keymap:?}: nothing is written");
        assert!(fx.right_text().starts_with("jello world"), "{keymap:?}");
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
        assert_eq!(fx.marks(), (false, false), "{keymap:?}");
        fx.undo();
        assert!(
            fx.right_text().starts_with("jello world"),
            "{keymap:?}: the undo history is cleared, got {:?}",
            fx.right_text()
        );
    }
}

#[test]
fn ac6_c_and_esc_cancel_and_keep_the_edits() {
    for keymap in BOTH {
        for answer in ["c", "esc"] {
            let mut fx = conflicting(keymap);
            fx.keys(answer);
            assert_eq!(
                fx.disk("a.rs"),
                FORMATTED,
                "{keymap:?} {answer}: nothing written"
            );
            assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?} {answer}: edits stay");
            assert!(
                fx.right_text().starts_with("Zhello world"),
                "{keymap:?} {answer}"
            );
            let status = fx.status();
            assert!(
                !status.contains("o overwrite"),
                "{keymap:?} {answer}: {status:?}"
            );
        }
    }
}

#[test]
fn ac6_enter_alone_selects_nothing() {
    for keymap in BOTH {
        let mut fx = conflicting(keymap);
        fx.keys("enter");
        let status = fx.status();
        assert!(
            status.contains(OVERWRITE_PROMPT),
            "{keymap:?}: still open: {status:?}"
        );
        assert_eq!(fx.disk("a.rs"), FORMATTED, "{keymap:?}");
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
        assert!(fx.right_text().starts_with("Zhello world"), "{keymap:?}");
        // Another key is no answer either.
        fx.keys("x");
        assert!(fx.status().contains(OVERWRITE_PROMPT), "{keymap:?}");
    }
}

// ---- AC7: the check is repeated just before the write ----

#[test]
fn ac7_a_change_after_the_last_check_is_caught_when_saving() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        // The file is shown again and found unchanged: no warning.
        fx.away_and_back();
        assert!(!fx.status().contains("changed on disk"), "{keymap:?}");
        // Then another program changes it, and mend is not told before the save.
        fx.outside("a.rs", FORMATTED.as_bytes(), 10);
        fx.save();
        let status = fx.status();
        assert!(status.contains(OVERWRITE_PROMPT), "{keymap:?}: {status:?}");
        assert_eq!(fx.disk("a.rs"), FORMATTED, "{keymap:?}: nothing written");
    }
}

#[test]
fn ac7_a_second_change_after_the_warning_is_caught_when_saving() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        fx.outside("a.rs", FORMATTED.as_bytes(), 10);
        fx.away_and_back();
        assert!(
            fx.status().contains("a.rs changed on disk"),
            "{keymap:?}: warned"
        );
        // Between the warning and the save the file changes again.
        fx.outside("a.rs", b"third version\n", 20);
        fx.save();
        let status = fx.status();
        assert!(status.contains(OVERWRITE_PROMPT), "{keymap:?}: {status:?}");
        assert_eq!(
            fx.disk("a.rs"),
            "third version\n",
            "{keymap:?}: nothing written"
        );
        fx.keys("c");
        assert_eq!(fx.disk("a.rs"), "third version\n", "{keymap:?}");
    }
}

#[test]
fn ac7_save_all_checks_every_file_before_its_write() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        fx.outside("a.rs", FORMATTED.as_bytes(), 10);
        fx.save_all();
        assert_eq!(
            fx.disk("a.rs"),
            FORMATTED,
            "{keymap:?}: a.rs is not overwritten"
        );
        assert!(fx.status().contains(OVERWRITE_PROMPT), "{keymap:?}");
    }
}

// ---- AC8: the quit prompt and the vim quit commands save ----

#[test]
fn ac8_s_in_the_quit_prompt_saves_all_and_quits() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        fx.edit_next();
        fx.quit();
        assert_eq!(
            fx.app.exit_code(),
            None,
            "{keymap:?}: the prompt asks first"
        );
        fx.keys("s");
        assert_eq!(fx.disk("a.rs"), EDITED, "{keymap:?}");
        assert_eq!(fx.disk("b.rs"), EDITED, "{keymap:?}");
        assert_eq!(fx.app.exit_code(), Some(0), "{keymap:?}");
    }
}

#[test]
fn ac8_wq_and_x_save_the_current_file_and_quit() {
    for command in [":wq", ":x"] {
        let mut fx = Fx::new(KeymapName::Vim);
        fx.edit();
        fx.command(command);
        assert_eq!(fx.disk("a.rs"), EDITED, "{command}");
        assert_eq!(fx.app.exit_code(), Some(0), "{command}");
    }
}

#[test]
fn ac8_wq_and_x_save_only_the_current_file() {
    for command in [":wq", ":x"] {
        let mut fx = Fx::two(KeymapName::Vim);
        fx.edit();
        fx.edit_next();
        fx.command(command);
        assert_eq!(fx.disk("b.rs"), EDITED, "{command}: the current file");
        assert_eq!(fx.disk("a.rs"), DISK, "{command}: the other is not written");
        assert_eq!(fx.mtime("a.rs"), at(0), "{command}");
    }
}

#[test]
fn ac8_wqa_and_xa_save_all_and_quit() {
    for command in [":wqa", ":xa"] {
        let mut fx = Fx::two(KeymapName::Vim);
        fx.edit();
        fx.edit_next();
        fx.command(command);
        assert_eq!(fx.disk("a.rs"), EDITED, "{command}");
        assert_eq!(fx.disk("b.rs"), EDITED, "{command}");
        assert_eq!(fx.app.exit_code(), Some(0), "{command}");
    }
}

#[test]
fn ac8_wq_without_edits_quits_and_writes_nothing() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.command(":wq");
    assert_eq!(fx.app.exit_code(), Some(0));
    assert_eq!(fx.mtime("a.rs"), at(0));
}

// ---- AC9 and AC12: read-only buffers are never written and say why ----

/// Files that cannot be edited: not UTF-8, and mixing line endings.
const NOT_UTF8: &[u8] = b"caf\xe9\nsecond line here\nthird\n";
const MIXED: &[u8] = b"hello\r\nsecond line here\nthird\n";

/// Tries to edit the review's `rel`, presses `save` and `save-all`, and checks that nothing was
/// written.
fn assert_nothing_written(mut fx: Fx, rel: &str, what: &str) {
    let before = fs::read(fx.dir.path().join(rel)).expect("read");
    let names = fx.names();
    fx.edit();
    fx.save();
    fx.save_all();
    assert_eq!(
        fs::read(fx.dir.path().join(rel)).expect("read"),
        before,
        "{what}: the bytes are as they were"
    );
    assert_eq!(fx.mtime(rel), at(0), "{what}: the file was not written");
    assert_eq!(fx.names(), names, "{what}: no temporary file");
    assert!(fx.unsaved().is_empty(), "{what}");
}

#[test]
fn ac9_save_and_save_all_write_nothing_under_staged() {
    for keymap in BOTH {
        let fx = Fx::files(keymap, &[("a.rs", DISK.as_bytes())], true);
        assert_nothing_written(fx, "a.rs", &format!("{keymap:?} --staged"));
    }
}

#[test]
fn ac9_save_and_save_all_write_nothing_for_a_file_that_is_not_utf8() {
    for keymap in BOTH {
        let fx = Fx::files(keymap, &[("a.rs", NOT_UTF8)], false);
        assert_nothing_written(fx, "a.rs", &format!("{keymap:?} not UTF-8"));
    }
}

#[test]
fn ac9_save_and_save_all_write_nothing_for_a_file_with_mixed_line_endings() {
    for keymap in BOTH {
        let fx = Fx::files(keymap, &[("a.rs", MIXED)], false);
        assert_nothing_written(fx, "a.rs", &format!("{keymap:?} mixed"));
    }
}

#[test]
fn ac12_save_in_history_mode_says_read_only_commit() {
    // Q299: history mode's panes are read-only as a commit's, not as `--staged`'s (D076).
    for keymap in BOTH {
        let mut fx = Fx::files(keymap, &[("a.rs", DISK.as_bytes())], false);
        fx.app.set_history(super::history::HistoryRun {
            commits: Vec::new(),
            more: false,
        });
        fx.save();
        let status = fx.status();
        assert!(
            status.contains("read-only: commit"),
            "{keymap:?}: {status:?}"
        );
        assert!(!status.contains("--staged"), "{keymap:?}: {status:?}");
    }
}

/// The status line after `save` in a review of `a.rs` that cannot be edited.
fn read_only_status(keymap: KeymapName, bytes: &[u8], staged: bool) -> String {
    let mut fx = Fx::files(keymap, &[("a.rs", bytes)], staged);
    fx.save();
    fx.status()
}

#[test]
fn ac12_save_under_staged_says_read_only_staged() {
    for keymap in BOTH {
        let status = read_only_status(keymap, DISK.as_bytes(), true);
        assert!(
            status.contains("read-only: --staged"),
            "{keymap:?}: {status:?}"
        );
    }
}

#[test]
fn ac12_save_on_a_file_that_is_not_utf8_says_so() {
    for keymap in BOTH {
        let status = read_only_status(keymap, NOT_UTF8, false);
        assert!(
            status.contains("read-only: not UTF-8"),
            "{keymap:?}: {status:?}"
        );
    }
}

#[test]
fn ac12_save_on_a_file_with_mixed_line_endings_says_so() {
    for keymap in BOTH {
        let status = read_only_status(keymap, MIXED, false);
        assert!(
            status.contains("read-only: mixed line endings"),
            "{keymap:?}: {status:?}"
        );
    }
}

#[test]
fn ac12_save_on_an_editable_file_does_not_say_read_only() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.save();
        let status = fx.status();
        assert!(!status.contains("read-only"), "{keymap:?}: {status:?}");
    }
}

// ---- AC16: `:wq` refuses a read-only buffer, `:x` quits without a word ----

/// The read-only reviews of `a.rs`: its bytes, whether under `--staged`, and the reason shown.
const READ_ONLY: [(&[u8], bool, &str); 3] = [
    (DISK.as_bytes(), true, "--staged"),
    (NOT_UTF8, false, "not UTF-8"),
    (MIXED, false, "mixed line endings"),
];

#[test]
fn ac16_wq_on_a_read_only_buffer_says_why_and_stays_open() {
    for (bytes, staged, reason) in READ_ONLY {
        let mut fx = Fx::files(KeymapName::Vim, &[("a.rs", bytes)], staged);
        fx.command(":wq");
        assert_eq!(fx.app.exit_code(), None, "{reason}: mend stays open");
        let status = fx.status();
        assert!(
            status.contains(&format!("read-only: {reason}")),
            "{reason}: {status:?}"
        );
        assert_eq!(fx.mtime("a.rs"), at(0), "{reason}: nothing written");
    }
}

#[test]
fn ac16_x_and_xa_on_a_read_only_buffer_quit_without_a_message() {
    for command in [":x", ":xa"] {
        for (bytes, staged, reason) in READ_ONLY {
            let mut fx = Fx::files(KeymapName::Vim, &[("a.rs", bytes)], staged);
            let quiet = fx.status();
            fx.command(command);
            assert_eq!(fx.app.exit_code(), Some(0), "{command} {reason}: quits");
            let status = fx.status();
            assert!(
                !status.contains("read-only"),
                "{command} {reason}: no message: {status:?}"
            );
            assert_eq!(
                status, quiet,
                "{command} {reason}: the status line is unchanged"
            );
            assert_eq!(
                fx.mtime("a.rs"),
                at(0),
                "{command} {reason}: nothing written"
            );
        }
    }
}

#[test]
fn ac16_x_without_edits_writes_nothing_and_quits() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.command(":x");
    assert_eq!(fx.app.exit_code(), Some(0));
    assert_eq!(fx.mtime("a.rs"), at(0), "an unedited buffer is not written");
    assert_eq!(fx.names(), ["a.rs"]);
}

#[test]
fn ac16_xa_without_edits_writes_nothing_and_quits() {
    let mut fx = Fx::two(KeymapName::Vim);
    fx.command(":xa");
    assert_eq!(fx.app.exit_code(), Some(0));
    assert_eq!(fx.mtime("a.rs"), at(0), "a.rs is not written");
    assert_eq!(fx.mtime("b.rs"), at(0), "b.rs is not written");
}

#[test]
fn ac16_x_on_an_edited_buffer_writes_it_and_quits() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.edit();
    fx.command(":x");
    assert_eq!(fx.disk("a.rs"), EDITED);
    assert_eq!(fx.app.exit_code(), Some(0));
}

// ---- AC11: saving all before quitting attempts every file ----

/// A review of `a.rs`, which can be written, and `sub/b.rs`, which cannot; both edited. `None`
/// where permissions are not enforced.
fn one_fails(keymap: KeymapName) -> Option<Fx> {
    let mut fx = Fx::files(
        keymap,
        &[("a.rs", DISK.as_bytes()), ("sub/b.rs", DISK.as_bytes())],
        false,
    );
    let sub = fx.dir.path().join("sub");
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o555))
        .expect("make the directory read-only");
    if !creating_is_refused(&sub) {
        return None;
    }
    fx.edit();
    fx.edit_next();
    assert_eq!(fx.unsaved(), ["a.rs", "sub/b.rs"], "{keymap:?}");
    Some(fx)
}

#[test]
fn ac11_a_failed_save_before_quitting_keeps_mend_open_and_the_error_until_esc() {
    for keymap in BOTH {
        let Some(mut fx) = one_fails(keymap) else {
            return;
        };
        fx.quit();
        fx.keys("s");
        assert_eq!(fx.app.exit_code(), None, "{keymap:?}: mend does not quit");
        assert_eq!(
            fx.disk("a.rs"),
            EDITED,
            "{keymap:?}: every file is attempted"
        );
        assert_eq!(fx.disk("sub/b.rs"), DISK, "{keymap:?}");
        assert_eq!(
            fx.unsaved(),
            ["sub/b.rs"],
            "{keymap:?}: only the failed file keeps its mark"
        );
        assert!(fx.has_error(), "{keymap:?}");
        let status = fx.status();
        assert!(
            status.contains("cannot save sub/b.rs: "),
            "{keymap:?}: it names the failed file: {status:?}"
        );
        fx.idle();
        fx.idle();
        assert!(fx.has_error(), "{keymap:?}: the error stays");
        fx.keys("esc");
        assert!(!fx.has_error(), "{keymap:?}: esc removes it");
    }
}

#[test]
fn ac11_a_save_all_before_quitting_that_succeeds_quits() {
    for keymap in BOTH {
        let mut fx = Fx::files(
            keymap,
            &[("a.rs", DISK.as_bytes()), ("sub/b.rs", DISK.as_bytes())],
            false,
        );
        fx.edit();
        fx.edit_next();
        fx.quit();
        fx.keys("s");
        assert_eq!(fx.app.exit_code(), Some(0), "{keymap:?}");
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac11_the_vim_wqa_command_stays_open_when_a_save_fails() {
    let Some(mut fx) = one_fails(KeymapName::Vim) else {
        return;
    };
    fx.command(":wqa");
    assert_eq!(fx.app.exit_code(), None);
    assert_eq!(fx.disk("a.rs"), EDITED);
    assert_eq!(fx.unsaved(), ["sub/b.rs"]);
    assert!(fx.has_error());
    let status = fx.status();
    assert!(status.contains("cannot save sub/b.rs: "), "{status:?}");
}

// ---- AC13: a file deleted on disk ----

/// A review whose `a.rs` was edited in mend and then deleted by another program, shown again.
fn deleted(keymap: KeymapName) -> Fx {
    let mut fx = Fx::two(keymap);
    fx.edit();
    fs::remove_file(fx.dir.path().join("a.rs")).expect("delete outside");
    fx.away_and_back();
    fx
}

#[test]
fn ac13_a_deleted_file_with_edits_shows_the_message_and_keeps_the_edits() {
    for keymap in BOTH {
        let mut fx = deleted(keymap);
        let status = fx.status();
        assert!(
            status.contains("a.rs was deleted on disk"),
            "{keymap:?}: {status:?}"
        );
        assert!(fx.has_error(), "{keymap:?}");
        assert!(fx.right_text().starts_with("Zhello world"), "{keymap:?}");
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
    }
}

#[test]
fn ac13_saving_a_deleted_file_opens_the_prompt() {
    for keymap in BOTH {
        let mut fx = deleted(keymap);
        fx.save();
        let status = fx.status();
        assert!(
            status.contains(&format!("a.rs {DELETED_PROMPT}")),
            "{keymap:?}: {status:?}"
        );
        assert!(
            !fx.dir.path().join("a.rs").exists(),
            "{keymap:?}: nothing written yet"
        );
    }
}

#[test]
fn ac13_overwrite_recreates_the_file_with_the_edits() {
    for keymap in BOTH {
        let mut fx = deleted(keymap);
        fx.save();
        fx.keys("o");
        assert_eq!(fx.disk("a.rs"), EDITED, "{keymap:?}");
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
        assert_eq!(fx.marks(), (false, false), "{keymap:?}");
    }
}

#[test]
fn ac13_reload_drops_the_edits() {
    for keymap in BOTH {
        let mut fx = deleted(keymap);
        fx.save();
        fx.keys("r");
        assert!(
            !fx.dir.path().join("a.rs").exists(),
            "{keymap:?}: nothing is written"
        );
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
        assert!(
            !fx.right_text().contains('Z'),
            "{keymap:?}: {:?}",
            fx.right_text()
        );
    }
}

#[test]
fn ac13_after_a_reload_new_edits_to_the_deleted_file_show_the_message_again() {
    for keymap in BOTH {
        let mut fx = deleted(keymap);
        fx.save();
        fx.keys("r");
        // The file is still gone: edited again and shown anew, it is a new detection.
        fx.edit();
        fx.away_and_back();
        let status = fx.status();
        assert!(
            status.contains("a.rs was deleted on disk"),
            "{keymap:?}: {status:?}"
        );
    }
}

#[test]
fn ac13_cancel_keeps_the_edits() {
    for keymap in BOTH {
        let mut fx = deleted(keymap);
        fx.save();
        fx.keys("c");
        assert!(!fx.dir.path().join("a.rs").exists(), "{keymap:?}");
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
        assert!(fx.right_text().starts_with("Zhello world"), "{keymap:?}");
    }
}

// ---- AC14: a file that can no longer be read ----

#[test]
fn ac14_an_unreadable_file_shows_the_message_and_keeps_the_buffer() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        let before = fx.right_text();
        // A new modification time makes mend read the file, which it then cannot.
        fx.outside("a.rs", DISK.as_bytes(), 10);
        fs::set_permissions(
            fx.dir.path().join("a.rs"),
            fs::Permissions::from_mode(0o000),
        )
        .expect("make the file unreadable");
        if !reading_is_refused(&fx.dir.path().join("a.rs")) {
            return;
        }
        fx.away_and_back();
        let status = fx.status();
        assert!(
            status.contains("cannot read a.rs: "),
            "{keymap:?}: {status:?}"
        );
        assert_eq!(
            fx.right_text(),
            before,
            "{keymap:?}: the buffer is as it was"
        );
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac14_a_file_that_cannot_be_read_when_saving_is_not_written_over() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        // Another program changes the file and leaves it writable but unreadable: whether it
        // differs cannot be known, so it must not be replaced (D018).
        fx.outside("a.rs", FORMATTED.as_bytes(), 10);
        let full = fx.dir.path().join("a.rs");
        fs::set_permissions(&full, fs::Permissions::from_mode(0o200)).expect("write-only");
        if !reading_is_refused(&full) {
            return;
        }
        fx.save();
        fs::set_permissions(&full, fs::Permissions::from_mode(0o644)).expect("readable again");
        assert_eq!(fx.disk("a.rs"), FORMATTED, "{keymap:?}: not written over");
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}: the edits stay unsaved");
        assert!(fx.right_text().starts_with("Zhello world"), "{keymap:?}");
        assert!(fx.has_error(), "{keymap:?}");
        let status = fx.status();
        assert!(
            status.contains("cannot read a.rs: "),
            "{keymap:?}: {status:?}"
        );
    }
}

// ---- AC8 and AC11: saving before quitting waits for the prompt of a file changed on disk ----

/// A way of saving and then quitting.
#[derive(Debug, Clone, Copy)]
enum SaveAndQuit {
    /// `quit`, then `s` in the quit prompt, in a keymap.
    Prompt(KeymapName),
    /// A vim command such as `:wq`.
    Command(&'static str),
}

const SAVE_AND_QUIT: [SaveAndQuit; 6] = [
    SaveAndQuit::Prompt(KeymapName::Meld),
    SaveAndQuit::Prompt(KeymapName::Vim),
    SaveAndQuit::Command(":wq"),
    SaveAndQuit::Command(":x"),
    SaveAndQuit::Command(":wqa"),
    SaveAndQuit::Command(":xa"),
];

impl SaveAndQuit {
    fn keymap(self) -> KeymapName {
        match self {
            SaveAndQuit::Prompt(keymap) => keymap,
            SaveAndQuit::Command(_) => KeymapName::Vim,
        }
    }

    /// Whether every file is saved, not only the current one.
    fn saves_all(self) -> bool {
        !matches!(self, SaveAndQuit::Command(":wq" | ":x"))
    }
}

/// A review of `a.rs` and `rel` with `rel` edited and open, and `a.rs` edited too when `how` saves
/// every file (`:wq` with another unsaved file would ask to quit); `rel` is then changed by
/// another program, `prepare` runs, and mend saves and quits as `how` says.
fn quitting_over_a_change(
    how: SaveAndQuit,
    rel: &str,
    prepare: impl Fn(&Fx) -> bool,
) -> Option<Fx> {
    let mut fx = Fx::files(
        how.keymap(),
        &[("a.rs", DISK.as_bytes()), (rel, DISK.as_bytes())],
        false,
    );
    if how.saves_all() {
        fx.edit();
    }
    fx.edit_next();
    fx.outside(rel, FORMATTED.as_bytes(), 10);
    if !prepare(&fx) {
        return None;
    }
    match how {
        SaveAndQuit::Prompt(_) => {
            fx.quit();
            fx.keys("s");
        }
        SaveAndQuit::Command(command) => fx.command(command),
    }
    Some(fx)
}

fn changed_b(how: SaveAndQuit) -> Fx {
    quitting_over_a_change(how, "b.rs", |_| true).expect("no preparation to refuse")
}

#[test]
fn ac8_saving_before_quitting_asks_about_a_file_changed_on_disk_first() {
    for how in SAVE_AND_QUIT {
        let mut fx = changed_b(how);
        let status = fx.status();
        assert!(
            status.contains(&format!("b.rs {OVERWRITE_PROMPT}")),
            "{how:?}: {status:?}"
        );
        assert_eq!(fx.app.exit_code(), None, "{how:?}: not before the answer");
        assert_eq!(fx.disk("b.rs"), FORMATTED, "{how:?}: nothing written yet");
        let a = if how.saves_all() { EDITED } else { DISK };
        assert_eq!(fx.disk("a.rs"), a, "{how:?}");
    }
}

#[test]
fn ac8_overwrite_or_reload_in_that_prompt_then_quits() {
    for how in SAVE_AND_QUIT {
        for (answer, on_disk) in [("o", EDITED), ("r", FORMATTED)] {
            let mut fx = changed_b(how);
            fx.keys(answer);
            assert_eq!(fx.app.exit_code(), Some(0), "{how:?} {answer}");
            assert_eq!(fx.disk("b.rs"), on_disk, "{how:?} {answer}");
        }
    }
}

#[test]
fn ac8_cancel_in_that_prompt_does_not_quit() {
    for how in SAVE_AND_QUIT {
        for answer in ["c", "esc"] {
            let mut fx = changed_b(how);
            fx.keys(answer);
            assert_eq!(
                fx.app.exit_code(),
                None,
                "{how:?} {answer}: mend stays open"
            );
            assert_eq!(fx.disk("b.rs"), FORMATTED, "{how:?} {answer}");
            assert!(
                fx.unsaved().contains(&"b.rs".to_string()),
                "{how:?} {answer}: the edits stay"
            );
            let status = fx.status();
            assert!(
                !status.contains(OVERWRITE_PROMPT),
                "{how:?} {answer}: the prompt closed: {status:?}"
            );
        }
    }
}

#[test]
fn ac11_a_failed_overwrite_in_that_prompt_does_not_quit() {
    for how in SAVE_AND_QUIT {
        let made_unwritable = |fx: &Fx| {
            let sub = fx.dir.path().join("sub");
            fs::set_permissions(&sub, fs::Permissions::from_mode(0o555))
                .expect("make the directory read-only");
            creating_is_refused(&sub)
        };
        let Some(mut fx) = quitting_over_a_change(how, "sub/b.rs", made_unwritable) else {
            return;
        };
        assert!(
            fx.status()
                .contains(&format!("sub/b.rs {OVERWRITE_PROMPT}")),
            "{how:?}"
        );
        fx.keys("o");
        assert_eq!(fx.app.exit_code(), None, "{how:?}: mend stays open");
        assert_eq!(fx.disk("sub/b.rs"), FORMATTED, "{how:?}");
        assert!(
            fx.unsaved().contains(&"sub/b.rs".to_string()),
            "{how:?}: the failed file keeps its mark"
        );
        assert!(fx.has_error(), "{how:?}");
        let status = fx.status();
        assert!(
            status.contains("cannot save sub/b.rs: "),
            "{how:?}: {status:?}"
        );
    }
}

// ---- AC15: `r` in the prompt says the file was reloaded ----

#[test]
fn ac15_r_in_the_changed_on_disk_prompt_shows_reloaded() {
    for keymap in BOTH {
        let mut fx = conflicting(keymap);
        assert!(fx.status().contains(OVERWRITE_PROMPT), "{keymap:?}");
        fx.keys("r");
        let status = fx.status();
        assert!(status.contains("reloaded a.rs"), "{keymap:?}: {status:?}");
        assert!(
            !status.contains("on disk"),
            "{keymap:?}: replaced: {status:?}"
        );
        assert!(!fx.has_error(), "{keymap:?}");
    }
}

#[test]
fn ac15_r_in_the_deleted_on_disk_prompt_shows_reloaded() {
    for keymap in BOTH {
        let mut fx = deleted(keymap);
        fx.save();
        assert!(fx.status().contains(DELETED_PROMPT), "{keymap:?}");
        fx.keys("r");
        let status = fx.status();
        assert!(status.contains("reloaded a.rs"), "{keymap:?}: {status:?}");
        assert!(
            !status.contains("on disk"),
            "{keymap:?}: replaced: {status:?}"
        );
        assert!(!fx.has_error(), "{keymap:?}");
    }
}

// ---- AC17: a reload keeps the place; opening a file places it as S046 does ----

#[test]
fn ac17_a_silent_reload_does_not_move_to_the_first_change() {
    for keymap in BOTH {
        let mut fx = scrolled(keymap);
        let offset = fx.app.right_view_offset();
        // The first change of the comparison is on line 0, far above the cursor.
        fx.outside(
            "a.rs",
            numbered(60).replace("line 1\n", "LINE 1\n").as_bytes(),
            10,
        );
        fx.away_and_back();
        assert!(fx.right_text().contains("LINE 1"), "{keymap:?}: reloaded");
        assert_eq!(fx.app.right_cursor_row(), 40, "{keymap:?}");
        assert_eq!(fx.app.right_view_offset(), offset, "{keymap:?}");
    }
}

#[test]
fn ac17_r_in_the_prompt_keeps_the_place() {
    for keymap in BOTH {
        let mut fx = scrolled(keymap);
        let offset = fx.app.right_view_offset();
        fx.edit();
        let row = fx.app.right_cursor_row();
        fx.outside(
            "a.rs",
            numbered(60).replace("line 1\n", "LINE 1\n").as_bytes(),
            10,
        );
        fx.save();
        fx.keys("r");
        assert!(fx.right_text().contains("LINE 1"), "{keymap:?}: reloaded");
        assert_eq!(fx.app.right_cursor_row(), row, "{keymap:?}");
        assert_eq!(fx.app.right_view_offset(), offset, "{keymap:?}");
    }
}

#[test]
fn ac17_opening_a_file_with_the_file_keys_places_it_at_the_first_change() {
    for keymap in BOTH {
        let mut fx = scrolled(keymap);
        // Nothing changed on disk: the file is opened again, not reloaded.
        fx.away_and_back();
        assert_eq!(fx.app.right_cursor_row(), 0, "{keymap:?}: the first change");
        assert_eq!(fx.app.right_view_offset(), 0, "{keymap:?}");
    }
}

#[test]
fn ac17_opening_a_file_from_the_sidebar_places_it_at_the_first_change() {
    for keymap in BOTH {
        let mut fx = scrolled(keymap);
        fx.click_row("b.rs");
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("b.rs")),
            "{keymap:?}"
        );
        fx.click_row("a.rs");
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("a.rs")),
            "{keymap:?}"
        );
        assert_eq!(fx.app.right_cursor_row(), 0, "{keymap:?}: the first change");
        assert_eq!(fx.app.right_view_offset(), 0, "{keymap:?}");
    }
}

// ---- S054 AC13: a terminal paste is saved with the file's own line ending ----

/// [`DISK`] with CRLF line endings.
const DISK_CRLF: &str = "hello world\r\nsecond line here\r\nthird\r\n";

#[test]
fn ac13_a_terminal_paste_into_a_crlf_file_is_saved_with_crlf_only() {
    for keymap in BOTH {
        let mut fx = Fx::files(keymap, &[("a.rs", DISK_CRLF.as_bytes())], false);
        if keymap == KeymapName::Vim {
            fx.keys("i");
        }
        fx.event(Event::Paste("one\r\ntwo\rthree\n".to_string()));
        if keymap == KeymapName::Vim {
            fx.keys("esc");
        }
        fx.save();
        assert_eq!(
            fx.disk("a.rs"),
            "one\r\ntwo\r\nthree\r\nhello world\r\nsecond line here\r\nthird\r\n",
            "{keymap:?}"
        );
    }
}

#[test]
fn ac1_a_right_pane_reloaded_from_disk_still_pastes_from_the_shared_clipboard() {
    use crate::app::clipboard::Clipboard;
    use crate::app::clipboard::tests::{FakeSystem, FakeTerminal};
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        let system = FakeSystem::new(true);
        fx.app.set_clipboard(Clipboard::new(
            Box::new(system.clone()),
            Box::new(FakeTerminal::default()),
        ));
        fx.edit();
        fx.outside("a.rs", FORMATTED.as_bytes(), 10);
        fx.save();
        fx.keys("r");
        assert_eq!(fx.right_text(), FORMATTED, "{keymap:?}: reloaded");
        system.0.borrow_mut().text = "Q".to_string();
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+v"),
            KeymapName::Vim => fx.keys("p"),
        }
        // The cursor is after the `j`: the reload kept its column (meld), `p` pastes after it (vim).
        assert!(
            fx.right_text().starts_with("jQello world\n"),
            "{keymap:?}: {:?}",
            fx.right_text()
        );
    }
}
