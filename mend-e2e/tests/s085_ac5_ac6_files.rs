//! S085 AC5 and AC6 on screen: the first commit's files in the sidebar, its first file in the
//! read-only panes against the first parent, the pane titles and the status line of history mode
//! (D014, D076).
//!
//! The `history` fixture at 120 x 40 in `iterm2`, meld keymap. The merge at the tip changes
//! `docs/topic.md` (added) and `src/main.py` against its first parent; the root commit adds
//! `README.md` and `src/app.py`; `greet the reader and say so in the guide` changes line 3 of
//! `docs/guide.md` and a line of `src/main.py`.

mod log_support;

use log_support::{git, history_repo, id_of, short, sidebar_width, slice, status_line};
use mend_e2e::{Mend, MouseButton, MouseKind, Options, Term};

/// Starts `mend --log <args>` on the `history` fixture in `iterm2` at 120 x 40.
fn start_log(args: &[&str]) -> Option<Mend> {
    let mut options = Options::new().arg("--log");
    for arg in args {
        options = options.arg(arg);
    }
    Mend::start_with("history", Term::iterm2().size(120, 40), options)
}

/// The text of the sidebar's inner rows, trailing spaces removed, down to the pane's height.
fn sidebar_rows(mend: &Mend) -> Vec<String> {
    let screen = mend.screen();
    let width = sidebar_width(&screen);
    (1..10)
        .map(|row| slice(&screen, row, 1, width - 1))
        .collect()
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_sidebar_lists_the_commits_files_as_it_lists_a_reviews() {
    let Some(mend) = start_log(&[]) else {
        return;
    };
    let rows = sidebar_rows(&mend);
    assert_eq!(rows[0], "A docs/topic.md", "{}", mend.screen().text());
    assert_eq!(rows[1], "M src/main.py", "{}", mend.screen().text());
    assert_eq!(rows[2], "");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_panes_show_the_first_file_against_the_first_parent() {
    let Some(mend) = start_log(&[]) else {
        return;
    };
    let repo = mend.repo();
    let screen = mend.screen();
    let top = screen.row_text(0);
    let parent = short(repo, "HEAD^1");
    let commit = short(repo, "HEAD");
    for title in [
        format!("{parent}:docs/topic.md"),
        format!("{commit}:docs/topic.md"),
    ] {
        assert!(top.contains(&title), "{title:?} in {top:?}");
    }
    // The first parent has no such file: the left pane is empty, the right one has it.
    let text = screen.text();
    assert!(text.contains("Work done on a branch."), "{text}");
    let left_rows: Vec<String> = (1..6).map(|row| slice(&screen, row, 31, 71)).collect();
    assert!(
        left_rows.iter().all(|row| !row.contains("Topic")),
        "{left_rows:?}"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_root_commits_left_title_is_empty() {
    let Some(mend) = start_log(&["v0.1"]) else {
        return;
    };
    let screen = mend.screen();
    let top = screen.row_text(0);
    let commit = short(mend.repo(), "v0.1");
    assert!(top.contains("empty"), "{top:?}");
    assert!(top.contains(&format!("{commit}:README.md")), "{top:?}");
    let rows = sidebar_rows(&mend);
    assert_eq!(rows[0], "A README.md", "{}", screen.text());
    assert_eq!(rows[1], "A src/app.py", "{}", screen.text());
    assert!(screen.text().contains("A fixture."), "{}", screen.text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_cursor_is_on_the_first_change_of_the_first_file() {
    let id = id_of(history_repo(), "greet the reader and say so in the guide");
    let Some(mend) = start_log(&[&id]) else {
        return;
    };
    let screen = mend.screen();
    // `docs/guide.md` changes on line 3, which is the third row inside the pane's border.
    let cursor = screen.cursor();
    assert!(cursor.visible, "{}", screen.text());
    assert_eq!(cursor.row, 3, "{}", screen.text());
    assert!(screen.row_text(3).contains("Run `run.sh` to be greeted."));
    assert!(
        status_line(&screen).contains("file 1/2"),
        "{}",
        status_line(&screen)
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_both_panes_are_read_only() {
    let Some(mut mend) = start_log(&[]) else {
        return;
    };
    let before: Vec<String> = (1..20).map(|row| mend.screen().row_text(row)).collect();
    // Click into each pane and type: nothing changes.
    for col in [60, 100] {
        mend.mouse(MouseKind::Down(MouseButton::Left), col, 3);
        mend.mouse(MouseKind::Up(MouseButton::Left), col, 3);
        mend.type_text("zz");
        mend.press("enter");
        mend.press("backspace");
        mend.settle();
    }
    let after: Vec<String> = (1..20).map(|row| mend.screen().row_text(row)).collect();
    assert_eq!(after, before, "{}", mend.screen().text());
    assert!(!mend.screen().text().contains('●'), "no unsaved mark");
}

// AC6

#[test]
#[ignore = "full e2e suite"]
fn ac6_the_status_line_counts_commits_files_and_changes() {
    let Some(mend) = start_log(&[]) else {
        return;
    };
    // 531 commits: the first page of 500 leaves more to load, hence the `+`.
    let line = status_line(&mend.screen());
    assert!(
        line.contains("commit 1/500+ \u{b7} file 1/2 \u{b7} change 1/1"),
        "{line:?}"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_no_plus_once_every_commit_is_loaded() {
    let Some(mend) = start_log(&["HEAD~3.."]) else {
        return;
    };
    let count = git(mend.repo(), &["rev-list", "--count", "HEAD~3..HEAD"]);
    assert_eq!(count, "5");
    let line = status_line(&mend.screen());
    assert!(
        line.contains("commit 1/5 \u{b7} file 1/2 \u{b7} change 1/1"),
        "{line:?}"
    );
    assert!(!line.contains("/5+"), "{line:?}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_a_root_commit_walk_counts_its_one_commit() {
    let Some(mend) = start_log(&["v0.1"]) else {
        return;
    };
    let line = status_line(&mend.screen());
    assert!(
        line.contains("commit 1/1 \u{b7} file 1/2 \u{b7} change 1/1"),
        "{line:?}"
    );
}

/// A renamed file's left title names its old path in the parent, as a review's does (D020); the
/// right title its path in the commit.
#[test]
#[ignore = "full e2e suite"]
fn ac5_a_renamed_files_left_title_names_its_old_path() {
    let id = id_of(history_repo(), "rename the application to main");
    let Some(mend) = start_log(&[&id]) else {
        return;
    };
    let repo = mend.repo();
    let screen = mend.screen();
    let top = screen.row_text(0);
    let parent = short(repo, &format!("{id}^"));
    let commit = short(repo, &id);
    assert!(top.contains(&format!("{parent}:src/app.py")), "{top:?}");
    assert!(top.contains(&format!("{commit}:src/main.py")), "{top:?}");
}

/// A commit that changes no file lists none, and the comparison area says `no changes`, as a
/// review emptied by a refresh does (D051), never `loading…`.
#[test]
#[ignore = "full e2e suite"]
fn ac5_a_commit_without_files_says_no_changes() {
    let term = Term::iterm2().size(120, 40);
    let Some(mut first) = Mend::start_with("clean", term.clone(), Options::new().arg("--log"))
    else {
        return;
    };
    first.quit();
    git(
        first.repo(),
        &[
            "-c",
            "user.name=mend test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "nothing",
        ],
    );
    let mend = first.restart(term);
    let text = mend.screen().text();
    assert!(text.contains("commit 1/"), "{text}");
    assert!(text.contains("no changes"), "{text}");
    assert!(!text.contains("loading"), "{text}");
}
