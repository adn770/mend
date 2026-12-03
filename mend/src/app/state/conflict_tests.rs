//! S056 tests: conflict resolution in the two-pane view (AC1 to AC18; D042, D046, D052, D061,
//! D063).
//!
//! The application works on real files in a throwaway directory. What git would answer about an
//! unmerged file, its three versions and the labels of the operation in progress, is a
//! [`ConflictVersions`] the fake loader hands over through [`Loader::conflict_versions`]; the real
//! loader's reading of them is tested in `loader/conflict_tests.rs`. The loader's [`Loaded::left`]
//! of an unmerged file is a text that is none of the versions, so a left pane that shows it did
//! not take its text from the versions (D042).
//!
//! The texts, worked out by hand. Every file has six lines, each ended by a newline:
//!
//! | version  | lines                                                  |
//! |----------|--------------------------------------------------------|
//! | ours     | `auto`, `head`, `ours a`, `mid`, `ours b`, `tail`       |
//! | theirs   | `AUTO merged`, `head`, `theirs a`, `mid`, `theirs b`, `tail` |
//! | ancestor | `auto`, `head`, `base a`, `mid`, `base b`, `tail`       |
//!
//! [`WORK`] is the working-tree file of a conflict in git's default style, 14 lines (rows from 0):
//! `AUTO merged` (a line git merged by itself: it differs from ours), `head`, block 1 on rows 2 to
//! 6 (`<<<<<<< HEAD`, `ours a`, `=======`, `theirs a`, `>>>>>>> topic`), `mid`, block 2 on rows 8
//! to 12, `tail`. [`WORK3`] is the same in the `diff3` style, 18 lines: each block also has
//! `||||||| base` and its ancestor line between the ours and theirs sections, so block 1 is rows
//! 2 to 8 and block 2 rows 10 to 16.
//!
//! The left pane's lines of a block are the lines of the left version between the equal lines
//! around the block (`head` and `mid` for block 1, `mid` and `tail` for block 2), as D063 says of
//! S028: `ours a` for ours, `theirs a` for theirs, `base a` for the ancestor. Both keymaps work
//! the same way; each test runs in both.

use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use crossterm::event::{Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers};
use edtui::Index2;
use mend_core::config::{Config, KeymapName};
use mend_core::git::{
    ChangeStatus, ChangedFile, ConflictLabels, ConflictSide, ConflictVersion, ResolvedBase,
    UnmergedFile,
};
use mend_core::keymap::{Focus, KeyCode, KeyEvent, KeySequence};
use mend_core::review::{RecoveredFile, RecoveryStore, ReviewModel, decode};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

use super::recovery::RecoveryCopies;
use super::{App, Clock, Look, Setup, SideNames};
use crate::app::loader::{
    ConflictVersions, Loaded, Loader, Placeholder, Refreshed, Relisted, Unshown,
};
use crate::ui::colors::{Background, Depth, Section, Styles};
use crate::ui::screen::ScreenLayout;
use crate::ui::summary::Summary;

const WIDTH: u16 = 160;
const HEIGHT: u16 = 24;
const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

const OURS: &str = "auto\nhead\nours a\nmid\nours b\ntail\n";
const THEIRS: &str = "AUTO merged\nhead\ntheirs a\nmid\ntheirs b\ntail\n";
const ANCESTOR: &str = "auto\nhead\nbase a\nmid\nbase b\ntail\n";

/// The working-tree file in git's default style, two blocks.
const WORK: &str = "AUTO merged\nhead\n\
<<<<<<< HEAD\nours a\n=======\ntheirs a\n>>>>>>> topic\n\
mid\n\
<<<<<<< HEAD\nours b\n=======\ntheirs b\n>>>>>>> topic\n\
tail\n";

/// The working-tree file in the `diff3` style, two blocks with an ancestor section.
const WORK3: &str = "AUTO merged\nhead\n\
<<<<<<< HEAD\nours a\n||||||| base\nbase a\n=======\ntheirs a\n>>>>>>> topic\n\
mid\n\
<<<<<<< HEAD\nours b\n||||||| base\nbase b\n=======\ntheirs b\n>>>>>>> topic\n\
tail\n";

/// What the loader hands over as the left text of an unmerged file: none of the versions.
const NOT_A_VERSION: &str = "not a version\n";

/// A fixed modification time, the same for every file the tests write.
fn at(secs: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::new(1_700_000_000 + secs, 123_456_789)
}

/// A throwaway directory.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("mend-s056-{}-{n}", std::process::id()));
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

/// A loader that reads each file from the working tree at once, decoding it as mend-core does,
/// and knows the versions of the unmerged files it was given.
struct FakeLoader {
    root: PathBuf,
    versions: HashMap<PathBuf, ConflictVersions>,
    /// The files whose reading ends with the summary of an unmerged file under `--staged`.
    summaries: Vec<PathBuf>,
    pending: Vec<Loaded>,
    pending_unshown: Vec<Unshown>,
    /// What a refresh lists; `None` for a loader that cannot refresh.
    relisted: Option<Relisted>,
}

