//! S053 tests: the refresh command and the refresh on focus regained (AC1 to AC15; D018, D034,
//! D058, D063).
//!
//! Like S051's tests, the application works on real files in a throwaway directory with fixed
//! modification times (`File::set_modified`), so no test depends on the clock or sleeps. What git
//! would answer to a refresh is a shared [`World`] the test edits: the changed files, the
//! unmerged files and the left side, which [`FakeLoader::relist`] hands over. The real listing is
//! tested in `startup/reread_tests.rs`, the real loader across a refresh in
//! `loader/relist_tests.rs`. The tests are grouped by theme in the submodules below.
//!
//! The files hold `hello world`, `second line here` and `third`, each line ended, so the right
//! cursor starts on row 0 (the left side's first line differs, D061). Both keymaps edit the same
//! way: typing `Z` at the start of the file (meld), or `i`, `Z`, `esc` (vim), so an edited file
//! reads `Zhello world` on its first line.

use std::cell::RefCell;
use std::collections::HashSet;
use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use crossterm::event::{Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers};
use mend_core::config::{Config, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile, ResolvedBase, UnmergedFile};
use mend_core::keymap::{Focus, KeyCode, KeyEvent, KeySequence};
use mend_core::review::{ReviewModel, decode};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{App, Look, Setup, SideNames};
use crate::app::loader::{Loaded, Loader, Placeholder, Refreshed, Relisted, Unshown};
use crate::ui::status::{Bar, Message};
use crate::ui::summary::Notice;

const WIDTH: u16 = 120;
const HEIGHT: u16 = 14;
const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

const LEFT: &str = "old first\nsecond line here\nthird";
/// The left side once `--base` has moved.
const MOVED_LEFT: &str = "brand new left line\nsecond line here\nthird";
const DISK: &str = "hello world\nsecond line here\nthird\n";
/// What [`DISK`] reads after [`Fx::edit`].
const EDITED: &str = "Zhello world\nsecond line here\nthird\n";
/// [`DISK`] with `hello` spelled `jello`: the same size, other bytes.
const FORMATTED: &str = "jello world\nsecond line here\nthird\n";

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

