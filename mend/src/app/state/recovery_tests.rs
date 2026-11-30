//! S052 tests: recovery copies, written on a timer and on signals, deleted when no longer needed,
//! offered back at start as `!` entries (AC1 to AC13; D044, D063, D067).
//!
//! The application works on real files in a throwaway working tree, with a recovery store in
//! another throwaway folder (the store of S020, whose own rules are not retested here). The clock
//! is injected and moved by hand, so no test sleeps; copies are read back from the store's folder
//! on disk. The time zone is fixed with [`App::set_time_zone`] and the copies' modification times
//! are set explicitly.
//!
//! The files hold `hello world`, `second line here` and `third`, each line ended. A recovered copy
//! holds `recovered words` in place of the first line, so the first change of a `!` entry is that
//! line. Both keymaps edit the same way: typing `Z` at the start of the file (meld), or `i`, `Z`,
//! `esc` (vim), so an edited file reads `Zhello world` on its first line.
//!
//! Where the story leaves a detail open the test pins only what the story says: the application is
//! asked for the copy of a buffer after exactly 30 seconds of the injected clock (AC1), and an
//! edited buffer's copy is the one a save would write (S020 AC12).

use std::cell::Cell;
use std::fs::{self, File};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use crossterm::event::{
    Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use jiff::tz::{self, TimeZone};
use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile};
use mend_core::keymap::{Focus, KeyCode, KeyEvent, KeySequence};
use mend_core::review::{RecoveredFile, RecoveryStore, ReviewModel, decode, recovery_dir_name};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::recovery::{RECOVERY_INTERVAL, RecoveryCopies, recovered_title};
use super::{App, Clock, Look, Setup, SideNames};
use crate::app::loader::{Loaded, Loader};
use crate::app::{Capabilities, Command, Ending, Session, TerminalOps};

const WIDTH: u16 = 120;
const HEIGHT: u16 = 14;
const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

/// The git base, which a `!` entry never shows.
const BASE: &str = "old first\nsecond line here\nthird";
const DISK: &str = "hello world\nsecond line here\nthird\n";
/// What [`DISK`] reads after [`Fx::edit`].
const EDITED: &str = "Zhello world\nsecond line here\nthird\n";
/// The text of a recovered copy, which differs from [`DISK`] on its first line.
const COPY: &str = "recovered words\nsecond line here\nthird\n";
/// [`DISK`] after the first change of a `!` entry is taken from the copy.
const TAKEN: &str = COPY;

/// 2026-11-27 13:03:30 UTC, the modification time given to every copy found at start.
const COPY_TIME: u64 = 1_795_784_610;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// A fixed modification time of a working-tree file.
fn at(n: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::new(1_700_000_000 + n, 123_456_789)
}

fn unix(n: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + secs(n)
}

fn set_mtime(path: &Path, when: SystemTime) {
    File::options()
        .write(true)
        .open(path)
        .expect("open for set_modified")
        .set_modified(when)
        .expect("set_modified");
}

/// A throwaway directory.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("mend-s052-{tag}-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).expect("create temp dir");
        Dir(path.canonicalize().expect("canonicalize temp dir"))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A loader that reads each file from the working tree at once, decoding it as mend-core does.
/// Its left side is always the git base.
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
            left: BASE.to_string(),
            right: decoded.text,
            right_read_only: decoded.read_only,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.pending)
    }
}

/// A clock the test moves by hand.
struct TestClock(Rc<Cell<Duration>>);

impl Clock for TestClock {
    fn now(&self) -> Duration {
        self.0.get()
    }
}

/// A terminal that accepts every command, for the session whose hook is under test.
struct Quiet;