impl Loader for FakeLoader {
    fn start(&mut self, path: &Path) {
        if self.summaries.iter().any(|p| p == path) {
            self.pending_unshown.push(Unshown {
                path: path.to_path_buf(),
                placeholder: Placeholder::Summary(Summary::Unmerged),
            });
            return;
        }
        let bytes = fs::read(self.root.join(path)).expect("the fixture file exists");
        let decoded = decode(&bytes);
        self.pending.push(Loaded {
            path: path.to_path_buf(),
            left: if self.versions.contains_key(path) {
                NOT_A_VERSION.to_string()
            } else {
                OURS.to_string()
            },
            right: decoded.text,
            right_read_only: decoded.read_only,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.pending)
    }

    fn unshown(&mut self) -> Vec<Unshown> {
        std::mem::take(&mut self.pending_unshown)
    }

    fn conflict_versions(&mut self, path: &Path) -> Option<ConflictVersions> {
        self.versions.get(path).cloned()
    }

    /// Lists [`FakeLoader::relisted`]; a file no longer unmerged has no versions from then on.
    fn relist(&mut self) -> Result<Refreshed, String> {
        let listing = self
            .relisted
            .clone()
            .ok_or_else(|| "cannot refresh this review".to_string())?;
        self.versions
            .retain(|path, _| listing.unmerged.iter().any(|file| &file.path == path));
        Ok(Refreshed {
            listing,
            base_moved: false,
            held: None,
        })
    }
}

/// A clock that never moves, so a large buffer's delayed comparison stays pending (D052).
struct StoppedClock;

impl Clock for StoppedClock {
    fn now(&self) -> Duration {
        Duration::ZERO
    }
}

/// The modified file at `path`, as git lists a resolved file once it is staged.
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

/// The labels of a merge of the branch `topic`.
fn merge_labels() -> ConflictLabels {
    ConflictLabels {
        ours: "ours (HEAD)".to_string(),
        theirs: "theirs (MERGE_HEAD topic)".to_string(),
        ancestor: "ancestor".to_string(),
    }
}

/// The three versions of a conflict of the file with the texts [`OURS`], [`THEIRS`] and
/// [`ANCESTOR`], with the labels of a merge.
fn all_versions() -> ConflictVersions {
    ConflictVersions {
        ours: Some(OURS.to_string()),
        theirs: Some(THEIRS.to_string()),
        ancestor: Some(ANCESTOR.to_string()),
        unreadable: Vec::new(),
        labels: merge_labels(),
    }
}

fn version(id: &str) -> Option<ConflictVersion> {
    Some(ConflictVersion {
        mode: 0o100644,
        id: id.repeat(40),
    })
}

/// The unmerged file at `path` whose three versions exist.
fn unmerged(path: &str) -> UnmergedFile {
    UnmergedFile {
        path: PathBuf::from(path),
        xy: "UU".to_string(),
        ancestor: version("1"),
        ours: version("2"),
        theirs: version("3"),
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
        KeyCode::End => CtKey::End,
        other => panic!("test helper has no terminal key for {other:?}"),
    };
    Event::Key(CtKeyEvent::new(code, modifiers))
}

impl App {
    /// The left pane's text.
    fn left_text(&self) -> String {
        self.open_file()
            .map(|view| view.left.lines.to_string())
            .unwrap_or_default()
    }
}

/// The application over a directory of files.
struct Fx {
    app: App,
    dir: Dir,
    keymap: KeymapName,
}

/// How an [`Fx`] is built: the working tree, the review's unmerged and changed files, and the
/// versions the loader knows.
struct Build {
    keymap: KeymapName,
    /// The files on disk, each written with the time `at(0)`.
    files: Vec<(String, String)>,
    unmerged: Vec<UnmergedFile>,
    changes: Vec<ChangedFile>,
    versions: Vec<(String, ConflictVersions)>,
    /// The files whose reading ends with the unmerged summary.
    summaries: Vec<String>,
    /// Draw with colours.
    coloured: bool,
    /// What a refresh lists.
    relisted: Option<Relisted>,
}

impl Build {
    /// A review of the unmerged file `a.rs` holding `work`, with all three versions.
    fn conflict(keymap: KeymapName, work: &str) -> Build {
        Build::of(keymap, &[("a.rs", work)], vec![("a.rs", all_versions())])
    }

    /// A review whose unmerged files are those of `versions`, over `files`.
    fn of(
        keymap: KeymapName,
        files: &[(&str, &str)],
        versions: Vec<(&str, ConflictVersions)>,
    ) -> Build {
        Build {
            keymap,
            files: files
                .iter()
                .map(|(path, text)| (path.to_string(), text.to_string()))
                .collect(),
            unmerged: versions.iter().map(|(path, _)| unmerged(path)).collect(),
            changes: Vec::new(),
            versions: versions
                .into_iter()
                .map(|(path, versions)| (path.to_string(), versions))
                .collect(),
            summaries: Vec::new(),
            coloured: false,
            relisted: None,
        }
    }
}

impl Fx {
    /// A review of the unmerged file `a.rs` holding `work`, with all three versions.
    fn conflict(keymap: KeymapName, work: &str) -> Fx {
        Fx::build(Build::conflict(keymap, work))
    }

    fn build(build: Build) -> Fx {
        let dir = Dir::new();
        for (path, text) in build.files {
            let full = dir.path().join(path);
            fs::write(&full, text).expect("write fixture");
            File::options()
                .write(true)
                .open(&full)
                .and_then(|file| file.set_modified(at(0)))
                .expect("set the modification time");
        }
        let mut model = ReviewModel::new();
        model.refresh(&build.changes, &build.unmerged, &[], &[]);
        let loader = FakeLoader {
            root: dir.path().to_path_buf(),
            versions: build
                .versions
                .into_iter()
                .map(|(path, versions)| (PathBuf::from(path), versions))
                .collect(),
            summaries: build.summaries.into_iter().map(PathBuf::from).collect(),
            pending: Vec::new(),
            pending_unshown: Vec::new(),
            relisted: build.relisted,
        };
        let mut look = Look {
            sides: SideNames::new("HEAD", false),
            ..Look::default()
        };
        if build.coloured {
            look.styles = Styles::new(Depth::Truecolor, Background::Dark, false);
            look.depth = Depth::Truecolor;
        }
        let config = Config {
            keymap: build.keymap,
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
            keymap: build.keymap,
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

    /// `cycle-conflict-side`.
    fn cycle(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+t"),
            KeymapName::Vim => self.keys("g s"),
        }
    }

    /// `next-conflict`.
    fn next(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+k"),
            KeymapName::Vim => self.keys("] n"),
        }
    }

    /// `previous-conflict`.
    fn previous(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+j"),
            KeymapName::Vim => self.keys("[ n"),
        }
    }

