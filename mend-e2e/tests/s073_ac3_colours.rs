//! S073 AC3, owner Q277: the colours of cells in the terminal's own colours depend on the
//! profile, and palette 0 to 15 are the owner's iTerm2 colours (D072).

mod gallery_support;

use gallery_support::*;
use mend_e2e::gallery::draw;
use mend_e2e::{Attrs, Cell, Color};

fn rgba(hex: u32) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

fn default_cell(ch: char) -> Cell {
    Cell {
        ch,
        wide_continuation: false,
        fg: Color::Default,
        bg: Color::Default,
        attrs: Attrs::default(),
    }
}

fn indexed_cell(ch: char, fg: u8, bg: u8) -> Cell {
    Cell {
        fg: Color::Indexed(fg),
        bg: Color::Indexed(bg),
        ..default_cell(ch)
    }
}

/// The picture of a one-cell screen drawn for `profile`.
fn picture(cell: Cell, profile: &str) -> mend_e2e::gallery::Picture {
    let dir = fonts_dir().expect("callers checked the fonts");
    draw(&snap(&screen(1, vec![cell])), &load(&dir), profile, &[])
}

const DARK: &[&str] = &[
    "iterm2",
    "apple_terminal",
    "ssh_linux",
    "tmux",
    "kitty",
    "basic16",
    "mono",
];

#[test]
#[ignore = "full e2e suite"]
fn ac3_default_background_is_1e1e1e_for_dark_and_non_answering_profiles() {
    crate::need_fonts!();
    for profile in DARK {
        let picture = picture(default_cell(' '), profile);
        assert!(
            cell_pixels(&picture, 0, 0)
                .iter()
                .all(|p| *p == rgba(0x1e1e1e)),
            "{profile}"
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_default_background_is_white_for_iterm2_light() {
    crate::need_fonts!();
    let picture = picture(default_cell(' '), "iterm2_light");
    assert!(
        cell_pixels(&picture, 0, 0)
            .iter()
            .all(|p| *p == rgba(0xffffff))
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_default_foreground_is_dcdcdc_for_dark_and_non_answering_profiles() {
    crate::need_fonts!();
    for profile in DARK {
        let picture = picture(default_cell('█'), profile);
        assert!(
            cell_pixels(&picture, 0, 0).contains(&rgba(0xdcdcdc)),
            "{profile}"
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_default_foreground_is_101010_for_iterm2_light() {
    crate::need_fonts!();
    let picture = picture(default_cell('█'), "iterm2_light");
    assert!(cell_pixels(&picture, 0, 0).contains(&rgba(0x101010)));
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_indexed_0_to_15_are_the_owners_iterm2_colours() {
    crate::need_fonts!();
    let owner = [
        0x14191e, 0xb43c2a, 0x00c200, 0xc7c400, 0x2744c7, 0xc040be, 0x00c5c7, 0xc7c7c7, 0x686868,
        0xdd7975, 0x58e790, 0xece100, 0xa7abf2, 0xe17ee1, 0x60fdff, 0xffffff,
    ];
    for (n, hex) in owner.iter().enumerate() {
        let n = n as u8;
        // The background paints the cell; the foreground paints a full block.
        let back = picture(indexed_cell(' ', 0, n), "iterm2");
        assert!(
            cell_pixels(&back, 0, 0).iter().all(|p| *p == rgba(*hex)),
            "background {n}"
        );
        let front = picture(indexed_cell('█', n, 0), "iterm2");
        assert!(
            cell_pixels(&front, 0, 0).contains(&rgba(*hex)),
            "foreground {n}"
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac3_indexed_16_231_255_follow_the_standard_xterm_palette() {
    crate::need_fonts!();
    for (n, hex) in [(16u8, 0x000000), (231, 0xffffff), (255, 0xeeeeee)] {
        let back = picture(indexed_cell(' ', 0, n), "iterm2");
        assert!(
            cell_pixels(&back, 0, 0).iter().all(|p| *p == rgba(hex)),
            "background {n}"
        );
    }
}
