//! S095 AC7: when the fonts are missing, filming fails with the gallery's message naming
//! `python3 scripts/gallery_fonts.py ensure`; playing without filming does not need the fonts
//! (D078).

mod common;
mod film_support;
mod gallery_support;

use common::start;
use film_support::film_fonts;
use gallery_support::{Spy, host};
use mend_e2e::Term;
use mend_e2e::film::{Film, Step, play};

#[test]
#[ignore = "full e2e suite"]
fn ac7_filming_without_the_fonts_fails_naming_why_and_the_font_script() {
    let spy = Spy::default();
    let missing = host(&spy, false, None, Err("no network".to_string()));
    let error = Film::open(&missing, "iterm2")
        .err()
        .expect("filming must fail");
    assert!(error.contains("no network"), "{error}");
    assert!(
        error.contains("python3 scripts/gallery_fonts.py ensure"),
        "{error}"
    );
    assert_eq!(spy.ensured.get(), 1, "the font script was asked once");
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_filming_does_not_need_the_gallery_switched_on() {
    // The variable that switches the gallery on says nothing about films: with fonts found, a
    // film opens whether it is set or not.
    let dir = film_fonts!();
    let spy = Spy::default();
    let off = host(&spy, false, Some(&dir), Err("must not run".to_string()));
    assert!(Film::open(&off, "iterm2").is_ok());
    assert_eq!(spy.ensured.get(), 0);
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_playing_without_filming_needs_no_fonts() {
    let spy = Spy::default();
    // A host with no fonts anywhere: nothing of it may be asked while only playing.
    let _missing = host(&spy, false, None, Err("must not run".to_string()));
    let mut mend = start!(Term::iterm2());
    play(
        &mut mend,
        &[Step::press("alt+down", "next change", "review", 500)],
        None,
    );
    assert!(mend.screen().text().contains("change 2/3"));
    assert_eq!(spy.ensured.get(), 0);
}
