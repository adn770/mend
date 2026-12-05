//! S096, S097: the four scenes filmed for the README, played as end-to-end tests in every run and,
//! with `MEND_DEMOS=1`, written as `target/demos/review.gif`, `edit.gif`, `history.gif` and
//! `bands.gif` (S101, D078, D072).
//!
//! Every terminal is iterm2 at 140 x 36 (S100, D078), meld keymap. The `demo` fixture (S096
//! AC1) holds `src/app.py` (modified: the comment `# say hi` is `# say hello` in the working tree,
//! the `world` of the last line is `everyone`: two changes), `src/config.rs` (S097 AC1: a Rust file
//! of 140 to 160 lines, modified, six to eight changes, the first within its first 19 lines),
//! `src/extra.py` (added to the index), `src/legacy.py` (deleted from the working tree) and
//! `web/site.js` (modified: two changes, `Welcome` is `Welcome back`). The sidebar lists them in
//! that order; the first file shows at start with the cursor in the working-tree pane on the
//! first change, the comment line.
//!
//! The bands scene (S097) opens `src/config.rs` and turns the mouse wheel over the working-tree
//! pane, 3 lines a step (D061); each step waits for the pane's top line to be the one expected,
//! so that its frame is never taken before the view has moved. At 140 x 36 a pane shows 33 lines
//! (rows 1 to 33) and the view stops with the file's last line on row 33.
//!
//! A scene is a list of beats: steps played together, then what the screen must show (or not) and
//! what the disk must hold. The status line of a pane that is still loading is not checked:
//! each key that loads a file is followed by a wait for the text that says it has loaded.
//!
//! A frame is the same in every run only if mend has finished drawing when it is taken. A key
//! that loads a file or a commit, and a typed filter, can redraw after the keys have settled, so
//! they are played off film and their one frame, in their caption, is taken by the wait for the
//! loaded or filtered screen (see [`key`] and [`typed`]).

mod common;
mod log_support;

use std::cell::RefCell;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

use common::{gutter, start_with};
use log_support::{Navigator, cell, sidebar_width};
use mend_e2e::film::{
    DEMO_COLUMNS, DEMO_ROWS, Film, Step, check_gif, demo_path, demo_term, keep_checked,
    key_caption, play, type_caption,
};
use mend_e2e::gallery::process_host;
use mend_e2e::{Color, Mend, MouseKind, Options, Screen, Term, make_fixture};

/// The hold of a step played off film: it adds no frame.
const OFF_FILM: u32 = 0;

/// A check of the screen and the repository on disk.
type Check = Box<dyn Fn(&Mend)>;

/// What a beat leaves on the screen and on the disk.
struct Beat {
    steps: Vec<Step>,
    /// Texts the screen must hold after the steps.
    shows: Vec<&'static str>,
    /// Texts the screen must not hold.
    hides: Vec<&'static str>,
    /// A check of the screen and the repository on disk, beyond the texts.
    check: Option<Check>,
    /// A turn of the mouse wheel, played before the steps (S097).
    wheel: Option<Wheel>,
}

/// One step of the mouse wheel over the working-tree pane, filmed once the view has moved.
struct Wheel {
    /// The line the pane's top row must show once the view has moved.
    top: usize,
    scene: &'static str,
    caption: &'static str,
    /// How long its frame stays, in milliseconds.
    millis: u32,
}

