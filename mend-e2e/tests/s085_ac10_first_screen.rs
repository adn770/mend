//! S085 AC10: snapshots of the first screen of `mend --log` on the `history` fixture in the
//! `iterm2` and `mono` profiles (D072, D076).
//!
//! 120 x 40. The screen to expect and check before accepting a snapshot: the sidebar on the left
//! with `A docs/topic.md` and `M src/main.py`, the panes above the navigator titled
//! `<short first parent>:docs/topic.md` and `<short merge>:docs/topic.md`; the navigator of 13
//! rows right of the sidebar, its list holding `Merge branch 'topic'` marked as selected, then the
//! subjects `document the topic`, `greet the topic`, the long subject cut with `…`, and so on; its
//! message panel holding `Merge branch 'topic'` and, at its bottom, the details `commit <hash>`,
//! `author mend fixture 2026-01-23 12:00`, `parents <short> <short>` and `main, v1.0`; the status
//! line `commit 1/500+ · file 1/2 · change 1/1` at the left.

mod common;

use common::start_with;
use mend_e2e::{Options, Term, snapshot};

#[test]
#[ignore = "full e2e suite"]
fn ac10_the_first_screen_in_iterm2() {
    let mend = start_with!(
        "history",
        Term::iterm2().size(120, 40),
        Options::new().arg("--log")
    );
    snapshot!(mend, "first");
}

#[test]
#[ignore = "full e2e suite"]
fn ac10_the_first_screen_in_mono() {
    let mend = start_with!(
        "history",
        Term::mono().size(120, 40),
        Options::new().arg("--log")
    );
    snapshot!(mend, "first");
}
