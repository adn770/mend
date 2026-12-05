//! S046 tests of what `mend .` needs beyond the loop itself: titles from the review's sides,
//! the colours and syntax highlighting of S037 and S039, the quit and keys hints from the keymap,
//! and the summaries and messages shown for a file without text (AC1, AC8, AC10; D014, D024,
//! D034, D050, D053, D063).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mend_core::config::{BandStyle, Config, KeyOverride, KeySection, KeySymbols, KeymapName};
use mend_core::git::{ChangeStatus, ChangedFile};
use mend_core::keymap::KeySequence;
use mend_core::review::ReviewModel;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

use super::{App, Look, Setup, SideNames};
use crate::app::loader::{Loaded, Loader, Placeholder, Unshown};
use crate::ui::colors::{Background, Change, Depth, Styles};
use crate::ui::summary::{Notice, Summary};

const WIDTH: u16 = 100;
const HEIGHT: u16 = 14;

/// A loader that answers every start at once, with text or with a placeholder.
#[derive(Default)]
struct Instant {
    texts: HashMap<PathBuf, (String, String)>,
    placeholders: HashMap<PathBuf, Placeholder>,
    loaded: Vec<Loaded>,
    unshown: Vec<Unshown>,
}

impl Loader for Instant {
    fn start(&mut self, path: &Path) {
        if let Some((left, right)) = self.texts.get(path) {
            self.loaded.push(Loaded {
                path: path.to_path_buf(),
                left: left.clone(),
                right: right.clone(),
                right_read_only: None,
            });
        } else if let Some(placeholder) = self.placeholders.get(path) {
            self.unshown.push(Unshown {
                path: path.to_path_buf(),
                placeholder: placeholder.clone(),
            });
        }
    }

    fn finished(&mut self) -> Vec<Loaded> {
        std::mem::take(&mut self.loaded)
    }