impl TerminalOps for Quiet {
    fn apply(&mut self, _command: Command) -> io::Result<()> {
        Ok(())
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

/// The application over a working tree and a recovery store.
struct Fx {
    app: App,
    work: Dir,
    /// Kept alive: the folder that holds the store.
    state: Dir,
    store: RecoveryStore,
    clock: Rc<Cell<Duration>>,
    keymap: KeymapName,
}

impl Fx {
    /// A review of `a.rs` holding [`DISK`], with no copies.
    fn new(keymap: KeymapName) -> Fx {
        Fx::build(keymap, &[("a.rs", DISK)], &["a.rs"], &[])
    }

    /// A review of `a.rs` and `b.rs` holding [`DISK`], with no copies.
    fn two(keymap: KeymapName) -> Fx {
        Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK)],
            &["a.rs", "b.rs"],
            &[],
        )
    }

    /// A working tree of `files`; `changed` of them are `M` rows; `copies` are recovery copies left
    /// by a previous run (path and text), each a `!` row, with the time [`COPY_TIME`].
    fn build(
        keymap: KeymapName,
        files: &[(&str, &str)],
        changed: &[&str],
        copies: &[(&str, &str)],
    ) -> Fx {
        let work = Dir::new("work");
        let state = Dir::new("state");
        for (path, text) in files {
            let full = work.path().join(path);
            fs::create_dir_all(full.parent().expect("a parent")).expect("create parent");
            fs::write(&full, text).expect("write fixture");
            set_mtime(&full, at(0));
        }
        let store = RecoveryStore::new(&state.path().join("mend").join("recovery"), work.path());
        let form = decode(DISK.as_bytes()).form;
        let mut recovered = Vec::new();
        for (path, text) in copies {
            store
                .write(Path::new(path), text, &form)
                .expect("write a copy");
            set_mtime(&store.dir().join(path), unix(COPY_TIME));
            recovered.push(RecoveredFile {
                path: PathBuf::from(path),
                content: fs::read(store.dir().join(path)).expect("read the copy"),
            });
        }
        let changes: Vec<ChangedFile> = changed.iter().map(|path| modified(path)).collect();
        let mut model = ReviewModel::new();
        let paths: Vec<PathBuf> = recovered.iter().map(|copy| copy.path.clone()).collect();
        model.refresh(&changes, &[], &paths, &[]);
        let look = Look {
            sides: SideNames::new("HEAD", false),
            ..Look::default()
        };
        let config = Config {
            keymap,
            ..Config::default()
        };
        let mut app = App::new(Setup {
            config,
            model,
            loader: Box::new(DiskLoader {
                root: work.path().to_path_buf(),
                pending: Vec::new(),
            }),
            size: (WIDTH, HEIGHT),
            look,
        });
        let clock = Rc::new(Cell::new(Duration::ZERO));
        app.set_clock(Box::new(TestClock(Rc::clone(&clock))));
        app.set_root(work.path().to_path_buf());
        app.set_time_zone(TimeZone::fixed(tz::offset(1)));
        app.set_recovery(store.clone(), recovered, RecoveryCopies::default());
        app.poll();
        Fx {
            app,
            work,
            state,
            store,
            clock,
            keymap,
        }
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

    fn command(&mut self, command: &str) {
        self.typed(command);
        self.keys("enter");
    }

    /// Moves the injected clock to `at` seconds and lets the application notice.
    fn time(&mut self, at: Duration) {
        self.clock.set(at);
        self.app.poll();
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

    fn save(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+s"),
            KeymapName::Vim => self.command(":w"),
        }
    }

    /// Quits, discarding every unsaved edit.
    fn quit_discarding(&mut self) {
        match self.keymap {
            KeymapName::Meld => {
                self.keys("ctrl+q");
                if self.app.exit_code().is_none() {
                    self.keys("d");
                }
            }
            KeymapName::Vim => self.command(":q!"),
        }
        assert_eq!(self.app.exit_code(), Some(0), "{:?}: quit", self.keymap);
    }

    fn step(&mut self, forward: bool) {
        match (self.keymap, forward) {
            (KeymapName::Meld, true) => self.keys("alt+shift+down"),
            (KeymapName::Meld, false) => self.keys("alt+shift+up"),
            (KeymapName::Vim, true) => self.keys("] f"),
            (KeymapName::Vim, false) => self.keys("[ f"),
        }
    }

    fn take(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("alt+shift+right"),
            KeymapName::Vim => self.keys("d o"),
        }
    }

    /// Moves the focus to the sidebar, from the right pane where files open.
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

    /// Selects the next sidebar row, with the focus in the sidebar.
    fn row_down(&mut self) {
        self.keys("down");
    }

    /// Clicks the sidebar row on screen row `row`.
    fn click(&mut self, row: usize) {
        self.event(Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 2,
            row: u16::try_from(row).expect("a screen row"),
            modifiers: KeyModifiers::NONE,
        }));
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

    fn screen_text(&mut self) -> String {
        self.screen().join("\n")
    }

    fn status(&mut self) -> String {
        self.screen().pop().unwrap_or_default()
    }

    /// The screen row index of the first row containing `needle`.
    fn row_of(&mut self, needle: &str) -> Option<usize> {
        self.screen().iter().position(|row| row.contains(needle))
    }

    /// The copy of `rel` in the store, or `None` when there is none.
    fn copy(&self, rel: &str) -> Option<String> {
        fs::read(self.store.dir().join(rel))
            .ok()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// The working-tree file's text.
    fn disk(&self, rel: &str) -> String {
        String::from_utf8_lossy(&fs::read(self.work.path().join(rel)).expect("read the file"))
            .into_owned()
    }

    fn mtime(&self, rel: &str) -> SystemTime {
        fs::metadata(self.work.path().join(rel))
            .and_then(|meta| meta.modified())
            .expect("modification time")
    }

    fn unsaved(&self) -> Vec<String> {
        self.app
            .unsaved_paths()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }

    /// The sidebar rows as `<code> <path>` in list order.
    fn rows(&self) -> Vec<String> {
        self.app
            .model
            .rows()
            .iter()
            .map(|entry| format!("{} {}", entry.status.code(), entry.path.display()))
            .collect()
    }
}

