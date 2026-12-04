//! Helpers shared by the filming suites of S095 (D078).
#![allow(dead_code)]

use std::path::Path;

use mend_e2e::film::Film;
use mend_e2e::gallery::{self, Fonts, Picture, draw};
use mend_e2e::{Screen, Snapshot};

pub const REGULAR: &str = gallery::REGULAR_FONT;
pub const BOLD: &str = gallery::BOLD_FONT;
pub const H: u32 = gallery::CELL_HEIGHT;
pub const W: u32 = gallery::CELL_WIDTH;

/// The folder of real fonts the filming tests use: the one `MEND_E2E_FONTS` names, `None` when it
/// is unset. A named folder lacking the fonts fails the test.
pub fn fonts_dir() -> Option<std::path::PathBuf> {
    let dir =
        std::path::PathBuf::from(std::env::var_os("MEND_E2E_FONTS").filter(|v| !v.is_empty())?);
    assert!(
        dir.join(REGULAR).is_file() && dir.join(BOLD).is_file(),
        "MEND_E2E_FONTS={} holds no {REGULAR} and {BOLD}",
        dir.display()
    );
    Some(dir)
}

/// Starts a test that draws with the real fonts, or ends it with a note on standard error when
/// `MEND_E2E_FONTS` is unset (the gallery and the films are optional, D072).
macro_rules! film_fonts {
    () => {
        match $crate::film_support::fonts_dir() {
            Some(dir) => dir,
            None => {
                eprintln!("MEND_E2E_FONTS is unset: test skipped");
                return;
            }
        }
    };
}
pub(crate) use film_fonts;

pub fn load(dir: &Path) -> Fonts {
    Fonts::load(dir).unwrap_or_else(|e| panic!("cannot load the fonts: {e}"))
}

/// An empty film in the real fonts for `profile`.
pub fn film(dir: &Path, profile: &str) -> Film {
    Film::new(load(dir), profile)
}

/// The gallery's picture of `screen`, as the gallery draws it.
pub fn gallery_picture(screen: &Screen, fonts: &Fonts, profile: &str) -> Picture {
    let snapshot = Snapshot::parse(&screen.styled()).expect("a screen's own text parses");
    draw(&snapshot, fonts, profile, &[])
}

/// The first position where the top `rows` cell rows of `frame` differ from `terminal`, the
/// gallery's picture of the screen, `None` when they are the same, pixel for pixel.
pub fn first_difference(frame: &Picture, terminal: &Picture) -> Option<(u32, u32)> {
    if frame.width() != terminal.width() {
        return Some((frame.width(), 0));
    }
    (0..terminal.height())
        .flat_map(|y| (0..terminal.width()).map(move |x| (x, y)))
        .find(|(x, y)| frame.pixel(*x, *y) != terminal.pixel(*x, *y))
}

/// Whether two pictures show the same pixels over the rectangle of `height` rows from `top`.
pub fn same_rows(a: &Picture, b: &Picture, top: u32, height: u32) -> bool {
    a.width() == b.width()
        && (top..top + height).all(|y| (0..a.width()).all(|x| a.pixel(x, y) == b.pixel(x, y)))
}

/// Every pixel of the rows `top..top + height`.
pub fn rows_of(picture: &Picture, top: u32, height: u32) -> Vec<[u8; 4]> {
    (top..top + height)
        .flat_map(|y| (0..picture.width()).map(move |x| picture.pixel(x, y)))
        .collect()
}
