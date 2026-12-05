//! S073 AC3, AC5: `snapshot!` with `MEND_E2E_GALLERY=1` draws into `target/e2e-gallery`, beside
//! the stored snapshot when the screen differs from it, and still asserts with insta (D072,
//! owner Q276). The macro reads the process's environment, so each case runs as a child run of
//! this test executable: the `child_` tests do nothing unless `MEND_E2E_S073_CHILD` is set.
//!
//! The stored snapshots of the `child_` tests are in `tests/snapshots/`, written by hand from
//! `Screen::styled`: the matching one holds the screen `same`, the differing one the screen
//! `old` while the test shows `new`.

mod gallery_support;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use gallery_support::*;
use mend_e2e::gallery::default_folder;
use mend_e2e::{Screen, snapshot};

const CHILD: &str = "MEND_E2E_S073_CHILD";

/// What the macro needs of a `Mend`.
struct Stand {
    screen: Screen,
}

impl Stand {
    fn screen(&self) -> Screen {
        self.screen.clone()
    }

    fn profile(&self) -> &str {
        "iterm2"
    }
}

#[test]
#[ignore = "full e2e suite"]
fn child_matching_step() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    snapshot!(
        Stand {
            screen: row("same")
        },
        "matching"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn child_differing_step() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    snapshot!(Stand { screen: row("new") }, "differing");
}

/// Runs the test `name` of this executable alone, with the gallery on and the fonts of `fonts`;
/// insta writes no pending snapshot.
fn child(name: &str, fonts: &Path) -> Output {
    let exe = std::env::current_exe().expect("the test executable");
    Command::new(exe)
        .args([
            name,
            "--exact",
            "--include-ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .env("MEND_E2E_GALLERY", "1")
        .env("MEND_E2E_FONTS", fonts)
        .env("INSTA_UPDATE", "no")
        .env_remove("INSTA_FORCE_PASS")
        .output()
        .expect("a child run")
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// The picture, metadata and stored picture of `stem` in `folder`.
fn files(folder: &Path, stem: &str) -> [PathBuf; 3] {
    [
        folder.join(format!("{stem}.png")),
        folder.join(format!("{stem}.meta")),
        folder.join(format!("{stem}.old.png")),
    ]
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_with_the_gallery_on_snapshot_draws_into_target_e2e_gallery() {
    let dir = crate::need_fonts!();
    let folder = default_folder(Some(env!("CARGO_TARGET_TMPDIR"))).expect("the gallery folder");
    let differing = "s073_ac5_gallery_on__child_differing_step__differing";
    let matching = "s073_ac5_gallery_on__child_matching_step__matching";

    // A screen differing from its stored snapshot: drawn old and new, and the test fails.
    let output = child("child_differing_step", &dir);
    assert!(!output.status.success(), "{}", said(&output));
    assert!(
        said(&output).contains("snapshot assertion"),
        "insta's failure:\n{}",
        said(&output)
    );
    let [picture, meta, old] = files(&folder, differing);
    assert!(
        picture.is_file() && meta.is_file() && old.is_file(),
        "{}",
        folder.display()
    );
    let text = std::fs::read_to_string(&meta).unwrap();
    for line in [
        "suite = s073_ac5_gallery_on",
        "test = child_differing_step",
        "step = differing",
        "size = 3x1",
        "profile = iterm2",
    ] {
        assert!(text.lines().any(|l| l == line), "{line} in:\n{text}");
    }
    let index = std::fs::read_to_string(folder.join("index.html")).expect("an index");
    let old_at = index
        .find(&format!("src=\"{differing}.old.png\""))
        .expect("old listed");
    let new_at = index
        .find(&format!("src=\"{differing}.png\""))
        .expect("new listed");
    assert!(old_at < new_at, "{index}");
    // The gallery is the owner's: this case leaves nothing in it.
    for file in [&picture, &meta, &old] {
        std::fs::remove_file(file).unwrap();
    }

    // A screen equal to its stored snapshot: one picture, and the test passes.
    let output = child("child_matching_step", &dir);
    assert!(output.status.success(), "{}", said(&output));
    let [picture, meta, old] = files(&folder, matching);
    assert!(picture.is_file() && meta.is_file(), "{}", folder.display());
    assert!(!old.exists());
    let index = std::fs::read_to_string(folder.join("index.html")).unwrap();
    assert!(
        index.contains(&format!("src=\"{matching}.png\"")),
        "{index}"
    );
    assert!(
        !index.contains(differing),
        "rebuilt from the files there:\n{index}"
    );
}