// ---- AC1: copies every 30 seconds, only of buffers with unsaved edits ----

#[test]
fn ac1_an_edited_buffer_is_copied_after_30_seconds_of_the_injected_clock() {
    assert_eq!(RECOVERY_INTERVAL, secs(30));
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}: no copy at once");
        fx.time(secs(29));
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}: none after 29 seconds");
        fx.time(secs(30));
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(EDITED),
            "{keymap:?}: the copy holds what a save would write"
        );
    }
}

#[test]
fn ac1_buffers_without_unsaved_edits_get_no_copy() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        // b.rs is opened and read, never edited.
        fx.step(true);
        fx.step(false);
        fx.time(secs(30));
        assert_eq!(fx.copy("a.rs").as_deref(), Some(EDITED), "{keymap:?}");
        assert_eq!(fx.copy("b.rs"), None, "{keymap:?}: b.rs has no edits");
    }
}

#[test]
fn ac1_every_buffer_with_unsaved_edits_is_copied() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        fx.step(true);
        fx.edit();
        fx.time(secs(30));
        assert_eq!(fx.copy("a.rs").as_deref(), Some(EDITED), "{keymap:?}");
        assert_eq!(fx.copy("b.rs").as_deref(), Some(EDITED), "{keymap:?}");
    }
}

#[test]
fn ac1_nothing_is_written_while_no_buffer_has_unsaved_edits() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.time(secs(30));
        fx.time(secs(90));
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}");
        assert!(
            !fx.store.dir().exists(),
            "{keymap:?}: the store's folder is not even created"
        );
    }
}

#[test]
fn ac1_the_copy_is_written_again_every_30_seconds() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.time(secs(30));
        assert_eq!(fx.copy("a.rs").as_deref(), Some(EDITED), "{keymap:?}");
        // More edits: the next copy comes 30 seconds after the last one.
        fx.edit();
        fx.time(secs(59));
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(EDITED),
            "{keymap:?}: still the first copy at 59 seconds"
        );
        fx.time(secs(60));
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some("ZZhello world\nsecond line here\nthird\n"),
            "{keymap:?}: the second copy has the new edit"
        );
    }
}

// ---- AC2: signals and panics write the copies at once, through the hook ----

#[test]
fn ac2_the_hook_writes_the_copies_of_unsaved_buffers_at_once() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        let mut hook = fx.app.recovery_hook();
        fx.edit();
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}: the timer has not fired");
        hook();
        assert_eq!(fx.copy("a.rs").as_deref(), Some(EDITED), "{keymap:?}");
        assert_eq!(fx.copy("b.rs"), None, "{keymap:?}: b.rs has no edits");
    }
}

#[test]
fn ac2_the_hook_writes_nothing_when_no_buffer_has_unsaved_edits() {
    for keymap in BOTH {
        let fx = Fx::new(keymap);
        let mut hook = fx.app.recovery_hook();
        hook();
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}");
    }
}

#[test]
fn ac2_sighup_sigterm_and_a_panic_write_the_copies_through_the_session_hook() {
    for (ending, writes) in [
        (Ending::Sighup, true),
        (Ending::Sigterm, true),
        (Ending::Panic, true),
        (Ending::Normal, false),
    ] {
        for keymap in BOTH {
            let mut fx = Fx::new(keymap);
            fx.edit();
            let mut session = Session::start(
                Quiet,
                &Capabilities::default(),
                false,
                fx.app.recovery_hook(),
            )
            .expect("the quiet terminal accepts every command");
            session.finish(ending);
            let expected = writes.then_some(EDITED);
            assert_eq!(
                fx.copy("a.rs").as_deref(),
                expected,
                "{keymap:?}: ending {ending:?}"
            );
        }
    }
}

// ---- AC3: copies are deleted when no longer needed ----

#[test]
fn ac3_saving_a_buffer_deletes_its_copy() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.time(secs(30));
        assert!(fx.copy("a.rs").is_some(), "{keymap:?}: copied");
        fx.save();
        assert_eq!(fx.disk("a.rs"), EDITED, "{keymap:?}");
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}: deleted by the save");
        fx.time(secs(60));
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}: not written again");
    }
}

#[test]
fn ac3_a_buffer_edited_and_saved_before_the_timer_gets_no_copy() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.save();
        fx.time(secs(30));
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}");
    }
}

#[test]
fn ac3_reloading_a_buffer_deletes_its_copy() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.time(secs(30));
        assert!(fx.copy("a.rs").is_some(), "{keymap:?}: copied");
        // Another program changes the file; saving asks, and `r` reloads from disk.
        let full = fx.work.path().join("a.rs");
        fs::write(&full, "jello world\nsecond line here\nthird\n").expect("write outside");
        set_mtime(&full, at(10));
        fx.save();
        fx.keys("r");
        assert!(fx.unsaved().is_empty(), "{keymap:?}: reloaded");
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}: deleted by the reload");
    }
}

