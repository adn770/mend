//! S078 AC5: with a dark background answer the dark theme's colours are drawn, with
//! `iterm2_light` the light theme's; colours are 24-bit; the empty side of a change has a
//! coloured underline; the separators `~`, `+` and `-` mark changed lines (S061 AC10 items 10.1,
//! 10.2, 10.3 and 10.5; D030, D053, D013, D074).
//!
//! The `modified` fixture at 120 x 40. Left pane: frame on column 30, numbers on 31 and 32,
//! separator on 33, text from 34 to 70. Right pane: frame on 77, numbers on 78 and 79,
//! separator on 80, text from 81 to 118. Row `n` shows line `n`; changed line 5 (words
//! `, changed` added on the right), removed line 11 (left only, the right underlined on row 10)
//! and added line 16 (right only, the left underlined on row 16).

mod common;

use common::{DARK_CHANGED, LIGHT_CHANGED, rgb, start};
use mend_e2e::{Color, Mend, Term, snapshot};

/// The colours of one theme set as the design draws them (D030, D053). The values are copied
/// from the sets in `mend/src/ui/colors/mod.rs`, which the harness cannot import (mend is a
/// binary); a change there must be made here too.
struct Set {
    /// Background of a changed line.
    changed: u32,
    /// Background of a changed word.
    changed_word: u32,
    /// Background of a removed line (left pane).
    removed: u32,
    /// Underline colour on the right of a removal: the removed word colour.
    removed_word: u32,
    /// Background of an added line (right pane).
    added: u32,
    /// Underline colour on the left of an insertion: the added word colour.
    added_word: u32,
    /// The syntax foreground of plain text in the set's `Monokai Extended` theme.
    text: Color,
}

const DARK: Set = Set {
    changed: DARK_CHANGED,
    changed_word: 0x33507d,
    removed: 0x3a1f3a,
    removed_word: 0x6a2f6a,
    added: 0x1e3a28,
    added_word: 0x2f6a43,
    text: Color::Rgb(0xf8, 0xf8, 0xf2),
};

const LIGHT: Set = Set {
    changed: LIGHT_CHANGED,
    changed_word: 0xb9cff5,
    removed: 0xf5dff3,
    removed_word: 0xe8b9e3,
    added: 0xddf3e3,
    added_word: 0xb2e2bf,
    text: Color::Rgb(0x49, 0x48, 0x3e),
};

fn bg(mend: &Mend, col: u16, row: u16) -> Color {
    mend.screen().cell(col, row).expect("a cell").bg
}

fn fg(mend: &Mend, col: u16, row: u16) -> Color {
    mend.screen().cell(col, row).expect("a cell").fg
}

