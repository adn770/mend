//! S079 AC8: in `ssh_linux`, colours follow `TERM` and `COLORTERM` as the profile sets them
//! (S061 AC12 item 12.5; D053, D074).
//!
//! The profile sets `TERM=xterm-256color` and `COLORTERM=truecolor`, and answers a dark
//! background. The `modified` fixture at 120 x 40: changed line 5 in both panes (left text from
//! column 34, right from 81), its added words on the right (column 87), removed line 11 on the
//! left, added line 16 on the right. With `COLORTERM` not forwarded the 256-colour entries of
//! D053 are drawn (dark: changed line 17, changed word 25, removed line 53, added line 22);
//! with `TERM=xterm` as well, the 16 colours (dark: blue 4, bright blue 12).

mod common;

use common::{DARK_CHANGED, rgb, start};
use mend_e2e::{Color, Mend, Term, snapshot};

fn bg(mend: &Mend, col: u16, row: u16) -> Color {
    mend.screen().cell(col, row).expect("a cell").bg
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_s061_12_5_the_profile_as_it_is_draws_24_bit_colours() {
    let mend = start!(Term::ssh_linux());
    assert_eq!(
        mend.env().get("COLORTERM").map(String::as_str),
        Some("truecolor")
    );
    assert_eq!(bg(&mend, 34, 5), rgb(DARK_CHANGED));
    assert_eq!(bg(&mend, 87, 5), Color::Rgb(0x33, 0x50, 0x7d));
    assert_eq!(bg(&mend, 34, 11), Color::Rgb(0x3a, 0x1f, 0x3a));
    assert_eq!(bg(&mend, 81, 16), Color::Rgb(0x1e, 0x3a, 0x28));
    snapshot!(mend, "truecolor");
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_s061_12_5_without_colorterm_the_256_colour_entries_are_drawn() {
    let term = Term::ssh_linux().without_var("COLORTERM");
    assert_eq!(term.var("COLORTERM"), None);
    let Some(mend) = Mend::start("modified", term) else {
        return;
    };
    assert!(!mend.env().contains_key("COLORTERM"));
    assert_eq!(bg(&mend, 34, 5), Color::Indexed(17), "changed line");
    assert_eq!(bg(&mend, 87, 5), Color::Indexed(25), "changed words");
    assert_eq!(bg(&mend, 34, 11), Color::Indexed(53), "removed line");
    assert_eq!(bg(&mend, 81, 16), Color::Indexed(22), "added line");
    snapshot!(mend, "colors256");
}

#[test]
#[ignore = "full e2e suite"]
fn ac8_s061_12_5_with_a_plain_xterm_the_16_colours_are_drawn() {
    let term = Term::ssh_linux()
        .without_var("COLORTERM")
        .with_terminfo_entry("xterm");
    let Some(mend) = Mend::start("modified", term) else {
        return;
    };
    assert_eq!(bg(&mend, 34, 5), Color::Indexed(4), "changed line: blue");
    assert_eq!(
        bg(&mend, 87, 5),
        Color::Indexed(12),
        "changed words: bright blue"
    );
    snapshot!(mend, "colors16");
}