    /// `take-both`.
    fn both(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+u"),
            KeymapName::Vim => self.keys("g b"),
        }
    }

    /// `take-change`.
    fn take(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("alt+shift+right"),
            KeymapName::Vim => self.keys("d o"),
        }
    }

    fn undo(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+z"),
            KeymapName::Vim => self.keys("u"),
        }
    }

    fn save(&mut self) {
        match self.keymap {
            KeymapName::Meld => self.keys("ctrl+s"),
            KeymapName::Vim => {
                self.typed(":w");
                self.keys("enter");
            }
        }
    }

    /// Types `Z` at the cursor of the right pane.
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

    /// Puts the right pane's cursor at the start of `row`.
    fn cursor_to(&mut self, row: usize) {
        self.app
            .edit_right(|state| state.cursor = Index2::new(row, 0));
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

    fn status(&mut self) -> String {
        self.screen().pop().unwrap_or_default()
    }

    /// The top border row of the panes, which holds both titles.
    fn titles(&mut self) -> String {
        self.screen().swap_remove(0)
    }

    /// The disk's text of `rel`.
    fn disk(&self, rel: &str) -> String {
        fs::read_to_string(self.dir.path().join(rel)).expect("read the file")
    }

    /// The status codes of the sidebar rows, in order.
    fn codes(&self) -> Vec<char> {
        self.app
            .model
            .rows()
            .into_iter()
            .map(|entry| entry.status.code())
            .collect()
    }

    /// The background colour of the first cell of `text` on a row of the right pane.
    fn right_bg(&mut self, text: &str) -> Option<Color> {
        let area = Rect::new(0, 0, WIDTH, HEIGHT);
        let mut buf = Buffer::empty(area);
        self.app.render(&mut buf);
        let layout =
            ScreenLayout::compute(area, self.app.sidebar_placement(), self.app.gutter_width, 0);
        let pane = layout.right;
        (pane.y..pane.bottom()).find_map(|y| {
            let row: String = (pane.x..pane.right())
                .map(|x| buf[(x, y)].symbol())
                .collect();
            let offset = row.find(text)?;
            let x = pane.x + u16::try_from(offset).expect("a column");
            Some(buf[(x, y)].bg)
        })
    }

    /// The right text of the file as it is after the keys pressed so far, for comparing.
    fn right(&self) -> String {
        self.app.right_text()
    }
}

// ---- AC1: the working-tree file with its markers on the right, ours on the left ----

#[test]
fn ac1_an_unmerged_file_opens_with_its_markers_on_the_right_and_ours_on_the_left() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        assert_eq!(fx.right(), WORK, "{keymap:?}: the file with its markers");
        assert_eq!(
            fx.app.left_text(),
            OURS,
            "{keymap:?}: ours, not the loader's left"
        );
        let titles = fx.titles();
        assert!(titles.contains("ours (HEAD)"), "{keymap:?}: {titles:?}");
        assert_eq!(fx.codes(), ['U'], "{keymap:?}");
    }
}

#[test]
fn ac1_the_right_pane_of_an_unmerged_file_is_editable() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        fx.edit();
        assert!(fx.right().starts_with("ZAUTO merged\n"), "{keymap:?}");
    }
}

// ---- AC2: cycling the left pane ----

#[test]
fn ac2_cycle_conflict_side_goes_ours_theirs_ancestor_and_back() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        let steps = [
            (THEIRS, "theirs (MERGE_HEAD topic)"),
            (ANCESTOR, "ancestor"),
            (OURS, "ours (HEAD)"),
            (THEIRS, "theirs (MERGE_HEAD topic)"),
        ];
        for (text, title) in steps {
            fx.cycle();
            assert_eq!(fx.app.left_text(), text, "{keymap:?}: {title}");
            let titles = fx.titles();
            assert!(
                titles.contains(title),
                "{keymap:?}: {titles:?} lacks {title:?}"
            );
        }
        assert_eq!(
            fx.right(),
            WORK,
            "{keymap:?}: the right pane is not touched"
        );
    }
}

#[test]
fn ac2_an_add_add_conflict_skips_the_missing_ancestor() {
    for keymap in BOTH {
        let versions = ConflictVersions {
            ancestor: None,
            ..all_versions()
        };
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", WORK)],
            vec![("a.rs", versions)],
        ));
        assert_eq!(fx.app.left_text(), OURS, "{keymap:?}");
        fx.cycle();
        assert_eq!(fx.app.left_text(), THEIRS, "{keymap:?}");
        fx.cycle();
        assert_eq!(
            fx.app.left_text(),
            OURS,
            "{keymap:?}: the ancestor is skipped"
        );
    }
}

#[test]
fn ac2_a_missing_theirs_is_skipped_too() {
    for keymap in BOTH {
        let versions = ConflictVersions {
            theirs: None,
            ..all_versions()
        };
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", "no markers\n")],
            vec![("a.rs", versions)],
        ));
        fx.cycle();
        assert_eq!(
            fx.app.left_text(),
            ANCESTOR,
            "{keymap:?}: theirs is skipped"
        );
        fx.cycle();
        assert_eq!(fx.app.left_text(), OURS, "{keymap:?}");
    }
}

// ---- AC3: titles that name the version, its role and the real ref ----

#[test]
fn ac3_the_left_title_names_each_version_with_the_labels_of_the_operation() {
    let operations = [
        ("ours (HEAD)", "theirs (MERGE_HEAD topic)"),
        (
            "ours: upstream (HEAD)",
            "theirs: your commit (REBASE_HEAD 259333c)",
        ),
        ("ours (HEAD)", "theirs: picked (CHERRY_PICK_HEAD 259333c)"),
        ("ours (HEAD)", "theirs: reverted (REVERT_HEAD a18f33a)"),
    ];
    for keymap in BOTH {
        for (ours, theirs) in operations {
            let versions = ConflictVersions {
                labels: ConflictLabels {
                    ours: ours.to_string(),
                    theirs: theirs.to_string(),
                    ancestor: "ancestor".to_string(),
                },
                ..all_versions()
            };
            let mut fx = Fx::build(Build::of(
                keymap,
                &[("a.rs", WORK)],
                vec![("a.rs", versions)],
            ));
            let titles = fx.titles();
            assert!(
                titles.contains(ours),
                "{keymap:?}: {titles:?} lacks {ours:?}"
            );
            fx.cycle();
            let titles = fx.titles();
            assert!(
                titles.contains(theirs),
                "{keymap:?}: {titles:?} lacks {theirs:?}"
            );
            fx.cycle();
            let titles = fx.titles();
            assert!(titles.contains("ancestor"), "{keymap:?}: {titles:?}");
        }
    }
}

