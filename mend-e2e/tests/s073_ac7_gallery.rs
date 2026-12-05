//! S073 AC7: the screens the owner reviews in the gallery (D072): the `modified` and
//! `wide-chars` fixtures in the `iterm2` profile, taken through `snapshot!`, so that a run with
//! `MEND_E2E_GALLERY=1` draws them. The `modified` screens show the bands with their sextant and
//! wedge edges and, in the status line and the keys overlay, the Mac key symbols; the
//! `wide-chars` screen shows CJK text and emoji over two cells each.

mod common;

use common::start;
use mend_e2e::{Term, snapshot};

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_modified_fixture_in_iterm2() {
    let mut mend = start!("modified", Term::iterm2());
    snapshot!(mend, "opened");
    let before = mend.screen().text();
    mend.press("ctrl+p");
    mend.wait_for(|screen| screen.text() != before);
    snapshot!(mend, "keys");
}

#[test]
#[ignore = "full e2e suite"]
fn ac7_the_wide_chars_fixture_in_iterm2() {
    let mend = start!("wide-chars", Term::iterm2());
    snapshot!(mend, "opened");
}
