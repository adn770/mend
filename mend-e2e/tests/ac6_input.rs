//! S071 AC6: keys, text, paste, mouse, resize and signals (D031, D072).

mod common;

use common::{panic_message, start};
use mend_e2e::{MouseButton, MouseKind, MouseModifiers, Signal, Term};

/// What the harness sent while running `act`.
fn bytes_of(mend: &mut mend_e2e::Mend, act: impl FnOnce(&mut mend_e2e::Mend)) -> Vec<u8> {
    let before = mend.sent().len();
    act(mend);
    mend.sent()[before..].to_vec()
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_kitty_encoding_while_mend_has_the_protocol_active() {
    let mut mend = start!(Term::iterm2());
    assert_eq!(mend.screen().modes().kitty_flags, 1);
    let cases: [(&str, &[u8]); 6] = [
        ("ctrl+i", b"\x1b[105;5u"),
        ("ctrl+w l", b"\x1b[119;5ul"),
        ("ctrl+shift+z", b"\x1b[122;6u"),
        ("esc", b"\x1b[27u"),
        ("alt+down", b"\x1b[1;3B"),
        ("f5", b"\x1b[15~"),
    ];
    for (keys, expected) in cases {
        let sent = bytes_of(&mut mend, |m| m.press(keys));
        assert_eq!(sent, expected, "press({keys:?})");
        // Leave any prompt or mode the key opened.
        mend.press("esc");
        mend.settle();
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_legacy_encoding_without_the_protocol() {
    let mut mend = start!(Term::apple_terminal());
    assert_eq!(mend.screen().modes().kitty_flags, 0);
    let cases: [(&str, &[u8]); 7] = [
        ("ctrl+i", b"\t"),
        ("ctrl+w l", b"\x17l"),
        ("esc", b"\x1b"),
        ("alt+down", b"\x1b[1;3B"),
        ("alt+x", b"\x1bx"),
        ("enter", b"\r"),
        ("f5", b"\x1b[15~"),
    ];
    for (keys, expected) in cases {
        let sent = bytes_of(&mut mend, |m| m.press(keys));
        assert_eq!(sent, expected, "press({keys:?})");
        mend.press("esc");
        mend.settle();
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_press_moves_mend() {
    let mut mend = start!(Term::iterm2());
    mend.press("alt+down");
    mend.wait_for_text("change 2/3");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_press_works_in_the_legacy_encoding_too() {
    let mut mend = start!(Term::apple_terminal());
    mend.press("alt+down");
    mend.wait_for_text("change 2/3");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_press_takes_the_plus_and_space_names() {
    let mut mend = start!(Term::apple_terminal());
    let sent = bytes_of(&mut mend, |m| m.press("space"));
    assert_eq!(sent, b" ");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_type_text_sends_the_text_as_typed() {
    let mut mend = start!(Term::iterm2());
    mend.press("ctrl+f");
    mend.wait_for_text("find:");
    let sent = bytes_of(&mut mend, |m| m.type_text("héllo wörld"));
    assert_eq!(sent, "héllo wörld".as_bytes());
    mend.wait_for_text("find: héllo wörld");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_paste_sends_bracketed_paste() {
    let mut mend = start!(Term::iterm2());
    assert!(mend.screen().modes().bracketed_paste);
    let sent = bytes_of(&mut mend, |m| m.paste("one\ntwo"));
    assert_eq!(sent, b"\x1b[200~one\ntwo\x1b[201~");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_mouse_sends_sgr_events_with_columns_and_rows_counted_from_one() {
    let mut mend = start!(Term::iterm2());
    assert!(mend.screen().modes().mouse_reporting);
    let cases: [(MouseKind, &[u8]); 6] = [
        (MouseKind::Down(MouseButton::Left), b"\x1b[<0;4;3M"),
        (MouseKind::Up(MouseButton::Left), b"\x1b[<0;4;3m"),
        (MouseKind::Down(MouseButton::Right), b"\x1b[<2;4;3M"),
        (MouseKind::Drag(MouseButton::Left), b"\x1b[<32;4;3M"),
        (MouseKind::ScrollUp, b"\x1b[<64;4;3M"),
        (MouseKind::ScrollDown, b"\x1b[<65;4;3M"),
    ];
    for (kind, expected) in cases {
        let sent = bytes_of(&mut mend, |m| m.mouse(kind, 3, 2));
        assert_eq!(sent, expected, "{kind:?}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_a_mouse_click_reaches_mend() {
    // The second row of the sidebar lists src/app.py.
    let mut mend = start!(Term::iterm2());
    mend.mouse(MouseKind::Down(MouseButton::Left), 3, 2);
    mend.mouse(MouseKind::Up(MouseButton::Left), 3, 2);
    mend.wait_for_text("file 2/2");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_resize_resizes_the_pseudo_terminal_and_mend_redraws() {
    let mut mend = start!(Term::iterm2());
    mend.resize(100, 30);
    mend.wait_for(|screen| screen.size() == (100, 30) && screen.row_text(29).contains("file 1/2"));
    assert_eq!(mend.screen().size(), (100, 30));
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_signal_sends_a_signal_to_mend() {
    let mut mend = start!(Term::iterm2());
    mend.signal(Signal::Terminate);
    let exit = mend.wait_exit();
    // mend ends on SIGTERM with the conventional 128 + 15.
    assert_eq!(exit.code, 143);
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_mouse_sends_the_middle_button() {
    let mut mend = start!(Term::iterm2());
    let cases: [(MouseKind, &[u8]); 3] = [
        (MouseKind::Down(MouseButton::Middle), b"\x1b[<1;1;1M"),
        (MouseKind::Up(MouseButton::Middle), b"\x1b[<1;1;1m"),
        (MouseKind::Drag(MouseButton::Middle), b"\x1b[<33;1;1M"),
    ];
    for (kind, expected) in cases {
        let sent = bytes_of(&mut mend, |m| m.mouse(kind, 0, 0));
        assert_eq!(sent, expected, "{kind:?}");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_a_signal_after_mend_has_exited_is_refused() {
    let mut mend = start!(Term::iterm2());
    mend.quit();
    let message = panic_message(|| mend.signal(Signal::Terminate));
    assert!(message.contains("mend has exited"), "{message}");
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_mouse_with_adds_modifier_codes_to_every_kind_of_event() {
    let mut mend = start!(Term::iterm2());
    let kinds: [(MouseKind, u32, char); 5] = [
        (MouseKind::Down(MouseButton::Left), 0, 'M'),
        (MouseKind::Up(MouseButton::Left), 0, 'm'),
        (MouseKind::Drag(MouseButton::Left), 32, 'M'),
        (MouseKind::ScrollUp, 64, 'M'),
        (MouseKind::ScrollDown, 65, 'M'),
    ];
    let both = MouseModifiers {
        shift: true,
        ctrl: true,
        ..MouseModifiers::NONE
    };
    let all = MouseModifiers {
        shift: true,
        alt: true,
        ctrl: true,
    };
    let mods = [
        (MouseModifiers::NONE, 0),
        (MouseModifiers::SHIFT, 4),
        (MouseModifiers::ALT, 8),
        (MouseModifiers::CTRL, 16),
        (both, 20),
        (all, 28),
    ];
    for (kind, base, last) in kinds {
        for (modifiers, add) in mods {
            let sent = bytes_of(&mut mend, |m| m.mouse_with(kind, modifiers, 3, 2));
            let expected = format!("\x1b[<{};4;3{last}", base + add);
            assert_eq!(sent, expected.as_bytes(), "{kind:?} {modifiers:?}");
        }
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac6_mouse_is_mouse_with_no_modifiers() {
    let mut mend = start!(Term::iterm2());
    let kind = MouseKind::Down(MouseButton::Right);
    let plain = bytes_of(&mut mend, |m| m.mouse(kind, 5, 6));
    let none = bytes_of(&mut mend, |m| {
        m.mouse_with(kind, MouseModifiers::NONE, 5, 6)
    });
    assert_eq!(plain, none);
    assert_eq!(plain, b"\x1b[<2;6;7M");
}
