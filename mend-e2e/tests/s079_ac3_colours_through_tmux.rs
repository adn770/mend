//! S079 AC3: through tmux, colours stay 24-bit (S061 AC11 item 11.3; D053, D074).
//!
//! The `modified` fixture through a real tmux at 120 x 40 (the `iterm2` profile around it, dark).
//! Row `n` of the left pane shows line `n`; mend's pane text spans columns 34 to 70 on the left
//! and 81 to 118 on the right. Changed line 5 (words `, changed` added on the right, columns 87
//! to 95), removed line 11 on the left, added line 16 on the right. tmux's own status line takes
//! the last row.

mod common;

use common::{DARK_CHANGED, rgb, start, tmux_term};
use mend_e2e::Color;

#[test]
#[ignore = "full e2e suite"]
fn ac3_s061_11_3_the_diff_colours_reach_the_outer_terminal_as_rgb() {
    let mend = start!(tmux_term());
    let screen = mend.screen();
    let bg = |col, row| screen.cell(col, row).expect("a cell").bg;
    // The dark set of the design (D030, D053), as `s078_ac5_colours` has it.
    assert_eq!(bg(34, 5), rgb(DARK_CHANGED), "left line 5");
    assert_eq!(bg(81, 5), rgb(DARK_CHANGED), "right line 5");
    assert_eq!(bg(87, 5), rgb(0x33507d), "the changed words");
    assert_eq!(bg(34, 11), rgb(0x3a1f3a), "removed line 11");
    assert_eq!(bg(81, 16), rgb(0x1e3a28), "added line 16");
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_s061_11_3_no_text_cell_falls_back_to_a_palette_colour() {
    let mend = start!(tmux_term());
    let screen = mend.screen();
    let mut rgb_cells = 0;
    // The text of both panes, inside the frames: mend's frame is drawn in a palette colour, and
    // tmux's status line takes the last row.
    for row in 1..37 {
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
    assert!(rgb_cells > 100, "{rgb_cells} 24-bit colours");
}
