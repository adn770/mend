//! S073 AC5: each picture has a metadata file beside it, `snapshot!` rebuilds
//! `target/e2e-gallery/index.html` from those files, and a snapshot that differs from the stored
//! one shows old and new side by side with the changed cells outlined (D072, owner Q276).
//!
//! The spellings the story leaves open are pinned here (the test writer's choice): the files of
//! an entry are `<suite>__<test>__<step>.png`, `<suite>__<test>__<step>.meta` (lines
//! `key = value`: `suite`, `test`, `step`, `size` as `COLUMNSxROWS`, `profile`) and, for the
//! stored screen, `<suite>__<test>__<step>.old.png`, the suite being the test file's module as
//! insta names its snapshot files; the index names a picture as `src="<file>"` and gives the old
//! one before the new one.

mod gallery_support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gallery_support::*;
use mend_e2e::Attrs;
use mend_e2e::gallery::{
    CELL_HEIGHT as H, CELL_WIDTH as W, Entry, Gallery, changed_cells, default_folder,
};

fn entry<'a>(test: &'a str, step: &'a str) -> Entry<'a> {
    Entry {
        suite: "suite",
        test,
        step,
        profile: "iterm2",
    }
}

fn meta(path: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn gallery(dir: &Path, folder: &Scratch, spy: &Spy) -> Gallery {
    Gallery::open(folder.0.join("e2e-gallery"), working_host(spy, dir))
}

// ---- which cells changed ----------------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_changed_cells_are_those_whose_look_differs() {
    let old = snap(&row("abc"));
    let new = snap(&row("axc"));
    assert_eq!(changed_cells(&old, &new), vec![(1, 0)]);
    assert_eq!(changed_cells(&old, &old), vec![]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_colour_or_attribute_change_is_a_change() {
    let base = vec![plain('a'), plain('b'), plain('c'), plain('d')];
    let mut other = base.clone();
    other[1] = cell('b', (255, 0, 0), (0, 0, 0), Attrs::default());
    other[2] = cell('c', (255, 255, 255), (0, 0, 255), Attrs::default());
    other[3] = cell(
        'd',
        (255, 255, 255),
        (0, 0, 0),
        Attrs {
            bold: true,
            ..Attrs::default()
        },
    );
    let changed = changed_cells(&snap(&screen(4, base)), &snap(&screen(4, other)));
    assert_eq!(changed, vec![(1, 0), (2, 0), (3, 0)]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_changed_cells_come_row_by_row() {
    let old = snap(&screen(
        2,
        vec![plain('a'), plain('b'), plain('c'), plain('d')],
    ));
    let new = snap(&screen(
        2,
        vec![plain('a'), plain('x'), plain('y'), plain('d')],
    ));
    assert_eq!(changed_cells(&old, &new), vec![(1, 0), (0, 1)]);
}

// ---- where the gallery lives ------------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_gallery_is_gathered_in_target_e2e_gallery() {
    // Cargo gives integration tests `CARGO_TARGET_TMPDIR`, `<target>/tmp`, whatever `--target`.
    assert_eq!(
        default_folder(Some("/work/mend/target/tmp")),
        Ok(PathBuf::from("/work/mend/target/e2e-gallery"))
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_without_cargos_folder_the_gallery_is_beside_the_target_folders_tag() {
    // The target folder is the one holding cargo's `CACHEDIR.TAG`, above the test executable.
    let folder = default_folder(None).expect("a target folder above the test executable");
    let target = folder.parent().expect("a parent");
    assert!(folder.ends_with("e2e-gallery"), "{}", folder.display());
    assert!(
        target.join("CACHEDIR.TAG").is_file(),
        "{}",
        target.display()
    );
    let exe = std::env::current_exe().unwrap();
    assert!(exe.starts_with(target), "{}", exe.display());
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_two_suites_with_the_same_test_and_step_keep_their_own_pictures() {
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("suites"), Spy::default());
    let gallery = gallery(&dir, &folder, &spy);
    let one = Entry {
        suite: "suite_one",
        ..entry("ac1_same", "start")
    };
    let two = Entry {
        suite: "suite_two",
        ..entry("ac1_same", "start")
    };
    let first = gallery
        .add(&one, &row("a"), Some(&row("b").styled()))
        .unwrap();
    let second = gallery.add(&two, &row("c"), None).unwrap();
    assert_ne!(first.picture, second.picture);
    assert!(first.picture.is_file() && second.picture.is_file());
    assert!(first.previous.as_ref().is_some_and(|p| p.is_file()));
    assert_eq!(meta(&second.metadata)["suite"], "suite_two");
    let index = std::fs::read_to_string(folder.0.join("e2e-gallery/index.html")).unwrap();
    assert!(
        index.contains("src=\"suite_one__ac1_same__start.png\""),
        "{index}"
    );
    assert!(
        index.contains("src=\"suite_two__ac1_same__start.png\""),
        "{index}"
    );
    assert!(index.contains("suite_one") && index.contains("suite_two"));
}

// ---- the files of an entry --------------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_picture_has_a_metadata_file_beside_it() {
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("meta"), Spy::default());
    let gallery = gallery(&dir, &folder, &spy);
    let added = gallery
        .add(&entry("ac1_shows_the_file", "opened"), &row("abc"), None)
        .expect("a picture");
    assert!(added.picture.is_file());
    assert_eq!(added.metadata.parent(), added.picture.parent());
    assert_eq!(
        added.picture.file_name().unwrap(),
        "suite__ac1_shows_the_file__opened.png"
    );
    let meta = meta(&added.metadata);
    assert_eq!(meta["suite"], "suite");
    assert_eq!(meta["test"], "ac1_shows_the_file");
    assert_eq!(meta["step"], "opened");
    assert_eq!(meta["size"], "3x1");
    assert_eq!(meta["profile"], "iterm2");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_picture_is_a_png_of_the_screens_cells() {
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("png"), Spy::default());
    let gallery = gallery(&dir, &folder, &spy);
    let screen = screen(2, vec![plain(' '), plain(' '), plain(' '), plain(' ')]);
    let added = gallery.add(&entry("t", "s"), &screen, None).unwrap();
    let (width, height, first) = decode_png(&added.picture);
    assert_eq!((width, height), (2 * W, 2 * H));
    assert_eq!(first, BLACK);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_size_and_profile_in_the_metadata_are_the_screens_and_the_entrys() {
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("size"), Spy::default());
    let gallery = gallery(&dir, &folder, &spy);
    let screen = screen(4, (0..12).map(|_| plain(' ')).collect());
    let entry = Entry {
        suite: "suite",
        test: "t",
        step: "s",
        profile: "apple_terminal",
    };
    let added = gallery.add(&entry, &screen, None).unwrap();
    let meta = meta(&added.metadata);
    assert_eq!(meta["size"], "4x3");
    assert_eq!(meta["profile"], "apple_terminal");
}

// ---- the index --------------------------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_index_lists_every_picture_with_its_metadata() {
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("index"), Spy::default());
    let gallery = gallery(&dir, &folder, &spy);
    gallery.add(&entry("ac1_first_test", "start"), &row("abc"), None);
    gallery.add(&entry("ac2_second_test", "end"), &row("de"), None);
    let index = std::fs::read_to_string(folder.0.join("e2e-gallery/index.html")).expect("an index");
    for (file, test, step, size) in [
        (
            "suite__ac1_first_test__start.png",
            "ac1_first_test",
            "start",
            "3x1",
        ),
        (
            "suite__ac2_second_test__end.png",
            "ac2_second_test",
            "end",
            "2x1",
        ),
    ] {
        assert!(
            index.contains(&format!("src=\"{file}\"")),
            "{file} in:\n{index}"
        );
        assert!(index.contains(test) && index.contains(step) && index.contains(size));
    }
    assert!(index.contains("iterm2"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_index_is_rebuilt_from_the_metadata_files_of_the_folder() {
    // Another process, an earlier run or another suite wrote the first entry.
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("rebuild"), Spy::default());
    gallery(&dir, &folder, &spy).add(&entry("ac1_early", "one"), &row("a"), None);
    gallery(&dir, &folder, &spy).add(&entry("ac1_late", "two"), &row("b"), None);
    let index = std::fs::read_to_string(folder.0.join("e2e-gallery/index.html")).unwrap();
    assert!(
        index.contains("src=\"suite__ac1_early__one.png\""),
        "{index}"
    );
    assert!(
        index.contains("src=\"suite__ac1_late__two.png\""),
        "{index}"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_adding_the_same_entry_again_lists_it_once() {
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("again"), Spy::default());
    let gallery = gallery(&dir, &folder, &spy);
    gallery.add(&entry("t", "s"), &row("a"), None);
    gallery.add(&entry("t", "s"), &row("b"), None);
    let index = std::fs::read_to_string(folder.0.join("e2e-gallery/index.html")).unwrap();
    assert_eq!(
        index.matches("src=\"suite__t__s.png\"").count(),
        1,
        "{index}"
    );
}

// ---- old and new side by side -----------------------------------------------------------------

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_screen_equal_to_the_stored_one_has_no_old_picture() {
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("same"), Spy::default());
    let gallery = gallery(&dir, &folder, &spy);
    let screen = row("abc");
    let added = gallery
        .add(&entry("t", "s"), &screen, Some(&screen.styled()))
        .unwrap();
    assert_eq!(added.previous, None);
    assert!(!folder.0.join("e2e-gallery/suite__t__s.old.png").exists());
    let index = std::fs::read_to_string(folder.0.join("e2e-gallery/index.html")).unwrap();
    assert!(!index.contains(".old.png"));
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_screen_differing_from_the_stored_one_shows_old_and_new_side_by_side() {
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("diff"), Spy::default());
    let gallery = gallery(&dir, &folder, &spy);
    let old = row("abc");
    let new = row("axc");
    let added = gallery
        .add(&entry("t", "s"), &new, Some(&old.styled()))
        .unwrap();
    let previous = added.previous.expect("the old picture");
    assert_eq!(previous.file_name().unwrap(), "suite__t__s.old.png");
    assert_eq!(previous.parent(), added.picture.parent());
    assert!(previous.is_file());
    let index = std::fs::read_to_string(folder.0.join("e2e-gallery/index.html")).unwrap();
    let old_at = index
        .find("src=\"suite__t__s.old.png\"")
        .expect("the old picture listed");
    let new_at = index
        .find("src=\"suite__t__s.png\"")
        .expect("the new picture listed");
    assert!(old_at < new_at, "old before new:\n{index}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_changed_cells_are_outlined_in_both_pictures() {
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("outline"), Spy::default());
    let gallery = gallery(&dir, &folder, &spy);
    // Only the middle cell changes; all three are empty, so any difference is the outline.
    let old = screen(
        3,
        vec![
            plain(' '),
            cell(' ', (255, 255, 255), (0, 0, 90), Attrs::default()),
            plain(' '),
        ],
    );
    let new = screen(
        3,
        vec![
            plain(' '),
            cell(' ', (255, 255, 255), (0, 90, 0), Attrs::default()),
            plain(' '),
        ],
    );
    let added = gallery
        .add(&entry("t", "s"), &new, Some(&old.styled()))
        .unwrap();
    let previous = added.previous.unwrap();
    for (path, background) in [
        (&previous, [0, 0, 90, 255]),
        (&added.picture, [0, 90, 0, 255]),
    ] {
        // The outline is on the changed cell's edge, not on its neighbours.
        assert_ne!(png_pixel(path, W, 0), background, "{}", path.display());
        assert_ne!(png_pixel(path, 2 * W - 1, H - 1), background);
        assert_eq!(png_pixel(path, 0, 0), BLACK);
        assert_eq!(png_pixel(path, 2 * W, 0), BLACK);
        // Inside the cell the background is as it was.
        assert_eq!(png_pixel(path, W + W / 2, H / 2), background);
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_stored_screen_that_no_longer_differs_drops_the_old_picture() {
    let dir = crate::need_fonts!();
    let (folder, spy) = (Scratch::new("drop"), Spy::default());
    let gallery = gallery(&dir, &folder, &spy);
    gallery.add(&entry("t", "s"), &row("axc"), Some(&row("abc").styled()));
    assert!(folder.0.join("e2e-gallery/suite__t__s.old.png").exists());
    gallery.add(&entry("t", "s"), &row("abc"), Some(&row("abc").styled()));
    assert!(!folder.0.join("e2e-gallery/suite__t__s.old.png").exists());
    let index = std::fs::read_to_string(folder.0.join("e2e-gallery/index.html")).unwrap();
    assert!(!index.contains(".old.png"), "{index}");
}