// ---- AC4: the sections are coloured distinctly and found again after each edit ----

/// An application drawn with colours, over [`WORK3`] so that all three sections exist.
fn coloured(keymap: KeymapName) -> Fx {
    let mut build = Build::conflict(keymap, WORK3);
    build.coloured = true;
    Fx::build(build)
}

#[test]
fn ac4_each_section_is_drawn_with_its_own_background() {
    let styles = Styles::new(Depth::Truecolor, Background::Dark, false);
    let bg = |section| styles.conflict(section).bg;
    assert!(bg(Section::Ours).is_some(), "the palette tints ours");
    assert_ne!(bg(Section::Ours), bg(Section::Theirs));
    assert_ne!(bg(Section::Ours), bg(Section::Ancestor));
    assert_ne!(bg(Section::Theirs), bg(Section::Ancestor));
    for keymap in BOTH {
        // With the left pane on the version of a section, that section's lines are equal on both
        // sides, so no diff colour competes with the conflict colour.
        let mut fx = coloured(keymap);
        assert_eq!(fx.right_bg("ours a"), bg(Section::Ours), "{keymap:?}: ours");
        fx.cycle();
        assert_eq!(
            fx.right_bg("theirs a"),
            bg(Section::Theirs),
            "{keymap:?}: theirs"
        );
        fx.cycle();
        assert_eq!(
            fx.right_bg("base a"),
            bg(Section::Ancestor),
            "{keymap:?}: ancestor"
        );
        assert_eq!(
            fx.right_bg("base b"),
            bg(Section::Ancestor),
            "{keymap:?}: block 2"
        );
        assert_eq!(
            fx.right_bg("head"),
            Some(Color::Reset),
            "{keymap:?}: outside a block"
        );
    }
}

#[test]
fn ac4_the_blocks_are_found_again_after_an_edit() {
    for keymap in BOTH {
        let mut fx = coloured(keymap);
        let ours = Styles::new(Depth::Truecolor, Background::Dark, false)
            .conflict(Section::Ours)
            .bg;
        assert_eq!(fx.right_bg("ours a"), ours, "{keymap:?}");
        // A `Z` before the opening marker of block 1 makes it plain text: the block is gone.
        fx.cursor_to(2);
        fx.edit();
        assert_eq!(
            fx.right_bg("ours a"),
            Some(Color::Reset),
            "{keymap:?}: block 1 is no longer a block"
        );
        assert_eq!(fx.right_bg("ours b"), ours, "{keymap:?}: block 2 still is");
        let status = fx.status();
        assert!(
            status.contains("conflict \u{2013}/1"),
            "{keymap:?}: {status:?}"
        );
    }
}

// ---- AC5: moving between blocks and the counter ----

#[test]
fn ac5_next_and_previous_conflict_move_between_blocks_and_the_status_line_counts_them() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        let status = fx.status();
        assert!(
            status.contains("file 1/1 \u{b7} conflict \u{2013}/2"),
            "{keymap:?}: {status:?}"
        );
        fx.next();
        assert_eq!(
            fx.app.right_cursor_row(),
            2,
            "{keymap:?}: block 1 starts on row 2"
        );
        let status = fx.status();
        assert!(
            status.contains("file 1/1 \u{b7} conflict 1/2"),
            "{keymap:?}: {status:?}"
        );
        fx.next();
        assert_eq!(
            fx.app.right_cursor_row(),
            8,
            "{keymap:?}: block 2 starts on row 8"
        );
        let status = fx.status();
        assert!(status.contains("conflict 2/2"), "{keymap:?}: {status:?}");
        fx.next();
        assert_eq!(
            fx.app.right_cursor_row(),
            8,
            "{keymap:?}: no block after the last"
        );
        let status = fx.status();
        assert!(status.contains("last conflict"), "{keymap:?}: {status:?}");
        fx.previous();
        assert_eq!(fx.app.right_cursor_row(), 2, "{keymap:?}");
        let status = fx.status();
        assert!(status.contains("conflict 1/2"), "{keymap:?}: {status:?}");
        fx.previous();
        let status = fx.status();
        assert!(status.contains("first conflict"), "{keymap:?}: {status:?}");
    }
}

/// A file over the 1 MB of D052, whose comparison is delayed after an edit: `head`, 10,100
/// filler lines of 100 bytes, one block on rows 10,101 to 10,105, and `tail`.
fn large_work() -> String {
    let mut text = String::from("head\n");
    for i in 0..10_100 {
        text.push_str(&format!("filler {i:05} {}\n", "x".repeat(86)));
    }
    text.push_str("<<<<<<< HEAD\nours a\n=======\ntheirs a\n>>>>>>> topic\ntail\n");
    text
}

#[test]
fn ac5_next_conflict_finds_the_blocks_of_the_text_as_edited_in_a_large_file() {
    for keymap in BOTH {
        let work = large_work();
        assert!(work.len() > 1_000_000);
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", &work)],
            vec![("a.rs", all_versions())],
        ));
        fx.app.set_clock(Box::new(StoppedClock));
        fx.cursor_to(0);
        // A new first line moves the block one row down; the comparison is still pending.
        match keymap {
            KeymapName::Meld => fx.keys("enter"),
            KeymapName::Vim => {
                fx.keys("i");
                fx.keys("enter");
                fx.keys("esc");
            }
        }
        assert!(fx.right().starts_with("\nhead\n"), "{keymap:?}");
        fx.next();
        assert_eq!(
            fx.app.right_cursor_row(),
            10_102,
            "{keymap:?}: the block's first line as the text is now"
        );
    }
}