/// A throwaway directory that is removable again even after a test made a file unreadable.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("mend-s053-state-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).expect("create temp dir");
        Dir(path.canonicalize().expect("canonicalize temp dir"))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        for entry in fs::read_dir(&self.0).into_iter().flatten().flatten() {
            let _ = fs::set_permissions(entry.path(), fs::Permissions::from_mode(0o644));
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Whether permissions stop this process from reading `file`; a process running as root ignores
/// them, so a test that relies on them returns early there instead of failing.
fn reading_is_refused(file: &Path) -> bool {
    if fs::read(file).is_ok() {
        eprintln!("permissions are not enforced (root?): skipping the test");
        return false;
    }
    true
}

/// What git would answer to a refresh, and what the fake loader did.
struct World {
    changes: Vec<ChangedFile>,
    unmerged: Vec<UnmergedFile>,
    base: ResolvedBase,
    left: String,
    /// The files whose reading ends with `git timed out`.
    timeouts: HashSet<PathBuf>,
    /// Every file the application asked the loader to read, in order.
    starts: Vec<PathBuf>,
    /// How often the application asked for the review again.
    relists: usize,
    pending: Vec<Loaded>,
    pending_unshown: Vec<Unshown>,
}

type Shared = Rc<RefCell<World>>;

/// A loader that reads each file from the directory at once, decoding it as mend-core does, with
/// the left side and the list the [`World`] holds.
struct FakeLoader {
    root: PathBuf,
    world: Shared,
    /// The id of the left side the files were read against, as a real loader keeps it.
    read_with: String,
}

impl Loader for FakeLoader {
    fn start(&mut self, path: &Path) {
        let mut world = self.world.borrow_mut();
        world.starts.push(path.to_path_buf());
        if world.timeouts.contains(path) {
            world.pending_unshown.push(Unshown {
                path: path.to_path_buf(),
                placeholder: Placeholder::Notice(Notice::GitTimedOut),
            });
            return;
        }
        let bytes = fs::read(self.root.join(path)).expect("the fixture file exists");
        let decoded = decode(&bytes);
        let left = world.left.clone();
        world.pending.push(Loaded {
            path: path.to_path_buf(),
            left,
            right: decoded.text,
            right_read_only: decoded.read_only,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.world.borrow_mut().pending)
    }

    fn unshown(&mut self) -> Vec<Unshown> {
        std::mem::take(&mut self.world.borrow_mut().pending_unshown)
    }

    fn relist(&mut self) -> Result<Refreshed, String> {
        let mut world = self.world.borrow_mut();
        world.relists += 1;
        let base_moved = world.base.id != self.read_with;
        self.read_with.clone_from(&world.base.id);
        Ok(Refreshed {
            listing: Relisted {
                base: world.base.clone(),
                entries: world.changes.clone(),
                unmerged: world.unmerged.clone(),
            },
            base_moved,
            held: None,
        })
    }
}

fn change(status: ChangeStatus, path: &str, old_path: Option<&str>) -> ChangedFile {
    ChangedFile {
        status,
        path: PathBuf::from(path),
        old_path: old_path.map(PathBuf::from),
        old_mode: Some(0o100644),
        new_mode: Some(0o100644),
        old_id: None,
        binary: false,
    }
}

fn modified(path: &str) -> ChangedFile {
    change(ChangeStatus::Modified, path, None)
}

fn unmerged(path: &str) -> UnmergedFile {
    UnmergedFile {
        path: PathBuf::from(path),
        xy: "UU".to_string(),
        ancestor: None,
        ours: None,
        theirs: None,
    }
}

/// A left side titled `title`, whose id differs with the title.
fn base(title: &str) -> ResolvedBase {
    ResolvedBase {
        id: title.bytes().map(|b| format!("{b:02x}")).collect(),
        description: "HEAD".to_string(),
        title: title.to_string(),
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
        KeyCode::Enter => CtKey::Enter,
        KeyCode::Esc => CtKey::Esc,
        KeyCode::Up => CtKey::Up,
        KeyCode::Down => CtKey::Down,
        KeyCode::Left => CtKey::Left,
        KeyCode::Right => CtKey::Right,
        KeyCode::F(n) => CtKey::F(n),
        other => panic!("test helper has no terminal key for {other:?}"),
    };
    Event::Key(CtKeyEvent::new(code, modifiers))
}

/// The application over a directory of files.
struct Fx {
    app: App,
    dir: Dir,
    keymap: KeymapName,
    world: Shared,
}

impl Fx {
    /// A review of `a.rs` holding [`DISK`], in `keymap`.
    fn new(keymap: KeymapName) -> Fx {
        Fx::files(keymap, &[("a.rs", DISK)])
    }

    /// A review of `files`, each listed as modified.
    fn files(keymap: KeymapName, files: &[(&str, &str)]) -> Fx {
        let changes = files.iter().map(|(path, _)| modified(path)).collect();
        Fx::build(keymap, files, changes, Vec::new(), &[])
    }

    /// A review of the listed `changes` and `unmerged` files, over `files` on disk, each written
    /// with the time `at(0)`; reading the `timeouts` ends with `git timed out`.
    fn build(
        keymap: KeymapName,
        files: &[(&str, &str)],
        changes: Vec<ChangedFile>,
        unmerged: Vec<UnmergedFile>,
        timeouts: &[&str],
    ) -> Fx {
        let dir = Dir::new();
        let mut model = ReviewModel::new();
        model.refresh(&changes, &unmerged, &[], &[]);
        for (path, text) in files {
            let full = dir.path().join(path);
            fs::write(&full, text).expect("write fixture");
            set_mtime(&full, at(0));
        }
        let world = Rc::new(RefCell::new(World {
            changes,
            unmerged,
            base: base("HEAD"),
            left: LEFT.to_string(),
            timeouts: timeouts.iter().map(PathBuf::from).collect(),
            starts: Vec::new(),
            relists: 0,
            pending: Vec::new(),
            pending_unshown: Vec::new(),
        }));
        let loader = FakeLoader {
            root: dir.path().to_path_buf(),
            world: Rc::clone(&world),
            read_with: base("HEAD").id,
        };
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
            loader: Box::new(loader),
            size: (WIDTH, HEIGHT),
            look,
        });
        app.set_root(dir.path().to_path_buf());
        app.poll();
        Fx {
            app,
            dir,
            keymap,
            world,
        }
    }

    fn event(&mut self, event: Event) {
        self.app.handle(event);
        self.app.poll();
    }

    /// Presses the keys of `notation`, such as `ctrl+r` or `f5`.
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

    /// Runs the vim command line `command`, such as `:e`.
    fn command(&mut self, command: &str) {
        self.typed(command);
        self.keys("enter");
    }

    /// `refresh` with the keymap's own way.
    fn refresh(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+r"),
            KeymapName::Vim => self.command(":e"),
        }
    }

    /// The terminal reports that its window regained focus.
    fn focus_gained(&mut self) {
        self.event(Event::FocusGained);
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

    /// Undoes with the keymap's own key.
    fn undo(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+z"),
            KeymapName::Vim => self.keys("u"),
        }
    }

    /// Writes `text` over `rel` as another program would, with the modification time `at(secs)`.
    fn outside(&self, rel: &str, text: &str, secs: u64) {
        let full = self.dir.path().join(rel);
        fs::write(&full, text).expect("write outside");
        set_mtime(&full, at(secs));
    }

    /// Lists a new file, as git would after another program created it.
    fn appears(&self, rel: &str, text: &str) {
        self.outside(rel, text, 0);
        self.world.borrow_mut().changes.push(modified(rel));
    }

    /// Stops listing `rel`, as git would once it equals the base.
    fn stops_differing(&self, rel: &str) {
        self.world
            .borrow_mut()
            .changes
            .retain(|c| c.path != Path::new(rel));
    }

    fn relists(&self) -> usize {
        self.world.borrow().relists
    }

    fn starts_of(&self, rel: &str) -> usize {
        let world = self.world.borrow();
        world.starts.iter().filter(|p| *p == Path::new(rel)).count()
    }

    /// The rows of the sidebar: code, path and whether it is marked `(no longer changed)`.
    fn rows(&self) -> Vec<(char, String, bool)> {
        self.app
            .model
            .rows()
            .into_iter()
            .map(|e| {
                (
                    e.status.code(),
                    e.path.to_string_lossy().into_owned(),
                    e.no_longer_changed,
                )
            })
            .collect()
    }

    fn row_paths(&self) -> Vec<String> {
        self.rows().into_iter().map(|(_, path, _)| path).collect()
    }

    fn selected_path(&self) -> Option<String> {
        self.app
            .model
            .selected()
            .map(|e| e.path.to_string_lossy().into_owned())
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

    fn disk(&self, rel: &str) -> String {
        fs::read_to_string(self.dir.path().join(rel)).expect("the file exists")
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

    fn message(&self) -> Option<Message> {
        self.app.status.message().cloned()
    }

    /// Whether the status line shows that something was reloaded.
    fn reloaded_message(&self) -> bool {
        matches!(self.message(), Some(Message::Info(text)) if text.starts_with("reloaded"))
    }
}

/// `n` lines `line 0` to `line n-1`, each ended.
fn lines(n: usize) -> String {
    (0..n).map(|i| format!("line {i}\n")).collect()
}

mod base;
mod disk;
mod focus;
mod list;
mod search;
