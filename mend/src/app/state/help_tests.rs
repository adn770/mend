//! S060 tests: the keys overlay in the running application and the status line's hints (AC1 to
//! AC9; D050, D063).
//!
//! The overlay's own drawing and scrolling are S043's and the status line's layout is S041's; the
//! tests here go through [`App::handle`] and [`App::render`] and read the screen: the overlay is
//! open when its box shows a `to close` hint, and the hints are the end of the status line.
//!
//! The hint texts are those of AC8 and D063: a key sequence of two keys is written without a space
//! (`]c`, `do`, `gs`), as the story's examples have it. Where the story leaves the order of hints
//! inside one context open (the sidebar's `r restore` against `enter open`), the tests pin only
//! what it states: every context hint comes before the quit hint.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crossterm::event::{
    Event, KeyCode as CtKey, KeyEvent as CtKeyEvent, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use mend_core::config::{Config, KeyOverride, KeySection, KeySymbols, KeymapName};
use mend_core::git::{
    ChangeStatus, ChangedFile, ConflictLabels, ConflictVersion, ResolvedBase, UnmergedFile,
};
use mend_core::keymap::{Focus, KeyCode, KeyEvent, KeySequence};
use mend_core::review::{RecoveredFile, RecoveryStore, ReviewModel, decode};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::recovery::RecoveryCopies;
use super::{App, KeyboardHost, Look, Setup, SideNames};
use crate::app::loader::{ConflictVersions, Loaded, Loader, Refreshed, Relisted};

const WIDTH: u16 = 120;
const HEIGHT: u16 = 14;
/// A screen tall enough for the whole list of the overlay, which takes at most 80% of it.
const TALL: u16 = 400;
const BOTH: [KeymapName; 2] = [KeymapName::Meld, KeymapName::Vim];

const OLD: &str = "old one\nold two\nold three\n";
const NOW: &str = "now one\nnow two\n";

const OURS: &str = "auto\nhead\nours a\nmid\nours b\ntail\n";
const THEIRS: &str = "AUTO merged\nhead\ntheirs a\nmid\ntheirs b\ntail\n";
const ANCESTOR: &str = "auto\nhead\nbase a\nmid\nbase b\ntail\n";
/// The working-tree file of a conflict in git's default style, two blocks.
const WORK: &str = "AUTO merged\nhead\n\
<<<<<<< HEAD\nours a\n=======\ntheirs a\n>>>>>>> topic\n\
mid\n\
<<<<<<< HEAD\nours b\n=======\ntheirs b\n>>>>>>> topic\n\
tail\n";

/// What the hints say after the context ones, in each keymap (D050).
fn quit_and_keys(keymap: KeymapName) -> &'static str {
    match keymap {
        KeymapName::Meld => "ctrl+q quit \u{b7} ctrl+p keys",
        KeymapName::Vim => ":q quit \u{b7} ? keys",
    }
}

/// A loader that answers every start at once: each file reads as its two texts, and the
/// unmerged ones have versions.
#[derive(Default)]
struct FakeLoader {
    texts: HashMap<PathBuf, (String, String)>,
    unmerged: Vec<PathBuf>,
    /// What `restore` answers when it is not `Ok`.
    restore_failure: Option<String>,
    pending: Vec<Loaded>,
}

impl Loader for FakeLoader {
    fn start(&mut self, path: &Path) {
        let (left, right) = self.texts.get(path).cloned().expect("a known file");
        self.pending.push(Loaded {
            path: path.to_path_buf(),
            left,
            right,
            right_read_only: None,
        });
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.pending)
    }

    fn conflict_versions(&mut self, path: &Path) -> Option<ConflictVersions> {
        self.unmerged
            .iter()
            .any(|p| p == path)
            .then(|| ConflictVersions {
                ours: Some(OURS.to_string()),
                theirs: Some(THEIRS.to_string()),
                ancestor: Some(ANCESTOR.to_string()),
                unreadable: Vec::new(),
                labels: ConflictLabels {
                    ours: "ours (HEAD)".to_string(),
                    theirs: "theirs (MERGE_HEAD topic)".to_string(),
                    ancestor: "ancestor".to_string(),
                },
            })
    }

    fn restore(&mut self, _path: &Path) -> Result<(), String> {
        Err(self.restore_failure.clone().unwrap_or_default())
    }

    fn relist(&mut self) -> Result<Refreshed, String> {
        Ok(Refreshed {
            listing: Relisted {
                base: ResolvedBase {
                    id: "head".to_string(),
                    description: "HEAD".to_string(),
                    title: "HEAD".to_string(),
                },
                entries: Vec::new(),
                unmerged: Vec::new(),
            },
            base_moved: false,
            held: None,
        })
    }
}

fn entry(status: ChangeStatus, path: &str) -> ChangedFile {
    ChangedFile {
        status,
        path: PathBuf::from(path),
        old_path: None,
        old_mode: (status != ChangeStatus::Added).then_some(0o100644),
        new_mode: (status != ChangeStatus::Deleted).then_some(0o100644),
        old_id: None,
        binary: false,
    }
}

