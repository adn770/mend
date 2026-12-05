//! S095 AC5: the frames are written as a GIF with the `gif` crate: every frame quantised to its
//! own palette of at most 256 colours, each frame's delay its hold time in hundredths of a
//! second (rounded, at least 2), looping forever; decoding the file with the same crate gives the
//! frames' count, size and delays (D078, Q332).

mod film_support;
mod gallery_support;

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use film_support::*;
use gallery_support::{Scratch, plain, screen};
use mend_e2e::film::Film;
use mend_e2e::{Attrs, Cell, Color, Screen};

/// What decoding a GIF gives: its size, its repeat, and per frame its delay and palette.
struct Decoded {
    width: u16,
    height: u16,
    repeat: gif::Repeat,
    frames: Vec<(u16, Option<Vec<u8>>)>,
}

fn decode(path: &Path) -> Decoded {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut decoder = gif::DecodeOptions::new()
        .read_info(BufReader::new(file))
        .expect("a GIF");
    let (width, height, repeat) = (decoder.width(), decoder.height(), decoder.repeat());
    let mut frames = Vec::new();
    while let Some(frame) = decoder.read_next_frame().expect("a frame") {
        frames.push((frame.delay, frame.palette.clone()));
    }
    Decoded {
        width,
        height,
        repeat,
        frames,
    }
}

/// A screen of `columns` by 2 cells whose text differs with `seed`.
fn text(columns: u16, seed: u8) -> Screen {
    let cells = (0..usize::from(columns) * 2)
        .map(|i| plain(char::from(b'a' + ((i as u8).wrapping_add(seed) % 26))))
        .collect();
    screen(columns, cells)
}

/// A screen of 40 by 8 cells with a different colour on each of its 320 cells.
fn many_colours() -> Screen {
    let cells: Vec<Cell> = (0..320u16)
        .map(|i| Cell {
            ch: 'x',
            wide_continuation: false,
            fg: Color::Rgb((i % 256) as u8, (i / 2) as u8, (255 - i % 256) as u8),
            bg: Color::Rgb((i * 7 % 256) as u8, (i * 3 % 256) as u8, (i % 251) as u8),
            attrs: Attrs::default(),
        })
        .collect();
    screen(40, cells)
}

fn written(film: &Film, scratch: &Scratch) -> Decoded {
    let path = scratch.0.join("out.gif");
    film.write(&path).expect("the GIF is written");
    decode(&path)
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_file_holds_every_frame_at_the_pictures_size() {
    let dir = film_fonts!();
    let scratch = Scratch::new("count");
    let mut film = film(&dir, "iterm2");
    for seed in 0..4 {
        film.add_frame(&text(30, seed), "scene", "key  caption", 500);
    }
    let gif = written(&film, &scratch);
    assert_eq!(gif.frames.len(), 4);
    assert_eq!(
        (gif.width, gif.height),
        ((30 * W) as u16, ((2 + 2) * H) as u16)
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_each_delay_is_the_hold_time_in_hundredths_rounded_and_at_least_two() {
    let dir = film_fonts!();
    let scratch = Scratch::new("delays");
    let mut film = film(&dir, "iterm2");
    let held = [1000, 1004, 1006, 500, 26, 14, 0, 1];
    for (seed, millis) in held.into_iter().enumerate() {
        film.add_frame(&text(30, seed as u8), "scene", "key  caption", millis);
    }
    let delays: Vec<u16> = written(&film, &scratch)
        .frames
        .iter()
        .map(|f| f.0)
        .collect();
    assert_eq!(delays, [100, 100, 101, 50, 3, 2, 2, 2]);
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_the_gif_loops_forever() {
    let dir = film_fonts!();
    let scratch = Scratch::new("loop");
    let mut film = film(&dir, "iterm2");
    film.add_frame(&text(30, 0), "scene", "caption", 500);
    film.add_frame(&text(30, 1), "scene", "caption", 500);
    assert!(matches!(
        written(&film, &scratch).repeat,
        gif::Repeat::Infinite
    ));
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_every_frame_has_its_own_palette_of_at_most_256_colours() {
    let dir = film_fonts!();
    let scratch = Scratch::new("palette");
    let mut film = film(&dir, "iterm2");
    film.add_frame(&many_colours(), "scene", "caption", 500);
    film.add_frame(&text(40, 3), "scene", "caption", 500);
    film.add_frame(&many_colours(), "scene", "caption", 500);
    let gif = written(&film, &scratch);
    assert_eq!(gif.frames.len(), 3);
    for (i, (_, palette)) in gif.frames.iter().enumerate() {
        let palette = palette
            .as_ref()
            .unwrap_or_else(|| panic!("frame {i} has no local palette"));
        assert!(!palette.is_empty() && palette.len() % 3 == 0, "frame {i}");
        assert!(
            palette.len() / 3 <= 256,
            "frame {i}: {} colours",
            palette.len() / 3
        );
    }
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_frame_of_many_colours_keeps_its_size_and_delay() {
    let dir = film_fonts!();
    let scratch = Scratch::new("many");
    let mut film = film(&dir, "iterm2");
    film.add_frame(&many_colours(), "scene", "caption", 1230);
    let gif = written(&film, &scratch);
    assert_eq!(gif.frames.len(), 1);
    assert_eq!(gif.frames[0].0, 123);
    assert_eq!(
        (gif.width, gif.height),
        ((40 * W) as u16, ((8 + 2) * H) as u16)
    );
}

#[test]
#[ignore = "full e2e suite"]
fn ac5_a_film_without_a_writable_place_gives_an_error() {
    let dir = film_fonts!();
    let scratch = Scratch::new("nowhere");
    let mut film = film(&dir, "iterm2");
    film.add_frame(&text(30, 0), "scene", "caption", 500);
    let missing = scratch.0.join("no-such-folder").join("out.gif");
    assert!(film.write(&missing).is_err());
}