impl Beat {
    fn new(steps: Vec<Step>, shows: &[&'static str]) -> Beat {
        Beat {
            steps,
            shows: shows.to_vec(),
            hides: Vec::new(),
            check: None,
            wheel: None,
        }
    }
    fn hides(mut self, hides: &[&'static str]) -> Beat {
        self.hides = hides.to_vec();
        self
    }
    fn checks(mut self, check: impl Fn(&Mend) + 'static) -> Beat {
        self.check = Some(Box::new(check));
        self
    }
    /// A beat that only turns the mouse wheel one step (S097).
    fn wheel_step(wheel: Wheel) -> Beat {
        Beat {
            wheel: Some(wheel),
            ..Beat::new(Vec::new(), &[])
        }
    }
}

/// A key pressed off film and the wait for the text that says its result has loaded: the key's
/// one frame, in its caption and held `hold`, shows the loaded result, never a screen half
/// drawn.
fn key(keys: &str, description: &str, scene: &str, loaded: &str, hold: u32) -> Vec<Step> {
    vec![
        Step::press(keys, description, scene, OFF_FILM),
        Step::wait_for(loaded, scene, &key_caption(keys, description), hold),
    ]
}

/// Types the single word `word` off film, then waits for each of `shown` in turn: the last wait
/// takes the step's one frame, captioned as the typing and held `millis`, once mend has drawn
/// what the word does.
fn typed(word: &str, scene: &str, shown: &[&str], millis: u32) -> Vec<Step> {
    assert_eq!(
        word.split_whitespace().count(),
        1,
        "one word: one frame (D078)"
    );
    let caption = type_caption(word);
    let mut steps = vec![Step::type_text(word, scene, OFF_FILM)];
    for (n, text) in shown.iter().enumerate() {
        let hold = if n + 1 == shown.len() {
            millis
        } else {
            OFF_FILM
        };
        steps.push(Step::wait_for(text, scene, &caption, hold));
    }
    steps
}

/// Plays `beats` on `mend` and checks each as it ends; a step held [`OFF_FILM`] is not filmed.
fn run(mend: &mut Mend, beats: &[Beat], mut film: Option<&mut Film>) {
    for (n, beat) in beats.iter().enumerate() {
        if let Some(wheel) = &beat.wheel {
            mend.mouse(MouseKind::ScrollDown, WHEEL_COL, WHEEL_ROW);
            mend.wait_for(|screen| top_line(screen) == Some(wheel.top));
            mend.settle();
            if let Some(film) = film.as_deref_mut() {
                film.add_frame(&mend.screen(), wheel.scene, wheel.caption, wheel.millis);
            }
        }
        for step in &beat.steps {
            let film = film.as_deref_mut().filter(|_| step.millis != OFF_FILM);
            play(mend, std::slice::from_ref(step), film);
        }
        let text = mend.screen().text();
        for shown in &beat.shows {
            assert!(text.contains(shown), "beat {n}: {shown:?} missing\n{text}");
        }
        for hidden in &beat.hides {
            assert!(!text.contains(hidden), "beat {n}: {hidden:?} shown\n{text}");
        }
        if let Some(check) = &beat.check {
            check(mend);
        }
    }
}

fn read(mend: &Mend, path: &str) -> String {
    std::fs::read_to_string(mend.repo().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The column and row of the first cell of `text`, on the first row that holds it.
fn find(screen: &Screen, text: &str) -> (u16, u16) {
    let (_, rows) = screen.size();
    for row in 0..rows {
        let line = screen.row_text(row);
        if let Some(at) = line.find(text) {
            let col = u16::try_from(line[..at].chars().count()).expect("a column");
            return (col, row);
        }
    }
    panic!("{text:?} is not on the screen\n{}", screen.text());
}

fn bg(screen: &Screen, col: u16, row: u16) -> Color {
    screen.cell(col, row).expect("a cell").bg
}

/// The background of the band of a changed line, at the first cell of `line`, and of its
/// changed word `offset` cells further: both coloured, and different.
fn band_and_word(screen: &Screen, line: &str, offset: u16) -> (Color, Color) {
    let (col, row) = find(screen, line);
    let (band, word) = (bg(screen, col, row), bg(screen, col + offset, row));
    assert!(
        matches!(band, Color::Rgb(..)),
        "{line:?}: no band, {band:?}"
    );
    assert!(
        matches!(word, Color::Rgb(..)),
        "{line:?}: no changed word, {word:?}"
    );
    assert_ne!(band, word, "{line:?}: the changed word looks like its band");
    (band, word)
}

// ---- the scenes ---------------------------------------------------------------------------

const REVIEW: &str = "review the changes side by side";
const FILTER: &str = "filter the file list";

fn review_beats() -> Vec<Beat> {
    vec![
        Beat::new(
            vec![Step::wait_for(
                "HEAD:src/app.py",
                REVIEW,
                "mend .  open the review",
                2500,
            )],
            &[
                "M src/app.py",
                "M src/config.rs",
                "A src/extra.py",
                "D src/legacy.py",
                "M web/site.js",
                "# say hi",
                "# say hello",
                "file 1/5 \u{b7} change 1/2",
            ],
        )
        .checks(|mend| {
            // The comment's line has a band on both sides, `hi` and `hello` are changed words;
            // an unchanged line has none.
            let screen = mend.screen();
            band_and_word(&screen, "# say hi", 6);
            band_and_word(&screen, "# say hello", 6);
            let (col, row) = find(&screen, "def greet(name):");
            assert_eq!(bg(&screen, col, row), Color::Default, "an unchanged line");
        }),
        Beat::new(
            key("alt+down", "next change", REVIEW, "change 2/2", 2300),
            &["file 1/5 \u{b7} change 2/2", "print(greet(\"everyone\"))"],
        ),
        Beat::new(
            key(
                "alt+shift+down",
                "next file",
                REVIEW,
                "HEAD:src/config.rs",
                1800,
            ),
            &["file 2/5", "HEAD:src/config.rs", "A small parser"],
        ),
        Beat::new(
            key(
                "alt+shift+down",
                "next file",
                REVIEW,
                "HEAD:src/extra.py",
                2300,
            ),
            &["file 3/5", "HEAD:src/extra.py", "Added, not committed yet."],
        ),
        Beat::new(
            key(
                "alt+shift+down",
                "next file",
                REVIEW,
                "HEAD:src/legacy.py",
                1800,
            ),
            &["file 4/5", "HEAD:src/legacy.py", "Kept for old callers."],
        ),
        Beat::new(
            key(
                "alt+shift+down",
                "next file",
                REVIEW,
                "HEAD:web/site.js",
                2300,
            ),
            &["file 5/5 \u{b7} change 1/2", "Welcome back"],
        ),
        Beat::new(
            [
                Step::press("ctrl+o", "focus the file list", FILTER, 500),
                Step::press("/", "filter files", FILTER, 500),
            ]
            .into_iter()
            .chain(typed("site", FILTER, &["files /site", "file 1/1"], 2600))
            .collect(),
            &["files /site", "M web/site.js", "file 1/1"],
        )
        .hides(&[
            "M src/app.py",
            "M src/config.rs",
            "A src/extra.py",
            "D src/legacy.py",
        ]),
        Beat::new(
            vec![Step::press("esc", "clear the filter", FILTER, 1500)],
            &[
                "M src/app.py",
                "M src/config.rs",
                "A src/extra.py",
                "D src/legacy.py",
                "M web/site.js",
            ],
        )
        .hides(&["files /site"]),
    ]
}

const EDIT: &str = "edit the file in place";
const RESTORE: &str = "restore a deleted file";

fn edit_beats() -> Vec<Beat> {
    vec![
        Beat::new(
            vec![Step::wait_for(
                "HEAD:src/app.py",
                EDIT,
                "mend .  open the review",
                2000,
            )],
            &["# say hello", "D src/legacy.py"],
        ),
        Beat::new(
            vec![Step::press("end", "end of the line", EDIT, 600)],
            &["# say hello"],
        )
        .checks(|mend| {
            // Past the comment's end, where the typing goes, the cell has the band's colour.
            let screen = mend.screen();
            let (band, _) = band_and_word(&screen, "# say hello", 6);
            let (col, row) = find(&screen, "# say hello");
            assert_eq!(bg(&screen, col + 12, row), band, "before the typing");
        }),
        Beat::new(
            vec![Step::type_text(" to every user", EDIT, 2000)],
            &["# say hello to every user", "working tree \u{25cf}"],
        )
        .checks(|mend| {
            // The changed words follow the typing: `to` is now a changed word, as `hello` is.
            let screen = mend.screen();
            let (_, word) = band_and_word(&screen, "# say hello to every user", 6);
            let (col, row) = find(&screen, "# say hello to every user");
            assert_eq!(bg(&screen, col + 12, row), word, "the typed word");
        }),
        Beat::new(
            key("ctrl+s", "save", EDIT, "saved src/app.py", 2800),
            &["saved src/app.py"],
        )
        .hides(&["working tree \u{25cf}"])
        .checks(|mend| {
            let file = read(mend, "src/app.py");
            assert!(file.contains("    # say hello to every user\n"), "{file}");
        }),
        Beat::new(
            vec![
                Step::press("ctrl+o", "focus the file list", RESTORE, 600),
                Step::press("down", "next row", RESTORE, 400),
                Step::press("down", "next row", RESTORE, 400),
                Step::press("down", "next row", RESTORE, 400),
                Step::wait_for(
                    "r restore",
                    RESTORE,
                    &key_caption("down", "select the deleted file"),
                    1500,
                ),
            ],
            &["D src/legacy.py", "r restore"],
        )
        .checks(|mend| {
            assert!(!mend.repo().join("src/legacy.py").exists());
        }),
        Beat::new(
            key("r", "restore the file", RESTORE, "file 1/4", 2300),
            &[
                "M src/app.py",
                "M src/config.rs",
                "A src/extra.py",
                "M web/site.js",
            ],
        )
        .hides(&["D src/legacy.py"])
        .checks(|mend| {
            let file = read(mend, "src/legacy.py");
            assert_eq!(
                file,
                "\"\"\"Kept for old callers.\"\"\"\n\n\ndef old():\n    return 1\n"
            );
        }),
    ]
}

const HISTORY: &str = "walk the history of the repository";
const FIND: &str = "find a commit";

/// The first row of the message panel that holds text.
fn message(screen: &Screen) -> String {
    let nav = Navigator::find(screen, sidebar_width(screen));
    nav.message(screen)
        .into_iter()
        .find(|row| !row.is_empty())
        .unwrap_or_default()
}

/// S098's details at the demo size (S100 AC2): above the `commit` row of the message panel stands
/// a rule of `\u{2500}` across the panel, and the keys `commit`, `author` and `parents` are bold
/// while the values after them are not, so that the history GIF's frames show both.
fn details_have_rule_and_bold_keys(screen: &Screen) {
    let nav = Navigator::find(screen, sidebar_width(screen));
    let row_of = |start: &str| {
        let index = nav
            .message(screen)
            .iter()
            .position(|row| row.starts_with(start))
            .unwrap_or_else(|| panic!("no message row starts with {start:?}\n{}", screen.text()));
        nav.top + 1 + u16::try_from(index).expect("a message row fits a screen's rows")
    };
    let inside = nav.middle + 1..nav.right - 1;
    let commit = row_of("commit ");
    assert!(
        inside
            .clone()
            .all(|col| cell(screen, col, commit - 1).ch == '\u{2500}'),
        "no rule above the commit row\n{}",
        screen.text()
    );
    for (key, len) in [("commit ", 6), ("author ", 6), ("parents ", 7)] {
        let row = row_of(key);
        for (n, col) in inside.clone().enumerate() {
            assert_eq!(
                cell(screen, col, row).attrs.bold,
                n < len,
                "{key:?}: bold at column {n}\n{}",
                screen.text()
            );
        }
    }
}

fn history_beats() -> Vec<Beat> {
    vec![
        Beat::new(
            vec![Step::wait_for(
                "commit 1/",
                HISTORY,
                "mend --log  open the history",
                2500,
            )],
            &[
                "commit 1/500+ \u{b7} file 1/2",
                "Merge branch 'topic'",
                "A docs/topic.md",
            ],
        )
        .checks(|mend| {
            let screen = mend.screen();
            assert_eq!(message(&screen), "Merge branch 'topic'");
            details_have_rule_and_bold_keys(&screen);
        }),
        Beat::new(
            key("alt+shift+down", "next file", HISTORY, ":src/main.py", 2300),
            &["commit 1/500+ \u{b7} file 2/2", ":src/main.py"],
        ),
        Beat::new(
            key(
                "ctrl+shift+down",
                "next commit",
                HISTORY,
                ":docs/topic.md",
                2100,
            ),
            &["commit 2/500+"],
        )
        .checks(|mend| assert_eq!(message(&mend.screen()), "document the topic")),
        Beat::new(
            key(
                "ctrl+shift+down",
                "next commit",
                HISTORY,
                "greet(\"topic\")",
                2100,
            ),
            &["commit 3/500+"],
        )
        .checks(|mend| assert_eq!(message(&mend.screen()), "greet the topic")),
        Beat::new(
            key(
                "ctrl+shift+down",
                "next commit",
                HISTORY,
                "greet(\"reader\")",
                2100,
            ),
            &["commit 4/500+", ":src/main.py", "print(greet(\"you\"))"],
        )
        .checks(|mend| {
            let first = message(&mend.screen());
            assert!(
                first.starts_with("rework how the application greets people so"),
                "{first}"
            );
        }),
        Beat::new(
            [
                Step::press("ctrl+o ctrl+o", "focus the commit list", FIND, 400),
                Step::press("/", "filter commits", FIND, 400),
            ]
            .into_iter()
            .chain(typed("greet", FIND, &["/greet", "commit 1/3 \u{b7}"], 2600))
            .collect(),
            &["/greet", "commit 1/3 \u{b7}"],
        )
        .checks(|mend| {
            let screen = mend.screen();
            let nav = Navigator::find(&screen, sidebar_width(&screen));
            let list: Vec<String> = nav
                .list(&screen)
                .into_iter()
                .filter(|row| !row.is_empty())
                .collect();
            assert_eq!(
                list,
                [
                    "greet the topic",
                    "rework how the application greets people so that ev\u{2026}",
                    "greet the reader and say so in the guide"
                ]
            );
        }),
        Beat::new(
            [Step::press("enter", "keep the filter", FIND, 600)]
                .into_iter()
                .chain(key("ctrl+n", "show the review", FIND, "file 0/0", 2800))
                .collect(),
            &["no changes", "file 0/0"],
        )
        .hides(&["commit 1/"]),
    ]
}

const BANDS: &str = "watch the bands follow the scroll";
const WHEEL: &str = "mouse wheel  scroll the file, 3 lines a step";
/// The column and row of the working-tree pane where the wheel turns (0-based).
const WHEEL_COL: u16 = 100;
const WHEEL_ROW: u16 = 10;
/// The lines of a pane, rows 1 to 33 of a 140 x 36 screen, and the lines one wheel step scrolls.
const PANE_LINES: usize = 33;
const WHEEL_LINES: usize = 3;
/// The columns of the gutter at 140 x 36, and the first column of each pane's line numbers: the
/// original pane's left border is column 32, the working-tree pane's column 88.
const GUTTER: Range<u16> = 83..88;
const LEFT_NUMBERS: u16 = 33;
const RIGHT_NUMBERS: u16 = 89;
/// How many characters of a pane's line the scene compares with the file.
const PANE_TEXT_WIDTH: usize = 24;
/// How long each wheel step's frame stays: a short hold (S097 AC2).
const WHEEL_HOLD: u32 = 300;

const CONFIG_PATH: &str = "src/config.rs";

/// The lines of `src/config.rs` as the `demo` fixture leaves it: in `HEAD` (the original pane)
/// and in the working tree. Made once with the fixture script, as `Mend::start` makes it: the
/// scene's steps follow from the working-tree file's length.
fn config_versions() -> &'static ConfigVersions {
    static VERSIONS: OnceLock<ConfigVersions> = OnceLock::new();
    VERSIONS.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("s097-demo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        make_fixture("demo", &dir);
        let text = std::fs::read_to_string(dir.join(CONFIG_PATH))
            .unwrap_or_else(|e| panic!("the demo fixture has no {CONFIG_PATH} (S097 AC1): {e}"));
        let shown = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["show", &format!("HEAD:{CONFIG_PATH}")])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap_or_else(|e| panic!("cannot run git: {e}"));
        assert!(shown.status.success(), "git show HEAD:{CONFIG_PATH} failed");
        let _ = std::fs::remove_dir_all(&dir);
        let lines = |text: &str| text.lines().map(str::to_string).collect();
        ConfigVersions {
            original: lines(&String::from_utf8_lossy(&shown.stdout)),
            working: lines(&text),
        }
    })
}

/// The two versions of `src/config.rs`, line by line.
struct ConfigVersions {
    original: Vec<String>,
    working: Vec<String>,
}

/// The lines of `src/config.rs` in the working tree.
fn config_lines() -> &'static [String] {
    &config_versions().working
}

