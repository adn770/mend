//! S090 AC8 on screen: the `history` fixture's `assets/logo.png`, touched after the fixture was
//! built (so after the index refresh of its `finish()`), does not show as modified in the review
//! (D064).
//!
//! The session starts in the log with `--log`; the review reads the tree when first opened
//! (S087), so the touch lands before that read.

mod common;

use std::fs;
use std::time::{Duration, SystemTime};

use common::start_with;
use mend_e2e::{Options, Term};

#[test]
#[ignore = "full e2e suite"]
fn ac8_a_touched_logo_png_of_the_history_fixture_is_not_listed_in_the_review() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    let logo = mend.repo().join("assets/logo.png");
    let file = fs::File::options().write(true).open(&logo).expect("open");
    file.set_modified(SystemTime::now() - Duration::from_secs(3600))
        .expect("set mtime");
    drop(file);
    mend.press("ctrl+n");
    // The review is read once it shows the file, or the notice of an empty list.
    mend.wait_for(|screen| {
        let text = screen.text();
        text.contains("logo.png") || text.contains("no changes")
    });
    let text = mend.screen().text();
    assert!(!text.contains("logo.png"), "{text}");
}
