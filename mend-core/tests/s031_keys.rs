//! S031: key notation and key events (D027, D031, D036, D055, D063).

use mend_core::keymap::{KeyCode, KeyEvent, KeySequence, Modifiers};

const NONE: Modifiers = Modifiers {
    ctrl: false,
    alt: false,
    shift: false,
};

fn mods(ctrl: bool, alt: bool, shift: bool) -> Modifiers {
    Modifiers { ctrl, alt, shift }
}

fn key(text: &str) -> KeyEvent {
    KeyEvent::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

fn seq(text: &str) -> KeySequence {
    KeySequence::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

const NAMED: [(&str, KeyCode); 15] = [
    ("up", KeyCode::Up),
    ("down", KeyCode::Down),
    ("left", KeyCode::Left),
    ("right", KeyCode::Right),
    ("home", KeyCode::Home),
    ("end", KeyCode::End),
    ("pageup", KeyCode::PageUp),
    ("pagedown", KeyCode::PageDown),
    ("enter", KeyCode::Enter),
    ("esc", KeyCode::Esc),
    ("tab", KeyCode::Tab),
    ("backspace", KeyCode::Backspace),
    ("delete", KeyCode::Delete),
    ("insert", KeyCode::Insert),
    ("space", KeyCode::Char(' ')),
];

fn all_key_names() -> Vec<(String, KeyCode)> {
    let mut v: Vec<(String, KeyCode)> = NAMED.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    for n in 1..=12u8 {
        v.push((format!("f{n}"), KeyCode::F(n)));
    }
    v.push(("plus".to_string(), KeyCode::Char('+')));
    v
}

// AC1

#[test]
fn ac1_modifier_combinations_parse() {
    assert_eq!(
        key("ctrl+s"),
        KeyEvent::new(KeyCode::Char('s'), mods(true, false, false))
    );
    assert_eq!(
        key("alt+down"),
        KeyEvent::new(KeyCode::Down, mods(false, true, false))
    );
    assert_eq!(
        key("alt+shift+right"),
        KeyEvent::new(KeyCode::Right, mods(false, true, true))
    );
    assert_eq!(
        key("ctrl+alt+x"),
        KeyEvent::new(KeyCode::Char('x'), mods(true, true, false))
    );
    assert_eq!(key("f5"), KeyEvent::new(KeyCode::F(5), NONE));
    assert_eq!(key("pagedown"), KeyEvent::new(KeyCode::PageDown, NONE));
    assert_eq!(key("]"), KeyEvent::new(KeyCode::Char(']'), NONE));
}

#[test]
fn ac1_ctrl_shift_z_keeps_both_modifiers() {
    let e = key("ctrl+shift+z");
    assert_ne!(e, key("ctrl+z"));
    assert_ne!(e, key("shift+z"));
    assert_eq!(e.to_string(), "ctrl+shift+z");
}

// AC2

#[test]
fn ac2_sequence_of_two_keys() {
    let s = seq("ctrl+w l");
    assert_eq!(
        s.events(),
        &[
            KeyEvent::new(KeyCode::Char('w'), mods(true, false, false)),
            KeyEvent::new(KeyCode::Char('l'), NONE)
        ]
    );
}

#[test]
fn ac2_sequence_with_shift_key_has_two_events() {
    let s = seq("ctrl+w shift+w");
    assert_eq!(s.events().len(), 2);
    assert_eq!(s.events()[0], key("ctrl+w"));
    assert_eq!(s.events()[1], key("shift+w"));
}

#[test]
fn ac2_single_key_is_a_sequence_of_one() {
    let s = seq("ctrl+s");
    assert_eq!(s.events(), &[key("ctrl+s")]);
}

#[test]
fn ac2_bracket_sequences_are_written_with_a_space() {
    assert_eq!(seq("] c").events(), &[key("]"), key("c")]);
    assert_eq!(seq("d o").events().len(), 2);
}

// AC3

#[test]
fn ac3_different_modifier_set_is_a_different_key() {
    assert_ne!(key("alt+right"), key("alt+shift+right"));
    assert_ne!(key("ctrl+z"), key("ctrl+shift+z"));
    assert_ne!(key("alt+down"), key("down"));
    assert_ne!(key("ctrl+alt+x"), key("ctrl+x"));
}

#[test]
fn ac3_scenario_alt_shift_down_differs_from_alt_down_event() {
    let event = KeyEvent::new(KeyCode::Down, mods(false, true, false));
    assert_ne!(key("alt+shift+down"), event);
    assert_eq!(key("alt+down"), event);
}

#[test]
fn ac3_normalising_keeps_named_key_modifiers_exact() {
    let alt_right = KeyEvent::new(KeyCode::Right, mods(false, true, false));
    assert_ne!(alt_right.normalized(), key("alt+shift+right"));
    assert_eq!(alt_right.normalized(), key("alt+right"));
    let ctrl_z = KeyEvent::new(KeyCode::Char('z'), mods(true, false, false));
    assert_ne!(ctrl_z.normalized(), key("ctrl+shift+z"));
    let ctrl_shift_z = KeyEvent::new(KeyCode::Char('z'), mods(true, false, true));
    assert_eq!(ctrl_shift_z.normalized(), key("ctrl+shift+z"));
}

// AC4

#[test]
fn ac4_named_keys_parse() {
    for (name, code) in all_key_names() {
        assert_eq!(key(&name), KeyEvent::new(code, NONE), "{name}");
    }
}

#[test]
fn ac4_single_printable_characters_parse() {
    for c in ('a'..='z')
        .chain('0'..='9')
        .chain("[]-/?:{}.,;'=\\`".chars())
    {
        assert_eq!(
            key(&c.to_string()),
            KeyEvent::new(KeyCode::Char(c), NONE),
            "{c}"
        );
    }
}

#[test]
fn ac4_each_name_has_one_spelling() {
    for bad in [
        "return", "escape", "pgup", "pgdn", "pgdown", "del", "ins", "bksp", "spacebar", "arrowup",
    ] {
        assert!(KeyEvent::parse(bad).is_err(), "{bad} should be rejected");
    }
}

#[test]
fn ac4_function_keys_beyond_twelve_are_errors() {
    for bad in ["f0", "f13", "f20"] {
        assert!(KeyEvent::parse(bad).is_err(), "{bad} should be rejected");
    }
}

// AC5

#[test]
fn ac5_unknown_key_name_names_the_token() {
    let err = KeyEvent::parse("ctrl+foo").unwrap_err();
    assert_eq!(err.token(), "foo");
    assert!(err.to_string().contains("foo"), "{err}");
}

#[test]
fn ac5_unknown_modifier_names_the_token() {
    let err = KeyEvent::parse("hyper+x").unwrap_err();
    assert_eq!(err.token(), "hyper");
    assert!(err.to_string().contains("hyper"), "{err}");
}

#[test]
fn ac5_uppercase_modifier_names_the_token() {
    let err = KeyEvent::parse("Ctrl+S").unwrap_err();
    assert_eq!(err.token(), "Ctrl");
    assert!(err.to_string().contains("Ctrl"), "{err}");
}

#[test]
fn ac5_uppercase_key_names_are_errors() {
    for bad in ["Down", "ENTER", "F5", "Esc", "ctrl+Tab"] {
        assert!(KeyEvent::parse(bad).is_err(), "{bad} should be rejected");
    }
    assert_eq!(KeyEvent::parse("Down").unwrap_err().token(), "Down");
    assert_eq!(KeyEvent::parse("ENTER").unwrap_err().token(), "ENTER");
}

#[test]
fn ac5_empty_key_and_dangling_plus_are_errors() {
    for bad in ["", "ctrl+", "+", "ctrl++", "+x", "ctrl+shift+"] {
        assert!(KeyEvent::parse(bad).is_err(), "{bad:?} should be rejected");
    }
}

#[test]
fn ac5_empty_sequence_is_an_error() {
    assert!(KeySequence::parse("").is_err());
    assert!(KeySequence::parse("   ").is_err());
}

#[test]
fn ac5_sequence_error_names_the_offending_token() {
    let err = KeySequence::parse("ctrl+w Foo").unwrap_err();
    assert_eq!(err.token(), "Foo");
    let err = KeySequence::parse("ctrl+w ctrl+").unwrap_err();
    assert_eq!(err.token(), "ctrl+");
}

#[test]
fn ac5_sequence_with_an_empty_key_names_the_whole_text() {
    for bad in ["ctrl+w  l", " ctrl+w l", "ctrl+w l ", "g  g"] {
        let err = KeySequence::parse(bad).unwrap_err();
        assert_eq!(err.token(), bad, "{bad:?}");
        assert!(err.to_string().contains(bad), "{err}");
    }
}

#[test]
fn ac5_sequence_separated_by_a_tab_names_the_offending_token() {
    let err = KeySequence::parse("ctrl+w\tl").unwrap_err();
    assert_eq!(err.token(), "w\tl");
}

#[test]
fn ac5_single_uppercase_letter_is_accepted() {
    assert!(KeyEvent::parse("G").is_ok());
    assert!(KeySequence::parse("g G").is_ok());
}

// AC6

fn modifier_prefixes() -> Vec<(String, Modifiers)> {
    let mut v = Vec::new();
    for bits in 0..8u8 {
        let m = mods(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
        let mut p = String::new();
        if m.ctrl {
            p.push_str("ctrl+");
        }
        if m.alt {
            p.push_str("alt+");
        }
        if m.shift {
            p.push_str("shift+");
        }
        v.push((p, m));
    }
    v
}

#[test]
fn ac6_print_parse_round_trip_for_named_keys_and_modifiers() {
    for (name, _) in all_key_names() {
        for (prefix, _) in modifier_prefixes() {
            let text = format!("{prefix}{name}");
            let e = key(&text);
            assert_eq!(e.to_string(), text, "printing {text}");
            assert_eq!(key(&e.to_string()), e, "round trip {text}");
        }
    }
}

#[test]
fn ac6_print_parse_round_trip_for_letters_with_every_modifier_set() {
    for c in 'a'..='z' {
        for (prefix, _) in modifier_prefixes() {
            let e = key(&format!("{prefix}{c}"));
            assert_eq!(key(&e.to_string()), e, "round trip {prefix}{c}");
        }
    }
}

#[test]
fn ac6_print_parse_round_trip_for_symbols_and_digits() {
    for c in "0123456789[]-/?:{}.,;'=\\`".chars() {
        for (prefix, _) in modifier_prefixes().into_iter().filter(|(_, m)| !m.shift) {
            let text = format!("{prefix}{c}");
            let e = key(&text);
            assert_eq!(e.to_string(), text);
            assert_eq!(key(&e.to_string()), e);
        }
    }
}

#[test]
fn ac6_shift_on_a_symbol_is_kept_as_written() {
    for text in ["shift+plus", "shift+?", "ctrl+shift+/"] {
        let e = key(text);
        assert_eq!(e.to_string(), text);
        assert_eq!(key(&e.to_string()), e);
    }
    assert_ne!(key("shift+?"), key("?"));
    assert_eq!(key("shift+?").normalized(), key("?"));
}

#[test]
fn ac6_non_ascii_letters_round_trip() {
    for text in ["é", "ctrl+ñ", "shift+ç"] {
        let e = key(text);
        assert_eq!(e.to_string(), text);
        assert_eq!(key(&e.to_string()), e);
    }
}

#[test]
fn ac6_plain_keys_print_as_their_notation() {
    assert_eq!(key("f5").to_string(), "f5");
    assert_eq!(key("]").to_string(), "]");
    assert_eq!(key("alt+shift+right").to_string(), "alt+shift+right");
}

#[test]
fn ac6_sequences_round_trip() {
    for text in [
        "ctrl+w l",
        "ctrl+w shift+w",
        "] c",
        "d o",
        "ctrl+s",
        "g g",
        "ctrl+alt+shift+f12 plus space",
    ] {
        let s = seq(text);
        assert_eq!(s.to_string(), text);
        assert_eq!(seq(&s.to_string()), s);
    }
}

#[test]
fn ac6_capital_letter_round_trips() {
    for text in ["G", "shift+g", "W"] {
        let e = key(text);
        assert_eq!(key(&e.to_string()), e, "{text}");
    }
    let s = seq("g G");
    assert_eq!(seq(&s.to_string()), s);
}

// AC7

#[test]
fn ac7_event_is_a_key_code_and_a_modifier_set() {
    let e = KeyEvent {
        code: KeyCode::Char('a'),
        modifiers: Modifiers {
            ctrl: true,
            alt: false,
            shift: false,
        },
    };
    assert_eq!(e, key("ctrl+a"));
    assert_eq!(e.code, KeyCode::Char('a'));
    assert!(e.modifiers.ctrl && !e.modifiers.alt && !e.modifiers.shift);
}

// AC8

#[test]
fn ac8_keys_of_the_tables_parse() {
    let cases = [
        ("ctrl+home", KeyCode::Home, mods(true, false, false)),
        ("ctrl+shift+left", KeyCode::Left, mods(true, false, true)),
        ("ctrl+left", KeyCode::Left, mods(true, false, false)),
        ("shift+tab", KeyCode::Tab, mods(false, false, true)),
        ("ctrl+i", KeyCode::Char('i'), mods(true, false, false)),
        ("f3", KeyCode::F(3), NONE),
        ("shift+f3", KeyCode::F(3), mods(false, false, true)),
        ("?", KeyCode::Char('?'), NONE),
        ("/", KeyCode::Char('/'), NONE),
        ("-", KeyCode::Char('-'), NONE),
        ("alt+shift+down", KeyCode::Down, mods(false, true, true)),
        ("ctrl+b", KeyCode::Char('b'), mods(true, false, false)),
        ("ctrl+shift+o", KeyCode::Char('o'), mods(true, false, true)),
    ];
    for (text, code, m) in cases {
        let e = key(text);
        assert_eq!(e.to_string(), text);
        assert_eq!(e, KeyEvent::new(code, m), "{text}");
    }
}

#[test]
fn ac8_ctrl_shift_g_and_ctrl_g_differ() {
    assert_ne!(key("ctrl+shift+g"), key("ctrl+g"));
    assert_eq!(key("ctrl+shift+g").to_string(), "ctrl+shift+g");
}

// AC9

#[test]
fn ac9_space_and_plus_have_names() {
    assert_eq!(key("space"), KeyEvent::new(KeyCode::Char(' '), NONE));
    assert_eq!(key("plus"), KeyEvent::new(KeyCode::Char('+'), NONE));
    assert_eq!(
        key("ctrl+plus"),
        KeyEvent::new(KeyCode::Char('+'), mods(true, false, false))
    );
    assert_eq!(key("ctrl+space").to_string(), "ctrl+space");
    assert_eq!(KeyEvent::new(KeyCode::Char('+'), NONE).to_string(), "plus");
    assert_eq!(KeyEvent::new(KeyCode::Char(' '), NONE).to_string(), "space");
}

#[test]
fn ac9_letters_digits_and_punctuation_are_the_character() {
    for c in ["a", "z", "7", "]", "-", "/"] {
        assert_eq!(key(c).to_string(), c);
    }
}

#[test]
fn ac9_literal_plus_and_space_are_not_key_names() {
    assert!(KeyEvent::parse("+").is_err());
    assert!(KeyEvent::parse(" ").is_err());
    assert!(KeyEvent::parse("ctrl+ ").is_err());
}

#[test]
fn ac9_keypad_keys_are_not_distinguished_and_other_names_are_errors() {
    for bad in [
        "kp5",
        "kp_enter",
        "keypad5",
        "numpad1",
        "kpenter",
        "capslock",
        "menu",
        "printscreen",
    ] {
        assert!(KeyEvent::parse(bad).is_err(), "{bad} should be rejected");
    }
}

// AC10

#[test]
fn ac10_capital_letter_equals_shift_letter() {
    assert_eq!(key("G"), key("shift+g"));
    assert_eq!(key("W"), key("shift+w"));
    assert_ne!(key("G"), key("g"));
}

#[test]
fn ac10_event_arriving_as_capital_with_or_without_shift() {
    let with = KeyEvent::new(KeyCode::Char('G'), mods(false, false, true));
    let without = KeyEvent::new(KeyCode::Char('G'), NONE);
    let lower_shift = KeyEvent::new(KeyCode::Char('g'), mods(false, false, true));
    assert_eq!(with.normalized(), key("G"));
    assert_eq!(without.normalized(), key("G"));
    assert_eq!(lower_shift.normalized(), key("shift+g"));
    assert_eq!(with.normalized(), without.normalized());
}

#[test]
fn ac10_capital_letter_with_ctrl_or_alt_keeps_them() {
    assert_eq!(key("ctrl+G"), key("ctrl+shift+g"));
    assert_eq!(key("É"), key("shift+é"));
    for m in [mods(true, false, false), mods(true, false, true)] {
        let e = KeyEvent::new(KeyCode::Char('G'), m);
        assert_eq!(e.normalized(), key("ctrl+shift+g"));
    }
    let alt = KeyEvent::new(KeyCode::Char('W'), mods(false, true, false));
    assert_eq!(alt.normalized(), key("alt+shift+w"));
}

#[test]
fn ac10_plain_lowercase_event_stays_lowercase() {
    let g = KeyEvent::new(KeyCode::Char('g'), NONE);
    assert_eq!(g.normalized(), key("g"));
    assert_ne!(g.normalized(), key("G"));
}

#[test]
fn ac10_normalising_is_idempotent() {
    for e in [
        KeyEvent::new(KeyCode::Char('G'), NONE),
        KeyEvent::new(KeyCode::Char('G'), mods(false, false, true)),
        KeyEvent::new(KeyCode::Char('?'), mods(false, false, true)),
        KeyEvent::new(KeyCode::Down, mods(false, true, true)),
    ] {
        assert_eq!(e.normalized().normalized(), e.normalized());
    }
}

// AC11

#[test]
fn ac11_shifted_symbols_match_as_their_character() {
    for c in ['?', ':', '{'] {
        let shifted = KeyEvent::new(KeyCode::Char(c), mods(false, false, true));
        let plain = KeyEvent::new(KeyCode::Char(c), NONE);
        assert_eq!(shifted.normalized(), key(&c.to_string()), "{c} with shift");
        assert_eq!(plain.normalized(), key(&c.to_string()), "{c} without shift");
    }
}

#[test]
fn ac11_other_modifiers_are_kept_on_symbols() {
    let ctrl = KeyEvent::new(KeyCode::Char('/'), mods(true, false, false));
    assert_eq!(ctrl.normalized(), key("ctrl+/"));
    assert_ne!(ctrl.normalized(), key("/"));
}

#[test]
fn ac11_shifted_symbol_with_ctrl_or_alt_drops_only_shift() {
    let alt = KeyEvent::new(KeyCode::Char('?'), mods(false, true, true));
    assert_eq!(alt.normalized(), key("alt+?"));
    let ctrl_alt = KeyEvent::new(KeyCode::Char(':'), mods(true, true, true));
    assert_eq!(ctrl_alt.normalized(), key("ctrl+alt+:"));
}

// AC12

#[test]
fn ac12_modifiers_in_any_order_are_equal() {
    assert_eq!(key("shift+ctrl+x"), key("ctrl+shift+x"));
    assert_eq!(key("shift+alt+ctrl+right"), key("ctrl+alt+shift+right"));
    assert_eq!(key("alt+ctrl+f5"), key("ctrl+alt+f5"));
    assert_eq!(key("shift+alt+down"), key("alt+shift+down"));
}

#[test]
fn ac12_modifiers_print_in_ctrl_alt_shift_order() {
    assert_eq!(key("shift+ctrl+x").to_string(), "ctrl+shift+x");
    assert_eq!(
        key("shift+alt+ctrl+right").to_string(),
        "ctrl+alt+shift+right"
    );
    assert_eq!(key("shift+alt+down").to_string(), "alt+shift+down");
    assert_eq!(key("alt+ctrl+f5").to_string(), "ctrl+alt+f5");
}
