//! S095 AC6: filming the same scene twice on the same fixture writes byte-identical GIFs (D078).

mod common;
mod film_support;
mod gallery_support;

use common::start;
use film_support::*;
use gallery_support::Scratch;
use mend_e2e::Term;
use mend_e2e::film::{Step, play};

fn scene() -> Vec<Step> {
    vec![
        Step::press("alt+down", "next change", "review the changes", 800),
        Step::press("alt+shift+down", "next file", "review the changes", 1200),
        Step::type_text("zzone zztwo", "reword it", 900),
    ]
}

fn film_once(dir: &std::path::Path, out: &std::path::Path) {
    let mut mend = start!(Term::iterm2());
    let mut film = film(dir, "iterm2");
    play(&mut mend, &scene(), Some(&mut film));
    assert_eq!(film.frames().len(), 4);
    film.write(out).expect("the GIF is written");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_the_same_scene_filmed_twice_gives_the_same_bytes() {
    let dir = film_fonts!();
    let scratch = Scratch::new("twice");
    let (first, second) = (scratch.0.join("one.gif"), scratch.0.join("two.gif"));
    film_once(&dir, &first);
    film_once(&dir, &second);
    let (a, b) = (
        std::fs::read(&first).unwrap(),
        std::fs::read(&second).unwrap(),
    );
    assert!(!a.is_empty());
    assert!(
        a == b,
        "the two GIFs differ ({} and {} bytes)",
        a.len(),
        b.len()
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_writing_the_same_film_twice_gives_the_same_bytes() {
    let dir = film_fonts!();
    let scratch = Scratch::new("rewrite");
    let mut mend = start!(Term::iterm2());
    let mut film = film(&dir, "iterm2");
    play(&mut mend, &scene(), Some(&mut film));
    let (first, second) = (scratch.0.join("one.gif"), scratch.0.join("two.gif"));
    film.write(&first).unwrap();
    film.write(&second).unwrap();
    assert_eq!(
        std::fs::read(&first).unwrap(),
        std::fs::read(&second).unwrap()
    );
}
