//! Filming a scene (S095, D078): a scene is a list of steps played on a running session; with a
//! [`Film`] every step adds frames, the gallery's picture of the screen with a caption strip of
//! two rows below it, and the film is written as an animated GIF.

use std::fs::File;
use std::io::BufWriter;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use mend_core::keymap::{KeyNotation, KeySequence};

use crate::gallery::{CELL_HEIGHT, CELL_WIDTH, Fonts, Host, Picture, draw_screen, find_fonts};
use crate::screen::{Cell, Cursor, CursorShape, Modes};
use crate::{Mend, Screen};

/// The command that fetches the fonts, named when they are missing (AC7).
const FONT_SCRIPT: &str = "python3 scripts/gallery_fonts.py ensure";
/// How long the frame of each word but the last of a typing step stays, in milliseconds.
const WORD_MILLIS: u32 = 250;
/// The NeuQuant speed for frames of more than 256 colours: the `gif` crate's middle ground
/// between quality (1) and speed (30).
const QUANTISE_SPEED: i32 = 10;
/// The demo terminal's columns (D078, S100).
pub const DEMO_COLUMNS: u16 = 140;
/// The demo terminal's rows (D078, S100).
pub const DEMO_ROWS: u16 = 36;
/// The caption strip's rows under the terminal.
const CAPTION_ROWS: u32 = 2;
/// A filmed GIF's picture: the demo terminal and its caption rows in gallery cells.
const DEMO_PIXELS: (u32, u32) = (
    DEMO_COLUMNS as u32 * CELL_WIDTH,
    (DEMO_ROWS as u32 + CAPTION_ROWS) * CELL_HEIGHT,
);
/// How long a filmed GIF may last, in milliseconds (D078).
const DEMO_MILLIS: RangeInclusive<u64> = 10_000..=20_000;
/// A filmed GIF stays under this many bytes, 5 MB (D078).
const MAX_GIF_BYTES: u64 = 5 * 1024 * 1024;

/// The terminal the demo scenes run in (D078, S100): the `iterm2` profile at 140 columns and 36
/// rows, twenty columns wider and four rows shorter than the harness's 120 x 40.
pub fn demo_term() -> crate::Term {
    crate::Term::iterm2().size(DEMO_COLUMNS, DEMO_ROWS)
}

/// Where a filming run writes the GIF of scene `name` (S101 AC1, D078): `target/demos/<name>.gif`
/// at the workspace's root.
pub fn demo_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/demos")
        .join(format!("{name}.gif"))
}

/// Checks a filmed GIF's bytes (S101 AC2, D078): they decode, last 10 to 20 seconds, are 1400 x
/// 912 pixels and are under 5 MB (5 x 1024 x 1024 bytes); an error says which check failed and
/// names the offending value: the length in milliseconds (`9000`), the size as `WIDTHxHEIGHT`
/// (`1401x912`) or the size in bytes.
pub fn check_gif(gif: &[u8]) -> Result<(), String> {
    let bytes = gif.len() as u64;
    if bytes >= MAX_GIF_BYTES {
        return Err(format!("{bytes} bytes, not under {MAX_GIF_BYTES}"));
    }
    let mut decoder = gif::DecodeOptions::new()
        .read_info(gif)
        .map_err(|e| format!("not a GIF: {e}"))?;
    let size = (u32::from(decoder.width()), u32::from(decoder.height()));
    if size != DEMO_PIXELS {
        return Err(format!(
            "{}x{} pixels, not {}x{}",
            size.0, size.1, DEMO_PIXELS.0, DEMO_PIXELS.1
        ));
    }
    let mut centis = 0u64;
    while let Some(frame) = decoder
        .read_next_frame()
        .map_err(|e| format!("a frame does not decode: {e}"))?
    {
        centis += u64::from(frame.delay);
    }
    let millis = centis * 10;
    if !DEMO_MILLIS.contains(&millis) {
        return Err(format!(
            "lasts {millis} ms, not {} to {}",
            DEMO_MILLIS.start(),
            DEMO_MILLIS.end()
        ));
    }
    Ok(())
}

/// Runs `check` on the file at `path` and removes the file when the check fails or the file
/// cannot be read (S101 AC2), so that a filmed GIF that fails its checks is never left for
/// `scripts/publish-demos.sh` to publish; the error names the path.
pub fn keep_checked(
    path: &Path,
    check: impl FnOnce(&[u8]) -> Result<(), String>,
) -> Result<(), String> {
    let checked = std::fs::read(path)
        .map_err(|e| e.to_string())
        .and_then(|bytes| check(&bytes));
    checked.map_err(|e| {
        let _ = std::fs::remove_file(path);
        format!("{}: {e}", path.display())
    })
}