#[test]
fn ac3_a_normal_quit_deletes_the_copies_of_this_sessions_buffers() {
    for keymap in BOTH {
        let mut fx = Fx::two(keymap);
        fx.edit();
        fx.step(true);
        fx.edit();
        fx.time(secs(30));
        assert!(
            fx.copy("a.rs").is_some() && fx.copy("b.rs").is_some(),
            "{keymap:?}"
        );
        fx.quit_discarding();
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}");
        assert_eq!(fx.copy("b.rs"), None, "{keymap:?}");
    }
}

#[test]
fn ac3_a_recovered_copy_neither_saved_nor_discarded_is_kept_on_a_normal_quit() {
    for keymap in BOTH {
        // a.rs has a copy from a previous run; b.rs is edited in this session.
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK)],
            &["b.rs"],
            &[("a.rs", COPY)],
        );
        assert_eq!(fx.rows(), ["! a.rs", "M b.rs"], "{keymap:?}");
        fx.step(true);
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("b.rs")),
            "{keymap:?}"
        );
        fx.edit();
        fx.time(secs(30));
        assert!(fx.copy("b.rs").is_some(), "{keymap:?}: b.rs copied");
        fx.quit_discarding();
        assert_eq!(fx.copy("b.rs"), None, "{keymap:?}: this session's copy");
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(COPY),
            "{keymap:?}: the recovered copy stays, unchanged"
        );
    }
}

// ---- AC4: where the copies live, and that the real file is only written by a save ----

#[test]
fn ac4_a_copy_lives_in_the_repositorys_folder_mirroring_the_files_path() {
    for keymap in BOTH {
        let mut fx = Fx::build(keymap, &[("src/deep/a.rs", DISK)], &["src/deep/a.rs"], &[]);
        fx.edit();
        fx.time(secs(30));
        let expected = fx
            .state
            .path()
            .join("mend")
            .join("recovery")
            .join(recovery_dir_name(fx.work.path()))
            .join("src/deep/a.rs");
        assert_eq!(
            fs::read_to_string(&expected).ok().as_deref(),
            Some(EDITED),
            "{keymap:?}: {}",
            expected.display()
        );
        let mode = fs::metadata(&expected)
            .expect("the copy")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "{keymap:?}: written through the store");
        assert!(
            !fx.work.path().join("src/deep/a.rs.recovery").exists(),
            "{keymap:?}: nothing beside the real file"
        );
    }
}

#[test]
fn ac4_the_real_file_is_written_only_by_an_explicit_save() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        let mut hook = fx.app.recovery_hook();
        fx.edit();
        fx.time(secs(30));
        hook();
        fx.time(secs(90));
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}: timer and hook");
        assert_eq!(fx.mtime("a.rs"), at(0), "{keymap:?}: untouched");
        fx.quit_discarding();
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}: quit");
        assert_eq!(fx.mtime("a.rs"), at(0), "{keymap:?}");
        let mut names: Vec<String> = fs::read_dir(fx.work.path())
            .expect("read the working tree")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["a.rs"], "{keymap:?}: no other file in the tree");
    }
}

// ---- AC5 and AC9: the start-up message and the `!` rows ----

#[test]
fn ac5_the_status_line_says_how_many_files_were_recovered() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK)],
            &[],
            &[("a.rs", COPY), ("b.rs", COPY)],
        );
        let status = fx.status();
        assert!(
            status.contains("2 recovered files"),
            "{keymap:?}: {status:?}"
        );
    }
}

#[test]
fn ac5_without_copies_the_status_line_says_nothing_of_recovery() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        let status = fx.status();
        assert!(!status.contains("recovered"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac5_the_sidebar_lists_recovered_files_with_a_bang_above_everything_else() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK), ("c.rs", DISK)],
            &["a.rs", "c.rs"],
            &[("b.rs", COPY), ("c.rs", COPY)],
        );
        assert_eq!(
            fx.rows(),
            ["! b.rs", "! c.rs", "M a.rs", "M c.rs"],
            "{keymap:?}: the model's order"
        );
        let b = fx.row_of("! b.rs").expect("the row of b.rs is drawn");
        let c = fx.row_of("! c.rs").expect("the row of c.rs is drawn");
        let a = fx.row_of("M a.rs").expect("the row of a.rs is drawn");
        assert!(b < c && c < a, "{keymap:?}: rows at {b}, {c}, {a}");
    }
}

