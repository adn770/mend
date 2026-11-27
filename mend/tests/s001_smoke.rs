//! S001 smoke tests that need only the code of the `mend` crate and its dependencies.

use edtui::{EditorState, Lines};

/// AC6 (D062): `mend` builds against the fork; text goes in and comes back unchanged.
#[test]
fn ac6_editor_state_roundtrips_text() {
    let text = "first line\nsecond line\n\nfourth, after a blank line";
    let state = EditorState::new(Lines::from(text));
    let back: String = String::from(state.lines);
    assert_eq!(back, text);
}

/// AC7 (D032): `insta` is available to `mend` and an inline snapshot matches.
#[test]
fn ac7_inline_snapshot_matches() {
    let screen = ["left | right", "-----+------"].join("\n");
    insta::assert_snapshot!(screen, @"
    left | right
    -----+------
    ");
}