fn unmerged(path: &str) -> UnmergedFile {
    let version = |id: &str| {
        Some(ConflictVersion {
            mode: 0o100644,
            id: id.repeat(40),
        })
    };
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

/// A throwaway folder for a recovery store.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("mend-s060-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).expect("create temp dir");
        Dir(path.canonicalize().expect("canonicalize temp dir"))
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Fx {
    app: App,
    keymap: KeymapName,
    height: u16,
    /// Kept alive while the application reads its recovery store.
    _dirs: Vec<Dir>,
}

/// The review of a [`Fx`].
struct Build {
    config: Config,
    entries: Vec<ChangedFile>,
    unmerged: Vec<UnmergedFile>,
    /// Paths of recovery copies offered at start.
    copies: Vec<&'static str>,
    height: u16,
    restore_failure: Option<String>,
    /// What `key_symbols = "auto"` sees of the system: none of D070's signs of a Mac.
    keyboard: KeyboardHost,
}

impl Build {
    fn new(keymap: KeymapName) -> Build {
        Build {
            config: Config {
                keymap,
                // Fixed: `auto` would follow the terminal running the tests (D070).
                key_symbols: KeySymbols::Plain,
                ..Config::default()
            },
            entries: vec![entry(ChangeStatus::Modified, "a.rs")],
            unmerged: Vec::new(),
            copies: Vec::new(),
            height: HEIGHT,
            restore_failure: None,
            keyboard: KeyboardHost::default(),
        }
    }

    fn overrides(mut self, section: KeySection, bindings: &[(&str, &str)]) -> Build {
        self.config.key_overrides = bindings
            .iter()
            .zip(1..)
            .map(|(&(keys, action), line)| KeyOverride {
                section,
                keys: KeySequence::parse(keys).expect("valid keys"),
                action: action.to_string(),
                line,
            })
            .collect();
        self
    }

    fn build(self) -> Fx {
        let keymap = self.config.keymap;
        let mut texts = HashMap::new();
        for e in &self.entries {
            let left = if e.status == ChangeStatus::Added {
                ""
            } else {
                OLD
            };
            let right = if e.status == ChangeStatus::Deleted {
                ""
            } else {
                NOW
            };
            texts.insert(e.path.clone(), (left.to_string(), right.to_string()));
        }
        for u in &self.unmerged {
            texts.insert(u.path.clone(), (OURS.to_string(), WORK.to_string()));
        }
        let loader = FakeLoader {
            texts,
            unmerged: self.unmerged.iter().map(|u| u.path.clone()).collect(),
            restore_failure: self.restore_failure,
            pending: Vec::new(),
        };
        let mut dirs = Vec::new();
        let mut recovered = Vec::new();
        let mut store = None;
        if !self.copies.is_empty() {
            let work = Dir::new();
            let state = Dir::new();
            let made = RecoveryStore::new(&state.0.join("mend").join("recovery"), &work.0);
            let form = decode(b"x\n").form;
            for path in &self.copies {
                made.write(Path::new(path), "recovered words\n", &form)
                    .expect("write a copy");
                recovered.push(RecoveredFile {
                    path: PathBuf::from(path),
                    content: fs::read(made.dir().join(path)).expect("read the copy"),
                });
            }
            store = Some(made);
            dirs.push(work);
            dirs.push(state);
        }
        let paths: Vec<PathBuf> = recovered.iter().map(|c| c.path.clone()).collect();
        let mut model = ReviewModel::new();
        model.refresh(&self.entries, &self.unmerged, &paths, &[]);
        let mut app = App::new(Setup {
            config: self.config,
            model,
            loader: Box::new(loader),
            size: (WIDTH, self.height),
            look: Look {
                sides: SideNames::new("HEAD", false),
                keyboard: self.keyboard,
                ..Look::default()
            },
        });
        if let Some(store) = store {
            app.set_recovery(store, recovered, RecoveryCopies::default());
        }
        app.poll();
        Fx {
            app,
            keymap,
            height: self.height,
            _dirs: dirs,
        }
    }
}

impl Fx {
    /// One modified file `a.rs`.
    fn new(keymap: KeymapName) -> Fx {
        Build::new(keymap).build()
    }

    /// The sidebar focused, over `build`.
    fn in_sidebar(build: Build) -> Fx {
        let mut fx = build.build();
        fx.app.set_focus(Focus::Sidebar);
        fx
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

    /// The `:help` command of the vim keymap.
    fn help_command(&mut self) {
        self.typed(":help");
        self.keys("enter");
    }

    fn screen(&mut self) -> Vec<String> {
        let mut buf = Buffer::empty(Rect::new(0, 0, WIDTH, self.height));
        self.app.render(&mut buf);
        (0..self.height)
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

    /// The overlay is on screen: its box says how to close it.
    fn overlay_open(&mut self) -> bool {
        self.screen().iter().any(|row| row.contains("to close"))
    }

    /// The overlay lists `keys` with the label `label` in one row of its box.
    fn lists(&mut self, keys: &str, label: &str) -> bool {
        self.screen().iter().any(|row| has_row(row, keys, label))
    }
}

/// Whether `row` of the screen holds a box row `│ <keys>  <label> │`.
fn has_row(row: &str, keys: &str, label: &str) -> bool {
    row.match_indices(keys).any(|(at, _)| {
        let before = row[..at].chars().next_back();
        let after = &row[at + keys.len()..];
        let spaces = after.len() - after.trim_start_matches(' ').len();
        matches!(before, Some(' ' | '\u{2502}'))
            && spaces >= 2
            && after
                .trim_start_matches(' ')
                .strip_prefix(label)
                .is_some_and(|rest| rest.trim_start_matches(' ').is_empty_or_border())
    })
}

trait EmptyOrBorder {
    fn is_empty_or_border(&self) -> bool;
}

impl EmptyOrBorder for str {
    fn is_empty_or_border(&self) -> bool {
        self.is_empty() || self.starts_with('\u{2502}')
    }
}

/// The index of `needle` in `status`, or a failure that shows the status line.
fn at(status: &str, needle: &str) -> usize {
    status
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} is not in {status:?}"))
}

// ---- AC1: show-keys opens the overlay ----

#[test]
fn ac1_meld_ctrl_p_opens_the_overlay_in_either_pane() {
    for focus in [Focus::RightPane, Focus::LeftPane] {
        let mut fx = Fx::new(KeymapName::Meld);
        fx.app.set_focus(focus);
        assert!(!fx.overlay_open(), "{focus:?}: closed at start");
        fx.keys("ctrl+p");
        assert!(fx.overlay_open(), "{focus:?}");
    }
}

#[test]
fn ac1_meld_question_mark_opens_the_overlay_in_the_sidebar() {
    let mut fx = Fx::in_sidebar(Build::new(KeymapName::Meld));
    fx.keys("?");
    assert!(fx.overlay_open());
}

#[test]
fn ac1_meld_ctrl_p_opens_the_overlay_in_the_sidebar() {
    let mut fx = Fx::in_sidebar(Build::new(KeymapName::Meld));
    fx.keys("ctrl+p");
    assert!(fx.overlay_open());
}

#[test]
fn ac1_meld_question_mark_in_a_pane_is_typed_text() {
    let mut fx = Fx::new(KeymapName::Meld);
    fx.typed("?");
    assert!(!fx.overlay_open());
    assert_eq!(fx.app.right_text(), format!("?{NOW}"));
}

#[test]
fn ac1_vim_question_mark_opens_the_overlay_in_normal_mode() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.keys("?");
    assert!(fx.overlay_open());
}

#[test]
fn ac1_vim_question_mark_opens_the_overlay_in_the_sidebar() {
    let mut fx = Fx::in_sidebar(Build::new(KeymapName::Vim));
    fx.keys("?");
    assert!(fx.overlay_open());
}

#[test]
fn ac1_vim_help_command_opens_the_overlay() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.help_command();
    assert!(fx.overlay_open());
}

