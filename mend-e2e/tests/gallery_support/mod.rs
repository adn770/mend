//! Helpers shared by the gallery suites of S073.
#![allow(dead_code)]

use std::cell::{Cell as Counter, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mend_e2e::gallery::{self, Fonts, Host, Picture};
use mend_e2e::{Attrs, Cell, Color, Cursor, CursorShape, Screen, Snapshot};

pub use mend_e2e::gallery::{BOLD_FONT as BOLD, REGULAR_FONT as REGULAR};
pub const BLACK: [u8; 4] = [0, 0, 0, 255];
pub const WHITE: [u8; 4] = [255, 255, 255, 255];

/// The folder of real fonts the drawing tests use: the one `MEND_E2E_FONTS` names, `None` when
/// it is unset. A named folder lacking the fonts fails the test, so that a run that asks for the
/// fonts never passes without drawing.
pub fn fonts_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("MEND_E2E_FONTS").filter(|v| !v.is_empty())?);
    assert!(
        dir.join(REGULAR).is_file() && dir.join(BOLD).is_file(),
        "MEND_E2E_FONTS={} holds no {REGULAR} and {BOLD}",
        dir.display()
    );
    Some(dir)
}

/// Starts a test that draws with the real fonts, or ends it with a note on standard error when
/// `MEND_E2E_FONTS` is unset (the gallery is optional, D072).
#[macro_export]
macro_rules! need_fonts {
    () => {
        match $crate::gallery_support::fonts_dir() {
            Some(dir) => dir,
            None => {
                eprintln!("MEND_E2E_FONTS is unset: test skipped");
                return;
            }
        }
    };
}

pub fn load(dir: &Path) -> Fonts {
    Fonts::load(dir).unwrap_or_else(|e| panic!("cannot load the fonts: {e}"))
}

/// A cell of the given look; `Rgb` colours so that no palette is involved.
pub fn cell(ch: char, fg: (u8, u8, u8), bg: (u8, u8, u8), attrs: Attrs) -> Cell {
    Cell {
        ch,
        wide_continuation: false,
        fg: Color::Rgb(fg.0, fg.1, fg.2),
        bg: Color::Rgb(bg.0, bg.1, bg.2),
        attrs,
    }
}

/// White on black, no attribute.
pub fn plain(ch: char) -> Cell {
    cell(ch, (255, 255, 255), (0, 0, 0), Attrs::default())
}

pub fn hidden_cursor() -> Cursor {
    Cursor {
        col: 0,
        row: 0,
        shape: CursorShape::Block,
        visible: false,
    }
}

/// A screen `columns` wide with its cursor hidden.
pub fn screen(columns: u16, cells: Vec<Cell>) -> Screen {
    screen_with(columns, cells, hidden_cursor())
}

pub fn screen_with(columns: u16, cells: Vec<Cell>, cursor: Cursor) -> Screen {
    let rows = (cells.len() / usize::from(columns)) as u16;
    let modes = mend_e2e::Modes {
        alt_screen: false,
        kitty_flags: 0,
        mouse_reporting: false,
        bracketed_paste: false,
    };
    Screen::new(columns, rows, cells, cursor, modes)
}

/// The snapshot the gallery draws from a screen: its styled text, parsed.
pub fn snap(screen: &Screen) -> Snapshot {
    Snapshot::parse(&screen.styled()).expect("a screen's own text parses")
}

/// A one-row screen of `ch` cells: white on black.
pub fn row(text: &str) -> Screen {
    screen(
        text.chars().count() as u16,
        text.chars().map(plain).collect(),
    )
}

/// Every pixel of the cell at `col`, `row`.
pub fn cell_pixels(picture: &Picture, col: u32, row: u32) -> Vec<[u8; 4]> {
    let (w, h) = (gallery::CELL_WIDTH, gallery::CELL_HEIGHT);
    let mut pixels = Vec::new();
    for y in row * h..(row + 1) * h {
        for x in col * w..(col + 1) * w {
            pixels.push(picture.pixel(x, y));
        }
    }
    pixels
}

/// How many pixels of a cell differ from `background`.
pub fn ink(picture: &Picture, col: u32, row: u32, background: [u8; 4]) -> usize {
    cell_pixels(picture, col, row)
        .iter()
        .filter(|p| **p != background)
        .count()
}

/// The sum of the red channels over a cell, as a measure of how much white ink there is.
pub fn brightness(picture: &Picture, col: u32, row: u32) -> u64 {
    cell_pixels(picture, col, row)
        .iter()
        .map(|p| u64::from(p[0]))
        .sum()
}

/// What a `Host` of a test records.
#[derive(Clone, Default)]
pub struct Spy {
    pub ensured: Rc<Counter<usize>>,
    pub said: Rc<RefCell<Vec<String>>>,
}

/// A host with the gallery switched on (or not), `MEND_E2E_FONTS` as given, and an `ensure`
/// giving `ensured`, counted.
pub fn host(
    spy: &Spy,
    gallery_on: bool,
    fonts_var: Option<&Path>,
    ensured: Result<PathBuf, String>,
) -> Host {
    let fonts_var = fonts_var.map(|p| p.to_string_lossy().into_owned());
    let counter = spy.ensured.clone();
    let said = spy.said.clone();
    Host {
        var: Box::new(move |name| match name {
            "MEND_E2E_GALLERY" => gallery_on.then(|| "1".to_string()),
            "MEND_E2E_FONTS" => fonts_var.clone(),
            _ => None,
        }),
        ensure: Box::new(move || {
            counter.set(counter.get() + 1);
            ensured.clone()
        }),
        say: Box::new(move |line| said.borrow_mut().push(line.to_string())),
    }
}

/// A host with the gallery on and the real fonts in `dir`.
pub fn working_host(spy: &Spy, dir: &Path) -> Host {
    host(
        spy,
        true,
        Some(dir),
        Err("ensure must not be needed".to_string()),
    )
}

/// Decodes a PNG file: its size and its first pixel's colour (alpha 255 when it has none).
pub fn decode_png(path: &Path) -> (u32, u32, [u8; 4]) {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("a PNG");
    let mut buffer = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut buffer).expect("a frame");
    let first = match info.color_type {
        png::ColorType::Rgb => [buffer[0], buffer[1], buffer[2], 255],
        png::ColorType::Rgba => [buffer[0], buffer[1], buffer[2], buffer[3]],
        other => panic!("unexpected colour type {other:?}"),
    };
    (info.width, info.height, first)
}

/// The decoded pixel at `x`, `y` of an RGB or RGBA PNG.
pub fn png_pixel(path: &Path, x: u32, y: u32) -> [u8; 4] {
    let file = std::fs::File::open(path).unwrap();
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap();
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buffer).unwrap();
    let step = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => panic!("unexpected colour type {other:?}"),
    };
    let at = (y as usize * info.width as usize + x as usize) * step;
    let alpha = if step == 4 { buffer[at + 3] } else { 255 };
    [buffer[at], buffer[at + 1], buffer[at + 2], alpha]
}

/// A fresh empty folder under the system's temporary folder, removed when dropped.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(label: &str) -> Scratch {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("mend-e2e-s073-{label}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
