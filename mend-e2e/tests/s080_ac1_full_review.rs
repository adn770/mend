//! S080 AC1 to AC4: one full review of the `full-review` fixture, run as its own test in the
//! `iterm2` profile, through a real tmux and in `ssh_linux` (S061 AC13 items 13.1 to 13.11,
//! AC16 items 16.1 to 16.3; D044, D051, D063, D074).
//!
//! The scenario goes through the items in the order of the checklist (AC2), on one fixture,
//! restarting mend where the item ends it (quit, the interrupted run). After every step the
//! files on disk and `git status --porcelain=v2` are compared with what the step must have left
//! (AC3): mend writes a file only on a save, restores the deleted file with `r`, and never
//! stages or touches the index. The screens are snapshotted (AC4) with what changes from run to
//! run blanked: in tmux the status row, which shows the host name and the clock, and on the
//! screens showing the recovered copy the pane titles, which hold the time of the copy.
//!
//! The fixture at 120 x 40, meld keymap. The sidebar lists, from row 1: `U conflict.txt`,
//! `A added.txt`, `D deleted.txt`, `M image.bin`, `M modified.txt` and the rename. `modified.txt`
//! reads `one`, `two changed`, `three` (one change, line 2) and the conflict block of
//! `conflict.txt` sits on lines 2 to 6 of the right pane.

mod common;

use std::collections::BTreeMap;
use std::process::Command;

use common::{assert_restored, click, gutter, porcelain, tmux, tmux_term};
use mend_e2e::{Attrs, Cell, Color, Mend, Options, Screen, Signal, Term, snapshot};

/// The files of the repository, by name and content, `.git` left out.
type Disk = BTreeMap<String, Vec<u8>>;

/// What the repository holds on disk now.
fn disk(mend: &Mend) -> Disk {
    let mut files = Disk::new();
    for entry in std::fs::read_dir(mend.repo()).expect("the repository folder reads") {
        let entry = entry.expect("an entry reads");
        let name = entry.file_name().to_string_lossy().into_owned();
        if name != ".git" {
            files.insert(name, std::fs::read(entry.path()).expect("a file reads"));
        }
    }
    files
}

/// AC3: the files on disk and the git status are exactly `files` and `status`.
fn check_disk(mend: &Mend, step: &str, files: &Disk, status: &str) {
    let now = disk(mend);
    for name in files.keys().chain(now.keys()) {
        assert_eq!(
            now.get(name).map(|bytes| String::from_utf8_lossy(bytes)),
            files.get(name).map(|bytes| String::from_utf8_lossy(bytes)),
            "{step}: {name} on disk"
        );
    }
    assert_eq!(
        porcelain(mend.repo(), mend.home()),
        status,
        "{step}: git status"
    );
}

/// The text of the right pane on `row`.
fn right(screen: &Screen, row: u16) -> String {
    (gutter(screen).end..screen.size().0)
        .map(|col| screen.cell(col, row).map_or(' ', |cell| cell.ch))
        .collect()
}

/// The text of the left pane on `row`.
fn left(screen: &Screen, row: u16) -> String {
    (0..gutter(screen).start)
        .map(|col| screen.cell(col, row).map_or(' ', |cell| cell.ch))
        .collect()
}

/// What a snapshot is taken of: mend's screen with `blanked` rows emptied, as `snapshot!` reads
/// it.
struct Shown<'a> {
    mend: &'a Mend,
    blanked: Vec<u16>,
}

impl Shown<'_> {
    /// The screen, every cell of a blanked row a space in the terminal's colours.
    fn screen(&self) -> Screen {
        let screen = self.mend.screen();
        let (columns, rows) = screen.size();
        let blank = Cell {
            ch: ' ',
            wide_continuation: false,
            fg: Color::Default,
            bg: Color::Default,
            attrs: Attrs::default(),
        };
        let cells = (0..rows)
            .flat_map(|row| (0..columns).map(move |col| (col, row)))
            .map(|(col, row)| match screen.cell(col, row) {
                Some(cell) if !self.blanked.contains(&row) => cell,
                _ => blank,
            })
            .collect();
        Screen::new(columns, rows, cells, screen.cursor(), screen.modes())
    }

    fn profile(&self) -> &str {
        self.mend.profile()
    }
}