#[test]
fn ac1_vim_help_command_opens_the_overlay_from_the_sidebar() {
    let mut fx = Fx::in_sidebar(Build::new(KeymapName::Vim));
    fx.help_command();
    assert!(fx.overlay_open());
}

// ---- AC2: esc or the key that opened it closes the overlay ----

#[test]
fn ac2_esc_closes_the_overlay_whatever_opened_it() {
    let cases: [(KeymapName, bool, &str); 5] = [
        (KeymapName::Meld, false, "ctrl+p"),
        (KeymapName::Meld, true, "?"),
        (KeymapName::Vim, false, "?"),
        (KeymapName::Vim, true, "?"),
        (KeymapName::Vim, false, ":help"),
    ];
    for (keymap, sidebar, opener) in cases {
        let mut fx = if sidebar {
            Fx::in_sidebar(Build::new(keymap))
        } else {
            Fx::new(keymap)
        };
        if opener == ":help" {
            fx.help_command();
        } else {
            fx.keys(opener);
        }
        assert!(fx.overlay_open(), "{keymap:?} {opener}: opened");
        fx.keys("esc");
        assert!(!fx.overlay_open(), "{keymap:?} {opener}: closed by esc");
    }
}

#[test]
fn ac2_the_key_that_opened_the_overlay_closes_it() {
    let cases: [(KeymapName, bool, &str); 4] = [
        (KeymapName::Meld, false, "ctrl+p"),
        (KeymapName::Meld, true, "?"),
        (KeymapName::Vim, false, "?"),
        (KeymapName::Vim, true, "?"),
    ];
    for (keymap, sidebar, opener) in cases {
        let mut fx = if sidebar {
            Fx::in_sidebar(Build::new(keymap))
        } else {
            Fx::new(keymap)
        };
        fx.keys(opener);
        assert!(fx.overlay_open(), "{keymap:?} {opener}: opened");
        fx.keys(opener);
        assert!(!fx.overlay_open(), "{keymap:?} {opener}: closed again");
    }
}

#[test]
fn ac2_after_closing_the_panes_take_keys_again() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.keys(if keymap == KeymapName::Meld {
            "ctrl+p"
        } else {
            "?"
        });
        assert!(fx.overlay_open(), "{keymap:?}: opened");
        fx.keys("esc");
        match keymap {
            KeymapName::Meld => fx.typed("Z"),
            KeymapName::Vim => {
                fx.keys("i");
                fx.typed("Z");
            }
        }
        assert_eq!(fx.app.right_text(), format!("Z{NOW}"), "{keymap:?}");
    }
}

// ---- AC3: the overlay is generated from the live key tables ----

#[test]
fn ac3_a_meld_override_shows_and_a_removed_binding_does_not() {
    let mut fx = Build::new(KeymapName::Meld).build();
    let mut buf_height = Build::new(KeymapName::Meld);
    buf_height.height = TALL;
    let mut default = buf_height.build();
    default.keys("ctrl+p");
    assert!(default.lists("ctrl+s", "save"), "the default has ctrl+s");
    assert!(!default.lists("f2", "save"));
    drop(fx.status());

    let mut build = Build::new(KeymapName::Meld)
        .overrides(KeySection::Meld, &[("ctrl+s", "none"), ("f2", "save")]);
    build.height = TALL;
    let mut fx = build.build();
    fx.keys("ctrl+p");
    assert!(fx.overlay_open());
    assert!(fx.lists("f2", "save"), "the added binding is listed");
    assert!(!fx.lists("ctrl+s", "save"), "the removed binding is not");
}

#[test]
fn ac3_a_vim_override_shows_and_a_removed_binding_does_not() {
    let mut build = Build::new(KeymapName::Vim);
    build.height = TALL;
    let mut default = build.build();
    default.keys("?");
    assert!(default.lists("u", "undo"), "the default has u");

    let mut build = Build::new(KeymapName::Vim)
        .overrides(KeySection::VimNormal, &[("u", "none"), ("f2", "undo")]);
    build.height = TALL;
    let mut fx = build.build();
    fx.keys("?");
    assert!(fx.overlay_open());
    assert!(fx.lists("f2", "undo"), "the added binding is listed");
    assert!(!fx.lists("u", "undo"), "the removed binding is not");
}

#[test]
fn ac3_an_overridden_key_opens_the_overlay() {
    let build = Build::new(KeymapName::Meld)
        .overrides(KeySection::Meld, &[("ctrl+p", "none"), ("f1", "show-keys")]);
    let mut fx = build.build();
    fx.keys("ctrl+p");
    assert!(!fx.overlay_open(), "the removed key no longer opens it");
    fx.keys("f1");
    assert!(fx.overlay_open(), "the key the user bound opens it");
}