/// The number on the working-tree pane's first row (row 1), if it shows one.
fn top_line(screen: &Screen) -> Option<usize> {
    line_number(screen, RIGHT_NUMBERS, 1)
}

/// The line number a pane whose numbers start at column `numbers` shows on `row`: its first
/// four cells hold the number right-aligned and then the change marker.
fn line_number(screen: &Screen, numbers: u16, row: u16) -> Option<usize> {
    let cells: String = (numbers..numbers + 3)
        .map(|col| screen.cell(col, row).map_or(' ', |cell| cell.ch))
        .collect();
    cells.trim().parse().ok()
}

/// The first [`PANE_TEXT_WIDTH`] characters of the working-tree pane's line on `row`, after its
/// number and marker, without trailing blanks.
fn pane_text(screen: &Screen, row: u16) -> String {
    (RIGHT_NUMBERS + 4..)
        .take(PANE_TEXT_WIDTH)
        .map(|col| screen.cell(col, row).map_or(' ', |cell| cell.ch))
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// A gutter cell that is part of a band: it draws a character or has a background (D069).
fn styled(screen: &Screen, col: u16, row: u16) -> bool {
    screen
        .cell(col, row)
        .is_some_and(|cell| cell.ch != ' ' || cell.bg != Color::Default)
}

/// What one frame of the bands scene shows in the gutter.
#[derive(Clone, Debug, Default)]
struct Seen {
    /// The line on the working-tree pane's first row, and its text.
    top: Option<usize>,
    top_text: String,
    /// The line on its last row (row 33), and its text.
    bottom: Option<usize>,
    bottom_text: String,
    /// The lines on the original pane's first and last rows.
    original_top: Option<usize>,
    original_bottom: Option<usize>,
    /// The mend arguments of the run.
    args: Vec<String>,
    /// The gutter's columns on the screen.
    gutter: Range<u16>,
    /// Some gutter cell is styled: a band is on screen.
    band: bool,
    /// A band touches both edges of the gutter, and its ends differ in their rows.
    bent: bool,
    /// Characters of the blocks style, `▀` or `▄`, in the gutter.
    half_blocks: usize,
    /// Characters of the smooth style, sextants and wedges (U+1FB00 to U+1FB67), in the gutter.
    shaped: usize,
}

/// The rows, from the first to the last of the gutter's columns, a band's two ends lie on, for
/// each band whose cells are joined from one edge of the gutter to the other: the rows the
/// band's cells touch at the first column and at the last column.
// The flood fill indexes `seen` by row and column, which reads clearer than iterators.
#[allow(clippy::needless_range_loop)]
fn band_ends(screen: &Screen) -> Vec<(Range<u16>, Range<u16>)> {
    let rows: Vec<u16> = (1..=PANE_LINES as u16).collect();
    let mut seen = vec![vec![false; GUTTER.len()]; rows.len()];
    let mut bands = Vec::new();
    for start_row in 0..rows.len() {
        for start_col in 0..GUTTER.len() {
            let at = |r: usize, c: usize| styled(screen, GUTTER.start + c as u16, rows[r]);
            if seen[start_row][start_col] || !at(start_row, start_col) {
                continue;
            }
            // Flood fill the band's cells, eight neighbours.
            let (mut left, mut right) = (Vec::new(), Vec::new());
            let mut todo = vec![(start_row, start_col)];
            seen[start_row][start_col] = true;
            while let Some((r, c)) = todo.pop() {
                if c == 0 {
                    left.push(rows[r]);
                }
                if c == GUTTER.len() - 1 {
                    right.push(rows[r]);
                }
                for nr in r.saturating_sub(1)..=(r + 1).min(rows.len() - 1) {
                    for nc in c.saturating_sub(1)..=(c + 1).min(GUTTER.len() - 1) {
                        if !seen[nr][nc] && at(nr, nc) {
                            seen[nr][nc] = true;
                            todo.push((nr, nc));
                        }
                    }
                }
            }
            if let (Some(l0), Some(l1), Some(r0), Some(r1)) = (
                left.iter().min(),
                left.iter().max(),
                right.iter().min(),
                right.iter().max(),
            ) {
                bands.push((*l0..*l1 + 1, *r0..*r1 + 1));
            }
        }
    }
    bands
}

fn seen(mend: &Mend) -> Seen {
    let screen = mend.screen();
    let found = gutter(&screen);
    let mut band = false;
    let (mut half_blocks, mut shaped) = (0, 0);
    for row in 1..=PANE_LINES as u16 {
        for col in GUTTER {
            band |= styled(&screen, col, row);
            let ch = screen.cell(col, row).map_or(' ', |cell| cell.ch);
            half_blocks += usize::from(matches!(ch, '\u{2580}' | '\u{2584}'));
            shaped += usize::from(('\u{1FB00}'..='\u{1FB67}').contains(&ch));
        }
    }
    let bent = band_ends(&screen).iter().any(|(left, right)| left != right);
    Seen {
        top: top_line(&screen),
        top_text: pane_text(&screen, 1),
        bottom: line_number(&screen, RIGHT_NUMBERS, PANE_LINES as u16),
        bottom_text: pane_text(&screen, PANE_LINES as u16),
        original_top: line_number(&screen, LEFT_NUMBERS, 1),
        original_bottom: line_number(&screen, LEFT_NUMBERS, PANE_LINES as u16),
        args: mend.args().to_vec(),
        gutter: found,
        band,
        bent,
        half_blocks,
        shaped,
    }
}

/// The steps of the wheel that scroll a file of `lines` lines from its top to its bottom: the
/// pane's top line after each, the last one clamped so that the last line stands on the pane's
/// last row.
fn wheel_tops(lines: usize) -> Vec<usize> {
    let last_top = lines.saturating_sub(PANE_LINES - 1).max(1);
    let mut tops = Vec::new();
    let mut top = 1;
    while top < last_top {
        top = (top + WHEEL_LINES).min(last_top);
        tops.push(top);
    }
    tops
}

/// The bands scene: `src/config.rs`, from its top to its bottom, one wheel step at a time; each
/// frame, once the view has moved, is recorded in `frames`.
fn bands_beats_into(frames: Rc<RefCell<Vec<Seen>>>) -> Vec<Beat> {
    let lines = config_lines();
    let record = |frames: &Rc<RefCell<Vec<Seen>>>| {
        let frames = Rc::clone(frames);
        move |mend: &Mend| frames.borrow_mut().push(seen(mend))
    };
    let mut beats = vec![
        Beat::new(
            vec![Step::wait_for(
                "HEAD:src/app.py",
                BANDS,
                "mend .  open the review",
                1000,
            )],
            &["M src/config.rs", "file 1/5"],
        ),
        Beat::new(
            key(
                "alt+shift+down",
                "next file",
                BANDS,
                "HEAD:src/config.rs",
                1500,
            ),
            &["file 2/5", "HEAD:src/config.rs"],
        )
        .checks(record(&frames)),
    ];
    let tops = wheel_tops(lines.len());
    let last = tops.len().saturating_sub(1);
    for (n, top) in tops.into_iter().enumerate() {
        let hold = if n == last { 2000 } else { WHEEL_HOLD };
        beats.push(
            Beat::wheel_step(Wheel {
                top,
                scene: BANDS,
                caption: WHEEL,
                millis: hold,
            })
            .checks(record(&frames)),
        );
    }
    beats
}

fn bands_beats() -> Vec<Beat> {
    bands_beats_into(Rc::default())
}

/// What the bands scene showed, frame by frame, from the file's first frame (before any turn of
/// the wheel) to the last; `None` when the machine lacks the iterm2 profile. The scene runs once
/// for all the tests that read it.
fn observed() -> Option<&'static (Vec<Seen>, Vec<String>)> {
    static RUN: OnceLock<Option<(Vec<Seen>, Vec<String>)>> = OnceLock::new();
    RUN.get_or_init(|| {
        let scene = scene_named("bands");
        let mut mend = Mend::start_with(scene.fixture, demo_term(), scene.options())?;
        let frames = Rc::new(RefCell::new(Vec::new()));
        run(&mut mend, &bands_beats_into(Rc::clone(&frames)), None);
        let frames = frames.borrow().clone();
        Some((frames, config_lines().to_vec()))
    })
    .as_ref()
}

