//! S085 AC9 on screen: text of a commit never reaches the terminal as control sequences (D057,
//! D063 S008, D076).
//!
//! The commit is made in the test's own repository, on the `clean` fixture, after a first run of
//! `mend --log` that is ended: its subject holds the sequence ESC `[2J` (which would clear the
//! screen), its author's name ESC `[1m`, and its message a tab, an indented line and a bell. git
//! refuses control characters in branch and tag names, so those are checked on `details_lines`
//! (S085's unit tests). 120 x 43 in `iterm2`; the default `tab_width` is 4.

mod log_support;

use std::process::Command;

use log_support::{Navigator, sidebar_width};
use mend_e2e::{Options, Term};

/// Makes the commit with control characters on top of the `clean` fixture in `repo`.
fn commit_with_controls(repo: &std::path::Path) {
    let status = Command::new("git")
        .args([
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "fix\x1b[2Jit",
            "-m",
            "a\tb\n\tindented\nbell\x07",
        ])
        .current_dir(repo)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Ev\x1b[1mil")
        .env("GIT_AUTHOR_EMAIL", "ev@example.invalid")
        .env("GIT_AUTHOR_DATE", "2026-02-03T04:05:06+00:00")
        .env("GIT_COMMITTER_NAME", "Carol Committer")
        .env("GIT_COMMITTER_EMAIL", "carol@example.invalid")
        .env("GIT_COMMITTER_DATE", "2026-02-03T04:05:06+00:00")
        .status()
        .expect("run git");
    assert!(status.success(), "git commit failed");
}

#[test]
#[ignore = "full e2e suite"]
fn ac9_control_characters_of_commit_text_are_shown_in_caret_notation() {
    // 43 rows, not 40: the rule of S098 takes a message row, and the bell line must still fit.
    let term = Term::iterm2().size(120, 43);
    let Some(mut first) =
        mend_e2e::Mend::start_with("clean", term.clone(), Options::new().arg("--log"))
    else {
        return;
    };
    first.quit();
    commit_with_controls(first.repo());
    let mend = first.restart(term);

    let screen = mend.screen();
    // Nothing is a control character on the screen, and the screen was not cleared.
    for (i, cell) in screen.cells().iter().enumerate() {
        assert!(!cell.ch.is_control(), "cell {i} is {:?}", cell.ch);
    }
    assert!(screen.text().contains("commit 1/"), "{}", screen.text());

    let nav = Navigator::find(&screen, sidebar_width(&screen));
    assert_eq!(nav.list(&screen)[0], "fix^[[2Jit", "{}", screen.text());
    let rows = nav.message(&screen);
    assert_eq!(rows[0], "fix^[[2Jit", "{}", screen.text());
    // The tab advances to the next multiple of 4 columns, in the middle of a line and at its
    // start.
    assert!(rows.iter().any(|row| row == "a   b"), "{rows:?}");
    assert!(rows.iter().any(|row| row == "    indented"), "{rows:?}");
    assert!(rows.iter().any(|row| row == "bell^G"), "{rows:?}");
    assert!(
        rows.iter()
            .any(|row| row == "author Ev^[[1mil 2026-02-03 04:05"),
        "{rows:?}"
    );
    assert!(
        rows.iter()
            .any(|row| row == "committer Carol Committer 2026-02-03 04:05"),
        "{rows:?}"
    );
}
