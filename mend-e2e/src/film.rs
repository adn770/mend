//! Filming a scene (S095, D078): a scene is a list of steps played on a running session; with a
//! [`Film`] every step adds frames and the film is written as an animated GIF.

use std::fs::File;
use std::path::Path;

use crate::gallery::{Fonts, Host, Picture};
use crate::{Mend, Screen};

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
    /// A step pressing `keys` (S031 notation) with `description`.
    pub fn press(_keys: &str, _description: &str, _scene: &str, _millis: u32) -> Step {
        todo!("S095")
    }
    /// A step typing `text`.
    pub fn type_text(_text: &str, _scene: &str, _millis: u32) -> Step {
        todo!("S095")
    }
    /// A step waiting for `text` on the screen, with the caption `caption`.
    pub fn wait_for(_text: &str, _scene: &str, _caption: &str, _millis: u32) -> Step {
        todo!("S095")
    }
}

/// The key caption of pressing `keys`, two spaces, then `description`.
pub fn key_caption(_keys: &str, _description: &str) -> String {
    todo!("S095")
}

/// The caption of a typing step.
pub fn type_caption(_text: &str) -> String {
    todo!("S095")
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

/// The picture of one frame: the screen with a caption strip of two rows below it.
pub fn frame_picture(
    _screen: &Screen,
    _fonts: &Fonts,
    _profile: &str,
    _scene: &str,
    _caption: &str,
) -> Picture {
    todo!("S095")
}

/// The frames of a scene filmed so far.
pub struct Film {
    frames: Vec<Frame>,
}

impl Film {
    /// An empty film drawn in `fonts` for `profile`.
    pub fn new(_fonts: Fonts, _profile: &str) -> Film {
        todo!("S095")
    }
    /// An empty film with the fonts `host` finds, or the reason they are missing.
    pub fn open(_host: &Host, _profile: &str) -> Result<Film, String> {
        todo!("S095")
    }
    /// Adds one frame of `screen` with the caption rows, held for `millis` milliseconds.
    pub fn add_frame(&mut self, _screen: &Screen, _scene: &str, _caption: &str, _millis: u32) {
        todo!("S095")
    }
    /// The frames added so far.
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }
    /// Writes the frames as a GIF at `path`.
    pub fn write(&self, _path: &Path) -> Result<(), String> {
        todo!("S095")
    }
}

/// Plays `steps` on `mend`; with a `film`, adds the frames of each step.
pub fn play(_mend: &mut Mend, _steps: &[Step], _film: Option<&mut Film>) {
    todo!("S095")
}

/// Writes the file at `path` through `write`, renamed over `path` only once whole.
fn replace_file(
    _path: &Path,
    _write: impl FnOnce(File) -> Result<(), String>,
) -> Result<(), String> {
    todo!("S095")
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
