//! The PNG gallery (S073, D072): signatures only, until the implementation.
#![allow(unused_variables, clippy::too_many_arguments)]

use std::path::{Path, PathBuf};

use crate::screen::Screen;
use crate::snapshot::Snapshot;

/// The width in pixels of one cell of a picture.
pub const CELL_WIDTH: u32 = 10;
/// The height in pixels of one cell of a picture.
pub const CELL_HEIGHT: u32 = 24;
/// The file of the Regular font.
pub const REGULAR_FONT: &str = "IosevkaTermNerdFontMono-Regular.ttf";
/// The file of the Bold font.
pub const BOLD_FONT: &str = "IosevkaTermNerdFontMono-Bold.ttf";

/// The Regular and Bold fonts the pictures are drawn with.
#[derive(Clone)]
pub struct Fonts;

impl Fonts {
    /// Loads the two fonts from `folder`.
    pub fn load(folder: &Path) -> Result<Fonts, String> {
        todo!("S073")
    }
}

/// Which snapshot a picture shows.
#[doc(hidden)]
pub struct Entry<'a> {
    /// The test file's module.
    pub suite: &'a str,
    /// The test function.
    pub test: &'a str,
    /// The step.
    pub step: &'a str,
    /// The terminal profile.
    pub profile: &'a str,
}

/// The files `Gallery::add` wrote.
#[doc(hidden)]
pub struct Added {
    /// The new picture.
    pub picture: PathBuf,
    /// Its metadata file.
    pub metadata: PathBuf,
    /// The picture of the stored screen, when it differs.
    pub previous: Option<PathBuf>,
}

/// A function giving the value of an environment variable.
#[doc(hidden)]
pub type VarFn = Box<dyn Fn(&str) -> Option<String>>;

/// The environment the gallery runs in.
#[doc(hidden)]
pub struct Host {
    /// Reads the variables.
    pub var: VarFn,
    /// Runs the font script's `ensure`.
    pub ensure: Box<dyn Fn() -> Result<PathBuf, String>>,
    /// Prints one line.
    pub say: Box<dyn Fn(&str)>,
}

/// The folder holding the fonts.
#[doc(hidden)]
pub fn find_fonts(
    var: &dyn Fn(&str) -> Option<String>,
    ensure: &dyn Fn() -> Result<PathBuf, String>,
) -> Result<PathBuf, String> {
    todo!("S073")
}

/// A gallery folder.
pub struct Gallery;

impl Gallery {
    /// A gallery writing into `folder`.
    pub fn open(folder: PathBuf, host: Host) -> Gallery {
        todo!("S073")
    }

    /// Draws `screen` as `entry` and rebuilds the index.
    pub fn add(&self, entry: &Entry, screen: &Screen, stored: Option<&str>) -> Option<Added> {
        todo!("S073")
    }
}

/// A drawn snapshot.
pub struct Picture;

impl Picture {
    /// The width in pixels.
    pub fn width(&self) -> u32 {
        todo!("S073")
    }
    /// The height in pixels.
    pub fn height(&self) -> u32 {
        todo!("S073")
    }
    /// The pixel at `x`, `y`.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        todo!("S073")
    }
}

/// Draws a snapshot.
pub fn draw(snapshot: &Snapshot, fonts: &Fonts, profile: &str, outlined: &[(u16, u16)]) -> Picture {
    todo!("S073")
}

/// The cells whose look differs.
pub fn changed_cells(old: &Snapshot, new: &Snapshot) -> Vec<(u16, u16)> {
    todo!("S073")
}

/// The name a snapshot is stored under.
#[doc(hidden)]
pub fn snapshot_name(test: &str, step: &str) -> String {
    todo!("S073")
}

/// The test function out of a type name.
#[doc(hidden)]
pub fn test_name(type_name: &str) -> String {
    todo!("S073")
}

/// The snapshot text inside an insta file.
#[doc(hidden)]
pub fn stored_body(contents: &str) -> Option<String> {
    todo!("S073")
}

/// The stored snapshot, if any.
#[doc(hidden)]
pub fn stored_snapshot(manifest_dir: &str, file: &str, module: &str, name: &str) -> Option<String> {
    todo!("S073")
}

/// The default gallery folder.
pub fn default_folder(target_tmpdir: Option<&str>) -> Result<PathBuf, String> {
    todo!("S073")
}

/// What `snapshot!` does.
#[doc(hidden)]
pub fn take_snapshot(screen: &Screen, profile: &str, step: &str) {
    todo!("S073")
}

/// Takes a screen snapshot of `mend` named after the calling test and `step`.
#[macro_export]
macro_rules! snapshot {
    ($mend:expr, $step:expr) => {{
        let mend = &$mend;
        $crate::gallery::take_snapshot(&mend.screen(), &mend.profile(), $step)
    }};
}
