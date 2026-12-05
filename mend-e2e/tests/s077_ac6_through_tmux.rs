//! S077 AC6: the calls of the harness work through tmux as in the plain profile; the screen is
//! tmux's, holding mend's (D072, D074).

mod common;

use common::{start, tmux_term, try_tmux};
use mend_e2e::{MouseButton, MouseKind, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac6_the_screen_is_tmuxs_and_holds_mends() {
    let mend = start!(tmux_term());
    let screen = mend.screen();
    assert_eq!(screen.size(), (120, 40));
    assert!(screen.modes().alt_screen, "tmux's own alternate screen");
    // tmux keeps the last row for its status line; mend's status is the row above.
    assert!(
        screen.row_text(38).contains("file 1/2"),
        "{}",
        screen.text()
    );
    assert!(
        !screen.row_text(39).contains("file 1/2"),
        "{}",
        screen.text()
    );
    assert!(
        screen.row_text(1).contains("M notes.txt"),
        "{}",
        screen.text()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_press_reaches_mend() {
    let mut mend = start!(tmux_term());
    mend.press("alt+down");
    mend.wait_for_text("change 2/3");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_type_text_reaches_mend() {
    let mut mend = start!(tmux_term());
    mend.press("ctrl+f");
    mend.wait_for_text("find:");
    mend.type_text("héllo wörld");
    mend.wait_for_text("find: héllo wörld");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_paste_reaches_mend_as_a_paste() {
    let mut mend = start!(tmux_term());
    assert!(
        mend.screen().modes().bracketed_paste,
        "tmux asks the outer terminal"
    );
    mend.paste("zz pasted");
    mend.wait_for_text("zz pasted");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_mouse_reaches_mend() {
    // The second row of the sidebar lists src/app.py.
    let mut mend = start!(tmux_term());
    assert!(mend.screen().modes().mouse_reporting);
    mend.mouse(MouseKind::Down(MouseButton::Left), 3, 2);
    mend.mouse(MouseKind::Up(MouseButton::Left), 3, 2);
    mend.wait_for_text("file 2/2");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_resize_resizes_tmux_and_mend_redraws() {
    let mut mend = start!(tmux_term());
    mend.resize(100, 30);
    mend.wait_for(|screen| screen.size() == (100, 30) && screen.row_text(28).contains("file 1/2"));
    assert!(!mend.screen().row_text(29).contains("file 1/2"));
    mend.resize(120, 40);
    mend.wait_for(|screen| screen.size() == (120, 40) && screen.row_text(38).contains("file 1/2"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_wait_for_text_and_gone_work() {
    let mut mend = start!(tmux_term());
    mend.press("ctrl+f");
    mend.wait_for_text("find:");
    assert!(mend.screen().text().contains("find:"));
    mend.press("esc");
    mend.wait_for_gone("find:");
    assert!(!mend.screen().text().contains("find:"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_wait_for_a_predicate_works() {
    let mut mend = start!(tmux_term());
    mend.press("alt+down");
    mend.wait_for(|screen| screen.row_text(38).contains("change 2/3"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_the_same_keys_give_the_same_text_as_in_the_plain_profile() {
    // mend gets one row fewer in tmux, whose status line takes the last row.
    let mut plain = start!(Term::iterm2().size(120, 39));
    let mut through = start!(tmux_term());
    for mend in [&mut plain, &mut through] {
        mend.press("alt+down");
        mend.press("alt+down");
        mend.wait_for_text("change 3/3");
    }
    // mend's screen is the same in both, with tmux's status line below it.
    let (plain, through) = (plain.screen(), through.screen());
    for row in 0..39 {
        assert_eq!(plain.row_text(row), through.row_text(row), "row {row}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_quit_ends_mend_and_the_session() {
    let mut mend = start!(tmux_term());
    let exit = mend.quit();
    assert_eq!(exit.code, 0, "{}", exit.stderr);
    assert_eq!(
        try_tmux(&mend, &["has-session"]),
        None,
        "the session is gone"
    );
}
