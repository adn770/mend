//! S095 AC1: a scene is a list of steps, each an action (a key or chord, text to type, a wait for
//! text), the scene line, the key caption and a duration in milliseconds; playing runs every
//! action on a running session and waits, after each, for the screen to settle (D078).
//!
//! The `modified` fixture at 120 x 40: `notes.txt` has three changes and `src/app.py` one; the
//! status line says `change 1/3` at first and `file 1/2`.

mod common;

use common::start;
use mend_e2e::Term;
use mend_e2e::film::{Action, Step, play};

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_step_holds_its_action_scene_line_caption_and_duration() {
    let step = Step::press("alt+down", "next change", "review the changes", 1500);
    assert_eq!(step.action, Action::Press("alt+down".to_string()));
    assert_eq!(step.scene, "review the changes");
    assert_eq!(step.caption, "⌥↓  next change");
    assert_eq!(step.millis, 1500);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_typing_step_holds_the_text_to_type() {
    let step = Step::type_text("reworded comment", "edit in place", 900);
    assert_eq!(step.action, Action::Type("reworded comment".to_string()));
    assert_eq!(step.scene, "edit in place");
    assert_eq!(step.millis, 900);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_waiting_step_holds_the_text_to_wait_for_and_its_own_caption() {
    let step = Step::wait_for("file 2/2", "walk the files", "(next file)", 400);
    assert_eq!(step.action, Action::WaitFor("file 2/2".to_string()));
    assert_eq!(step.scene, "walk the files");
    assert_eq!(step.caption, "(next file)");
    assert_eq!(step.millis, 400);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_playing_a_scene_runs_its_key_actions_in_order() {
    let mut mend = start!(Term::iterm2());
    let steps = [
        Step::press("alt+down", "next change", "review", 100),
        Step::press("alt+down", "next change", "review", 100),
    ];
    play(&mut mend, &steps, None);
    assert!(mend.screen().text().contains("change 3/3"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_the_screen_has_settled_when_a_step_ends() {
    let mut mend = start!(Term::iterm2());
    play(
        &mut mend,
        &[Step::press("alt+down", "next change", "review", 100)],
        None,
    );
    // No wait of the test's own: the step already waited for the screen to settle.
    let text = mend.screen().text();
    assert!(text.contains("change 2/3"), "{text}");
    assert_eq!(mend.screen().cursor().row, 10);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_typing_step_types_its_text_and_waits_for_it_to_settle() {
    let mut mend = start!(Term::iterm2());
    play(
        &mut mend,
        &[Step::type_text("zzalpha zzbeta", "edit", 100)],
        None,
    );
    let text = mend.screen().text();
    assert!(text.contains("zzalpha zzbeta"), "{text}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_waiting_step_waits_for_the_text_on_screen() {
    let mut mend = start!(Term::iterm2());
    mend.press("alt+shift+down");
    play(
        &mut mend,
        &[Step::wait_for("file 2/2", "walk", "", 100)],
        None,
    );
    assert!(mend.screen().text().contains("file 2/2"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_a_waiting_step_whose_text_never_comes_fails_as_a_wait_does() {
    let mut mend = start!(Term::iterm2());
    mend.set_timeout(std::time::Duration::from_millis(300));
    let steps = [Step::wait_for("no such text", "walk", "", 100)];
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        play(&mut mend, &steps, None)
    }));
    assert!(result.is_err(), "the wait must time out");
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_steps_of_different_kinds_play_in_one_scene() {
    let mut mend = start!(Term::iterm2());
    let steps = [
        Step::press("alt+shift+down", "next file", "walk", 100),
        Step::wait_for("file 2/2", "walk", "", 100),
        Step::press("alt+shift+up", "previous file", "walk", 100),
        Step::wait_for("file 1/2", "walk", "", 100),
    ];
    play(&mut mend, &steps, None);
    assert!(mend.screen().text().contains("file 1/2"));
}
