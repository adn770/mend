//! S087 AC1 and AC2 on screen: `toggle-history` switches between a review and the history, each
//! view keeping its place (D076).
//!
//! iterm2 at 120 x 40, meld keymap (`ctrl+n`; `g l` under `--keymap vim`). The `modified`
//! fixture is a review of `notes.txt` and `src/app.py` against `HEAD`, whose only commit is the
//! root `add notes and app`; the `history` fixture's tip is the merge `Merge branch 'topic'`,
//! its third commit `greet the topic`, and its working tree is clean.

mod common;
mod log_support;

use common::start_with;
use log_support::{
    Navigator, above_status, focus_of, id_of, is_history, right_title, short, sidebar_rows,
    sidebar_width, status_line,
};
use mend_e2e::{Options, Term};

fn term() -> Term {
    Term::iterm2().size(120, 40)
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_toggle_history_opens_the_history_from_head_on_its_first_commit() {
    let mut mend = start_with!("modified", term(), Options::new());
    mend.press("ctrl+n");
    // The root commit's files against the empty tree, once they have loaded.
    let id = short(mend.repo(), "HEAD");
    let title = format!("{id}:notes.txt");
    mend.wait_for(|screen| is_history(screen) && right_title(screen).contains(&title));
    let screen = mend.screen();
    let nav = Navigator::find(&screen, sidebar_width(&screen));
    assert_eq!(
        nav.list(&screen)[0],
        "add notes and app",
        "{}",
        screen.text()
    );
    assert!(
        status_line(&screen).contains("commit 1/1"),
        "{}",
        status_line(&screen)
    );
    assert!(right_title(&screen).contains(&title));
    assert_eq!(sidebar_rows(&screen)[0], "A notes.txt", "{}", screen.text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_toggle_history_again_returns_to_the_review_as_it_was() {
    let mut mend = start_with!("modified", term(), Options::new());
    // A place to keep: the second file, the cursor moved, the focus on the left pane.
    mend.press("alt+shift+down");
    mend.wait_for_text("file 2/2");
    mend.press("ctrl+o");
    mend.press("ctrl+o");
    mend.wait_for(|screen| focus_of(screen).is_some_and(|f| f == ["left"]));
    mend.press("down");
    mend.settle();
    let before = mend.screen();
    mend.press("ctrl+n");
    mend.wait_for(is_history);
    mend.press("ctrl+n");
    mend.wait_for(|screen| !is_history(screen));
    mend.settle();
    let after = mend.screen();
    assert_eq!(above_status(&after), above_status(&before));
    assert_eq!(status_line(&after), status_line(&before));
    assert_eq!(after.cursor(), before.cursor());
    assert_eq!(focus_of(&after), focus_of(&before));
    assert_eq!(focus_of(&after), Some(vec!["left"]));
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_reviews_scroll_and_a_hidden_sidebar_come_back() {
    let mut mend = start_with!("large-file", term(), Options::new());
    mend.press("ctrl+b");
    mend.press("pagedown");
    mend.press("pagedown");
    mend.settle();
    let before = mend.screen();
    assert!(before.cursor().row > 0);
    mend.press("ctrl+n");
    mend.wait_for(is_history);
    mend.press("ctrl+n");
    mend.wait_for(|screen| !is_history(screen));
    mend.settle();
    let after = mend.screen();
    assert_eq!(above_status(&after), above_status(&before));
    assert_eq!(after.cursor(), before.cursor());
    assert_eq!(focus_of(&after), focus_of(&before));
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_history_walks_with_the_reviews_paths() {
    let options = Options::new().arg("--").arg("notes.txt");
    let mut mend = start_with!("modified", term(), options);
    mend.press("ctrl+n");
    mend.wait_for(is_history);
    let screen = mend.screen();
    let rows = sidebar_rows(&screen);
    assert_eq!(rows[0], "A notes.txt", "{}", screen.text());
    assert_eq!(
        rows[1],
        "",
        "src/app.py is outside the paths: {}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_vim_keymap_toggles_with_g_l() {
    let options = Options::new().arg("--keymap").arg("vim");
    let mut mend = start_with!("modified", term(), options);
    mend.press("g l");
    mend.wait_for(is_history);
    mend.press("g l");
    mend.wait_for(|screen| !is_history(screen));
    assert!(mend.screen().text().contains("file 1/2"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_toggle_history_in_a_log_session_opens_the_default_review() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    // The review is `HEAD` against the working tree: change a file after the start.
    std::fs::write(mend.repo().join("README.md"), "# history\n\nedited here\n")
        .expect("the file is written");
    mend.press("ctrl+n");
    mend.wait_for(|screen| !is_history(screen));
    mend.wait_for_text("edited here");
    let screen = mend.screen();
    assert_eq!(sidebar_rows(&screen)[0], "M README.md", "{}", screen.text());
    assert!(screen.row_text(0).contains("HEAD:README.md"));
    assert!(screen.row_text(0).contains("working tree"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_review_has_the_sessions_paths() {
    let options = Options::new().arg("--log").arg("--").arg("README.md");
    let mut mend = start_with!("history", term(), options);
    std::fs::write(mend.repo().join("README.md"), "# history\n\nedited here\n")
        .expect("the file is written");
    std::fs::write(mend.repo().join("src/main.py"), "print('elsewhere')\n")
        .expect("the file is written");
    mend.press("ctrl+n");
    mend.wait_for_text("edited here");
    let rows = sidebar_rows(&mend.screen());
    assert_eq!(rows[0], "M README.md");
    assert_eq!(rows[1], "", "{}", mend.screen().text());
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_toggle_history_again_returns_to_the_history_as_it_was() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    mend.press("ctrl+o ctrl+o");
    mend.press("down down");
    mend.wait_for(|screen| status_line(screen).contains("commit 3/500+"));
    // The selected commit's files, once they have loaded.
    let third = short(mend.repo(), &id_of(mend.repo(), "greet the topic"));
    mend.wait_for(|screen| {
        right_title(screen).contains(&format!("{third}:src/main.py"))
            && sidebar_rows(screen)[0] == "M src/main.py"
    });
    mend.press("ctrl+o");
    mend.wait_for(|screen| focus_of(screen).is_some_and(|f| f == ["message"]));
    mend.settle();
    let before = mend.screen();
    assert_eq!(
        focus_of(&before),
        Some(vec!["message"]),
        "{}",
        before.text()
    );
    mend.press("ctrl+n");
    mend.wait_for(|screen| !is_history(screen));
    mend.press("ctrl+n");
    mend.wait_for(is_history);
    mend.settle();
    let after = mend.screen();
    assert_eq!(above_status(&after), above_status(&before));
    assert_eq!(status_line(&after), status_line(&before));
    assert_eq!(after.cursor(), before.cursor());
    assert_eq!(focus_of(&after), Some(vec!["message"]));
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_review_with_no_changes_shows_its_empty_state_and_mend_goes_on() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    // The working tree of the fixture is clean.
    mend.press("ctrl+n");
    mend.wait_for(|screen| !is_history(screen));
    mend.wait_for_text("no changes");
    // Not ended: the key goes back to the history.
    mend.press("ctrl+n");
    mend.wait_for(is_history);
    let screen = mend.screen();
    assert!(
        status_line(&screen).contains("commit 1/500+"),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_cursor_in_the_historys_pane_comes_back() {
    let mut mend = start_with!("history", term(), Options::new().arg("--log"));
    mend.press("ctrl+o ctrl+o");
    mend.press("down down");
    let third = short(mend.repo(), &id_of(mend.repo(), "greet the topic"));
    mend.wait_for(|screen| {
        right_title(screen).contains(&format!("{third}:src/main.py"))
            && sidebar_rows(screen)[0] == "M src/main.py"
    });
    // `enter` in the commit list moves focus to the right pane, where the cursor moves down.
    mend.press("enter");
    mend.wait_for(|screen| focus_of(screen).is_some_and(|f| f == ["right"]));
    mend.settle();
    let start = mend.screen().cursor();
    mend.press("down");
    mend.wait_for(|screen| screen.cursor() != start);
    mend.settle();
    let before = mend.screen();
    mend.press("ctrl+n");
    mend.wait_for(|screen| !is_history(screen));
    mend.press("ctrl+n");
    mend.wait_for(is_history);
    mend.settle();
    let after = mend.screen();
    assert_eq!(after.cursor(), before.cursor());
    assert_eq!(above_status(&after), above_status(&before));
    assert_eq!(status_line(&after), status_line(&before));
    assert_eq!(focus_of(&after), Some(vec!["right"]));
}