// ---- AC4: `?` in insert mode is typed text ----

#[test]
fn ac4_vim_question_mark_in_insert_mode_is_typed() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.keys("i");
    fx.typed("?");
    assert!(!fx.overlay_open(), "the overlay stays closed");
    assert_eq!(fx.app.right_text(), format!("?{NOW}"));
    // Back in normal mode the same key opens the overlay, so it is `?` that was typed, not a
    // missing binding.
    fx.keys("esc");
    fx.keys("?");
    assert!(fx.overlay_open());
}

// ---- AC5: the quit and keys hints, from the keys bound ----

#[test]
fn ac5_the_hints_end_the_status_line_in_every_context() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        assert!(fx.status().ends_with(quit_and_keys(keymap)), "{keymap:?}");
        fx.app.set_focus(Focus::LeftPane);
        assert!(
            fx.status().ends_with(quit_and_keys(keymap)),
            "{keymap:?} left"
        );
        fx.app.set_focus(Focus::Sidebar);
        assert!(
            fx.status().ends_with(quit_and_keys(keymap)),
            "{keymap:?} sidebar"
        );
    }
}

#[test]
fn ac5_a_rebound_quit_key_shows_its_new_key() {
    let build = Build::new(KeymapName::Meld)
        .overrides(KeySection::Meld, &[("ctrl+q", "none"), ("ctrl+w", "quit")]);
    let mut fx = build.build();
    let status = fx.status();
    assert!(
        status.ends_with("ctrl+w quit \u{b7} ctrl+p keys"),
        "{status:?}"
    );
}

#[test]
fn ac5_the_hints_stay_while_the_overlay_is_open() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.keys(if keymap == KeymapName::Meld {
            "ctrl+p"
        } else {
            "?"
        });
        assert!(fx.overlay_open(), "{keymap:?}");
        assert!(fx.status().ends_with(quit_and_keys(keymap)), "{keymap:?}");
    }
}

// ---- AC6: context hints come before them when there is room ----

#[test]
fn ac6_a_deleted_files_row_hints_restore_before_the_quit_hint() {
    for keymap in BOTH {
        let mut build = Build::new(keymap);
        build.entries = vec![entry(ChangeStatus::Deleted, "a.rs")];
        let mut fx = Fx::in_sidebar(build);
        let status = fx.status();
        assert!(status.ends_with(quit_and_keys(keymap)), "{keymap:?}");
        assert!(
            at(&status, "r restore") < at(&status, quit_and_keys(keymap)),
            "{keymap:?}: {status:?}"
        );
    }
}

