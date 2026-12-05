//! S086 AC8 on screen: the review keys work in history mode as in a review, and editing keys,
//! `save`, `take-change` and `put-change` do nothing in its read-only panes (D076).
//!
//! `mend --log` on the `history` fixture in `iterm2` at 120 x 40, meld keymap. The first commit
//! is the merge of `topic`: against its first parent it adds `docs/topic.md` (`# Topic`, a blank
//! line, `Work done on a branch.`, three lines with the cursor on the first) and changes
//! `src/main.py`. The right pane starts focused, its cursor on row 1 of the screen, the first
//! line of the file.

mod common;
mod log_support;

use std::time::{Duration, Instant};

use log_support::{focused_are, right_title, short, status_line};
use mend_e2e::{Mend, Options, Term};

fn start() -> Option<Mend> {
    Mend::start_with(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log"),
    )
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_next_file_and_previous_file_move_through_the_files_of_the_commit() {
    let Some(mut mend) = start() else {
        return;
    };
    let id = short(mend.repo(), "HEAD");
    assert!(right_title(&mend.screen()).contains(&format!("{id}:docs/topic.md")));
    mend.press("alt+shift+down");
    mend.wait_for(|screen| right_title(screen).contains(&format!("{id}:src/main.py")));
    assert!(status_line(&mend.screen()).contains("file 2/2"));
    mend.press("alt+shift+down");
    mend.wait_for(|screen| status_line(screen).contains("last file"));
    mend.press("alt+shift+up");
    mend.wait_for(|screen| right_title(screen).contains(&format!("{id}:docs/topic.md")));
    // The commit did not change.
    assert!(status_line(&mend.screen()).contains("commit 1/500+"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_next_change_and_previous_change_move_between_the_changes_of_a_file() {
    let Some(mut mend) = start() else {
        return;
    };
    // `docs/topic.md` is one change: the first, which is the last.
    mend.press("alt+down");
    mend.wait_for(|screen| status_line(screen).contains("last change"));
    mend.press("alt+up");
    mend.wait_for(|screen| status_line(screen).contains("first change"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_find_moves_the_cursor_to_a_match() {
    let Some(mut mend) = start() else {
        return;
    };
    assert_eq!(mend.screen().cursor().row, 1);
    mend.press("ctrl+f");
    mend.type_text("branch");
    mend.press("enter");
    mend.settle();
    mend.press("esc");
    // `Work done on a branch.` is the third line of the file, on row 3 of the screen.
    mend.wait_for(|screen| screen.cursor().row == 3);
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_copy_copies_from_the_commits_pane() {
    let Some(mut mend) = start() else {
        return;
    };
    mend.press("ctrl+a");
    mend.press("ctrl+c");
    // The copy shows nothing on the screen: the clipboard is read until it holds it.
    let deadline = Instant::now() + Duration::from_secs(10);
    while mend.clipboard().is_empty() && Instant::now() < deadline {
        mend.settle();
    }
    let copied = mend.clipboard();
    assert_eq!(
        copied.last().map(String::as_str),
        Some("# Topic\n\nWork done on a branch.\n"),
        "{copied:?}"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_show_keys_opens_the_overlay_with_the_commit_list_focused() {
    let Some(mut mend) = start() else {
        return;
    };
    mend.press("ctrl+o ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["list"]));
    mend.press("ctrl+p");
    mend.wait_for_text("Changes");
    mend.press("esc");
    mend.wait_for_gone("Changes");
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_the_sidebar_keys_work_in_the_sidebar() {
    let Some(mut mend) = start() else {
        return;
    };
    let id = short(mend.repo(), "HEAD");
    mend.press("ctrl+o");
    mend.press("down");
    mend.press("enter");
    mend.wait_for(|screen| right_title(screen).contains(&format!("{id}:src/main.py")));
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_editing_keys_save_take_and_put_do_nothing_in_the_read_only_panes() {
    let Some(mut mend) = start() else {
        return;
    };
    // The panes: the 26 rows above the navigator. The status line may say why nothing changed.
    let panes = |mend: &Mend| -> Vec<String> {
        let screen = mend.screen();
        (0..26).map(|row| screen.row_text(row)).collect()
    };
    let before = panes(&mend);
    mend.type_text("xyz");
    mend.press("backspace");
    mend.press("enter");
    mend.press("ctrl+x");
    mend.press("ctrl+v");
    mend.press("alt+shift+right");
    // A key that visibly acts, pressed after them: once it has, they have been handled.
    mend.press("ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["sidebar"]));
    assert_eq!(panes(&mend), before);
    assert!(!mend.screen().text().contains('●'));
    mend.press("ctrl+o ctrl+o ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["left"]));
    // The left pane.
    mend.press("alt+right");
    mend.press("ctrl+o");
    mend.wait_for(|screen| focused_are(screen, &["right"]));
    assert!(!mend.screen().text().contains('●'));
    mend.press("ctrl+s");
    mend.wait_for(|screen| status_line(screen).contains("read-only: commit"));
}