/// Waits until the right pane shows `text` on `row`.
fn wait_right(mend: &mut Mend, row: u16, text: &str) {
    let text = text.to_string();
    mend.wait_for(move |screen| right(screen, row).contains(&text));
}

/// Ends mend as closing the connection does: `SIGHUP` to mend, which tmux's client does not
/// pass on, so through tmux it goes to the process in tmux's pane.
fn hang_up(mend: &mut Mend) {
    if mend.tmux_socket().is_some() {
        let pid = tmux(mend, &["display-message", "-p", "#{pane_pid}"]);
        let status = Command::new("kill")
            .args(["-s", "HUP", &pid])
            .status()
            .expect("kill runs");
        assert!(status.success(), "kill -s HUP {pid}");
        mend.wait_exit();
    } else {
        mend.signal(Signal::Hangup);
        let exit = mend.wait_exit();
        assert_eq!(exit.code, 129, "{}", exit.stderr);
    }
}

/// Runs the whole review as `term`. Snapshot names start with `setup`, as the three runs share
/// this function's name; through tmux the last row, tmux's status line, is blanked.
fn review(term: Term, setup: &str) {
    let status_row = |mend: &Mend| {
        mend.tmux_socket()
            .map(|_| mend.screen().size().1.saturating_sub(1))
    };
    macro_rules! shot {
        ($mend:ident, $step:expr) => {
            shot!($mend, $step, Vec::new())
        };
        ($mend:ident, $step:expr, $blanked:expr) => {{
            let mut blanked: Vec<u16> = $blanked;
            blanked.extend(status_row(&$mend));
            let shown = Shown {
                mend: &$mend,
                blanked,
            };
            snapshot!(shown, &format!("{setup}_{}", $step));
        }};
    }
    let Some(mut mend) = Mend::start_with("full-review", term.clone(), Options::new().arg("."))
    else {
        return;
    };
    let status = porcelain(mend.repo(), mend.home());
    let mut files = disk(&mend);
    assert_eq!(status.lines().count(), 6, "a change of each kind: {status}");

    // 13.1 start: `mend .` opens the review.
    let screen = mend.screen();
    for (row, entry) in [
        "U conflict.txt",
        "A added.txt",
        "D deleted.txt",
        "M image.bin",
        "M modified.txt",
        "R …d_name.txt → new_name.txt",
    ]
    .iter()
    .enumerate()
    {
        assert!(
            screen.row_text(row as u16 + 1).contains(entry),
            "13.1 row {}: {}",
            row + 1,
            screen.text()
        );
    }
    let text = screen.text();
    assert!(text.contains("file 1/6 · conflict 1/1"), "13.1: {text}");
    assert!(text.contains("ours (HEAD)"), "13.1: {text}");
    assert!(!text.contains("recovered"), "13.1: {text}");
    shot!(mend, "13_1_started");
    check_disk(&mend, "13.1", &files, &status);

    // 13.2 navigate: among files and among changes.
    mend.press("alt+shift+down");
    mend.wait_for_text("HEAD:added.txt");
    mend.wait_for_text("file 2/6 · change 1/1");
    mend.press("alt+shift+down");
    mend.wait_for_text("HEAD:deleted.txt");
    mend.wait_for_text("file 3/6 · change 1/1");
    mend.press("alt+shift+down");
    mend.wait_for_text("file 4/6");
    mend.press("alt+shift+down");
    mend.wait_for_text("HEAD:modified.txt");
    mend.wait_for_text("file 5/6 · change 1/1");
    mend.press("alt+down");
    mend.wait_for_text("last change");
    mend.press("alt+up");
    mend.wait_for_text("first change");
    mend.press("alt+shift+up");
    mend.wait_for_text("file 4/6");
    mend.press("alt+shift+down");
    mend.wait_for_text("HEAD:modified.txt");
    mend.wait_for_text("file 5/6 · change 1/1");
    wait_right(&mut mend, 2, "2~two changed");
    shot!(mend, "13_2_navigated");
    check_disk(&mend, "13.2", &files, &status);

    // 13.3 edit: typing, undo and redo; nothing is written.
    mend.type_text("X");
    wait_right(&mut mend, 2, "2~Xtwo changed");
    assert!(mend.screen().text().contains("working tree ●"));
    shot!(mend, "13_3_typed");
    mend.press("ctrl+z");
    wait_right(&mut mend, 2, "2~two changed");
    assert!(!mend.screen().text().contains("working tree ●"), "undone");
    shot!(mend, "13_3_undone");
    mend.press("ctrl+y");
    wait_right(&mut mend, 2, "2~Xtwo changed");
    assert!(mend.screen().text().contains("working tree ●"), "redone");
    shot!(mend, "13_3_redone");
    check_disk(&mend, "13.3", &files, &status);

    // 13.4 take: taking and putting a change is one undo step each, so the typed `X` stays.
    mend.press("alt+shift+right");
    wait_right(&mut mend, 2, "2 two");
    assert!(!right(&mend.screen(), 2).contains('X'), "taken");
    shot!(mend, "13_4_taken");
    mend.press("ctrl+z");
    wait_right(&mut mend, 2, "2~Xtwo changed");
    // The left pane is focused by a click on its line 2, where the change is.
    click(&mut mend, 36, 2);
    mend.press("alt+right");
    wait_right(&mut mend, 2, "2 two");
    assert!(!right(&mend.screen(), 2).contains('X'), "put");
    shot!(mend, "13_4_put");
    click(&mut mend, 90, 2);
    mend.press("ctrl+z");
    wait_right(&mut mend, 2, "2~Xtwo changed");
    check_disk(&mend, "13.4", &files, &status);

    // 13.5 save: the file is written, and mend does not touch the index; then a refresh shows
    // what changed on disk meanwhile.
    mend.press("ctrl+s");
    mend.wait_for_text("saved modified.txt");
    assert!(!mend.screen().text().contains("working tree ●"), "saved");
    files.insert(
        "modified.txt".into(),
        b"one\nXtwo changed\nthree\n".to_vec(),
    );
    shot!(mend, "13_5_saved");
    check_disk(&mend, "13.5 save", &files, &status);
    files.insert(
        "modified.txt".into(),
        b"one\nXtwo changed\nthree\nfour\n".to_vec(),
    );
    std::fs::write(mend.repo().join("modified.txt"), &files["modified.txt"])
        .expect("the file is written");
    mend.press("ctrl+r");
    mend.wait_for_text("reloaded modified.txt");
    wait_right(&mut mend, 4, "4+four");
    shot!(mend, "13_5_refreshed");
    check_disk(&mend, "13.5 refresh", &files, &status);

    // 13.6 quit: with unsaved edits mend asks, and cancelling keeps them; discarding ends mend
    // with the terminal restored and nothing written.
    click(&mut mend, 90, 2);
    mend.type_text("Y");
    mend.wait_for_text("working tree ●");
    mend.press("ctrl+q");
    mend.wait_for_text("1 unsaved file: s save all · d discard · c cancel");
    shot!(mend, "13_6_prompt");
    mend.press("c");
    mend.wait_for_gone("1 unsaved file");
    assert!(mend.screen().text().contains("working tree ●"), "kept");
    check_disk(&mend, "13.6 cancel", &files, &status);
    mend.press("ctrl+q");
    mend.wait_for_text("1 unsaved file");
    mend.press("d");
    let exit = mend.wait_exit();
    assert_eq!(exit.code, 0, "{}", exit.stderr);
    assert_restored(&mend.screen());
    shot!(mend, "13_6_discarded");
    check_disk(&mend, "13.6 discard", &files, &status);
    // Without unsaved edits, nothing is asked: the discarded edit left no recovery copy.
    let mut mend = mend.restart(term.clone());
    assert!(!mend.screen().text().contains("recovered"), "13.6");
    let exit = mend.quit();
    assert_eq!(exit.code, 0, "{}", exit.stderr);
    assert_restored(&mend.screen());
    check_disk(&mend, "13.6 quit", &files, &status);
    let mut mend = mend.restart(term.clone());

    // 13.7 conflict: choose theirs for the left pane, take the block, save.
    mend.wait_for_text("file 1/6 · conflict 1/1");
    mend.press("ctrl+t");
    mend.wait_for_text("theirs (MERGE_HEAD topic)");
    mend.press("alt+shift+right");
    mend.wait_for_text("conflict –/0");
    wait_right(&mut mend, 2, "2 middle from topic");
    assert!(!mend.screen().text().contains("<<<<<<<"), "markers gone");
    shot!(mend, "13_7_taken");
    check_disk(&mend, "13.7 take", &files, &status);
    mend.press("ctrl+s");
    mend.wait_for_text("✓ conflict.txt");
    mend.wait_for_text("git add conflict.txt");
    files.insert(
        "conflict.txt".into(),
        b"first\nmiddle from topic\nlast\n".to_vec(),
    );
    shot!(mend, "13_7_resolved");
    // mend does not stage: git still sees the file as unmerged.
    check_disk(&mend, "13.7 save", &files, &status);

    // 13.8 restore: `r` on the deleted file's row brings it back from HEAD.
    mend.press("ctrl+o");
    mend.press("down");
    mend.press("down");
    mend.wait_for_text("r restore");
    mend.press("r");
    mend.wait_for_gone("D deleted.txt");
    files.insert(
        "deleted.txt".into(),
        b"this file\nwill be\ndeleted\n".to_vec(),
    );
    let restored: String = status
        .lines()
        .filter(|line| !line.ends_with(" deleted.txt"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(restored.lines().count(), 5);
    shot!(mend, "13_8_restored");
    check_disk(&mend, "13.8", &files, &restored);

    // 13.9 recovery: an interrupted run with an unsaved edit leaves a copy that the next start
    // lists with `!`; the file itself is not written.
    click(&mut mend, 3, 4);
    mend.wait_for_text("HEAD:modified.txt");
    click(&mut mend, 90, 2);
    mend.type_text("Z");
    mend.wait_for_text("working tree ●");
    hang_up(&mut mend);
    assert_restored(&mend.screen());
    check_disk(&mend, "13.9 interrupted", &files, &restored);
    let mut mend = mend.restart(term.clone());
    let screen = mend.screen();
    assert!(
        screen.row_text(1).contains("! modified.txt"),
        "13.9: {}",
        screen.text()
    );
    assert!(
        screen.text().contains("1 recovered file"),
        "13.9: {}",
        screen.text()
    );
    assert!(
        left(&screen, 2).contains('Z'),
        "recovered text: {}",
        screen.text()
    );
    assert!(
        !right(&screen, 2).contains('Z'),
        "the file: {}",
        screen.text()
    );
    // From here the left pane's title, on row 0, gives the time of the copy.
    shot!(mend, "13_9_recovered", vec![0]);
    check_disk(&mend, "13.9 recovery", &files, &restored);

    // 13.10 help: the status line hints, then the keys overlay.
    assert!(
        screen.text().contains("⌃Q quit · ⌃P keys"),
        "13.10: {}",
        screen.text()
    );
    mend.press("ctrl+p");
    mend.wait_for_text("⎋ or ⌃P to close");
    let text = mend.screen().text();
    shot!(mend, "13_10_keys", vec![0]);
    for word in [
        "Changes",
        "next change",
        "Conflicts",
        "next conflict",
        "Prompts",
    ] {
        assert!(text.contains(word), "13.10 {word}: {text}");
    }
    mend.press("esc");
    mend.wait_for_gone("⎋ or ⌃P to close");
    mend.press("ctrl+o");
    mend.wait_for_text("↩ open");
    assert!(mend.screen().text().contains("⌃Q quit · ⌃P keys"), "13.10");
    shot!(mend, "13_10_hints", vec![0]);
    check_disk(&mend, "13.10", &files, &restored);

    // 13.11 the terminal ends restored, and every result stays as the steps left it.
    let exit = mend.quit();
    assert_eq!(exit.code, 0, "{}", exit.stderr);
    assert!(
        exit.stderr.trim().is_empty(),
        "standard error: {}",
        exit.stderr
    );
    assert_restored(&mend.screen());
    shot!(mend, "13_11_restored");
    check_disk(&mend, "13.11", &files, &restored);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_ac2_ac3_ac4_s061_13_a_full_review_in_iterm2() {
    review(Term::iterm2(), "iterm2");
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_ac2_ac3_ac4_s061_13_a_full_review_through_tmux() {
    review(tmux_term(), "tmux");
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_ac2_ac3_ac4_s061_13_a_full_review_over_ssh() {
    review(Term::ssh_linux(), "ssh_linux");
}