// ---- filming ------------------------------------------------------------------------------

/// A scene: the GIF it is filmed into, its fixture, whether mend starts with `--log`, and its
/// beats.
struct Scene {
    name: &'static str,
    fixture: &'static str,
    log: bool,
    beats: fn() -> Vec<Beat>,
}

impl Scene {
    fn options(&self) -> Options {
        if self.log {
            Options::new().arg("--log")
        } else {
            Options::new()
        }
    }
    /// The milliseconds its filmed frames last in all.
    fn millis(&self) -> u32 {
        let beats = (self.beats)();
        let steps: u32 = beats
            .iter()
            .flat_map(|beat| &beat.steps)
            .filter(|step| step.millis != OFF_FILM)
            .map(Step::duration)
            .sum();
        let wheel: u32 = beats
            .iter()
            .filter_map(|beat| beat.wheel.as_ref())
            .map(|w| w.millis)
            .sum();
        steps + wheel
    }
}

const SCENES: [Scene; 4] = [
    Scene {
        name: "review",
        fixture: "demo",
        log: false,
        beats: review_beats,
    },
    Scene {
        name: "edit",
        fixture: "demo",
        log: false,
        beats: edit_beats,
    },
    Scene {
        name: "history",
        fixture: "history",
        log: true,
        beats: history_beats,
    },
    Scene {
        name: "bands",
        fixture: "demo",
        log: false,
        beats: bands_beats,
    },
];