// ---- AC6: take-change replaces the whole block with the left pane's version ----

/// [`WORK`] with block 1 replaced by `lines`.
fn work_with_block_1(lines: &str) -> String {
    WORK.replacen(
        "<<<<<<< HEAD\nours a\n=======\ntheirs a\n>>>>>>> topic\n",
        lines,
        1,
    )
}

#[test]
fn ac6_take_change_with_ours_on_the_left_keeps_the_ours_section() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        fx.next();
        fx.take();
        assert_eq!(fx.right(), work_with_block_1("ours a\n"), "{keymap:?}");
    }
}

#[test]
fn ac6_take_change_with_theirs_on_the_left_keeps_the_theirs_section() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cycle();
        fx.cursor_to(0);
        fx.next();
        fx.take();
        assert_eq!(fx.right(), work_with_block_1("theirs a\n"), "{keymap:?}");
    }
}

#[test]
fn ac6_take_change_with_the_ancestor_on_the_left_keeps_the_ancestor_lines() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK3);
        fx.cycle();
        fx.cycle();
        assert_eq!(fx.app.left_text(), ANCESTOR, "{keymap:?}");
        fx.cursor_to(0);
        fx.next();
        fx.take();
        let expected = WORK3.replacen(
            "<<<<<<< HEAD\nours a\n||||||| base\nbase a\n=======\ntheirs a\n>>>>>>> topic\n",
            "base a\n",
            1,
        );
        assert_eq!(fx.right(), expected, "{keymap:?}");
    }
}

#[test]
fn ac6_take_change_with_the_ancestor_on_the_left_in_a_block_without_an_ancestor_section() {
    for keymap in BOTH {
        // WORK's blocks have no ancestor section, but the ancestor version exists.
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cycle();
        fx.cycle();
        assert_eq!(fx.app.left_text(), ANCESTOR, "{keymap:?}");
        fx.cursor_to(0);
        fx.next();
        fx.take();
        assert_eq!(fx.right(), work_with_block_1("base a\n"), "{keymap:?}");
    }
}

#[test]
fn ac6_take_change_works_from_any_line_of_the_block_and_in_the_second_block() {
    for keymap in BOTH {
        // Row 4 is the `=======` line of block 1.
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(4);
        fx.take();
        assert_eq!(
            fx.right(),
            work_with_block_1("ours a\n"),
            "{keymap:?}: marker line"
        );
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cycle();
        fx.cursor_to(11);
        fx.take();
        let expected = WORK.replacen(
            "<<<<<<< HEAD\nours b\n=======\ntheirs b\n>>>>>>> topic\n",
            "theirs b\n",
            1,
        );
        assert_eq!(fx.right(), expected, "{keymap:?}: block 2");
    }
}

#[test]
fn ac6_take_change_in_a_block_is_one_undo_step() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        fx.next();
        fx.take();
        assert_eq!(fx.right(), work_with_block_1("ours a\n"), "{keymap:?}");
        fx.undo();
        assert_eq!(fx.right(), WORK, "{keymap:?}: one undo restores the block");
    }
}

// ---- AC7 and AC15: take-both ----

#[test]
fn ac7_take_both_replaces_the_block_with_ours_then_theirs() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        fx.next();
        fx.both();
        assert_eq!(
            fx.right(),
            work_with_block_1("ours a\ntheirs a\n"),
            "{keymap:?}"
        );
        // The second block is now the only one.
        fx.next();
        fx.both();
        let expected = work_with_block_1("ours a\ntheirs a\n").replacen(
            "<<<<<<< HEAD\nours b\n=======\ntheirs b\n>>>>>>> topic\n",
            "ours b\ntheirs b\n",
            1,
        );
        assert_eq!(fx.right(), expected, "{keymap:?}: block 2");
    }
}

#[test]
fn ac7_take_both_does_not_depend_on_the_side_on_the_left() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cycle();
        fx.cursor_to(0);
        fx.next();
        fx.both();
        assert_eq!(
            fx.right(),
            work_with_block_1("ours a\ntheirs a\n"),
            "{keymap:?}: ours first, whatever is on the left"
        );
    }
}

#[test]
fn ac7_take_both_is_one_undo_step() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        fx.next();
        fx.both();
        assert_eq!(
            fx.right(),
            work_with_block_1("ours a\ntheirs a\n"),
            "{keymap:?}"
        );
        fx.undo();
        assert_eq!(fx.right(), WORK, "{keymap:?}");
    }
}

#[test]
fn ac15_take_both_on_a_block_with_an_ancestor_drops_the_ancestor_and_every_marker() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK3);
        fx.cursor_to(0);
        fx.next();
        fx.both();
        let expected = WORK3.replacen(
            "<<<<<<< HEAD\nours a\n||||||| base\nbase a\n=======\ntheirs a\n>>>>>>> topic\n",
            "ours a\ntheirs a\n",
            1,
        );
        assert_eq!(fx.right(), expected, "{keymap:?}");
        assert!(
            !fx.right().lines().any(|line| line == "base a"),
            "{keymap:?}"
        );
        // Only block 2 is left, and it has not been touched.
        let status = fx.status();
        assert!(status.contains("/1"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac7_take_both_outside_every_block_of_a_file_with_markers_changes_nothing() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        // Row 1 is `head`, an equal line between the top of the file and block 1.
        fx.cursor_to(1);
        fx.both();
        assert_eq!(fx.right(), WORK, "{keymap:?}");
        assert_eq!(fx.app.right_cursor_row(), 1, "{keymap:?}: the cursor stays");
    }
}

// ---- AC8: outside the blocks the comparison is as usual ----

#[test]
fn ac8_a_change_outside_the_blocks_can_be_taken_from_the_left_version() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        fx.take();
        let expected = WORK.replacen("AUTO merged\n", "auto\n", 1);
        assert_eq!(fx.right(), expected, "{keymap:?}: row 0 takes ours' `auto`");
    }
}