#[test]
fn ac6_a_modified_files_row_does_not_hint_restore() {
    for keymap in BOTH {
        let mut fx = Fx::in_sidebar(Build::new(keymap));
        let status = fx.status();
        assert!(status.contains("enter open"), "{keymap:?}: {status:?}");
        assert!(!status.contains("restore"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac6_a_narrow_line_drops_the_context_hints_and_keeps_the_others() {
    // At 56 columns the position and the quit and keys hints fit, the context hints do not.
    for keymap in BOTH {
        let mut buf = Buffer::empty(Rect::new(0, 0, 56, HEIGHT));
        let mut fx = Fx::new(keymap);
        assert!(fx.status().contains(" next"), "{keymap:?}: room at 120");
        fx.app.handle(Event::Resize(56, HEIGHT));
        fx.app.render(&mut buf);
        let status: String = (0..56).map(|x| buf[(x, HEIGHT - 1)].symbol()).collect();
        let status = status.trim_end();
        assert!(
            status.ends_with(quit_and_keys(keymap)),
            "{keymap:?}: {status:?}"
        );
        assert!(!status.contains("next"), "{keymap:?}: {status:?}");
    }
}

// ---- AC7: messages and the hints ----

/// `previous-file` on the first of one file: the information message `first file`.
fn first_file(fx: &mut Fx) {
    match fx.keymap {
        KeymapName::Meld => fx.keys("alt+shift+up"),
        KeymapName::Vim => fx.keys("[ f"),
    }
}

/// A key that does nothing visible and shows no message.
fn quiet_key(fx: &mut Fx) {
    match fx.keymap {
        KeymapName::Meld => fx.keys("left"),
        KeymapName::Vim => fx.keys("l"),
    }
}

#[test]
fn ac7_an_information_message_replaces_the_context_hints_and_keeps_the_others() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        assert!(fx.status().contains(" next"), "{keymap:?}: hints before");
        first_file(&mut fx);
        let status = fx.status();
        assert!(status.contains("first file"), "{keymap:?}: {status:?}");
        assert!(
            status.ends_with(&format!("first file {}", quit_and_keys(keymap))),
            "{keymap:?}: {status:?}"
        );
        assert!(!status.contains(" next"), "{keymap:?}: {status:?}");
        assert!(!status.contains(" take"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac7_the_context_hints_return_at_the_next_key_press() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        first_file(&mut fx);
        quiet_key(&mut fx);
        let status = fx.status();
        assert!(!status.contains("first file"), "{keymap:?}: {status:?}");
        assert!(status.contains(" next"), "{keymap:?}: {status:?}");
        assert!(status.ends_with(quit_and_keys(keymap)), "{keymap:?}");
    }
}

#[test]
fn ac7_an_error_stays_until_esc_and_keeps_the_quit_and_keys_hints() {
    for keymap in BOTH {
        let mut build = Build::new(keymap);
        build.entries = vec![entry(ChangeStatus::Deleted, "a.rs")];
        build.restore_failure = Some("boom".to_string());
        let mut fx = Fx::in_sidebar(build);
        fx.keys("r");
        let status = fx.status();
        assert!(
            status.ends_with(&format!("boom {}", quit_and_keys(keymap))),
            "{keymap:?}: {status:?}"
        );
        assert!(!status.contains("r restore"), "{keymap:?}: {status:?}");

        // Other keys leave the error, and the context hints stay away.
        fx.keys(if keymap == KeymapName::Meld {
            "down"
        } else {
            "j"
        });
        let status = fx.status();
        assert!(status.contains("boom"), "{keymap:?}: {status:?}");
        assert!(!status.contains("enter open"), "{keymap:?}: {status:?}");

        fx.keys("esc");
        let status = fx.status();
        assert!(!status.contains("boom"), "{keymap:?}: {status:?}");
        assert!(status.contains("r restore"), "{keymap:?}: {status:?}");
        assert!(status.ends_with(quit_and_keys(keymap)), "{keymap:?}");
    }
}

/// The status line of `fx` drawn `width` columns wide.
fn status_at(fx: &mut Fx, width: u16) -> String {
    fx.app.handle(Event::Resize(width, fx.height));
    let mut buf = Buffer::empty(Rect::new(0, 0, width, fx.height));
    fx.app.render(&mut buf);
    let status: String = (0..width)
        .map(|x| buf[(x, fx.height - 1)].symbol())
        .collect();
    status.trim_end().to_string()
}

#[test]
fn ac7_a_line_too_narrow_for_the_whole_message_keeps_the_quit_and_keys_hints() {
    // At 54 columns the hints fit beside the position, the message only in part.
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        first_file(&mut fx);
        let status = status_at(&mut fx, 54);
        assert!(
            status.ends_with(quit_and_keys(keymap)),
            "{keymap:?}: {status:?}"
        );
        assert!(status.contains('\u{2026}'), "{keymap:?}: {status:?}");
        assert!(!status.contains("first file"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac7_a_line_too_narrow_for_both_drops_the_quit_and_keys_hints_for_the_message() {
    // At 44 columns the position and the quit and keys hints leave no room for the message.
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        first_file(&mut fx);
        let status = status_at(&mut fx, 44);
        assert!(status.ends_with("first file"), "{keymap:?}: {status:?}");
        assert!(!status.contains("quit"), "{keymap:?}: {status:?}");
        assert!(!status.contains("keys"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac7_closing_the_overlay_with_esc_leaves_the_error() {
    // The overlay takes every key, the esc that closes it too: only the next esc clears the
    // error.
    for keymap in BOTH {
        let mut build = Build::new(keymap);
        build.entries = vec![entry(ChangeStatus::Deleted, "a.rs")];
        build.restore_failure = Some("boom".to_string());
        let mut fx = Fx::in_sidebar(build);
        fx.keys("r");
        assert!(fx.status().contains("boom"), "{keymap:?}");
        fx.keys("?");
        assert!(fx.overlay_open(), "{keymap:?}");
        fx.keys("esc");
        assert!(!fx.overlay_open(), "{keymap:?}");
        let status = fx.status();
        assert!(status.contains("boom"), "{keymap:?}: {status:?}");
        fx.keys("esc");
        let status = fx.status();
        assert!(!status.contains("boom"), "{keymap:?}: {status:?}");
    }
}

// ---- AC8: the context hints, from the keys of the active table ----

#[test]
fn ac8_right_pane_hints_next_and_take() {
    let expected = [
        (
            KeymapName::Meld,
            "alt+down next \u{b7} alt+shift+right take \u{b7} ctrl+q quit \u{b7} ctrl+p keys",
        ),
        (
            KeymapName::Vim,
            "]c next \u{b7} do take \u{b7} :q quit \u{b7} ? keys",
        ),
    ];
    for (keymap, hints) in expected {
        let mut fx = Fx::new(keymap);
        assert_eq!(fx.app.focus(), Focus::RightPane);
        let status = fx.status();
        assert!(status.ends_with(hints), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac8_left_pane_hints_next_and_put() {
    let expected = [
        (
            KeymapName::Meld,
            "alt+down next \u{b7} alt+right put \u{b7} ctrl+q quit \u{b7} ctrl+p keys",
        ),
        (
            KeymapName::Vim,
            "]c next \u{b7} dp put \u{b7} :q quit \u{b7} ? keys",
        ),
    ];
    for (keymap, hints) in expected {
        let mut fx = Fx::new(keymap);
        fx.app.set_focus(Focus::LeftPane);
        let status = fx.status();
        assert!(status.ends_with(hints), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac8_a_conflict_file_hints_side_and_both() {
    let expected = [
        (
            KeymapName::Meld,
            "ctrl+t side \u{b7} ctrl+u both \u{b7} ctrl+q quit \u{b7} ctrl+p keys",
        ),
        (
            KeymapName::Vim,
            "gs side \u{b7} gb both \u{b7} :q quit \u{b7} ? keys",
        ),
    ];
    for (keymap, hints) in expected {
        let mut build = Build::new(keymap);
        build.entries = Vec::new();
        build.unmerged = vec![unmerged("a.rs")];
        let mut fx = build.build();
        let status = fx.status();
        assert!(status.ends_with(hints), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac8_the_sidebar_hints_open_and_filter() {
    for keymap in BOTH {
        let mut fx = Fx::in_sidebar(Build::new(keymap));
        let status = fx.status();
        let hints = format!(
            "enter open \u{b7} / filter \u{b7} {}",
            quit_and_keys(keymap)
        );
        assert!(status.ends_with(&hints), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac8_the_sidebar_hints_restore_on_a_deleted_file() {
    for keymap in BOTH {
        let mut build = Build::new(keymap);
        build.entries = vec![entry(ChangeStatus::Deleted, "a.rs")];
        let mut fx = Fx::in_sidebar(build);
        let status = fx.status();
        let quit = at(&status, quit_and_keys(keymap));
        assert!(
            at(&status, "enter open \u{b7} / filter") < quit,
            "{status:?}"
        );
        assert!(at(&status, "r restore") < quit, "{keymap:?}: {status:?}");
        assert!(!status.contains("discard"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac8_the_sidebar_hints_discard_on_a_recovered_file() {
    for keymap in BOTH {
        let mut build = Build::new(keymap);
        build.entries = Vec::new();
        build.copies = vec!["a.rs"];
        let mut fx = Fx::in_sidebar(build);
        // The start-up message `recovered 1 file` lasts until the next key press.
        fx.keys(if keymap == KeymapName::Meld {
            "down"
        } else {
            "j"
        });
        let status = fx.status();
        let quit = at(&status, quit_and_keys(keymap));
        assert!(
            at(&status, "enter open \u{b7} / filter") < quit,
            "{status:?}"
        );
        assert!(at(&status, "x discard") < quit, "{keymap:?}: {status:?}");
        assert!(!status.contains("restore"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac8_a_sequence_with_a_space_key_keeps_its_separators() {
    // `space` and `plus` are words of the notation: run together with another key they would
    // read as one word (`gspace`).
    let build = Build::new(KeymapName::Vim).overrides(
        KeySection::VimNormal,
        &[("] c", "none"), ("g space", "next-change")],
    );
    let mut fx = build.build();
    let status = fx.status();
    assert!(
        status.ends_with("g space next \u{b7} do take \u{b7} :q quit \u{b7} ? keys"),
        "{status:?}"
    );
}

// ---- AC9: while the overlay is open, no key reaches the panes ----

#[test]
fn ac9_typing_and_moving_while_the_overlay_is_open_leave_the_panes_alone() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        let row = fx.app.right_cursor_row();
        fx.keys(if keymap == KeymapName::Meld {
            "ctrl+p"
        } else {
            "?"
        });
        assert!(fx.overlay_open());
        // Keys that would type, split a line, enter insert mode or move the cursor.
        fx.typed("Zi");
        fx.keys("enter");
        fx.keys("down");
        fx.typed("jx");
        fx.keys("ctrl+d");
        assert!(fx.overlay_open(), "{keymap:?}: still open");
        fx.keys("esc");
        assert_eq!(fx.app.right_text(), NOW, "{keymap:?}: text unchanged");
        assert_eq!(fx.app.right_cursor_row(), row, "{keymap:?}: cursor unmoved");
        assert!(fx.app.unsaved_paths().is_empty(), "{keymap:?}");
    }
}

#[test]
fn ac9_a_vim_insert_key_does_not_switch_the_pane_to_insert_mode() {
    let mut fx = Fx::new(KeymapName::Vim);
    fx.keys("?");
    assert!(fx.overlay_open());
    fx.keys("i");
    fx.keys("esc");
    fx.typed("Z");
    assert_eq!(fx.app.right_text(), NOW, "Z in normal mode is no text");
}

#[test]
fn ac9_keys_do_not_reach_the_sidebar() {
    for keymap in BOTH {
        let mut build = Build::new(keymap);
        build.entries = vec![
            entry(ChangeStatus::Modified, "a.rs"),
            entry(ChangeStatus::Modified, "b.rs"),
        ];
        let mut fx = Fx::in_sidebar(build);
        let before = fx.app.open_path();
        fx.keys(if keymap == KeymapName::Meld {
            "ctrl+p"
        } else {
            "?"
        });
        fx.keys("down");
        fx.typed("j");
        fx.keys("enter");
        fx.keys("esc");
        assert_eq!(fx.app.open_path(), before, "{keymap:?}: no file was opened");
        assert!(!fx.overlay_open(), "{keymap:?}");
        let status = fx.status();
        assert!(status.contains("file 1/2"), "{keymap:?}: {status:?}");
    }
}

#[test]
fn ac9_a_click_and_a_paste_while_the_overlay_is_open_leave_the_panes_alone() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        let row = fx.app.right_cursor_row();
        fx.keys(if keymap == KeymapName::Meld {
            "ctrl+p"
        } else {
            "?"
        });
        assert!(fx.overlay_open(), "{keymap:?}");
        // A click on the left half of the screen, which focuses whatever lies there.
        for kind in [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Up(MouseButton::Left),
        ] {
            fx.event(Event::Mouse(MouseEvent {
                kind,
                column: WIDTH / 4,
                row: 2,
                modifiers: KeyModifiers::NONE,
            }));
        }
        fx.event(Event::Paste("pasted\n".to_string()));
        assert!(fx.overlay_open(), "{keymap:?}: still open");
        fx.keys("esc");
        assert_eq!(fx.app.focus(), Focus::RightPane, "{keymap:?}");
        assert_eq!(fx.app.right_text(), NOW, "{keymap:?}: text unchanged");
        assert_eq!(fx.app.right_cursor_row(), row, "{keymap:?}: cursor unmoved");
        assert!(fx.app.unsaved_paths().is_empty(), "{keymap:?}");
    }
}

// ---- AC10, AC11: the overlay on a too-small screen ----

/// The overlay's key of `keymap`.
fn open_key(keymap: KeymapName) -> &'static str {
    match keymap {
        KeymapName::Meld => "ctrl+p",
        KeymapName::Vim => "?",
    }
}

/// Resizes the app to `width` by `height` and draws it there.
fn draw_at(fx: &mut Fx, width: u16, height: u16) -> Vec<String> {
    fx.app.handle(Event::Resize(width, height));
    let mut buf = Buffer::empty(Rect::new(0, 0, width, height));
    fx.app.render(&mut buf);
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}

/// The overlay open, then the window shrunk below 40 columns.
fn small_with_overlay(keymap: KeymapName) -> Fx {
    let mut fx = Fx::new(keymap);
    fx.keys(open_key(keymap));
    assert!(fx.overlay_open(), "{keymap:?}");
    let screen = draw_at(&mut fx, 30, HEIGHT);
    assert!(screen.iter().any(|r| r.contains("terminal too small")));
    fx
}

#[test]
fn ac10_meld_quit_works_while_the_overlay_is_open_and_the_screen_too_small() {
    let mut fx = small_with_overlay(KeymapName::Meld);
    fx.keys("ctrl+q");
    assert_eq!(fx.app.exit_code(), Some(0));
}

#[test]
fn ac10_meld_other_keys_are_ignored_on_a_too_small_screen() {
    let mut fx = small_with_overlay(KeymapName::Meld);
    let row = fx.app.right_cursor_row();
    fx.typed("Zi");
    fx.keys("enter");
    fx.keys("down");
    fx.keys("ctrl+s");
    fx.keys("esc");
    fx.keys("ctrl+p");
    assert_eq!(fx.app.exit_code(), None);
    assert_eq!(fx.app.right_text(), NOW);
    assert_eq!(fx.app.right_cursor_row(), row);
    assert!(fx.app.unsaved_paths().is_empty());
    // The overlay is still open, esc and its own key did not close it.
    let screen = draw_at(&mut fx, WIDTH, HEIGHT);
    assert!(screen.iter().any(|r| r.contains("to close")), "{screen:#?}");
}

#[test]
fn ac10_the_overlay_shows_again_when_the_window_grows() {
    for keymap in BOTH {
        let mut fx = small_with_overlay(keymap);
        fx.keys("x");
        let screen = draw_at(&mut fx, WIDTH, HEIGHT);
        assert!(
            !screen.iter().any(|r| r.contains("too small")),
            "{keymap:?}"
        );
        assert!(screen.iter().any(|r| r.contains("to close")), "{keymap:?}");
        assert_eq!(fx.app.exit_code(), None, "{keymap:?}");
    }
}

#[test]
fn ac10_a_resize_back_does_not_close_the_overlay_so_esc_does() {
    for keymap in BOTH {
        let mut fx = small_with_overlay(keymap);
        draw_at(&mut fx, WIDTH, HEIGHT);
        fx.keys("esc");
        assert!(!fx.overlay_open(), "{keymap:?}");
    }
}

#[test]
fn ac10_a_rebound_meld_quit_key_quits() {
    let mut build = Build::new(KeymapName::Meld)
        .overrides(KeySection::Meld, &[("ctrl+q", "none"), ("ctrl+w", "quit")]);
    build.height = HEIGHT;
    let mut fx = build.build();
    fx.keys("ctrl+p");
    draw_at(&mut fx, 30, HEIGHT);
    fx.keys("ctrl+q");
    assert_eq!(fx.app.exit_code(), None);
    fx.keys("ctrl+w");
    assert_eq!(fx.app.exit_code(), Some(0));
}

#[test]
fn ac11_vim_colon_q_quits_while_the_overlay_is_open_and_the_screen_too_small() {
    for command in [":q", ":q!", ":qa!"] {
        let mut fx = small_with_overlay(KeymapName::Vim);
        fx.typed(command);
        assert_eq!(fx.app.exit_code(), None, "{command}: not before enter");
        fx.keys("enter");
        assert_eq!(fx.app.exit_code(), Some(0), "{command}");
    }
}

#[test]
fn ac11_vim_other_keys_are_ignored_on_a_too_small_screen() {
    let mut fx = small_with_overlay(KeymapName::Vim);
    let row = fx.app.right_cursor_row();
    fx.typed("xjiZ");
    fx.keys("enter");
    fx.keys("ctrl+d");
    fx.keys("esc");
    fx.keys("ctrl+q");
    assert_eq!(fx.app.exit_code(), None);
    assert_eq!(fx.app.right_text(), NOW);
    assert_eq!(fx.app.right_cursor_row(), row);
    let screen = draw_at(&mut fx, WIDTH, HEIGHT);
    assert!(screen.iter().any(|r| r.contains("to close")), "{screen:#?}");
}

#[test]
fn ac11_vim_the_command_line_takes_only_q_bang_a_enter_and_esc() {
    let mut fx = small_with_overlay(KeymapName::Vim);
    // `x` is ignored inside the line, so `:xq` is `:q`.
    fx.typed(":xq");
    fx.keys("enter");
    assert_eq!(fx.app.exit_code(), Some(0));
    // `esc` cancels the line: enter then does not quit.
    let mut fx = small_with_overlay(KeymapName::Vim);
    fx.typed(":q");
    fx.keys("esc");
    fx.keys("enter");
    assert_eq!(fx.app.exit_code(), None);
    let screen = draw_at(&mut fx, WIDTH, HEIGHT);
    assert!(screen.iter().any(|r| r.contains("to close")), "{screen:#?}");
}

#[test]
fn ac11_vim_the_command_line_is_not_drawn_on_a_too_small_screen() {
    let mut fx = small_with_overlay(KeymapName::Vim);
    fx.typed(":q");
    let screen = draw_at(&mut fx, 30, HEIGHT);
    let shown: Vec<_> = screen.iter().filter(|r| !r.is_empty()).collect();
    assert_eq!(shown.len(), 1, "{screen:#?}");
    assert!(shown[0].contains("terminal too small"), "{screen:#?}");
}

#[test]
fn ac10_unsaved_edits_show_the_quit_prompt_whose_answers_act() {
    for keymap in BOTH {
        let mut fx = Fx::new(keymap);
        fx.app.set_unsaved(true);
        fx.keys(open_key(keymap));
        draw_at(&mut fx, 30, HEIGHT);
        if keymap == KeymapName::Meld {
            fx.keys("ctrl+q");
        } else {
            fx.typed(":q");
            fx.keys("enter");
        }
        assert_eq!(fx.app.exit_code(), None, "{keymap:?}: prompt first");
        fx.keys("c");
        assert_eq!(fx.app.exit_code(), None, "{keymap:?}");
        if keymap == KeymapName::Meld {
            fx.keys("ctrl+q");
        } else {
            fx.typed(":q");
            fx.keys("enter");
        }
        fx.keys("d");
        assert_eq!(fx.app.exit_code(), Some(0), "{keymap:?}");
    }
}

// ---- S067 AC11: the hints and the overlay in the chosen notation (D070) ----

/// A review in the keymap `keymap` that writes its keys with the Mac symbols.
fn mac_fx(keymap: KeymapName) -> Fx {
    let mut build = Build::new(keymap);
    build.config.key_symbols = KeySymbols::Mac;
    build.build()
}

#[test]
fn ac11_the_status_line_hints_use_mac_symbols() {
    let mut fx = mac_fx(KeymapName::Meld);
    let status = fx.status();
    assert!(
        status.ends_with("\u{2303}Q quit \u{b7} \u{2303}P keys"),
        "{status:?}"
    );
    assert!(!status.contains("ctrl"), "{status:?}");
}

#[test]
fn ac11_the_context_hints_use_mac_symbols() {
    let mut fx = mac_fx(KeymapName::Meld);
    assert_eq!(fx.app.focus(), Focus::RightPane);
    let status = fx.status();
    assert!(
        status.ends_with(
            "\u{2325}\u{2193} next \u{b7} \u{2325}\u{21e7}\u{2192} take \u{b7} \u{2303}Q quit \u{b7} \u{2303}P keys"
        ),
        "{status:?}"
    );
    fx.app.set_focus(Focus::LeftPane);
    let status = fx.status();
    assert!(
        status.ends_with(
            "\u{2325}\u{2193} next \u{b7} \u{2325}\u{2192} put \u{b7} \u{2303}Q quit \u{b7} \u{2303}P keys"
        ),
        "{status:?}"
    );
}

#[test]
fn ac11_vim_hints_without_modifiers_keep_their_text() {
    let mut fx = mac_fx(KeymapName::Vim);
    let status = fx.status();
    assert!(status.ends_with(":q quit \u{b7} ? keys"), "{status:?}");
}

#[test]
fn ac11_the_plain_setting_keeps_the_configuration_notation() {
    let mut fx = Build::new(KeymapName::Meld).build();
    let status = fx.status();
    assert!(
        status.ends_with("ctrl+q quit \u{b7} ctrl+p keys"),
        "{status:?}"
    );
}

/// Whether a screen line holds `keys`, then at least two blanks, then `label`: the label's place
/// depends on the widest keys of the overlay's column (S067 AC5), so the gap is not fixed.
fn has_entry(screen: &str, keys: &str, label: &str) -> bool {
    screen.lines().any(|line| {
        line.match_indices(keys).any(|(at, _)| {
            let after = &line[at + keys.len()..];
            let rest = after.trim_start_matches(' ');
            after.len() - rest.len() >= 2 && rest.starts_with(label)
        })
    })
}

#[test]
fn ac11_the_overlay_opened_in_the_app_uses_mac_symbols_and_a_mac_footer() {
    let mut fx = mac_fx(KeymapName::Meld);
    fx.keys("ctrl+p");
    assert!(fx.overlay_open());
    let screen = fx.screen().join("\n");
    assert!(
        has_entry(&screen, "\u{2325}\u{2193}, \u{2303}D", "next change"),
        "{screen}"
    );
    assert!(
        screen.contains("\u{238b} or \u{2303}P to close"),
        "{screen}"
    );
    assert!(!screen.contains("alt+down"), "{screen}");
}

#[test]
fn ac9_the_overlay_opened_in_the_app_keeps_the_plain_notation_when_asked() {
    let mut fx = Build::new(KeymapName::Meld).build();
    fx.keys("ctrl+p");
    let screen = fx.screen().join("\n");
    assert!(
        has_entry(&screen, "alt+down, ctrl+d", "next change"),
        "{screen}"
    );
    assert!(screen.contains("esc or ctrl+p to close"), "{screen}");
}

/// A meld review on the default `key_symbols = "auto"` over `keyboard`.
fn auto_fx(keyboard: KeyboardHost) -> Fx {
    let mut build = Build::new(KeymapName::Meld);
    build.config.key_symbols = KeySymbols::Auto;
    build.keyboard = keyboard;
    build.build()
}

#[test]
fn ac10_the_app_resolves_auto_from_the_system_it_is_given() {
    let mac_signs = [
        KeyboardHost {
            macos: true,
            ..KeyboardHost::default()
        },
        KeyboardHost {
            term_program: Some("iTerm.app".to_string()),
            ..KeyboardHost::default()
        },
        KeyboardHost {
            term_program: Some("Apple_Terminal".to_string()),
            ..KeyboardHost::default()
        },
        KeyboardHost {
            lc_terminal: Some("iTerm2".to_string()),
            ..KeyboardHost::default()
        },
    ];
    for keyboard in mac_signs {
        let mut fx = auto_fx(keyboard.clone());
        let status = fx.status();
        assert!(
            status.ends_with("\u{2303}Q quit \u{b7} \u{2303}P keys"),
            "{keyboard:?}: {status:?}"
        );
        fx.keys("ctrl+p");
        let screen = fx.screen().join("\n");
        assert!(
            has_entry(&screen, "\u{2325}\u{2193}, \u{2303}D", "next change"),
            "{keyboard:?}: {screen}"
        );
    }
}

#[test]
fn ac10_the_app_resolves_auto_to_plain_without_a_sign_of_a_mac() {
    let others = [
        KeyboardHost::default(),
        KeyboardHost {
            term_program: Some("WezTerm".to_string()),
            lc_terminal: Some("other".to_string()),
            ..KeyboardHost::default()
        },
    ];
    for keyboard in others {
        let mut fx = auto_fx(keyboard.clone());
        let status = fx.status();
        assert!(
            status.ends_with("ctrl+q quit \u{b7} ctrl+p keys"),
            "{keyboard:?}: {status:?}"
        );
        fx.keys("ctrl+p");
        let screen = fx.screen().join("\n");
        assert!(
            has_entry(&screen, "alt+down, ctrl+d", "next change"),
            "{keyboard:?}: {screen}"
        );
    }
}