fn assert_colours_of(mend: &Mend, set: &Set) {
    // Changed line 5 on both sides; its added words on the right, `, changed` on columns 87 to
    // 95; the removed line 11 on the left; the added line 16 on the right.
    assert_eq!(bg(mend, 34, 5), rgb(set.changed), "left line 5");
    assert_eq!(bg(mend, 81, 5), rgb(set.changed), "right line 5");
    assert_eq!(bg(mend, 87, 5), rgb(set.changed_word), "the changed words");
    assert_eq!(bg(mend, 95, 5), rgb(set.changed_word), "the changed words");
    assert_eq!(bg(mend, 96, 5), rgb(set.changed), "after the changed words");
    assert_eq!(bg(mend, 34, 11), rgb(set.removed), "left line 11");
    assert_eq!(bg(mend, 81, 16), rgb(set.added), "right line 16");
    // An unchanged line has the terminal's own background and the theme's text colour.
    assert_eq!(bg(mend, 34, 2), Color::Default, "unchanged line 2");
    assert_eq!(fg(mend, 34, 2), set.text, "the syntax theme's text colour");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_10_1_a_dark_background_gives_the_dark_theme() {
    let mend = start!(Term::iterm2());
    assert_colours_of(&mend, &DARK);
    snapshot!(mend, "dark");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_10_1_a_light_background_gives_the_light_theme() {
    let mend = start!(Term::iterm2_light());
    assert_colours_of(&mend, &LIGHT);
    snapshot!(mend, "light");
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_10_2_the_colours_are_24_bit() {
    let mend = start!(Term::iterm2());
    assert_eq!(
        mend.env().get("COLORTERM").map(String::as_str),
        Some("truecolor")
    );
    let screen = mend.screen();
    let mut rgb_cells = 0;
    // The text of both panes: no palette colour, only the default or a 24-bit one.
    for row in 1..38 {
        for col in (31..=70).chain(78..=118) {
            let cell = screen.cell(col, row).expect("a cell");
            for colour in [cell.fg, cell.bg] {
                assert!(
                    !matches!(colour, Color::Indexed(_)),
                    "{col},{row} {:?} has the palette colour {colour:?}",
                    cell.ch
                );
                rgb_cells += usize::from(matches!(colour, Color::Rgb(..)));
            }
        }
    }
    assert!(rgb_cells > 100, "the panes use 24-bit colours: {rgb_cells}");
    snapshot!(mend, "truecolor");
}

/// Asserts that `row` of `mend` is underlined from column `from` to `to`, inclusive, in `colour`,
/// and that the rows in `neighbours`, over the same columns, are not.
fn assert_underlined(mend: &Mend, row: u16, from: u16, to: u16, colour: u32, neighbours: [u16; 2]) {
    let screen = mend.screen();
    for col in from..=to {
        let cell = screen.cell(col, row).expect("a cell");
        assert!(
            cell.attrs.underline,
            "{col},{row} is not underlined\n{}",
            screen.text()
        );
        assert_eq!(
            screen.underline_color(col, row),
            Some(rgb(colour)),
            "the underline colour at {col},{row}"
        );
        for other in neighbours {
            let cell = screen.cell(col, other).expect("a cell");
            assert!(
                !cell.attrs.underline,
                "{col},{other} is underlined\n{}",
                screen.text()
            );
        }
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_10_3_the_empty_side_of_a_removal_has_a_coloured_underline() {
    // Change 2 removes left line 11: the right pane has no line there, so its row 10, the row
    // above the gap, is underlined across the pane (D013), in the removed words' colour.
    let mend = start!(Term::iterm2());
    snapshot!(mend, "underlines");
    assert_underlined(&mend, 10, 78, 118, DARK.removed_word, [9, 11]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_10_3_the_empty_side_of_an_insertion_has_a_coloured_underline() {
    // Change 3 adds right line 16: the left pane has no line there, so its row 16 is underlined.
    let mend = start!(Term::iterm2());
    snapshot!(mend, "underlines");
    assert_underlined(&mend, 16, 31, 70, DARK.added_word, [15, 17]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_10_3_the_underline_follows_the_light_theme() {
    let mend = start!(Term::iterm2_light());
    snapshot!(mend, "underlines");
    assert_underlined(&mend, 10, 78, 118, LIGHT.removed_word, [9, 11]);
    assert_underlined(&mend, 16, 31, 70, LIGHT.added_word, [15, 17]);
}

/// The separator of `row` in the left pane (column 33) and in the right pane (column 80).
fn separators(mend: &Mend, row: u16) -> (char, char) {
    let screen = mend.screen();
    let at = |col| screen.cell(col, row).expect("a cell").ch;
    (at(33), at(80))
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_s061_10_5_separators_mark_changed_lines() {
    let mend = start!(Term::iterm2());
    // A changed line has `~` on both sides, a removed line `-` on the left, an added line `+`
    // on the right; the other side of those has no line, and the lines around have a space.
    assert_eq!(separators(&mend, 5), ('~', '~'));
    assert_eq!(separators(&mend, 11).0, '-');
    assert_eq!(separators(&mend, 16).1, '+');
    for row in [2, 4, 6, 10, 12, 15, 17, 20] {
        assert_eq!(separators(&mend, row), (' ', ' '), "row {row}");
    }
    snapshot!(mend, "separators");
}