#[test]
fn ac8_take_change_on_an_equal_line_outside_the_blocks_takes_no_block() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(1);
        fx.take();
        assert_eq!(
            fx.right(),
            WORK,
            "{keymap:?}: no change and no block under `head`"
        );
    }
}

#[test]
fn ac8_the_other_actions_of_the_comparison_work_in_an_unmerged_file() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        // A change is the line `AUTO merged` and each run of marker lines against ours.
        match keymap {
            KeymapName::Meld => fx.keys("alt+down"),
            KeymapName::Vim => fx.keys("] c"),
        }
        assert_eq!(fx.app.right_cursor_row(), 2, "{keymap:?}: next-change");
    }
}

// ---- AC9 and AC14: a side deleted the file ----

/// The versions of a file that our side deleted: the working-tree file is theirs, unmarked.
fn deleted_by_us() -> ConflictVersions {
    ConflictVersions {
        ours: None,
        ..all_versions()
    }
}

#[test]
fn ac14_a_file_deleted_on_our_side_opens_on_an_empty_pane_titled_no_ours() {
    for keymap in BOTH {
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", THEIRS)],
            vec![("a.rs", deleted_by_us())],
        ));
        assert_eq!(fx.app.left_text(), "", "{keymap:?}: an empty pane");
        let titles = fx.titles();
        assert!(titles.contains("(no ours)"), "{keymap:?}: {titles:?}");
        assert_eq!(fx.right(), THEIRS, "{keymap:?}: the working-tree file");
    }
}

#[test]
fn ac14_the_empty_no_ours_pane_is_read_only() {
    for keymap in BOTH {
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", THEIRS)],
            vec![("a.rs", deleted_by_us())],
        ));
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+shift+o"),
            KeymapName::Vim => fx.keys("ctrl+w h"),
        }
        assert_eq!(fx.app.focus(), Focus::LeftPane, "{keymap:?}");
        fx.edit();
        assert_eq!(fx.app.left_text(), "", "{keymap:?}: the pane stays empty");
        assert_eq!(fx.right(), THEIRS, "{keymap:?}");
    }
}

#[test]
fn ac9_the_cycle_of_a_file_deleted_on_our_side_shows_the_versions_that_exist() {
    for keymap in BOTH {
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", THEIRS)],
            vec![("a.rs", deleted_by_us())],
        ));
        fx.cycle();
        assert_eq!(fx.app.left_text(), THEIRS, "{keymap:?}");
        assert!(
            fx.titles().contains("theirs (MERGE_HEAD topic)"),
            "{keymap:?}"
        );
        fx.cycle();
        assert_eq!(fx.app.left_text(), ANCESTOR, "{keymap:?}");
        fx.cycle();
        assert_eq!(
            fx.app.left_text(),
            THEIRS,
            "{keymap:?}: ours is skipped, no empty pane"
        );
        assert!(!fx.titles().contains("(no ours)"), "{keymap:?}");
    }
}

#[test]
fn ac9_the_block_actions_do_nothing_in_a_file_without_markers() {
    for keymap in BOTH {
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", THEIRS)],
            vec![("a.rs", deleted_by_us())],
        ));
        fx.cursor_to(2);
        fx.both();
        assert_eq!(fx.right(), THEIRS, "{keymap:?}: take-both");
        fx.next();
        let status = fx.status();
        assert!(status.contains("no conflicts"), "{keymap:?}: {status:?}");
        assert_eq!(fx.right(), THEIRS, "{keymap:?}");
        assert_eq!(fx.app.right_cursor_row(), 2, "{keymap:?}: the cursor stays");
    }
}

// ---- AC10 and AC13: saving ----

#[test]
fn ac10_saving_with_markers_warns_how_many_remain_and_saves() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        fx.edit();
        fx.save();
        let status = fx.status();
        assert!(
            status.contains("2 conflicts remain"),
            "{keymap:?}: {status:?}"
        );
        assert!(
            fx.disk("a.rs").starts_with("ZAUTO merged\n"),
            "{keymap:?}: saved"
        );
        assert_eq!(fx.codes(), ['U'], "{keymap:?}: still unmerged");
        assert!(!status.contains("git add"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac13_one_remaining_block_reads_in_the_singular() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        fx.next();
        fx.take();
        fx.save();
        let status = fx.status();
        assert!(
            status.contains("1 conflict remains"),
            "{keymap:?}: {status:?}"
        );
        assert!(!status.contains("1 conflicts"), "{keymap:?}: {status:?}");
        assert_eq!(
            fx.disk("a.rs"),
            work_with_block_1("ours a\n"),
            "{keymap:?}: saved"
        );
    }
}

#[test]
fn ac10_saving_without_markers_marks_the_row_resolved_and_suggests_git_add() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        fx.next();
        fx.take();
        fx.next();
        fx.take();
        fx.save();
        assert_eq!(
            fx.disk("a.rs"),
            "AUTO merged\nhead\nours a\nmid\nours b\ntail\n",
            "{keymap:?}"
        );
        assert_eq!(
            fx.codes(),
            ['\u{2713}'],
            "{keymap:?}: the row shows the check"
        );
        let status = fx.status();
        assert!(status.contains("git add a.rs"), "{keymap:?}: {status:?}");
        assert!(!status.contains("remain"), "{keymap:?}: {status:?}");
        let screen = fx.screen().join("\n");
        assert!(
            screen.contains('\u{2713}'),
            "{keymap:?}: the sidebar draws the check"
        );
    }
}

#[test]
fn ac10_the_row_is_resolved_only_once_the_file_is_saved() {
    for keymap in BOTH {
        let mut fx = Fx::conflict(keymap, WORK);
        fx.cursor_to(0);
        fx.next();
        fx.take();
        fx.next();
        fx.take();
        assert_eq!(
            fx.right(),
            "AUTO merged\nhead\nours a\nmid\nours b\ntail\n",
            "{keymap:?}: no marker is left"
        );
        assert_eq!(
            fx.codes(),
            ['U'],
            "{keymap:?}: unsaved edits do not resolve it"
        );
    }
}

// ---- AC11: --staged and --base ----

