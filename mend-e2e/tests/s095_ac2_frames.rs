//! S095 AC2: filming adds one frame per step after its action has settled, held for the step's
//! duration; a step that types text adds one frame per word, each held 250 ms except the last,
//! which holds the step's duration; playing without filming adds no frame and writes nothing
//! (D078, owner Q337).

mod common;
mod film_support;

use std::path::{Path, PathBuf};

use common::start;
use film_support::*;
use mend_e2e::Term;
use mend_e2e::film::{Step, play};

fn press(keys: &str, millis: u32) -> Step {
    Step::press(keys, "a key", "a scene", millis)
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_every_step_adds_one_frame_held_for_its_duration() {
    let dir = film_fonts!();
    let mut mend = start!(Term::iterm2());
    let mut film = film(&dir, "iterm2");
    let steps = [
        press("alt+down", 700),
        press("alt+down", 1200),
        press("alt+up", 300),
    ];
    play(&mut mend, &steps, Some(&mut film));
    let held: Vec<u32> = film.frames().iter().map(|f| f.millis()).collect();
    assert_eq!(held, [700, 1200, 300]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_frame_shows_the_screen_after_the_action_has_settled() {
    let dir = film_fonts!();
    let fonts = load(&dir);
    let mut mend = start!(Term::iterm2());
    let mut film = film(&dir, "iterm2");
    play(&mut mend, &[press("alt+down", 500)], Some(&mut film));
    let [frame] = film.frames() else {
        panic!("one frame expected, got {}", film.frames().len());
    };
    // The screen after the step is the one the frame shows, cursor included.
    let expected = gallery_picture(&mend.screen(), &fonts, "iterm2");
    assert_eq!(first_difference(frame.picture(), &expected), None);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_waiting_step_adds_a_frame_too() {
    let dir = film_fonts!();
    let mut mend = start!(Term::iterm2());
    let mut film = film(&dir, "iterm2");
    mend.press("alt+shift+down");
    play(
        &mut mend,
        &[Step::wait_for("file 2/2", "walk", "waiting", 450)],
        Some(&mut film),
    );
    let held: Vec<u32> = film.frames().iter().map(|f| f.millis()).collect();
    assert_eq!(held, [450]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_typing_step_adds_one_frame_per_word() {
    let dir = film_fonts!();
    let mut mend = start!(Term::iterm2());
    let mut film = film(&dir, "iterm2");
    let steps = [Step::type_text("zzone zztwo zzthree", "edit", 900)];
    play(&mut mend, &steps, Some(&mut film));
    assert_eq!(film.frames().len(), 3);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_last_frame_of_a_typing_step_holds_the_steps_duration() {
    let dir = film_fonts!();
    let mut mend = start!(Term::iterm2());
    let mut film = film(&dir, "iterm2");
    let steps = [Step::type_text("zzone zztwo zzthree", "edit", 900)];
    play(&mut mend, &steps, Some(&mut film));
    assert_eq!(film.frames().last().map(|f| f.millis()), Some(900));
}

/// How long each frame of a scene of `steps` holds, in milliseconds, or `None` without fonts.
fn holds(steps: &[Step]) -> Option<Vec<u32>> {
    let dir = film_support::fonts_dir()?;
    let mut mend = mend_e2e::Mend::start("modified", Term::iterm2())?;
    let mut film = film(&dir, "iterm2");
    play(&mut mend, steps, Some(&mut film));
    Some(film.frames().iter().map(|f| f.millis()).collect())
}

/// The holds of `steps`, or ends the test with a note when `MEND_E2E_FONTS` is unset.
macro_rules! holds {
    ($steps:expr) => {
        match holds($steps) {
            Some(held) => held,
            None => {
                eprintln!("MEND_E2E_FONTS is unset or the profile is missing: test skipped");
                return;
            }
        }
    };
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_word_frames_before_the_last_hold_250_ms() {
    let held = holds!(&[Step::type_text("zzone zztwo zzthree", "edit", 900)]);
    assert_eq!(held, [250, 250, 900]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_the_word_frames_hold_250_ms_even_when_the_step_is_shorter() {
    let held = holds!(&[Step::type_text("zzone zztwo zzthree", "edit", 100)]);
    assert_eq!(held, [250, 250, 100]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_a_one_word_typing_step_adds_one_frame_held_for_its_duration() {
    let held = holds!(&[Step::type_text("one", "edit", 600)]);
    assert_eq!(held, [600]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_blanks_around_and_between_words_add_no_frame() {
    let held = holds!(&[Step::type_text("  a  b  ", "edit", 600)]);
    assert_eq!(held, [250, 600]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_typing_an_empty_text_adds_one_frame_held_for_its_duration() {
    let held = holds!(&[Step::type_text("", "edit", 600)]);
    assert_eq!(held, [600]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_each_word_of_a_typing_step_shows_more_typed_text() {
    let dir = film_fonts!();
    let fonts = load(&dir);
    let mut mend = start!(Term::iterm2());
    let mut film = film(&dir, "iterm2");
    let steps = [
        press("alt+down", 400),
        Step::type_text("zzone zztwo zzthree", "edit", 900),
    ];
    play(&mut mend, &steps, Some(&mut film));
    let frames = film.frames();
    assert_eq!(frames.len(), 4, "one for the key, three for the words");
    let terminal = |i: usize| rows_of(frames[i].picture(), 0, 40 * H);
    for pair in [(0, 1), (1, 2), (2, 3)] {
        assert_ne!(terminal(pair.0), terminal(pair.1), "frames {pair:?} differ");
    }
    // The last word's frame is the screen once the whole text is typed.
    let expected = gallery_picture(&mend.screen(), &fonts, "iterm2");
    assert_eq!(first_difference(frames[3].picture(), &expected), None);
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_playing_without_a_film_adds_no_frame() {
    let dir = film_fonts!();
    let mut mend = start!(Term::iterm2());
    let mut film = film(&dir, "iterm2");
    play(&mut mend, &[press("alt+down", 700)], None);
    assert!(film.frames().is_empty());
    // The same film still films the next scene from its first frame.
    play(&mut mend, &[press("alt+down", 300)], Some(&mut film));
    assert_eq!(film.frames().len(), 1);
}

/// Every path under `dir`, recursively, sorted.
fn tree(dir: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            if path.is_dir() {
                pending.push(path.clone());
            }
            paths.push(path);
        }
    }
    paths.sort();
    paths
}

#[test]
#[ignore = "full e2e suite"]
fn ac2_playing_without_a_film_writes_nothing() {
    // No fonts are needed: playing without filming must not reach for them.
    let mut mend = start!(Term::iterm2());
    let here = std::env::current_dir().expect("the working folder");
    let watched = [here, mend.repo().to_path_buf(), mend.tmpdir().to_path_buf()];
    let before: Vec<Vec<PathBuf>> = watched.iter().map(|dir| tree(dir)).collect();
    let steps = [
        press("alt+down", 700),
        Step::type_text("zzone zztwo", "edit", 300),
    ];
    play(&mut mend, &steps, None);
    for (dir, before) in watched.iter().zip(before) {
        assert_eq!(tree(dir), before, "{} changed", dir.display());
    }
}