#[test]
fn ac9_the_start_up_message_for_one_copy_is_singular() {
    for keymap in BOTH {
        let mut fx = Fx::build(keymap, &[("a.rs", DISK)], &[], &[("a.rs", COPY)]);
        let status = fx.status();
        assert!(
            status.contains("1 recovered file"),
            "{keymap:?}: {status:?}"
        );
        assert!(
            !status.contains("1 recovered files"),
            "{keymap:?}: {status:?}"
        );
    }
}

#[test]
fn ac9_the_start_up_message_for_more_copies_is_plural() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK), ("c.rs", DISK)],
            &[],
            &[("a.rs", COPY), ("b.rs", COPY), ("c.rs", COPY)],
        );
        let status = fx.status();
        assert!(
            status.contains("3 recovered files"),
            "{keymap:?}: {status:?}"
        );
    }
}

// ---- AC6: opening a recovered file ----

#[test]
fn ac6_a_recovered_file_opens_with_the_copy_on_the_left_and_the_current_file_on_the_right() {
    for keymap in BOTH {
        let mut fx = Fx::build(keymap, &[("a.rs", DISK)], &[], &[("a.rs", COPY)]);
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("a.rs")),
            "{keymap:?}"
        );
        let screen = fx.screen_text();
        assert!(screen.contains("recovered words"), "{keymap:?}: {screen}");
        assert!(screen.contains("hello world"), "{keymap:?}: {screen}");
        assert!(
            !screen.contains("old first"),
            "{keymap:?}: the git base is not shown: {screen}"
        );
        assert!(fx.app.right_text().starts_with("hello world"), "{keymap:?}");
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac6_the_recovered_text_on_the_left_is_read_only() {
    for keymap in BOTH {
        let mut fx = Fx::build(keymap, &[("a.rs", DISK)], &[], &[("a.rs", COPY)]);
        // Focus the left pane: the right pane's neighbour on its left.
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+o ctrl+o"),
            KeymapName::Vim => fx.keys("ctrl+w h"),
        }
        assert_eq!(fx.app.focus(), Focus::LeftPane, "{keymap:?}");
        fx.edit();
        let screen = fx.screen_text();
        assert!(!screen.contains("Zrecovered"), "{keymap:?}: {screen}");
        assert!(screen.contains("recovered words"), "{keymap:?}: {screen}");
        assert!(fx.unsaved().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac6_changes_can_be_taken_across_and_saved_as_usual() {
    for keymap in BOTH {
        let mut fx = Fx::build(keymap, &[("a.rs", DISK)], &[], &[("a.rs", COPY)]);
        fx.take();
        assert!(
            fx.app.right_text().starts_with("recovered words"),
            "{keymap:?}"
        );
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}");
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}: not saved yet");
        fx.save();
        assert_eq!(fx.disk("a.rs"), TAKEN, "{keymap:?}");
    }
}

#[test]
fn ac6_a_file_with_a_copy_has_both_rows_and_each_compares_against_its_own_left() {
    for keymap in BOTH {
        let mut fx = Fx::build(keymap, &[("a.rs", DISK)], &["a.rs"], &[("a.rs", COPY)]);
        assert_eq!(fx.rows(), ["! a.rs", "M a.rs"], "{keymap:?}");
        let screen = fx.screen_text();
        assert!(screen.contains("recovered words"), "{keymap:?}: {screen}");
        // The `M` row compares the file with the git base.
        fx.step(true);
        let screen = fx.screen_text();
        assert!(screen.contains("old first"), "{keymap:?}: {screen}");
        assert!(!screen.contains("recovered words"), "{keymap:?}: {screen}");
        // And back to the `!` row.
        fx.step(false);
        let screen = fx.screen_text();
        assert!(screen.contains("recovered words"), "{keymap:?}: {screen}");
        assert!(!screen.contains("old first"), "{keymap:?}: {screen}");
    }
}

// ---- AC7: `x` discards a recovery copy ----

#[test]
fn ac7_x_on_a_recovered_row_discards_its_copy_and_the_row_leaves_the_list() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK)],
            &["b.rs"],
            &[("a.rs", COPY)],
        );
        fx.focus_sidebar();
        fx.keys("x");
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}: the copy is deleted");
        assert_eq!(fx.rows(), ["M b.rs"], "{keymap:?}: the row left the list");
        assert!(fx.row_of("! a.rs").is_none(), "{keymap:?}: and the screen");
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}: the file is not written");
    }
}

#[test]
fn ac7_x_discards_only_the_selected_recovered_row() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK)],
            &[],
            &[("a.rs", COPY), ("b.rs", COPY)],
        );
        fx.focus_sidebar();
        fx.row_down();
        fx.keys("x");
        assert_eq!(fx.copy("b.rs"), None, "{keymap:?}");
        assert_eq!(fx.copy("a.rs").as_deref(), Some(COPY), "{keymap:?}");
        assert_eq!(fx.rows(), ["! a.rs"], "{keymap:?}");
    }
}