/// What a step does on the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Presses a key or a sequence in the notation of S031, as [`Mend::press`].
    Press(String),
    /// Types text, as [`Mend::type_text`].
    Type(String),
    /// Waits until the screen shows the text, as [`Mend::wait_for_text`].
    WaitFor(String),
}

/// One step of a scene: an action, the two caption rows and how long its frame stays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// What to do.
    pub action: Action,
    /// The scene line, the first caption row.
    pub scene: String,
    /// The key caption, the second caption row.
    pub caption: String,
    /// How long the frame after the action stays on screen, in milliseconds.
    pub millis: u32,
}

impl Step {
    /// A step pressing `keys` (S031 notation); its caption is [`key_caption`] of `keys` and
    /// `description`.
    pub fn press(keys: &str, description: &str, scene: &str, millis: u32) -> Step {
        Step {
            action: Action::Press(keys.to_string()),
            scene: scene.to_string(),
            caption: key_caption(keys, description),
            millis,
        }
    }
    /// A step typing `text`; its caption is [`type_caption`] of `text`.
    pub fn type_text(text: &str, scene: &str, millis: u32) -> Step {
        Step {
            action: Action::Type(text.to_string()),
            scene: scene.to_string(),
            caption: type_caption(text),
            millis,
        }
    }
    /// A step waiting for `text` on the screen, with the caption `caption`.
    pub fn wait_for(text: &str, scene: &str, caption: &str, millis: u32) -> Step {
        Step {
            action: Action::WaitFor(text.to_string()),
            scene: scene.to_string(),
            caption: caption.to_string(),
            millis,
        }
    }
    /// How long the frames [`play`] films for this step stay on screen in all, in
    /// milliseconds: its hold, and for a typing step 250 ms more for each word but the last.
    pub fn duration(&self) -> u32 {
        match &self.action {
            Action::Type(text) => {
                let held = u32::try_from(words(text).len().saturating_sub(1)).unwrap_or(u32::MAX);
                WORD_MILLIS.saturating_mul(held).saturating_add(self.millis)
            }
            Action::Press(_) | Action::WaitFor(_) => self.millis,
        }
    }
}

/// The key caption of pressing `keys` (S031 notation, one key or a sequence): the keys in the
/// Mac notation of the keys overlay (D070), two spaces, then `description`. Panics when `keys`
/// is not in that notation, as [`Mend::press`] does.
pub fn key_caption(keys: &str, description: &str) -> String {
    let sequence =
        KeySequence::parse(keys).unwrap_or_else(|e| panic!("key_caption({keys:?}): {e}"));
    format!("{}  {description}", KeyNotation::Mac.sequence(&sequence))
}

/// The caption of a typing step: `type`, two spaces, then `text` in double quotes.
pub fn type_caption(text: &str) -> String {
    format!("type  \"{text}\"")
}

/// One frame of a film: a picture and how long it stays, in milliseconds.
pub struct Frame {
    picture: Picture,
    millis: u32,
}

impl Frame {
    /// The picture: the terminal and the caption strip.
    pub fn picture(&self) -> &Picture {
        &self.picture
    }
    /// How long the frame stays on screen, in milliseconds.
    pub fn millis(&self) -> u32 {
        self.millis
    }
}

/// The picture of one frame: the gallery's picture of `screen` in `fonts` for `profile`, with a
/// caption strip of two cell rows below it, in the same font and cell size, on the profile's
/// background: `scene` on the first row and `caption` on the second, each cut at the screen's
/// width.
pub fn frame_picture(
    screen: &Screen,
    fonts: &Fonts,
    profile: &str,
    scene: &str,
    caption: &str,
) -> Picture {
    let (columns, _) = screen.size();
    let terminal = draw_screen(screen, fonts, profile);
    let strip = draw_screen(&strip(columns, [scene, caption]), fonts, profile);
    let [r, g, b, _] = strip.pixel(0, 0);
    terminal.above(&strip, [r, g, b])
}

