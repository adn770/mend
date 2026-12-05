//! S086 AC12: the snapshot of a commit past the first page (D076).
//!
//! `mend --log` on the `history` fixture in `iterm2` at 120 x 40: `end` in the commit list twice,
//! the second after the next page has been read. The screen to expect and check before
//! accepting the snapshot: the status line `commit 531/531 . file 1/2 . change 1/1`, the
//! commit list ending with `add the readme and the application` as its selected last row, the
//! message panel holding that subject and its details (`commit <hash>`, `author mend fixture
//! ...`, no `parents`, as it is a root commit, and no branch line), the sidebar listing the
//! root commit's two files `A README.md` and `A src/app.py`, the left pane titled `empty`.

mod common;

use common::start_with;
use mend_e2e::{Options, Term, snapshot};

#[test]
#[ignore = "full e2e suite"]
fn ac12_a_commit_past_the_first_page() {
    let mut mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    mend.press("ctrl+o ctrl+o");
    mend.press("end");
    mend.wait_for(|screen| screen.text().contains("commit 500/531"));
    mend.press("end");
    mend.wait_for(|screen| screen.text().contains("commit 531/531"));
    // The panes follow once the selection rested.
    mend.wait_for(|screen| screen.text().contains("empty"));
    snapshot!(mend, "last");
}
