//! S067: the `key_symbols` setting and the Mac key notation (D031, D070).
//!
//! The expected strings are those of D070 and the story's AC8; each Mac string was recounted
//! symbol by symbol (one character per key part) when the tests were written.

use std::path::Path;

use mend_core::config::{Config, ConfigError, KeySymbols, parse_config};
use mend_core::keymap::{KeyEvent, KeyNotation, KeySequence};

const FILE: &str = "/cfg/mend/config.toml";

fn ok(text: &str) -> Config {
    parse_config(Path::new(FILE), Some(text))
        .unwrap_or_else(|e| panic!("{text:?} should be valid: {e:?}"))
}

fn err(text: &str) -> ConfigError {
    match parse_config(Path::new(FILE), Some(text)) {
        Ok(c) => panic!("{text:?} should be an error, got {c:?}"),
        Err(e) => e,
    }
}

fn mac(notation: &str) -> String {
    let key = KeyEvent::parse(notation).unwrap_or_else(|e| panic!("{notation}: {e}"));
    KeyNotation::Mac.key(&key)
}

fn mac_sequence(notation: &str) -> String {
    let keys = KeySequence::parse(notation).unwrap_or_else(|e| panic!("{notation}: {e}"));
    KeyNotation::Mac.sequence(&keys)
}

// ---- AC7: the setting ----

#[test]
fn ac7_the_default_is_auto() {
    assert_eq!(Config::default().key_symbols, KeySymbols::Auto);
    assert_eq!(ok("").key_symbols, KeySymbols::Auto);
    assert_eq!(
        parse_config(Path::new(FILE), None).unwrap().key_symbols,
        KeySymbols::Auto
    );
}

#[test]
fn ac7_auto_mac_and_plain_are_accepted() {
    assert_eq!(ok("key_symbols = \"auto\"\n").key_symbols, KeySymbols::Auto);
    assert_eq!(ok("key_symbols = \"mac\"\n").key_symbols, KeySymbols::Mac);
    assert_eq!(
        ok("key_symbols = \"plain\"\n").key_symbols,
        KeySymbols::Plain
    );
}

#[test]
fn ac7_the_setting_changes_nothing_else() {
    let want = Config {
        key_symbols: KeySymbols::Mac,
        ..Config::default()
    };
    assert_eq!(ok("key_symbols = \"mac\"\n"), want);
}

#[test]
fn ac7_any_other_value_is_an_error_naming_the_line() {
    // The setting exists: only its value is wrong below.
    ok("key_symbols = \"mac\"\n");
    let e = err("# comment\nmouse = true\nkey_symbols = \"emoji\"\n");
    assert_eq!(e.path(), Path::new(FILE));
    assert_eq!(e.line(), Some(3), "{e:?}");
    let message = e.message().to_lowercase();
    assert!(
        message.contains("key_symbols"),
        "{message:?} names the setting"
    );
    assert!(
        message.contains("auto") && message.contains("mac") && message.contains("plain"),
        "{message:?} lists the three values"
    );
}

#[test]
fn ac7_wrong_spellings_and_types_are_errors() {
    ok("key_symbols = \"plain\"\n");
    for value in [
        "\"Mac\"",
        "\"PLAIN\"",
        "\"\"",
        "\"mac \"",
        "1",
        "true",
        "[\"mac\"]",
    ] {
        let text = format!("mouse = true\nkey_symbols = {value}\n");
        let e = err(&text);
        assert_eq!(e.line(), Some(2), "{value}: {e:?}");
    }
}

// ---- AC8: the Mac notation ----

#[test]
fn ac8_modifiers_come_as_control_option_shift_then_the_key() {
    assert_eq!(mac("alt+shift+down"), "⌥⇧↓");
    assert_eq!(mac("ctrl+d"), "⌃D");
    assert_eq!(mac("shift+f3"), "⇧F3");
    assert_eq!(mac("ctrl+shift+z"), "⌃⇧Z");
    assert_eq!(mac("ctrl+alt+shift+left"), "⌃⌥⇧←");
    assert_eq!(mac("ctrl+alt+x"), "⌃⌥X");
    assert_eq!(mac("alt+shift+right"), "⌥⇧→");
    assert_eq!(mac("ctrl+shift+o"), "⌃⇧O");
}

#[test]
fn ac8_a_letter_after_a_modifier_is_upper_case() {
    assert_eq!(mac("ctrl+a"), "⌃A");
    assert_eq!(mac("alt+x"), "⌥X");
    assert_eq!(mac("shift+n"), "⇧N");
    // An upper-case letter is `shift+` its lower-case letter (D031).
    assert_eq!(mac("G"), "⇧G");
}

#[test]
fn ac8_a_key_without_a_modifier_is_written_as_typed() {
    for key in ["n", "k", "j", "g", "r", "x", "?", "/", "-", "]", "[", ":"] {
        assert_eq!(mac(key), key);
    }
}

#[test]
fn ac8_named_keys_have_their_symbols() {
    let cases = [
        ("up", "↑"),
        ("down", "↓"),
        ("left", "←"),
        ("right", "→"),
        ("pageup", "fn↑"),
        ("pagedown", "fn↓"),
        ("home", "fn←"),
        ("end", "fn→"),
        ("esc", "⎋"),
        ("enter", "↩"),
        ("backspace", "⌫"),
        ("delete", "fn⌫"),
        ("tab", "⇥"),
    ];
    for (key, symbol) in cases {
        assert_eq!(mac(key), symbol, "{key}");
    }
}