/// A screen of two rows, `columns` wide, holding `lines` in the terminal's own colours, with
/// the cursor hidden.
fn strip(columns: u16, lines: [&str; 2]) -> Screen {
    let width = usize::from(columns);
    let cells = lines
        .iter()
        .flat_map(|line| {
            let mut chars: Vec<char> = line
                .chars()
                .map(|ch| if ch.is_control() { ' ' } else { ch })
                .take(width)
                .collect();
            chars.resize(width, ' ');
            chars.into_iter().map(|ch| Cell::plain(ch, false))
        })
        .collect();
    let cursor = Cursor {
        col: 0,
        row: 0,
        shape: CursorShape::Block,
        visible: false,
    };
    let modes = Modes {
        alt_screen: false,
        kitty_flags: 0,
        mouse_reporting: false,
        bracketed_paste: false,
    };
    Screen::new(columns, 2, cells, cursor, modes)
}

/// A frame's delay in hundredths of a second: `millis` rounded, at least 2 (AC5).
fn delay(millis: u32) -> u16 {
    let hundredths = millis.saturating_add(5) / 10;
    u16::try_from(hundredths).unwrap_or(u16::MAX).max(2)
}

/// The frames of a scene filmed so far, drawn in one set of fonts for one profile.
pub struct Film {
    fonts: Fonts,
    profile: String,
    frames: Vec<Frame>,
}

impl Film {
    /// An empty film drawn in `fonts` for `profile`.
    pub fn new(fonts: Fonts, profile: &str) -> Film {
        Film {
            fonts,
            profile: profile.to_string(),
            frames: Vec::new(),
        }
    }
    /// An empty film with the fonts `host` finds (see `gallery::find_fonts`), or the reason
    /// they are missing, naming `python3 scripts/gallery_fonts.py ensure`.
    pub fn open(host: &Host, profile: &str) -> Result<Film, String> {
        let fonts = find_fonts(&*host.var, &*host.ensure)
            .and_then(|dir| Fonts::load(&dir))
            .map_err(|why| {
                format!("mend-e2e: cannot film without the fonts: {why}; run {FONT_SCRIPT}")
            })?;
        Ok(Film::new(fonts, profile))
    }
    /// Adds one frame of `screen` with the caption rows, held for `millis` milliseconds.
    pub fn add_frame(&mut self, screen: &Screen, scene: &str, caption: &str, millis: u32) {
        let picture = frame_picture(screen, &self.fonts, &self.profile, scene, caption);
        self.frames.push(Frame { picture, millis });
    }
    /// The frames added so far.
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }
    /// Writes the frames as a GIF at `path` (AC5): each frame quantised to its own palette of
    /// at most 256 colours and delayed by its hold time, the whole looping forever. The GIF is
    /// as large as the largest frame; each frame stands at its top left. An error says why when
    /// there is no frame, a frame is too large for a GIF or the file cannot be written; the file
    /// is written beside `path` and renamed over it once whole, so a failed write leaves what
    /// was at `path`.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        if self.frames.is_empty() {
            return Err("a film without frames has nothing to write".to_string());
        }
        let sizes = self
            .frames
            .iter()
            .map(|frame| gif_size(frame.picture()))
            .collect::<Result<Vec<_>, _>>()?;
        let width = sizes.iter().map(|(w, _)| *w).max().unwrap_or(0);
        let height = sizes.iter().map(|(_, h)| *h).max().unwrap_or(0);
        replace_file(path, |file| {
            let at = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
            let mut encoder =
                gif::Encoder::new(BufWriter::new(file), width, height, &[]).map_err(|e| at(&e))?;
            encoder
                .set_repeat(gif::Repeat::Infinite)
                .map_err(|e| at(&e))?;
            for (frame, (width, height)) in self.frames.iter().zip(sizes) {
                let mut rgba = frame.picture().rgba();
                let mut gif_frame =
                    gif::Frame::from_rgba_speed(width, height, &mut rgba, QUANTISE_SPEED);
                gif_frame.delay = delay(frame.millis());
                encoder.write_frame(&gif_frame).map_err(|e| at(&e))?;
            }
            encoder
                .into_inner()
                .map_err(|e| at(&e))?
                .into_inner()
                .map_err(|e| at(&e.error()))?
                .sync_all()
                .map_err(|e| at(&e))
        })
    }
}

/// The size of `picture` as a GIF holds it, or why it is too large.
fn gif_size(picture: &Picture) -> Result<(u16, u16), String> {
    let (width, height) = (picture.width(), picture.height());
    match (u16::try_from(width), u16::try_from(height)) {
        (Ok(w), Ok(h)) => Ok((w, h)),
        _ => Err(format!(
            "a frame of {width}x{height} pixels is too large for a GIF"
        )),
    }
}