#[test]
fn ac11_under_staged_the_summary_replaces_the_panes_and_the_cycle_changes_nothing() {
    for keymap in BOTH {
        let mut build = Build::conflict(keymap, WORK);
        build.summaries = vec!["a.rs".to_string()];
        build.versions.clear();
        let mut fx = Fx::build(build);
        fx.app.set_staged(true);
        let screen = fx.screen().join("\n");
        assert!(
            screen.contains("unmerged: resolve in the working tree"),
            "{keymap:?}: {screen}"
        );
        fx.cycle();
        fx.next();
        fx.both();
        let again = fx.screen().join("\n");
        assert!(
            again.contains("unmerged: resolve in the working tree"),
            "{keymap:?}"
        );
        assert!(!again.contains("ours (HEAD)"), "{keymap:?}");
    }
}

// ---- AC12: a recovered copy of an unmerged file ----

#[test]
fn ac12_the_markers_of_a_recovered_copy_are_recognised_in_the_right_pane() {
    for keymap in BOTH {
        let work = Dir::new();
        let state = Dir::new();
        fs::write(work.path().join("a.rs"), WORK).expect("write the file");
        let store = RecoveryStore::new(&state.path().join("mend").join("recovery"), work.path());
        let form = decode(WORK.as_bytes()).form;
        let copy = "recovered words\nhead\n";
        store
            .write(Path::new("a.rs"), copy, &form)
            .expect("write a copy");
        let recovered = vec![RecoveredFile {
            path: PathBuf::from("a.rs"),
            content: fs::read(store.dir().join("a.rs")).expect("read the copy"),
        }];
        let mut model = ReviewModel::new();
        model.refresh(&[], &[unmerged("a.rs")], &[PathBuf::from("a.rs")], &[]);
        let loader = FakeLoader {
            root: work.path().to_path_buf(),
            versions: HashMap::from([(PathBuf::from("a.rs"), all_versions())]),
            summaries: Vec::new(),
            pending: Vec::new(),
            pending_unshown: Vec::new(),
            relisted: None,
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
            look: Look::default(),
        });
        app.set_root(work.path().to_path_buf());
        app.set_recovery(store, recovered, RecoveryCopies::default());
        app.poll();
        let rows: Vec<char> = app
            .model
            .rows()
            .into_iter()
            .map(|entry| entry.status.code())
            .collect();
        assert_eq!(rows, ['!', 'U'], "{keymap:?}");
        let mut fx = Fx {
            app,
            dir: work,
            keymap,
        };
        assert_eq!(
            fx.app.left_text(),
            copy,
            "{keymap:?}: the `!` row opens on the copy"
        );
        assert_eq!(
            fx.right(),
            WORK,
            "{keymap:?}: the current file on the right"
        );
        fx.cursor_to(0);
        let status = fx.status();
        assert!(
            status.contains("conflict \u{2013}/2"),
            "{keymap:?}: {status:?}"
        );
        fx.next();
        assert_eq!(fx.app.right_cursor_row(), 2, "{keymap:?}");
        let status = fx.status();
        assert!(status.contains("conflict 1/2"), "{keymap:?}: {status:?}");
        drop(state);
    }
}

// ---- A file resolved outside mend ----

#[test]
fn ac10_a_file_staged_outside_mend_compares_as_any_other_after_a_refresh() {
    for keymap in BOTH {
        let mut build = Build::conflict(keymap, WORK);
        // After `git add` the file is listed as modified, no longer unmerged.
        build.relisted = Some(Relisted {
            base: ResolvedBase {
                id: "0".repeat(40),
                description: "HEAD".to_string(),
                title: "HEAD".to_string(),
            },
            entries: vec![modified("a.rs")],
            unmerged: Vec::new(),
        });
        let mut fx = Fx::build(build);
        fx.cycle();
        assert_eq!(fx.app.left_text(), THEIRS, "{keymap:?}");
        fx.event(Event::FocusGained);
        // The left pane is read again from the left side, as for any changed file.
        assert_eq!(fx.app.left_text(), OURS, "{keymap:?}");
        let titles = fx.titles();
        assert!(!titles.contains("MERGE_HEAD"), "{keymap:?}: {titles:?}");
        let status = fx.status();
        assert!(!status.contains("conflict"), "{keymap:?}: {status:?}");
        fx.cycle();
        assert_eq!(fx.app.left_text(), OURS, "{keymap:?}: no versions to cycle");
        fx.cursor_to(3);
        fx.both();
        assert_eq!(fx.right(), WORK, "{keymap:?}: no block actions");
        fx.cursor_to(0);
        fx.edit();
        fx.save();
        let status = fx.status();
        assert!(status.contains("saved a.rs"), "{keymap:?}: {status:?}");
        assert_eq!(fx.codes(), vec!['M'], "{keymap:?}");
    }
}

// ---- AC16: take-change from a missing version refuses ----

#[test]
fn ac16_take_change_in_a_block_with_ours_missing_refuses_and_leaves_the_block() {
    for keymap in BOTH {
        // Our side deleted the file, yet the working-tree file has a block.
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", WORK)],
            vec![("a.rs", deleted_by_us())],
        ));
        assert!(fx.titles().contains("(no ours)"), "{keymap:?}");
        fx.cursor_to(3);
        fx.take();
        assert_eq!(fx.right(), WORK, "{keymap:?}: the block stays");
        let status = fx.status();
        assert!(
            status.contains("no ours version to take"),
            "{keymap:?}: {status:?}"
        );
    }
}

// ---- AC17: a version git fails to read ----

/// What git said when it failed to read a version, in the tests below.
const GIT_SAID: &str = "error: cannot read object 2222 'a.rs'";

/// The versions of [`all_versions`] with the one on `side` unreadable.
fn unreadable(side: ConflictSide) -> ConflictVersions {
    let mut versions = all_versions();
    match side {
        ConflictSide::Ours => versions.ours = None,
        ConflictSide::Theirs => versions.theirs = None,
        ConflictSide::Ancestor => versions.ancestor = None,
    }
    versions.unreadable = vec![(side, GIT_SAID.to_string())];
    versions
}