fn scene_named(name: &str) -> &'static Scene {
    SCENES
        .iter()
        .find(|scene| scene.name == name)
        .unwrap_or_else(|| panic!("no scene {name}"))
}

/// A film opened with the fonts, found as the gallery finds them.
fn open_film() -> Film {
    Film::open(&process_host(), "iterm2").unwrap_or_else(|e| panic!("{e}"))
}

/// Where a run writes the GIF of scene `name`, given `MEND_DEMOS`'s value (S101 AC1): only a
/// filming run, `MEND_DEMOS=1`, writes one, to `target/demos/<name>.gif`.
fn output_of(mend_demos: Option<&str>, name: &str) -> Option<PathBuf> {
    (mend_demos == Some("1")).then(|| demo_path(name))
}

/// Plays `scene`, filming it when `film` is given; ends early, as every end-to-end test does,
/// when the machine lacks the profile.
fn play_scene(scene: &Scene, film: Option<&mut Film>) {
    let mut mend = start_with!(scene.fixture, demo_term(), scene.options());
    run(&mut mend, &(scene.beats)(), film);
}

/// Films `scene` into a GIF at `path`; panics when nothing was filmed, so that a run asked to
/// film never passes without its GIF.
fn film_scene(scene: &Scene, path: &Path) {
    let mut film = open_film();
    play_scene(scene, Some(&mut film));
    assert!(
        !film.frames().is_empty(),
        "{}: nothing was filmed (is the iterm2 profile's terminfo entry missing?): {} was not \
         written",
        scene.name,
        path.display()
    );
    film.write(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// Plays a scene as every run does; with `MEND_DEMOS=1`, films it into `target/demos/<name>.gif`
/// (S101 AC1).
fn run_scene(name: &str) {
    let scene = scene_named(name);
    match output_of(std::env::var("MEND_DEMOS").ok().as_deref(), name) {
        None => play_scene(scene, None),
        Some(path) => film_into(scene, &path),
    }
}

/// Films `scene` into `path`, making its folder when missing, then checks the file just written
/// and removes it when it fails (S101 AC1, AC2).
fn film_into(scene: &Scene, path: &Path) {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
    }
    film_scene(scene, path);
    keep_checked(path, check_gif).unwrap_or_else(|e| panic!("{}: {e}", scene.name));
}

// ---- S100 AC1: 140 x 36 for the demos only ------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_demo_terminal_is_iterm2_at_140_x_36() {
    let term = demo_term();
    assert_eq!(term.name(), "iterm2");
    assert_eq!(term.dimensions(), (140, 36));
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_every_demo_scene_starts_mend_at_140_x_36() {
    for scene in &SCENES {
        let mend = start_with!(scene.fixture, demo_term(), scene.options());
        assert_eq!(mend.screen().size(), (140, 36), "{}", scene.name);
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_harness_default_stays_at_120_x_40() {
    assert_eq!(Term::iterm2().dimensions(), (120, 40));
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_demo_size_constants_match_the_demo_terminal() {
    assert_eq!(demo_term().dimensions(), (DEMO_COLUMNS, DEMO_ROWS));
}

// ---- AC2: the review scene ----------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_review_scene_shows_the_changes_the_walk_and_the_filter() {
    run_scene("review");
}

// ---- AC3: the edit scene ------------------------------------------------------------------

#[test]
fn ac3_the_edit_scene_rewords_saves_and_restores_the_deleted_file() {
    run_scene("edit");
}

// ---- AC4: the history scene ---------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac4_the_history_scene_walks_commits_filters_and_returns_to_the_review() {
    run_scene("history");
}

// ---- AC5: 10 to 20 seconds, and the files -------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac5_each_scene_lasts_between_10_and_20_seconds() {
    for scene in &SCENES {
        let millis = scene.millis();
        assert!(
            (10_000..=20_000).contains(&millis),
            "{} lasts {millis} ms",
            scene.name
        );
    }
}

// ---- S101 AC1: the GIFs go to target/demos, only when asked --------------------------------

/// `path` without its `.` and `..` components, so that `a/../b` and `b` compare equal.
fn lexically_normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_filming_run_writes_each_gif_under_target_demos_at_the_workspace_root_not_docs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in SCENES.map(|scene| scene.name) {
        let path = output_of(Some("1"), name).unwrap_or_else(|| panic!("{name}: no output path"));
        let path = lexically_normal(&path);
        assert_eq!(
            path,
            lexically_normal(&root.join("target/demos").join(format!("{name}.gif"))),
            "{name}"
        );
        assert!(
            !path.starts_with(lexically_normal(&root.join("docs"))),
            "{}",
            path.display()
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_four_gifs_are_named_after_the_four_scenes() {
    let names: Vec<&str> = SCENES.iter().map(|scene| scene.name).collect();
    assert_eq!(names, ["review", "edit", "history", "bands"]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_without_mend_demos_1_nothing_is_written() {
    for name in SCENES.map(|scene| scene.name) {
        for value in [None, Some(""), Some("0"), Some("yes")] {
            assert_eq!(output_of(value, name), None, "{name}, MEND_DEMOS={value:?}");
        }
    }
}

// ---- S101 AC2: a filmed GIF is checked as the committed ones were ---------------------------
//
// The GIFs are made in memory and checked as bytes: no test reads a GIF file.

const GOOD: (u16, u16) = (1400, 912);
const MIB: usize = 5 * 1024 * 1024;

/// A GIF of `size` whose frames last `centis` hundredths of a second each; the pictures are
/// pseudo-random indices per frame when `noise` is asked, flat otherwise.
fn gif_bytes(size: (u16, u16), centis: &[u16], noise: bool) -> Vec<u8> {
    let palette: Vec<u8> = (0..=255u8).flat_map(|v| [v, v, v]).collect();
    let mut out = Vec::new();
    {
        let mut encoder =
            gif::Encoder::new(&mut out, size.0, size.1, &palette).expect("an encoder");
        let mut seed = 12345u32;
        for (index, delay) in centis.iter().enumerate() {
            let len = usize::from(size.0) * usize::from(size.1);
            let pixels: Vec<u8> = (0..len)
                .map(|_| {
                    if noise {
                        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                        (seed >> 16) as u8
                    } else {
                        index as u8
                    }
                })
                .collect();
            let mut frame = gif::Frame::from_indexed_pixels(size.0, size.1, pixels, None);
            frame.delay = *delay;
            encoder.write_frame(&frame).expect("a frame");
        }
    }
    out
}

/// A good GIF padded after its trailer to exactly `len` bytes.
fn good_gif_of_len(len: usize) -> Vec<u8> {
    let mut gif = gif_bytes(GOOD, &[600, 600], false);
    assert!(gif.len() < len, "the GIF is {} bytes", gif.len());
    gif.resize(len, 0);
    gif
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_gif_of_the_right_size_and_length_passes() {
    assert_eq!(check_gif(&gif_bytes(GOOD, &[400, 400, 400], false)), Ok(()));
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_bounds_of_10_and_20_seconds_pass() {
    for centis in [[500, 500], [1000, 1000]] {
        assert_eq!(
            check_gif(&gif_bytes(GOOD, &centis, false)),
            Ok(()),
            "{centis:?}"
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_gif_under_10_seconds_fails() {
    let error = check_gif(&gif_bytes(GOOD, &[400, 500], false)).expect_err("9 s is too short");
    assert!(
        error.contains("9000"),
        "the error names the length: {error}"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_gif_without_frames_fails() {
    // The decoder reports the missing first frame before any length is summed.
    assert!(check_gif(&gif_bytes(GOOD, &[], false)).is_err());
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_gif_over_20_seconds_fails() {
    let error = check_gif(&gif_bytes(GOOD, &[1000, 1001], false)).expect_err("20.01 s is too long");
    assert!(
        error.contains("20010"),
        "the error names the length: {error}"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_gif_of_another_size_fails() {
    for size in [(1401, 912), (1400, 911)] {
        let error = check_gif(&gif_bytes(size, &[600, 600], false)).expect_err("the wrong size");
        assert!(
            error.contains(&format!("{}x{}", size.0, size.1)),
            "the error names the size: {error}"
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_gif_of_5_mb_or_more_fails() {
    let gif = gif_bytes(GOOD, &[250; 6], true);
    assert!(gif.len() > MIB, "the GIF is {} bytes", gif.len());
    let error = check_gif(&gif).expect_err("over 5 MB");
    assert!(
        error.contains(&gif.len().to_string()),
        "the error names the size: {error}"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_exactly_5_mb_fails_and_one_byte_less_passes() {
    let error = check_gif(&good_gif_of_len(MIB)).expect_err("5 MB is not under 5 MB");
    assert!(
        error.contains(&MIB.to_string()),
        "the error names the size: {error}"
    );
    assert_eq!(check_gif(&good_gif_of_len(MIB - 1)), Ok(()));
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_bytes_that_are_not_a_gif_fail() {
    assert!(check_gif(b"not a gif").is_err());
    assert!(check_gif(b"").is_err());
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("s101-files");
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir.join(name)
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_file_that_passes_its_check_is_kept() {
    let path = scratch("kept.bin");
    std::fs::write(&path, b"good").expect("a file");
    let result = keep_checked(&path, |bytes| {
        assert_eq!(bytes, b"good");
        Ok(())
    });
    assert_eq!(result, Ok(()));
    assert_eq!(std::fs::read(&path).ok(), Some(b"good".to_vec()));
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_file_that_fails_its_check_is_removed_so_it_is_never_published() {
    let path = scratch("removed.bin");
    std::fs::write(&path, b"bad").expect("a file");
    let error = keep_checked(&path, |_| Err("lasts 0 ms".to_string())).expect_err("a failure");
    assert!(error.contains("lasts 0 ms"), "{error}");
    assert!(
        error.contains(&path.display().to_string()),
        "names the path: {error}"
    );
    assert!(!path.exists(), "{} was left", path.display());
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_missing_file_fails_its_check() {
    let path = scratch("absent.bin");
    let _ = std::fs::remove_file(&path);
    let error = keep_checked(&path, |_| Ok(())).expect_err("no file");
    assert!(error.contains(&path.display().to_string()), "{error}");
}

// ---- S097 AC2: the bands scene scrolls from the top to the bottom --------------------------

/// The frames of the bands scene, the first one (the file at its top) apart from the steps of
/// the wheel; ends the calling test when the machine lacks the profile.
macro_rules! bands_frames {
    () => {
        match observed() {
            Some((frames, lines)) => (frames, lines),
            None => return,
        }
    };
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_bands_scene_opens_the_file_at_its_top() {
    let (frames, lines) = bands_frames!();
    assert!((140..=160).contains(&lines.len()), "{} lines", lines.len());
    let first = &frames[0];
    assert_eq!(first.top, Some(1), "the file opens at its top");
    assert_eq!(first.top_text, pane_prefix(&lines[0]));
    assert_eq!(
        first.original_top,
        Some(1),
        "the original opens at its top too"
    );
    assert_eq!(first.gutter, GUTTER, "the gutter's columns");
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_bands_scene_the_original_pane_scrolls_along_to_its_last_line() {
    let (frames, _) = bands_frames!();
    let original = &config_versions().original;
    let tops: Vec<usize> = frames
        .iter()
        .map(|frame| frame.original_top.expect("an original top line"))
        .collect();
    // The panes scroll together (D045): the original pane never goes back, and inside a block
    // added in the working tree it may hold still for a step while the other pane moves.
    for (step, pair) in tops.windows(2).enumerate() {
        assert!(
            pair[1] >= pair[0],
            "step {step}: the original went back: {tops:?}"
        );
    }
    assert!(
        tops.windows(2).filter(|pair| pair[1] > pair[0]).count() > tops.len() / 2,
        "the original pane moves with most steps: {tops:?}"
    );
    let last = &frames[frames.len() - 1];
    assert_eq!(
        last.original_bottom,
        Some(original.len()),
        "the original's last line stands on the last row at the end"
    );
}

/// The first [`PANE_TEXT_WIDTH`] characters of a file line, without trailing blanks, as
/// `pane_text` shows it.
fn pane_prefix(line: &str) -> String {
    line.chars()
        .take(PANE_TEXT_WIDTH)
        .collect::<String>()
        .trim_end()
        .to_string()
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_bands_scene_each_step_moves_the_view_3_lines_and_shows_the_expected_top_line() {
    let (frames, lines) = bands_frames!();
    let tops = wheel_tops(lines.len());
    assert_eq!(
        frames.len(),
        tops.len() + 1,
        "one frame for the file, one per step"
    );
    let mut before = frames[0].top.expect("a first top line");
    for (step, (frame, want)) in frames[1..].iter().zip(&tops).enumerate() {
        let top = frame.top.expect("a top line");
        assert_eq!(top, *want, "step {step}: the pane's top line");
        assert!(
            top > before,
            "step {step}: the view moved ({before} to {top})"
        );
        if step + 1 < tops.len() {
            assert_eq!(
                top,
                before + WHEEL_LINES,
                "step {step}: 3 lines a step (D061)"
            );
        }
        assert_eq!(
            frame.top_text,
            pane_prefix(&lines[top - 1]),
            "step {step}: line {top}"
        );
        before = top;
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_bands_scene_the_last_step_shows_the_last_line_of_the_file() {
    let (frames, lines) = bands_frames!();
    let last = &frames[frames.len() - 1];
    assert_eq!(
        last.bottom,
        Some(lines.len()),
        "the last line stands on the last row"
    );
    assert_eq!(last.bottom_text, pane_prefix(&lines[lines.len() - 1]));
    // The first frame does not show it yet: the scene scrolls the whole file.
    assert!(frames[0].bottom.is_some_and(|line| line < lines.len()));
}

// ---- S097 AC3: bands on screen, and one that bends -----------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac3_bands_scene_has_a_band_on_screen_in_every_frame_after_the_first_change() {
    let (frames, _) = bands_frames!();
    let first = frames
        .iter()
        .position(|frame| frame.band)
        .expect("a band comes into view");
    assert!(
        first <= 1,
        "the first change is in view at the top of the file: frame {first}"
    );
    for (n, frame) in frames.iter().enumerate().skip(first) {
        assert!(
            frame.band,
            "frame {n} (top line {:?}) has no band",
            frame.top
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_bands_scene_some_step_shows_a_band_whose_two_ends_lie_on_different_rows() {
    let (frames, _) = bands_frames!();
    let bent: Vec<_> = frames
        .iter()
        .filter(|frame| frame.bent)
        .map(|f| f.top)
        .collect();
    assert!(
        !bent.is_empty(),
        "no frame has a band with ends on different rows"
    );
}

// ---- S097 AC4: the default smooth style ----------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac4_bands_scene_passes_no_band_style_and_draws_smooth_bands() {
    let (frames, _) = bands_frames!();
    for frame in frames {
        assert!(
            !frame.args.iter().any(|arg| arg.starts_with("--band-style")),
            "arguments {:?}",
            frame.args
        );
        assert_eq!(
            frame.half_blocks, 0,
            "blocks draw half blocks, smooth does not"
        );
    }
    assert!(
        frames.iter().any(|frame| frame.shaped > 0),
        "smooth bands draw sextants or wedges"
    );
}

// ---- S097 AC5: from the SCENES table, in every run ----------------------------------------

#[test]
fn ac5_the_bands_scene_runs_from_the_scenes_table() {
    assert!(SCENES.iter().any(|scene| scene.name == "bands"));
    run_scene("bands");
}
