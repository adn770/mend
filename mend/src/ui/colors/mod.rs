//! Colour depth, themes, diff palettes and coloured-underline support (S037; D011, D013, D030,
//! D031, D042, D044, D053, D060, D063). Pure: every input, including what the terminal answered,
//! is an argument.

use std::fmt;
use std::path::{Path, PathBuf};

use mend_core::config::{ColorSetting, Config, UnderlineColor};
use ratatui::style::Style;

/// A colour as red, green and blue bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// How many colours the terminal shows (D053).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// 24-bit colour.
    Truecolor,
    /// The xterm 256-colour palette.
    Colors256,
    /// The terminal's own 16 colours.
    Colors16,
    /// No colour.
    None,
}

/// A dark or light background, and the diff set chosen with it (D030).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Background {
    /// A dark background.
    Dark,
    /// A light background.
    Light,
}

/// The kinds of change a line or a word can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// A changed line or word.
    Changed,
    /// An added line or word.
    Added,
    /// A removed line or word.
    Removed,
}

/// The sections of a conflict block (D042).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// Our side.
    Ours,
    /// The common ancestor (`|||||||`).
    Ancestor,
    /// Their side.
    Theirs,
}

/// The environment variables colour detection reads; `None` is unset. The caller fills it from
/// the process environment at start-up (S045, S046), so everything here stays testable.
#[derive(Clone, Debug, Default)]
pub struct Env {
    /// `COLORTERM`.
    pub colorterm: Option<String>,
    /// `TERM`.
    pub term: Option<String>,
    /// `TERM_PROGRAM`.
    pub term_program: Option<String>,
    /// `NO_COLOR`.
    pub no_color: Option<String>,
    /// `COLORFGBG`.
    pub colorfgbg: Option<String>,
    /// `TMUX`.
    pub tmux: Option<String>,
    /// `VTE_VERSION`.
    pub vte_version: Option<String>,
}

/// The terminfo capabilities for coloured underlines, read by S045.
#[derive(Clone, Copy, Debug, Default)]
pub struct Terminfo {
    /// The entry has `Smulx`.
    pub smulx: bool,
    /// The entry has `Setulc`.
    pub setulc: bool,
}

/// An unknown theme name: the configuration file, the line and the problem (D030, D063).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeError {
    path: PathBuf,
    line: Option<usize>,
    message: String,
}

impl ThemeError {
    /// The configuration file.
    pub fn path(&self) -> &Path {
        todo!("S037")
    }

    /// The 1-based line of the setting.
    pub fn line(&self) -> Option<usize> {
        todo!("S037")
    }

    /// The problem, naming the theme.
    pub fn message(&self) -> &str {
        todo!("S037")
    }
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("S037")
    }
}

impl std::error::Error for ThemeError {}

/// The styles every widget draws with.
#[derive(Clone, Debug)]
pub struct Styles {
    _todo: (),
}

impl Styles {
    /// The styles of one palette; `coloured_underline` gives the empty-side underline the colour
    /// of its change.
    pub fn new(depth: Depth, set: Background, coloured_underline: bool) -> Styles {
        let _ = (depth, set, coloured_underline);
        todo!("S037")
    }

    /// A whole changed line (background).
    pub fn line(&self, change: Change) -> Style {
        let _ = change;
        todo!("S037")
    }

    /// A changed word (background, stronger than the line).
    pub fn word(&self, change: Change) -> Style {
        let _ = change;
        todo!("S037")
    }

    /// A status code (foreground): `M A D R C T ? U ! ✓`.
    pub fn status(&self, code: char) -> Style {
        let _ = code;
        todo!("S037")
    }

    /// A section of a conflict block (background).
    pub fn conflict(&self, section: Section) -> Style {
        let _ = section;
        todo!("S037")
    }

    /// The row above the gap on the empty side of a change: underlined.
    pub fn empty_side(&self, change: Change) -> Style {
        let _ = change;
        todo!("S037")
    }
}

/// What `resolve` needs, all of it already read.
pub struct Inputs<'a> {
    /// The environment.
    pub env: &'a Env,
    /// The parsed configuration.
    pub config: &'a Config,
    /// The configuration file, for errors.
    pub config_path: &'a Path,
    /// The terminfo capabilities.
    pub terminfo: Terminfo,
    /// The background colour the terminal answered, if it did.
    pub background: Option<Rgb>,
}

/// The decisions of this story.
#[derive(Clone, Debug)]
pub struct Resolved {
    /// The colour depth.
    pub depth: Depth,
    /// The `two-face` name of the syntax theme.
    pub syntax_theme: String,
    /// The diff set.
    pub set: Background,
    /// The styles.
    pub styles: Styles,
}

/// The colour depth from the environment alone (D053).
pub fn detect_depth(env: &Env) -> Depth {
    let _ = env;
    todo!("S037")
}

/// The colour depth with the `color` setting applied (D053, D031).
pub fn resolve_depth(env: &Env, setting: ColorSetting) -> Depth {
    let _ = (env, setting);
    todo!("S037")
}

/// The nearest of the xterm palette entries 16 to 255 (D053, D063).
pub fn rgb_to_256(color: Rgb) -> u8 {
    let _ = color;
    todo!("S037")
}

/// The background named by the last field of `COLORFGBG` (D063).
pub fn background_from_colorfgbg(value: &str) -> Option<Background> {
    let _ = value;
    todo!("S037")
}

/// Whether a colour is dark: relative luminance below 0.5 (D063).
pub fn is_dark(color: Rgb) -> bool {
    let _ = color;
    todo!("S037")
}

/// Whether the terminal should be asked for its background colour (D030): only when `theme` is
/// unset, since a set `theme` is used on any background.
pub fn needs_background_query(config: &Config) -> bool {
    let _ = config;
    todo!("S037")
}

/// Whether coloured underlines are used (D031, D060, D063).
pub fn coloured_underlines(setting: UnderlineColor, terminfo: &Terminfo, env: &Env) -> bool {
    let _ = (setting, terminfo, env);
    todo!("S037")
}

/// The diff set of a forced `theme`, from its own background colour (D063).
fn set_of_theme(background: Option<Rgb>) -> Background {
    let _ = background;
    todo!("S037")
}

/// Decide depth, syntax theme, diff set and styles.
pub fn resolve(inputs: &Inputs<'_>) -> Result<Resolved, ThemeError> {
    let _ = inputs;
    todo!("S037")
}

#[cfg(test)]
mod tests;
