//! S095 AC4: key captions write keys in the Mac notation of the keys overlay (D070), followed by
//! two spaces and the action's description; a typing step's caption is `type  "<text>"`
//! (D078).

use mend_e2e::film::{Step, key_caption, type_caption};

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_chord_is_written_with_mac_symbols() {
    assert_eq!(key_caption("ctrl+down", "next file"), "⌃↓  next file");
    assert_eq!(key_caption("alt+down", "next change"), "⌥↓  next change");
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_modifiers_come_in_the_order_control_option_shift() {
    assert_eq!(
        key_caption("alt+shift+right", "take change from the left"),
        "⌥⇧→  take change from the left"
    );
    assert_eq!(key_caption("shift+alt+ctrl+up", "x"), "⌃⌥⇧↑  x");
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_letter_after_a_modifier_is_upper_case() {
    assert_eq!(key_caption("ctrl+s", "save"), "⌃S  save");
    assert_eq!(
        key_caption("shift+f3", "find previous"),
        "⇧F3  find previous"
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_key_without_a_modifier_is_written_as_typed() {
    assert_eq!(key_caption("n", "next match"), "n  next match");
    assert_eq!(key_caption("esc", "close"), "⎋  close");
    assert_eq!(key_caption("enter", "open"), "↩  open");
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_the_keys_of_a_sequence_are_separated_by_a_space() {
    assert_eq!(key_caption("ctrl+w h", "focus left"), "⌃W h  focus left");
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_the_keys_a_macbook_types_with_fn_are_written_as_the_overlay_writes_them() {
    assert_eq!(key_caption("pagedown", "scroll down"), "fn↓  scroll down");
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_a_typing_caption_quotes_the_text() {
    assert_eq!(
        type_caption("reworded comment"),
        "type  \"reworded comment\""
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac4_the_steps_built_by_the_constructors_carry_these_captions() {
    let key = Step::press("ctrl+down", "next file", "review", 1000);
    assert_eq!(key.caption, key_caption("ctrl+down", "next file"));
    let typed = Step::type_text("reworded comment", "edit", 1000);
    assert_eq!(typed.caption, "type  \"reworded comment\"");
}
