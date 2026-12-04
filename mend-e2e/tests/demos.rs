//! S096: the three scenes filmed for the README, played as end-to-end tests in every run and, with
//! `MEND_DEMOS=1`, written as `docs/demos/review.gif`, `edit.gif` and `history.gif` (D078, D072).
//!
//! Every terminal is iterm2 at 120 x 40, meld keymap. The `demo` fixture (S096 AC1) holds
//! `src/app.py` (modified: the comment `# say hi` is `# say hello` in the working tree, the
//! `world` of the last line is `everyone`: two changes), `src/extra.py` (added to the index),
//! `src/legacy.py` (deleted from the working tree) and `web/site.js` (modified: two changes,
//! `Welcome` is `Welcome back`). The sidebar lists them in that order; the first file shows at
//! start with the cursor in the working-tree pane on the first change, the comment line.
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

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use common::start_with;
use log_support::{Navigator, sidebar_width};
use mend_e2e::film::{Film, Step, key_caption, play, type_caption};
use mend_e2e::gallery::process_host;
use mend_e2e::{Color, Mend, Options, Screen, Term};

/// The hold of a step played off film: it adds no frame.
const OFF_FILM: u32 = 0;

fn term() -> Term {
    Term::iterm2().size(120, 40)
}

/// What a beat leaves on the screen and on the disk.
struct Beat {
    steps: Vec<Step>,
    /// Texts the screen must hold after the steps.
    shows: Vec<&'static str>,
    /// Texts the screen must not hold.
    hides: Vec<&'static str>,
    /// A check of the screen and the repository on disk, beyond the texts.
    check: Option<fn(&Mend)>,
}

impl Beat {
    fn new(steps: Vec<Step>, shows: &[&'static str]) -> Beat {
        Beat {
            steps,
            shows: shows.to_vec(),
            hides: Vec::new(),
            check: None,
        }
    }
    fn hides(mut self, hides: &[&'static str]) -> Beat {
        self.hides = hides.to_vec();
        self
    }
    fn checks(mut self, check: fn(&Mend)) -> Beat {
        self.check = Some(check);
        self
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
        if let Some(check) = beat.check {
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
                "A src/extra.py",
                "D src/legacy.py",
                "M web/site.js",
                "# say hi",
                "# say hello",
                "file 1/4 \u{b7} change 1/2",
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
            &["file 1/4 \u{b7} change 2/2", "print(greet(\"everyone\"))"],
        ),
        Beat::new(
            key(
                "alt+shift+down",
                "next file",
                REVIEW,
                "HEAD:src/extra.py",
                2300,
            ),
            &["file 2/4", "HEAD:src/extra.py", "Added, not committed yet."],
        ),
        Beat::new(
            key(
                "alt+shift+down",
                "next file",
                REVIEW,
                "HEAD:src/legacy.py",
                1800,
            ),
            &["file 3/4", "HEAD:src/legacy.py", "Kept for old callers."],
        ),
        Beat::new(
            key(
                "alt+shift+down",
                "next file",
                REVIEW,
                "HEAD:web/site.js",
                2300,
            ),
            &["file 4/4 \u{b7} change 1/2", "Welcome back"],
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
        .hides(&["M src/app.py", "A src/extra.py", "D src/legacy.py"]),
        Beat::new(
            vec![Step::press("esc", "clear the filter", FILTER, 1500)],
            &[
                "M src/app.py",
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
            key("r", "restore the file", RESTORE, "file 1/3", 2300),
            &["M src/app.py", "A src/extra.py", "M web/site.js"],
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
        .checks(|mend| assert_eq!(message(&mend.screen()), "Merge branch 'topic'")),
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
                    "rework how the application greets people s\u{2026}",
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
        (self.beats)()
            .iter()
            .flat_map(|beat| &beat.steps)
            .filter(|step| step.millis != OFF_FILM)
            .map(Step::duration)
            .sum()
    }
}

const SCENES: [Scene; 3] = [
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

/// Where the GIFs are written: `docs/demos` at the repository's root.
fn docs_demos() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/demos")
}

fn demos_on() -> bool {
    std::env::var("MEND_DEMOS").is_ok_and(|value| value == "1")
}

/// Plays `scene`, filming it when `film` is given; ends early, as every end-to-end test does,
/// when the machine lacks the profile.
fn play_scene(scene: &Scene, film: Option<&mut Film>) {
    let mut mend = start_with!(scene.fixture, term(), scene.options());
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

/// Plays a scene as every run does; with `MEND_DEMOS=1`, films it into `docs/demos/<name>.gif`.
fn run_scene(name: &str) {
    let scene = scene_named(name);
    if !demos_on() {
        return play_scene(scene, None);
    }
    std::fs::create_dir_all(docs_demos()).expect("docs/demos");
    film_scene(scene, &docs_demos().join(format!("{name}.gif")));
}

/// What decoding a GIF gives: the frames' count and the sum of their delays in milliseconds.
fn decode(path: &Path) -> (usize, u64) {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut decoder = gif::DecodeOptions::new()
        .read_info(BufReader::new(file))
        .expect("a GIF");
    let (mut frames, mut centis) = (0, 0u64);
    while let Some(frame) = decoder.read_next_frame().expect("a frame") {
        frames += 1;
        centis += u64::from(frame.delay);
    }
    (frames, centis * 10)
}

// ---- AC2: the review scene ----------------------------------------------------------------

#[test]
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
fn ac4_the_history_scene_walks_commits_filters_and_returns_to_the_review() {
    run_scene("history");
}

// ---- AC5: 10 to 20 seconds, and the files -------------------------------------------------

#[test]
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

#[test]
fn ac5_filmed_scenes_decode_to_gifs_of_10_to_20_seconds() {
    // Needs the fonts, which the font script may have to download: run when MEND_E2E_FONTS
    // names them or MEND_DEMOS=1 asks for filming, skipped otherwise, as the gallery is.
    let fonts = std::env::var_os("MEND_E2E_FONTS").is_some_and(|v| !v.is_empty());
    if !fonts && !demos_on() {
        eprintln!("mend-e2e: MEND_E2E_FONTS is unset and MEND_DEMOS is not 1: test skipped");
        return;
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("s096-films");
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    for scene in &SCENES {
        let path = dir.join(format!("{}.gif", scene.name));
        film_scene(scene, &path);
        let (frames, millis) = decode(&path);
        assert!(frames > 5, "{}: {frames} frames", scene.name);
        assert!(
            (10_000..=20_000).contains(&millis),
            "{}: the GIF lasts {millis} ms",
            scene.name
        );
    }
}

// ---- AC6: the committed files -------------------------------------------------------------

#[test]
fn ac6_the_three_gifs_are_committed_decode_and_stay_under_5_mb() {
    for name in SCENES.map(|scene| scene.name) {
        let path = docs_demos().join(format!("{name}.gif"));
        let size = std::fs::metadata(&path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            .len();
        assert!(size <= 5 * 1024 * 1024, "{name}.gif is {size} bytes");
        let (frames, millis) = decode(&path);
        assert!(frames > 5, "{name}.gif: {frames} frames");
        assert!(
            (10_000..=20_000).contains(&millis),
            "{name}.gif lasts {millis} ms"
        );
    }
}
