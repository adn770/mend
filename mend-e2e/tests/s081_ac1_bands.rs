//! S081 AC1: in `iterm2`, through a real tmux and in `ssh_linux`, the bands of the gutter draw
//! only the characters of their style, in the gutter's columns, with the panes' columns
//! unshifted (S066 AC12 items 1 to 3: iTerm2, tmux, SSH; D069, D074).
//!
//! The `modified` fixture at 120 x 40: the gutter is columns 72 to 76, the left pane's text
//! starts at column 34 and the right pane's at column 81 (line `n` of a file on row `n`). Its
//! three changes draw bands on rows 5, 10 to 12 and 15 to 17. `smooth` is the default style;
//! its set is blank, full, `▌`, `▐`, the sextants U+1FB00 to U+1FB3B and the wedges U+1FB3C to
//! U+1FB67; `blocks` draws blank, full, `▀` and `▄`.

mod common;

use common::{gutter, row_chars, start_with, tmux_term};
use mend_e2e::{Mend, Options, Term};

/// The sextants and the smooth diagonal wedges, U+1FB00 to U+1FB67 (D069).
fn is_smooth_shape(ch: char) -> bool {
    ('\u{1FB00}'..='\u{1FB67}').contains(&ch)
}

/// Whether `ch` is in the smooth set.
fn in_smooth_set(ch: char) -> bool {
    matches!(ch, ' ' | '█' | '▌' | '▐') || is_smooth_shape(ch)
}

/// Whether `ch` is in the blocks set.
fn in_blocks_set(ch: char) -> bool {
    matches!(ch, ' ' | '█' | '▀' | '▄')
}

/// Starts mend on the `modified` fixture as `term`, with `--band-style blocks` or the default
/// style, and checks the gutter's characters and the panes' columns.
fn check(term: Term, blocks: bool) {
    let options = if blocks {
        Options::new().arg("--band-style").arg("blocks")
    } else {
        Options::new()
    };
    let mend: Mend = start_with!("modified", term, options);
    let screen = mend.screen();
    let (columns, rows) = screen.size();
    assert_eq!(columns, 120, "the screen is 120 columns wide");
    let gutter = gutter(&screen);
    assert_eq!(gutter, 72..77, "the gutter's columns");

    // The panes' columns are unshifted: their borders stand next to the gutter on every
    // content row, and their text starts where it always did.
    for row in 1..=20 {
        let chars = row_chars(&screen, row);
        assert_eq!(chars[71], '│', "left pane's right border, row {row}");
        assert_eq!(chars[77], '│', "right pane's left border, row {row}");
    }
    let row5 = row_chars(&screen, 5);
    let at = |col: usize, len: usize| row5[col..col + len].iter().collect::<String>();
    assert_eq!(at(34, 6), "line 5", "left pane's text");
    assert_eq!(at(81, 15), "line 5, changed", "right pane's text");

    let mut band_cells = 0;
    let mut shaped = 0;
    let mut half_blocks = 0;
    for row in 0..rows {
        for (col, ch) in row_chars(&screen, row).into_iter().enumerate() {
            if gutter.contains(&(col as u16)) {
                let allowed = if blocks {
                    in_blocks_set(ch)
                } else {
                    in_smooth_set(ch)
                };
                assert!(
                    allowed,
                    "{ch:?} at column {col}, row {row} is not in the set"
                );
                band_cells += usize::from(ch != ' ');
                shaped += usize::from(is_smooth_shape(ch));
                half_blocks += usize::from(matches!(ch, '▀' | '▄'));
            } else {
                // No band character reaches the panes' columns or the sidebar's: mend draws
                // block characters only in the gutter, and the fixture's text holds none.
                assert!(
                    ch == ' ' || !(in_smooth_set(ch) || in_blocks_set(ch)),
                    "{ch:?} outside the gutter, column {col}, row {row}\n{}",
                    screen.text()
                );
            }
        }
    }
    assert!(band_cells > 0, "the gutter draws bands\n{}", screen.text());
    if blocks {
        assert!(
            half_blocks > 0,
            "blocks draw half blocks\n{}",
            screen.text()
        );
        assert_eq!(shaped, 0, "blocks draw no sextants or wedges");
    } else {
        assert!(
            shaped > 0,
            "smooth draws sextants or wedges\n{}",
            screen.text()
        );
        assert_eq!(half_blocks, 0, "smooth draws no half blocks");
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s066_12_1_iterm2_smooth_bands_draw_the_smooth_set() {
    check(Term::iterm2(), false);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s066_12_1_iterm2_blocks_bands_draw_the_blocks_set() {
    check(Term::iterm2(), true);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s066_12_2_tmux_smooth_bands_draw_the_smooth_set() {
    check(tmux_term(), false);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s066_12_2_tmux_blocks_bands_draw_the_blocks_set() {
    check(tmux_term(), true);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s066_12_3_ssh_linux_smooth_bands_draw_the_smooth_set() {
    check(Term::ssh_linux(), false);
}

#[test]
#[ignore = "full e2e suite"]
fn ac1_s066_12_3_ssh_linux_blocks_bands_draw_the_blocks_set() {
    check(Term::ssh_linux(), true);
}