/// How many `cycle-conflict-side` steps from ours reach `side` when all three exist.
fn steps_to(side: ConflictSide) -> usize {
    match side {
        ConflictSide::Ours => 0,
        ConflictSide::Theirs => 1,
        ConflictSide::Ancestor => 2,
    }
}

const SIDES: [(ConflictSide, &str); 3] = [
    (ConflictSide::Ours, "ours"),
    (ConflictSide::Theirs, "theirs"),
    (ConflictSide::Ancestor, "ancestor"),
];

#[test]
fn ac17_an_unreadable_ours_opens_the_file_beside_an_empty_pane() {
    for keymap in BOTH {
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", WORK)],
            vec![("a.rs", unreadable(ConflictSide::Ours))],
        ));
        assert_eq!(fx.right(), WORK, "{keymap:?}: the working-tree file");
        assert_eq!(fx.app.left_text(), "", "{keymap:?}: an empty pane");
        let titles = fx.titles();
        assert!(
            titles.contains("(ours unreadable)"),
            "{keymap:?}: {titles:?}"
        );
        let status = fx.status();
        assert!(
            status.contains(&format!("cannot read ours: {GIT_SAID}")),
            "{keymap:?}: {status:?}"
        );
    }
}

#[test]
fn ac17_each_unreadable_version_is_titled_and_reported_when_shown() {
    for keymap in BOTH {
        for (side, name) in SIDES {
            let mut fx = Fx::build(Build::of(
                keymap,
                &[("a.rs", WORK)],
                vec![("a.rs", unreadable(side))],
            ));
            for _ in 0..steps_to(side) {
                fx.cycle();
            }
            assert_eq!(fx.app.left_text(), "", "{keymap:?} {name}: an empty pane");
            let titles = fx.titles();
            assert!(
                titles.contains(&format!("({name} unreadable)")),
                "{keymap:?}: {titles:?}"
            );
            let status = fx.status();
            assert!(
                status.contains(&format!("cannot read {name}: {GIT_SAID}")),
                "{keymap:?}: {status:?}"
            );
        }
    }
}

#[test]
fn ac17_an_unreadable_version_stays_in_the_cycle() {
    for keymap in BOTH {
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", WORK)],
            vec![("a.rs", unreadable(ConflictSide::Theirs))],
        ));
        fx.cycle();
        assert!(fx.titles().contains("(theirs unreadable)"), "{keymap:?}");
        fx.cycle();
        assert_eq!(fx.app.left_text(), ANCESTOR, "{keymap:?}");
        fx.cycle();
        assert_eq!(fx.app.left_text(), OURS, "{keymap:?}");
    }
}

#[test]
fn ac17_taking_a_block_from_an_unreadable_version_refuses() {
    for keymap in BOTH {
        for (side, name) in SIDES {
            let mut fx = Fx::build(Build::of(
                keymap,
                &[("a.rs", WORK)],
                vec![("a.rs", unreadable(side))],
            ));
            for _ in 0..steps_to(side) {
                fx.cycle();
            }
            fx.cursor_to(3);
            fx.take();
            assert_eq!(fx.right(), WORK, "{keymap:?} {name}: the block stays");
            let status = fx.status();
            assert!(
                status.contains(&format!("no {name} version to take")),
                "{keymap:?}: {status:?}"
            );
        }
    }
}

#[test]
fn ac17_the_unreadable_pane_is_read_only() {
    for keymap in BOTH {
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", WORK)],
            vec![("a.rs", unreadable(ConflictSide::Ours))],
        ));
        match keymap {
            KeymapName::Meld => fx.keys("ctrl+shift+o"),
            KeymapName::Vim => fx.keys("ctrl+w h"),
        }
        assert_eq!(fx.app.focus(), Focus::LeftPane, "{keymap:?}");
        fx.edit();
        assert_eq!(fx.app.left_text(), "", "{keymap:?}: the pane stays empty");
        assert_eq!(fx.right(), WORK, "{keymap:?}");
    }
}

// ---- AC18: the conflict counter follows the text as edited ----

#[test]
fn ac18_the_conflict_counter_follows_the_text_while_a_comparison_is_pending() {
    for keymap in BOTH {
        let work = large_work();
        let mut fx = Fx::build(Build::of(
            keymap,
            &[("a.rs", &work)],
            vec![("a.rs", all_versions())],
        ));
        // The cursor is put on the filler line above the block before the clock stops, as
        // `cursor_to` compares again.
        fx.cursor_to(10_100);
        fx.app.set_clock(Box::new(StoppedClock));
        // A new line below the cursor moves the block to rows 10,102 to 10,106 and the cursor
        // to row 10,101, where the block began; the comparison is pending.
        match keymap {
            KeymapName::Meld => {
                fx.keys("end");
                fx.keys("enter");
            }
            KeymapName::Vim => {
                fx.keys("o");
                fx.keys("esc");
            }
        }
        assert_eq!(fx.app.right_cursor_row(), 10_101, "{keymap:?}");
        assert_eq!(
            fx.right().lines().nth(10_102),
            Some("<<<<<<< HEAD"),
            "{keymap:?}"
        );
        let status = fx.status();
        assert!(
            status.contains("conflict \u{2013}/1"),
            "{keymap:?}: {status:?}"
        );
    }
}

// ---- The fixtures ----

#[test]
fn the_fixtures_are_what_the_module_comment_says() {
    let lines = |text: &str| text.lines().count();
    assert_eq!(lines(WORK), 14);
    assert_eq!(lines(WORK3), 18);
    assert_eq!(WORK.lines().nth(2), Some("<<<<<<< HEAD"));
    assert_eq!(WORK.lines().nth(6), Some(">>>>>>> topic"));
    assert_eq!(WORK.lines().nth(8), Some("<<<<<<< HEAD"));
    assert_eq!(WORK3.lines().nth(8), Some(">>>>>>> topic"));
    assert_eq!(WORK3.lines().nth(10), Some("<<<<<<< HEAD"));
}
