//! S068: the keys a MacBook types with fn, in the Mac notation (D070, D071).
//!
//! The expected strings are those of D071's table; each was recounted part by part (modifier
//! symbols in the order of D070, then `fn`, then the arrow or `⌫`).

use mend_core::keymap::{KeyEvent, KeyNotation, KeySequence};

fn mac(notation: &str) -> String {
    let key = KeyEvent::parse(notation).unwrap_or_else(|e| panic!("{notation}: {e}"));
    KeyNotation::Mac.key(&key)
}

fn plain(notation: &str) -> String {
    let key = KeyEvent::parse(notation).unwrap_or_else(|e| panic!("{notation}: {e}"));
    KeyNotation::Plain.key(&key)
}

#[test]
fn ac1_the_five_keys_are_written_with_fn() {
    let cases = [
        ("home", "fn←"),
        ("end", "fn→"),
        ("pageup", "fn↑"),
        ("pagedown", "fn↓"),
        ("delete", "fn⌫"),
    ];
    for (key, written) in cases {
        assert_eq!(mac(key), written, "{key}");
    }
}

#[test]
fn ac1_modifiers_come_before_fn_in_the_order_of_d070() {
    assert_eq!(mac("ctrl+home"), "⌃fn←");
    assert_eq!(mac("shift+end"), "⇧fn→");
    assert_eq!(mac("ctrl+shift+end"), "⌃⇧fn→");
    assert_eq!(mac("shift+pageup"), "⇧fn↑");
    assert_eq!(mac("shift+pagedown"), "⇧fn↓");
    assert_eq!(mac("ctrl+end"), "⌃fn→");
    assert_eq!(mac("ctrl+shift+home"), "⌃⇧fn←");
    assert_eq!(mac("alt+shift+delete"), "⌥⇧fn⌫");
    assert_eq!(mac("ctrl+alt+shift+pagedown"), "⌃⌥⇧fn↓");
}

#[test]
fn ac1_a_sequence_writes_each_key_with_fn() {
    let keys = KeySequence::parse("ctrl+home").unwrap();
    assert_eq!(KeyNotation::Mac.sequence(&keys), "⌃fn←");
}

#[test]
fn ac2_every_other_key_keeps_the_mac_notation_of_d070() {
    let cases = [
        ("up", "↑"),
        ("down", "↓"),
        ("left", "←"),
        ("right", "→"),
        ("esc", "⎋"),
        ("enter", "↩"),
        ("backspace", "⌫"),
        ("tab", "⇥"),
        ("f5", "F5"),
        ("ctrl+d", "⌃D"),
        ("alt+shift+down", "⌥⇧↓"),
        ("ctrl+left", "⌃←"),
        ("shift+tab", "⇧⇥"),
        ("shift+f3", "⇧F3"),
        ("n", "n"),
        ("shift+n", "⇧N"),
    ];
    for (key, written) in cases {
        assert_eq!(mac(key), written, "{key}");
    }
    let keys = KeySequence::parse("ctrl+w l").unwrap();
    assert_eq!(KeyNotation::Mac.sequence(&keys), "⌃W l");
}

#[test]
fn ac2_the_plain_notation_is_unchanged() {
    for key in [
        "home",
        "end",
        "pageup",
        "pagedown",
        "delete",
        "ctrl+home",
        "ctrl+shift+end",
        "shift+pageup",
        "alt+shift+down",
    ] {
        assert_eq!(plain(key), key, "{key}");
    }
}

#[test]
fn ac2_the_configuration_notation_of_s031_is_unchanged() {
    for notation in [
        "home",
        "end",
        "pageup",
        "pagedown",
        "delete",
        "ctrl+home",
        "shift+end",
    ] {
        let key = KeyEvent::parse(notation).unwrap_or_else(|e| panic!("{notation}: {e}"));
        assert_eq!(key.to_string(), notation);
    }
    let keys = KeySequence::parse("ctrl+home delete").unwrap();
    assert_eq!(keys.to_string(), "ctrl+home delete");
}
