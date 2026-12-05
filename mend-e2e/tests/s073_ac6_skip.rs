//! S073 AC6: without `MEND_E2E_GALLERY` nothing is drawn and no font is needed; with it and the
//! fonts unavailable the suites pass and one line says the gallery was skipped; the fonts are
//! found by running `python3 scripts/gallery_fonts.py ensure` once per test process, unless
//! `MEND_E2E_FONTS` names a folder holding them (D072, owner Q276).

mod gallery_support;

use std::path::PathBuf;

use gallery_support::*;
use mend_e2e::gallery::{Entry, Gallery, find_fonts};

fn entry() -> Entry<'static> {
    Entry {
        suite: "suite",
        test: "t",
        step: "s",
        profile: "iterm2",
    }
}

fn folder_with(files: &[&str]) -> Scratch {
    let scratch = Scratch::new("fonts");
    for file in files {
        std::fs::write(scratch.0.join(file), b"not a font").unwrap();
    }
    scratch
}

fn is_empty(folder: &std::path::Path) -> bool {
    !folder.exists() || std::fs::read_dir(folder).unwrap().next().is_none()
}

// ---- finding the fonts --------------------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac6_a_fonts_folder_named_by_the_variable_is_used_without_running_ensure() {
    let named = folder_with(&[REGULAR, BOLD]);
    let spy = Spy::default();
    let host = host(&spy, true, Some(&named.0), Err("must not run".into()));
    assert_eq!(find_fonts(&*host.var, &*host.ensure), Ok(named.0.clone()));
    assert_eq!(spy.ensured.get(), 0);
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_a_named_folder_lacking_a_font_falls_back_to_ensure() {
    let named = folder_with(&[REGULAR]);
    let spy = Spy::default();
    let cache = PathBuf::from("/cache/mend-e2e/fonts");
    let host = host(&spy, true, Some(&named.0), Ok(cache.clone()));
    assert_eq!(find_fonts(&*host.var, &*host.ensure), Ok(cache));
    assert_eq!(spy.ensured.get(), 1);
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_without_the_variable_ensure_gives_the_folder() {
    let spy = Spy::default();
    let cache = PathBuf::from("/cache/mend-e2e/fonts");
    let host = host(&spy, true, None, Ok(cache.clone()));
    assert_eq!(find_fonts(&*host.var, &*host.ensure), Ok(cache));
    assert_eq!(spy.ensured.get(), 1);
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_a_failing_ensure_is_an_error_naming_why() {
    let spy = Spy::default();
    let host = host(&spy, true, None, Err("no network".to_string()));
    let error = find_fonts(&*host.var, &*host.ensure).unwrap_err();
    assert!(error.contains("no network"), "{error}");
}

// ---- without the gallery ------------------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac6_without_the_variable_no_picture_is_drawn_and_no_font_is_needed() {
    let folder = Scratch::new("off");
    let target = folder.0.join("e2e-gallery");
    let spy = Spy::default();
    let gallery = Gallery::open(
        target.clone(),
        host(&spy, false, None, Err("must not run".into())),
    );
    assert!(gallery.add(&entry(), &row("abc"), None).is_none());
    assert!(
        gallery
            .add(&entry(), &row("abc"), Some(&row("abd").styled()))
            .is_none()
    );
    assert_eq!(spy.ensured.get(), 0, "no font is looked for");
    assert!(spy.said.borrow().is_empty(), "nothing is said");
    assert!(is_empty(&target), "nothing is written");
}

// ---- with the gallery, without fonts ----------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac6_unavailable_fonts_skip_the_gallery_with_one_line() {
    let folder = Scratch::new("skip");
    let target = folder.0.join("e2e-gallery");
    let spy = Spy::default();
    let gallery = Gallery::open(
        target.clone(),
        host(&spy, true, None, Err("no network".into())),
    );
    assert!(gallery.add(&entry(), &row("abc"), None).is_none());
    assert!(gallery.add(&entry(), &row("abc"), None).is_none());
    assert!(gallery.add(&entry(), &row("abc"), None).is_none());
    let said = spy.said.borrow();
    assert_eq!(said.len(), 1, "one line in all: {said:?}");
    assert!(!said[0].contains('\n'), "a single line: {:?}", said[0]);
    let line = said[0].to_lowercase();
    assert!(
        line.contains("gallery") && line.contains("skipped"),
        "{line}"
    );
    assert!(is_empty(&target), "no picture, no index");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_ensure_is_run_once_however_many_snapshots_follow() {
    let spy = Spy::default();
    let folder = Scratch::new("once");
    let gallery = Gallery::open(
        folder.0.join("g"),
        host(&spy, true, None, Err("offline".into())),
    );
    for _ in 0..4 {
        gallery.add(&entry(), &row("a"), None);
    }
    assert_eq!(spy.ensured.get(), 1);
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_files_that_are_not_fonts_also_skip_the_gallery_with_one_line() {
    let named = folder_with(&[REGULAR, BOLD]);
    let folder = Scratch::new("broken");
    let target = folder.0.join("e2e-gallery");
    let spy = Spy::default();
    let gallery = Gallery::open(
        target.clone(),
        host(&spy, true, Some(&named.0), Err("x".into())),
    );
    assert!(gallery.add(&entry(), &row("abc"), None).is_none());
    assert!(gallery.add(&entry(), &row("abc"), None).is_none());
    assert_eq!(spy.said.borrow().len(), 1);
    assert!(is_empty(&target));
}

// ---- with the fonts ---------------------------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac6_ensure_is_run_once_per_process_when_it_finds_the_fonts() {
    let dir = crate::need_fonts!();
    let spy = Spy::default();
    let folder = Scratch::new("found");
    let gallery = Gallery::open(folder.0.join("g"), host(&spy, true, None, Ok(dir)));
    assert!(gallery.add(&entry(), &row("a"), None).is_some());
    assert!(gallery.add(&entry(), &row("b"), None).is_some());
    assert_eq!(spy.ensured.get(), 1);
    assert!(spy.said.borrow().is_empty());
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_the_fonts_variable_makes_ensure_unnecessary() {
    let dir = crate::need_fonts!();
    let spy = Spy::default();
    let folder = Scratch::new("var");
    let gallery = Gallery::open(folder.0.join("g"), working_host(&spy, &dir));
    assert!(gallery.add(&entry(), &row("a"), None).is_some());
    assert_eq!(spy.ensured.get(), 0);
}