#[test]
fn ac8_named_keys_keep_their_symbols_after_modifiers() {
    assert_eq!(mac("ctrl+home"), "⌃fn←");
    assert_eq!(mac("ctrl+shift+end"), "⌃⇧fn→");
    assert_eq!(mac("shift+pageup"), "⇧fn↑");
    assert_eq!(mac("shift+pagedown"), "⇧fn↓");
    assert_eq!(mac("shift+tab"), "⇧⇥");
    assert_eq!(mac("alt+left"), "⌥←");
    assert_eq!(mac("ctrl+right"), "⌃→");
}

#[test]
fn ac8_function_keys_are_f1_to_f12() {
    for n in 1..=12 {
        assert_eq!(mac(&format!("f{n}")), format!("F{n}"));
    }
    assert_eq!(mac("shift+f3"), "⇧F3");
    assert_eq!(mac("ctrl+f5"), "⌃F5");
}

#[test]
fn ac8_the_keys_of_a_sequence_are_separated_by_a_space() {
    assert_eq!(mac_sequence("ctrl+w l"), "⌃W l");
    assert_eq!(mac_sequence("] c"), "] c");
    assert_eq!(mac_sequence("[ f"), "[ f");
    assert_eq!(mac_sequence("d o"), "d o");
    assert_eq!(mac_sequence("g b"), "g b");
    assert_eq!(mac_sequence("ctrl+w shift+w"), "⌃W ⇧W");
    assert_eq!(mac_sequence("alt+shift+down"), "⌥⇧↓");
}

#[test]
fn ac8_a_space_after_a_modifier_keeps_its_name() {
    // A lone blank after the modifiers would read as a bare modifier.
    assert_eq!(mac("space"), "space");
    assert_eq!(mac("ctrl+space"), "⌃space");
    assert_eq!(mac("alt+space"), "⌥space");
    assert_eq!(mac("ctrl+shift+space"), "⌃⇧space");
}

// ---- AC9: the plain notation ----

#[test]
fn ac9_plain_is_the_notation_of_the_configuration() {
    for text in [
        "alt+shift+down",
        "ctrl+d",
        "shift+f3",
        "ctrl+shift+z",
        "esc",
        "enter",
        "pageup",
        "f5",
        "n",
        "shift+n",
        "?",
        "ctrl+home",
        "shift+tab",
        "backspace",
    ] {
        let key = KeyEvent::parse(text).unwrap();
        assert_eq!(KeyNotation::Plain.key(&key), text);
        assert_eq!(KeyNotation::Plain.key(&key), key.to_string());
    }
}

#[test]
fn ac9_plain_sequences_are_keys_separated_by_a_space() {
    for text in ["ctrl+w l", "] c", "ctrl+w shift+w", "d o", "alt+shift+down"] {
        let keys = KeySequence::parse(text).unwrap();
        assert_eq!(KeyNotation::Plain.sequence(&keys), text);
        assert_eq!(KeyNotation::Plain.sequence(&keys), keys.to_string());
    }
}

// ---- AC10: auto ----

fn auto(macos: bool, term_program: Option<&str>, lc_terminal: Option<&str>) -> KeyNotation {
    KeyNotation::resolve(KeySymbols::Auto, macos, term_program, lc_terminal)
}

#[test]
fn ac10_auto_is_mac_on_macos() {
    assert_eq!(auto(true, None, None), KeyNotation::Mac);
    assert_eq!(auto(true, Some("xterm"), Some("other")), KeyNotation::Mac);
}

#[test]
fn ac10_auto_is_mac_in_iterm_and_the_apple_terminal_on_any_system() {
    assert_eq!(auto(false, Some("iTerm.app"), None), KeyNotation::Mac);
    assert_eq!(auto(false, Some("Apple_Terminal"), None), KeyNotation::Mac);
}

#[test]
fn ac10_auto_is_mac_when_ssh_forwards_lc_terminal_iterm2() {
    assert_eq!(auto(false, None, Some("iTerm2")), KeyNotation::Mac);
    assert_eq!(auto(false, Some("tmux"), Some("iTerm2")), KeyNotation::Mac);
}

#[test]
fn ac10_auto_is_plain_everywhere_else() {
    assert_eq!(auto(false, None, None), KeyNotation::Plain);
    assert_eq!(auto(false, Some("vscode"), None), KeyNotation::Plain);
    assert_eq!(
        auto(false, Some("WezTerm"), Some("other")),
        KeyNotation::Plain
    );
    assert_eq!(auto(false, Some(""), Some("")), KeyNotation::Plain);
    // The values are compared exactly.
    assert_eq!(auto(false, Some("iterm.app"), None), KeyNotation::Plain);
    assert_eq!(auto(false, None, Some("iTerm")), KeyNotation::Plain);
}

#[test]
fn ac10_mac_and_plain_ignore_the_system_and_the_variables() {
    for macos in [true, false] {
        for term in [None, Some("iTerm.app"), Some("vscode")] {
            for lc in [None, Some("iTerm2"), Some("other")] {
                assert_eq!(
                    KeyNotation::resolve(KeySymbols::Mac, macos, term, lc),
                    KeyNotation::Mac
                );
                assert_eq!(
                    KeyNotation::resolve(KeySymbols::Plain, macos, term, lc),
                    KeyNotation::Plain
                );
            }
        }
    }
}

// ---- AC11: messages quoting the configuration file keep its notation ----

#[test]
fn ac11_a_message_quoting_a_key_of_the_file_keeps_its_notation_under_mac() {
    let e = err("key_symbols = \"mac\"\n[keys.meld]\n\"ctrl+n\" = 1\n");
    assert_eq!(e.line(), Some(3), "{e:?}");
    let message = e.message();
    assert!(
        message.contains("'ctrl+n'"),
        "{message:?} quotes the file's key"
    );
    assert!(
        !message.contains('\u{2303}'),
        "{message:?} has no Mac symbol"
    );
}