    fn unshown(&mut self) -> Vec<Unshown> {
        std::mem::take(&mut self.unshown)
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

fn app_with(config: Config, loader: Instant, look: Look) -> App {
    let mut model = ReviewModel::new();
    model.refresh(&[modified("a.rs")], &[], &[], &[]);
    let mut app = App::new(Setup {
        config,
        model,
        loader: Box::new(loader),
        size: (WIDTH, HEIGHT),
        look,
    });
    app.poll();
    app
}

/// `a.rs` with one changed line, `fn main() {}` on both sides around it.
fn rust_file() -> Instant {
    let mut loader = Instant::default();
    loader.texts.insert(
        PathBuf::from("a.rs"),
        (
            "fn main() {}\nline one\n".to_string(),
            "fn main() {}\nLINE ONE\n".to_string(),
        ),
    );
    loader
}

fn placeholder(placeholder: Placeholder) -> Instant {
    let mut loader = Instant::default();
    loader
        .placeholders
        .insert(PathBuf::from("a.rs"), placeholder);
    loader
}

fn buffer(app: &mut App) -> Buffer {
    let mut buf = Buffer::empty(Rect::new(0, 0, WIDTH, HEIGHT));
    app.render(&mut buf);
    buf
}

fn rows(buf: &Buffer) -> Vec<String> {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}

/// The cell where the last occurrence of `text` starts on screen: the right pane's copy when
/// both panes show it.
fn last_cell(buf: &Buffer, text: &str) -> (u16, u16) {
    let rows = rows(buf);
    for (y, row) in rows.iter().enumerate().rev() {
        if let Some(byte) = row.rfind(text) {
            let x = row[..byte].chars().count();
            return (x as u16, y as u16);
        }
    }
    panic!("{text:?} is not on screen: {rows:#?}");
}

fn coloured_look() -> Look {
    Look {
        styles: Styles::new(Depth::Truecolor, Background::Dark, false),
        depth: Depth::Truecolor,
        syntax_theme: "Monokai Extended".to_string(),
        ..Look::default()
    }
}

fn names(left: &str, right: &str) -> Look {
    Look {
        sides: SideNames {
            left: left.to_string(),
            right: right.to_string(),
        },
        ..Look::default()
    }
}

// ---- AC1: titles from the review's sides ----

#[test]
fn ac1_side_names_of_head_against_the_working_tree() {
    assert_eq!(
        SideNames::new("HEAD", false),
        SideNames {
            left: "HEAD".to_string(),
            right: "working tree".to_string(),
        }
    );
}

#[test]
fn ac1_side_names_of_a_base_against_the_index() {
    assert_eq!(
        SideNames::new("main (a1b2c3d)", true),
        SideNames {
            left: "main (a1b2c3d)".to_string(),
            right: "index".to_string(),
        }
    );
}

#[test]
fn ac1_the_left_title_is_the_resolved_base_joined_to_the_path() {
    let mut app = app_with(
        Config::default(),
        rust_file(),
        names("main (a1b2c3d)", "index"),
    );
    let top = rows(&buffer(&mut app)).remove(0);
    assert!(top.contains("main (a1b2c3d):a.rs"), "{top:?}");
    assert!(top.contains("index"), "{top:?}");
    assert!(!top.contains("HEAD"), "{top:?}");
    assert!(!top.contains("working tree"), "{top:?}");
}

#[test]
fn ac1_without_commits_the_left_title_is_alone() {
    let mut app = app_with(
        Config::default(),
        rust_file(),
        names("(no commits)", "working tree"),
    );
    let top = rows(&buffer(&mut app)).remove(0);
    assert!(top.contains("(no commits)"), "{top:?}");
    assert!(!top.contains("(no commits):"), "{top:?}");
}

// ---- AC1: colours and syntax highlighting ----

#[test]
fn ac1_changed_lines_have_the_palette_colour() {
    let look = coloured_look();
    let expected = look.styles.line(Change::Changed).bg;
    let mut app = app_with(Config::default(), rust_file(), look);
    let buf = buffer(&mut app);
    let (x, y) = last_cell(&buf, "LINE ONE");
    // The line colour reaches past the end of the text.
    let past = x + 20;
    assert_eq!(Some(buf[(past, y)].bg), expected);
}

#[test]
fn ac1_without_colour_nothing_is_coloured() {
    let mut app = app_with(Config::default(), rust_file(), Look::default());
    let buf = buffer(&mut app);
    let (x, y) = last_cell(&buf, "fn main");
    assert_eq!(buf[(x, y)].fg, Color::Reset);
    let (x, y) = last_cell(&buf, "LINE ONE");
    assert_eq!(buf[(x + 20, y)].bg, Color::Reset);
}

#[test]
fn ac1_the_text_is_syntax_highlighted_by_the_file_name() {
    let mut app = app_with(Config::default(), rust_file(), coloured_look());
    let buf = buffer(&mut app);
    let (x, y) = last_cell(&buf, "fn main");
    assert_ne!(buf[(x, y)].fg, Color::Reset, "`fn` has a syntax colour");
}

#[test]
fn ac1_a_long_line_turns_syntax_highlighting_off() {
    let mut loader = Instant::default();
    let long = "x".repeat(10_001);
    loader.texts.insert(
        PathBuf::from("a.rs"),
        (
            "fn main() {}\nline one\n".to_string(),
            format!("fn main() {{}}\n{long}\n"),
        ),
    );
    let mut app = app_with(Config::default(), loader, coloured_look());
    let buf = buffer(&mut app);
    let (x, y) = last_cell(&buf, "fn main");
    assert_eq!(buf[(x, y)].fg, Color::Reset, "no syntax colour");
}

// ---- AC8: the quit and keys hints come from the keymap ----

fn status(app: &mut App) -> String {
    rows(&buffer(app)).pop().unwrap_or_default()
}

#[test]
fn ac8_meld_hints_name_the_default_keys() {
    // The notation is fixed: `auto` would follow the terminal running the tests (D070).
    let config = Config {
        key_symbols: KeySymbols::Plain,
        ..Config::default()
    };
    let mut app = app_with(config, rust_file(), Look::default());
    let status = status(&mut app);
    assert!(
        status.ends_with("ctrl+q quit \u{b7} ctrl+p keys"),
        "{status:?}"
    );
}

#[test]
fn ac8_vim_hints_name_the_quit_command_and_the_keys_key() {
    let config = Config {
        keymap: KeymapName::Vim,
        key_symbols: KeySymbols::Plain,
        ..Config::default()
    };
    let mut app = app_with(config, rust_file(), Look::default());
    let status = status(&mut app);
    assert!(status.ends_with(":q quit \u{b7} ? keys"), "{status:?}");
}

#[test]
fn ac8_hints_follow_the_configured_keys() {
    let binding = |keys: &str, action: &str, line| KeyOverride {
        section: KeySection::Meld,
        keys: KeySequence::parse(keys).expect("valid keys"),
        action: action.to_string(),
        line,
    };
    let config = Config {
        key_overrides: vec![
            binding("ctrl+q", "none", 1),
            binding("ctrl+x", "quit", 2),
            binding("ctrl+p", "none", 3),
            binding("f1", "show-keys", 4),
        ],
        key_symbols: KeySymbols::Plain,
        ..Config::default()
    };
    let mut app = app_with(config, rust_file(), Look::default());
    let status = status(&mut app);
    assert!(status.ends_with("ctrl+x quit \u{b7} f1 keys"), "{status:?}");
}

// ---- AC10: a file without text ----

#[test]
fn ac10_a_summary_replaces_the_panes() {
    let mut app = app_with(
        Config::default(),
        placeholder(Placeholder::Summary(Summary::Binary {
            old: Some(3),
            new: Some(5),
        })),
        Look::default(),
    );
    let screen = rows(&buffer(&mut app));
    assert!(
        screen
            .iter()
            .any(|r| r.contains("binary file \u{b7} 3 \u{2192} 5 bytes")),
        "{screen:#?}"
    );
    assert!(!screen.iter().any(|r| r.contains("loading")), "{screen:#?}");
}

#[test]
fn ac10_a_timed_out_read_shows_git_timed_out() {
    let mut app = app_with(
        Config::default(),
        placeholder(Placeholder::Notice(Notice::GitTimedOut)),
        Look::default(),
    );
    let screen = rows(&buffer(&mut app));
    assert!(
        screen.iter().any(|r| r.contains("git timed out")),
        "{screen:#?}"
    );
    assert!(!screen.iter().any(|r| r.contains("loading")), "{screen:#?}");
}

#[test]
fn ac10_a_failed_read_shows_why() {
    let mut app = app_with(
        Config::default(),
        placeholder(Placeholder::Error("a.rs: Permission denied".to_string())),
        Look::default(),
    );
    let screen = rows(&buffer(&mut app));
    assert!(
        screen.iter().any(|r| r.contains("a.rs: Permission denied")),
        "{screen:#?}"
    );
    assert!(!screen.iter().any(|r| r.contains("loading")), "{screen:#?}");
}

// ---- S066 AC2: the band style reaches the drawn gutter (D069) ----

/// Two lines added after the first line: the band has a thin end on the left (D069).
fn slanted_file() -> Instant {
    let mut loader = Instant::default();
    loader.texts.insert(
        PathBuf::from("a.rs"),
        (
            "fn main() {}\n".to_string(),
            "fn main() {}\nadded one\nadded two\n".to_string(),
        ),
    );
    loader
}

fn gutter_symbols(config: Config) -> Vec<String> {
    let mut app = app_with(config, slanted_file(), coloured_look());
    let buf = buffer(&mut app);
    let gutter = app.layout().gutter;
    (gutter.y..gutter.bottom())
        .flat_map(|y| (gutter.x..gutter.right()).map(move |x| (x, y)))
        .map(|position| buf[position].symbol().to_string())
        .collect()
}

#[test]
fn ac2_the_blocks_style_draws_only_spaces_and_half_blocks() {
    let config = Config {
        band_style: BandStyle::Blocks,
        ..Config::default()
    };
    let symbols = gutter_symbols(config);
    assert!(
        symbols
            .iter()
            .all(|s| matches!(s.as_str(), " " | "\u{2580}" | "\u{2584}")),
        "{symbols:?}"
    );
    assert!(
        symbols.iter().any(|s| s != " "),
        "the band's thin end is an edge cell: {symbols:?}"
    );
}

#[test]
fn ac2_the_smooth_style_draws_sextants_or_wedges_on_a_slanted_edge() {
    let config = Config {
        band_style: BandStyle::Smooth,
        ..Config::default()
    };
    let symbols = gutter_symbols(config);
    assert!(
        symbols.iter().any(|s| s
            .chars()
            .next()
            .is_some_and(|c| ('\u{1FB00}'..='\u{1FB67}').contains(&c))),
        "{symbols:?}"
    );
    assert!(!symbols.iter().any(|s| s == "\u{2588}"), "{symbols:?}");
}

/// The look (foreground, bold) of the cell at (`x`, `y`).
fn cell_look(buf: &Buffer, x: u16, y: u16) -> (Color, bool) {
    let cell = &buf[(x, y)];
    (
        cell.fg,
        cell.modifier.contains(ratatui::style::Modifier::BOLD),
    )
}

/// The screen with the keys overlay open, drawn by the application, as S103 looks at it.
fn overlay_screen(look: Look) -> Buffer {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    let mut app = app_with(Config::default(), rust_file(), look);
    app.handle(Event::Key(KeyEvent::new(
        KeyCode::Char('p'),
        KeyModifiers::CONTROL,
    )));
    buffer(&mut app)
}

#[test]
fn ac1_the_application_draws_the_overlay_with_the_focus_look() {
    // S103 AC1 and AC2: a topic heading is bold cyan; the footer hint and a label are plain.
    let buf = overlay_screen(coloured_look());
    let (x, y) = last_cell(&buf, "to close");
    assert_eq!(
        cell_look(&buf, x, y),
        (Color::Reset, false),
        "the footer hint"
    );
    let (x, y) = last_cell(&buf, "Changes");
    assert_eq!(cell_look(&buf, x, y), (Color::Cyan, true), "the heading");
    let (x, y) = last_cell(&buf, "next change");
    assert_eq!(cell_look(&buf, x, y), (Color::Reset, false), "a label");
}

#[test]
fn ac3_the_application_draws_the_overlay_bold_without_colour_when_colour_is_off() {
    let look = Look {
        styles: Styles::new(Depth::None, Background::Dark, false),
        depth: Depth::None,
        ..Look::default()
    };
    let buf = overlay_screen(look);
    let (x, y) = last_cell(&buf, "Changes");
    assert_eq!(cell_look(&buf, x, y), (Color::Reset, true), "the heading");
    let (x, y) = last_cell(&buf, "next change");
    assert_eq!(cell_look(&buf, x, y), (Color::Reset, false), "a label");
}