#[test]
fn ac7_x_on_a_changed_files_row_does_not_discard_the_copy_of_the_same_path() {
    for keymap in BOTH {
        let mut fx = Fx::build(keymap, &[("a.rs", DISK)], &["a.rs"], &[("a.rs", COPY)]);
        fx.focus_sidebar();
        fx.row_down();
        fx.keys("x");
        assert_eq!(fx.copy("a.rs").as_deref(), Some(COPY), "{keymap:?}");
        assert_eq!(fx.rows(), ["! a.rs", "M a.rs"], "{keymap:?}");
    }
}

#[test]
fn ac7_a_discarded_copy_is_not_offered_at_the_next_start() {
    for keymap in BOTH {
        let mut fx = Fx::build(keymap, &[("a.rs", DISK)], &[], &[("a.rs", COPY)]);
        fx.focus_sidebar();
        fx.keys("x");
        let listing = fx.store.list().expect("list the store");
        assert!(listing.copies.is_empty(), "{keymap:?}");
    }
}

// ---- AC8: a copy is never applied automatically ----

#[test]
fn ac8_a_recovery_copy_is_never_applied_to_a_file_automatically() {
    for keymap in BOTH {
        let mut fx = Fx::build(keymap, &[("a.rs", DISK)], &[], &[("a.rs", COPY)]);
        let mut hook = fx.app.recovery_hook();
        fx.time(secs(30));
        fx.time(secs(120));
        hook();
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}: the file is as it was");
        assert_eq!(fx.mtime("a.rs"), at(0), "{keymap:?}: and was not written");
        assert!(fx.app.right_text().starts_with("hello world"), "{keymap:?}");
        assert!(fx.unsaved().is_empty(), "{keymap:?}: the buffer is clean");
        fx.quit_discarding();
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}: after the quit");
        assert_eq!(fx.mtime("a.rs"), at(0), "{keymap:?}");
        assert_eq!(fx.copy("a.rs").as_deref(), Some(COPY), "{keymap:?}: kept");
    }
}

// ---- AC10: the title of the left pane ----

#[test]
fn ac10_the_title_is_recovered_date_and_time_in_the_given_zone() {
    // 2026-11-27 13:03:30 UTC, checked with `date -u -r 1795784610`.
    let utc_plus_1 = TimeZone::fixed(tz::offset(1));
    assert_eq!(
        recovered_title(unix(COPY_TIME), &utc_plus_1),
        "recovered 2026-11-27 14:03"
    );
    assert_eq!(
        recovered_title(unix(COPY_TIME), &TimeZone::UTC),
        "recovered 2026-11-27 13:03"
    );
}

#[test]
fn ac10_seconds_are_cut_off_not_rounded() {
    // 13:03:59 UTC.
    assert_eq!(
        recovered_title(unix(1_795_784_639), &TimeZone::UTC),
        "recovered 2026-11-27 13:03"
    );
}

#[test]
fn ac10_the_date_follows_the_zone_across_midnight() {
    // 2026-11-27 23:30:00 UTC and 2026-11-28 00:30:00 UTC.
    assert_eq!(
        recovered_title(unix(1_795_822_200), &TimeZone::fixed(tz::offset(2))),
        "recovered 2026-11-28 01:30"
    );
    assert_eq!(
        recovered_title(unix(1_795_825_800), &TimeZone::fixed(tz::offset(-5))),
        "recovered 2026-11-27 19:30"
    );
}

#[test]
fn ac10_the_left_pane_of_a_recovered_file_carries_the_title_and_the_right_keeps_its_own() {
    for keymap in BOTH {
        let mut fx = Fx::build(keymap, &[("a.rs", DISK)], &["a.rs"], &[("a.rs", COPY)]);
        let screen = fx.screen();
        let title = screen
            .iter()
            .find(|row| row.contains("recovered 2026-11-27 14:03"))
            .unwrap_or_else(|| panic!("{keymap:?}: the left title is drawn: {screen:#?}"));
        assert!(!title.contains("HEAD"), "{keymap:?}: {title:?}");
        assert!(
            screen.iter().any(|row| row.contains("working tree")),
            "{keymap:?}: the right pane's title stays"
        );
        // The `M` row of the same file keeps the base's title.
        fx.step(true);
        let screen = fx.screen_text();
        assert!(!screen.contains("recovered 2026"), "{keymap:?}: {screen}");
        assert!(screen.contains("HEAD"), "{keymap:?}: {screen}");
    }
}

// ---- AC11: saving or discarding a `!` entry deletes its copy and removes its row ----

#[test]
fn ac11_saving_the_right_pane_of_a_recovered_entry_deletes_its_copy_and_removes_its_row() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK)],
            &["b.rs"],
            &[("a.rs", COPY)],
        );
        assert_eq!(fx.rows(), ["! a.rs", "M b.rs"], "{keymap:?}");
        fx.edit();
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(COPY),
            "{keymap:?}: kept until saved"
        );
        fx.save();
        assert_eq!(fx.disk("a.rs"), EDITED, "{keymap:?}");
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}: the copy is deleted");
        assert_eq!(fx.rows(), ["M b.rs"], "{keymap:?}: the `!` row is gone");
        assert!(fx.row_of("! a.rs").is_none(), "{keymap:?}: and the screen");
    }
}