/// Plays `steps` on `mend`: runs each action and waits for the screen to settle; with a `film`,
/// adds the frames of each step after its action.
pub fn play(mend: &mut Mend, steps: &[Step], mut film: Option<&mut Film>) {
    for step in steps {
        let mut add = |mend: &Mend, millis: u32| {
            if let Some(film) = film.as_deref_mut() {
                film.add_frame(&mend.screen(), &step.scene, &step.caption, millis);
            }
        };
        match &step.action {
            Action::Press(keys) => {
                mend.press(keys);
                mend.settle();
                add(mend, step.millis);
            }
            Action::WaitFor(text) => {
                mend.wait_for_text(text);
                add(mend, step.millis);
            }
            Action::Type(text) => {
                let words = words(text);
                let last = words.len().saturating_sub(1);
                for (i, word) in words.iter().enumerate() {
                    mend.type_text(word);
                    mend.settle();
                    add(mend, if i == last { step.millis } else { WORD_MILLIS });
                }
            }
        }
    }
}

/// `text` cut into the pieces typed one frame each: every word with the blanks before it, the
/// blanks at the end with the last word; one empty piece for an empty text.
fn words(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let (mut from, mut blanks_from, mut in_word) = (0, None, false);
    for (at, ch) in text.char_indices() {
        if ch.is_whitespace() {
            blanks_from = blanks_from.or(Some(at));
        } else {
            // A word after blanks that follow an earlier word starts a new piece at the blanks.
            if let (Some(start), true) = (blanks_from, in_word) {
                pieces.extend(text.get(from..start));
                from = start;
            }
            blanks_from = None;
            in_word = true;
        }
    }
    pieces.extend(text.get(from..));
    pieces
}

/// Writes the file at `path` through `write`, into a sibling file named after it with `.part`
/// added, renamed over `path` only once `write` has succeeded: a failure leaves what was at
/// `path` untouched and removes the partial file.
fn replace_file(path: &Path, write: impl FnOnce(File) -> Result<(), String>) -> Result<(), String> {
    let name = path
        .file_name()
        .ok_or_else(|| format!("{}: not a file name", path.display()))?;
    let mut part_name = name.to_os_string();
    part_name.push(".part");
    let part = path.with_file_name(part_name);
    let at = |e: &dyn std::fmt::Display| format!("{}: {e}", part.display());
    let written = File::create(&part)
        .map_err(|e| at(&e))
        .and_then(write)
        .and_then(|()| {
            std::fs::rename(&part, path).map_err(|e| format!("{}: {e}", path.display()))
        });
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn scratch(label: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mend-e2e-s095-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        dir
    }

    #[test]
    fn a_steps_duration_is_its_hold_plus_250_ms_per_typed_word_but_the_last() {
        assert_eq!(Step::press("down", "next row", "s", 400).duration(), 400);
        assert_eq!(Step::wait_for("x", "s", "c", 700).duration(), 700);
        assert_eq!(Step::type_text("greet", "s", 900).duration(), 900);
        assert_eq!(
            Step::type_text(" to every user", "s", 2000).duration(),
            2500
        );
        assert_eq!(Step::type_text("", "s", 100).duration(), 100);
    }

    #[test]
    fn ac5_a_failed_write_leaves_the_old_file_and_no_partial_one() {
        let dir = scratch("failed-write");
        let path = dir.join("film.gif");
        std::fs::write(&path, b"a good film").expect("the old file");
        let result = replace_file(&path, |mut file| {
            file.write_all(b"half a f").map_err(|e| e.to_string())?;
            Err("the encoder failed".to_string())
        });
        assert_eq!(result, Err("the encoder failed".to_string()));
        assert_eq!(std::fs::read(&path).ok(), Some(b"a good film".to_vec()));
        let left: Vec<_> = std::fs::read_dir(&dir)
            .expect("the scratch folder")
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(left, ["film.gif"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ac5_a_whole_write_replaces_the_old_file() {
        let dir = scratch("whole-write");
        let path = dir.join("film.gif");
        std::fs::write(&path, b"an old film").expect("the old file");
        let result = replace_file(&path, |mut file| {
            file.write_all(b"a new film").map_err(|e| e.to_string())
        });
        assert_eq!(result, Ok(()));
        assert_eq!(std::fs::read(&path).ok(), Some(b"a new film".to_vec()));
        let left: Vec<_> = std::fs::read_dir(&dir)
            .expect("the scratch folder")
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(left, ["film.gif"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