#[test]
fn ac11_discarding_a_recovered_entry_with_x_does_the_same_without_saving() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK)],
            &["b.rs"],
            &[("a.rs", COPY)],
        );
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("a.rs")),
            "{keymap:?}"
        );
        fx.focus_sidebar();
        fx.keys("x");
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}");
        assert_eq!(fx.rows(), ["M b.rs"], "{keymap:?}");
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}: nothing was saved");
        assert_eq!(fx.mtime("a.rs"), at(0), "{keymap:?}");
    }
}

#[test]
fn ac11_a_click_on_the_recovered_row_opens_it_with_the_copy_on_the_left() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK)],
            &["b.rs"],
            &[("a.rs", COPY)],
        );
        fx.step(true);
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("b.rs")),
            "{keymap:?}"
        );
        let row = fx.row_of("! a.rs").expect("the recovered row is drawn");
        fx.click(row);
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("a.rs")),
            "{keymap:?}"
        );
        let screen = fx.screen_text();
        assert!(screen.contains("recovered words"), "{keymap:?}: {screen}");
    }
}

#[test]
fn ac3_discarding_an_edited_buffer_deletes_its_copy_before_any_quit() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK)],
            &["b.rs"],
            &[("a.rs", COPY)],
        );
        // The open `!` row's right pane is edited, then the row is discarded with `x`.
        fx.edit();
        assert_eq!(fx.unsaved(), ["a.rs"], "{keymap:?}: edited");
        fx.focus_sidebar();
        fx.keys("x");
        assert_eq!(fx.app.exit_code(), None, "{keymap:?}: still running");
        assert!(
            fx.unsaved().is_empty(),
            "{keymap:?}: the edits are discarded"
        );
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}: and the copy deleted");
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}: nothing was saved");
    }
}

// ---- AC12: a pending recovered copy is never overwritten ----

/// A review of `a.rs` (an `M` row) and `b.rs`, with a copy of `a.rs` from a previous run: the
/// rows are `! a.rs`, `M a.rs`, `M b.rs`, and the `!` row is open.
fn pending(keymap: KeymapName) -> Fx {
    let fx = Fx::build(
        keymap,
        &[("a.rs", DISK), ("b.rs", DISK)],
        &["a.rs", "b.rs"],
        &[("a.rs", COPY)],
    );
    assert_eq!(fx.rows(), ["! a.rs", "M a.rs", "M b.rs"], "{keymap:?}");
    fx
}

#[test]
fn ac12_the_timer_writes_no_copy_of_a_file_whose_recovered_copy_is_pending() {
    for keymap in BOTH {
        let mut fx = pending(keymap);
        // The `!` row's right pane is edited.
        fx.edit();
        fx.time(secs(30));
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(COPY),
            "{keymap:?}: `!` row"
        );
        // So is the same file's review row.
        fx.step(true);
        fx.edit();
        fx.time(secs(60));
        fx.time(secs(90));
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(COPY),
            "{keymap:?}: `M` row"
        );
    }
}

#[test]
fn ac12_the_hook_writes_no_copy_of_a_file_whose_recovered_copy_is_pending() {
    for keymap in BOTH {
        let mut fx = pending(keymap);
        let mut hook = fx.app.recovery_hook();
        fx.edit();
        hook();
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(COPY),
            "{keymap:?}: `!` row"
        );
        fx.step(true);
        fx.edit();
        hook();
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(COPY),
            "{keymap:?}: `M` row"
        );
    }
}

#[test]
fn ac12_other_files_are_still_copied_while_one_has_a_pending_copy() {
    for keymap in BOTH {
        let mut fx = pending(keymap);
        let mut hook = fx.app.recovery_hook();
        fx.edit();
        fx.step(true);
        fx.step(true);
        fx.edit();
        hook();
        assert_eq!(fx.copy("b.rs").as_deref(), Some(EDITED), "{keymap:?}: hook");
        assert_eq!(fx.copy("a.rs").as_deref(), Some(COPY), "{keymap:?}");
        fs::remove_file(fx.store.dir().join("b.rs")).expect("remove the hook's copy");
        fx.time(secs(30));
        assert_eq!(
            fx.copy("b.rs").as_deref(),
            Some(EDITED),
            "{keymap:?}: timer"
        );
        assert_eq!(fx.copy("a.rs").as_deref(), Some(COPY), "{keymap:?}");
    }
}

#[test]
fn ac12_saving_or_quitting_the_review_row_keeps_the_pending_copy() {
    for keymap in BOTH {
        let mut fx = pending(keymap);
        let mut hook = fx.app.recovery_hook();
        fx.step(true);
        fx.edit();
        fx.time(secs(30));
        hook();
        fx.save();
        assert_eq!(
            fx.disk("a.rs"),
            EDITED,
            "{keymap:?}: the review row is saved"
        );
        assert_eq!(fx.copy("a.rs").as_deref(), Some(COPY), "{keymap:?}: save");
        fx.edit();
        fx.time(secs(60));
        hook();
        fx.quit_discarding();
        assert_eq!(fx.copy("a.rs").as_deref(), Some(COPY), "{keymap:?}: quit");
    }
}

#[test]
fn ac12_protection_resumes_once_the_recovered_row_is_discarded() {
    for keymap in BOTH {
        let mut fx = pending(keymap);
        let mut hook = fx.app.recovery_hook();
        // The review row is edited while the `!` row is pending.
        fx.step(true);
        fx.edit();
        fx.time(secs(30));
        assert_eq!(fx.copy("a.rs").as_deref(), Some(COPY), "{keymap:?}");
        // The `!` row is discarded with `x`.
        fx.focus_sidebar();
        fx.keys("up");
        fx.keys("x");
        assert_eq!(fx.rows(), ["M a.rs", "M b.rs"], "{keymap:?}");
        assert_eq!(
            fx.unsaved(),
            ["a.rs"],
            "{keymap:?}: the review row's edits stay"
        );
        hook();
        assert_eq!(fx.copy("a.rs").as_deref(), Some(EDITED), "{keymap:?}: hook");
        fs::remove_file(fx.store.dir().join("a.rs")).expect("remove the hook's copy");
        fx.time(secs(60));
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(EDITED),
            "{keymap:?}: timer"
        );
    }
}

#[test]
fn ac12_protection_resumes_once_the_recovered_row_is_saved() {
    /// [`TAKEN`] after [`Fx::edit`].
    const TAKEN_EDITED: &str = "Zrecovered words\nsecond line here\nthird\n";
    for keymap in BOTH {
        let mut fx = pending(keymap);
        let mut hook = fx.app.recovery_hook();
        // The `!` row takes the copy's change and is saved; the review row opens in its place.
        fx.take();
        fx.save();
        assert_eq!(fx.disk("a.rs"), TAKEN, "{keymap:?}");
        assert_eq!(fx.rows(), ["M a.rs", "M b.rs"], "{keymap:?}");
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("a.rs")),
            "{keymap:?}"
        );
        fx.edit();
        hook();
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(TAKEN_EDITED),
            "{keymap:?}: hook"
        );
        fs::remove_file(fx.store.dir().join("a.rs")).expect("remove the hook's copy");
        fx.time(secs(30));
        assert_eq!(
            fx.copy("a.rs").as_deref(),
            Some(TAKEN_EDITED),
            "{keymap:?}: timer"
        );
    }
}

// ---- AC13: saving a `!` row settles it even without edits ----

#[test]
fn ac13_saving_an_unedited_recovered_row_writes_nothing_deletes_the_copy_and_removes_the_row() {
    for keymap in BOTH {
        let mut fx = Fx::build(
            keymap,
            &[("a.rs", DISK), ("b.rs", DISK)],
            &["b.rs"],
            &[("a.rs", COPY)],
        );
        assert_eq!(
            fx.app.open_path(),
            Some(PathBuf::from("a.rs")),
            "{keymap:?}: the `!` row is open"
        );
        assert!(fx.unsaved().is_empty(), "{keymap:?}: without edits");
        fx.save();
        assert_eq!(fx.disk("a.rs"), DISK, "{keymap:?}: nothing written");
        assert_eq!(fx.mtime("a.rs"), at(0), "{keymap:?}: the file is untouched");
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}: the copy is deleted");
        assert_eq!(fx.rows(), ["M b.rs"], "{keymap:?}: the row is removed");
        assert!(fx.row_of("! a.rs").is_none(), "{keymap:?}: and the screen");
    }
}

#[test]
fn ac13_saving_an_unedited_review_row_of_the_same_file_keeps_the_recovered_copy() {
    for keymap in BOTH {
        let mut fx = pending(keymap);
        fx.step(true);
        fx.save();
        assert_eq!(fx.copy("a.rs").as_deref(), Some(COPY), "{keymap:?}");
        assert_eq!(fx.rows(), ["! a.rs", "M a.rs", "M b.rs"], "{keymap:?}");
        assert_eq!(fx.mtime("a.rs"), at(0), "{keymap:?}");
    }
}

#[test]
fn ac3_no_copy_is_written_after_a_normal_quit() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.edit();
        fx.quit_discarding();
        // The loop may poll once more before it ends.
        fx.time(secs(30));
        assert_eq!(fx.copy("a.rs"), None, "{keymap:?}");
    }
}
