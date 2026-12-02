//! Colour depth, themes, diff palettes and coloured-underline support (S037; D011, D013, D030,
//! D031, D042, D044, D053, D060, D063). Pure: every input, including what the terminal answered,
//! is an argument.

use std::fmt;
use std::path::{Path, PathBuf};

use mend_core::compare::ChangeKind;
use mend_core::config::{ColorSetting, Config, ThemeName, UnderlineColor};
use ratatui::style::{Color, Modifier, Style};
use two_face::re_exports::syntect::highlighting::Theme;
use two_face::theme::LazyThemeSet;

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

impl From<ChangeKind> for Change {
    /// The palette entry of a kind of change in the comparison.
    fn from(kind: ChangeKind) -> Change {
        match kind {
            ChangeKind::Changed => Change::Changed,
            ChangeKind::Added => Change::Added,
            ChangeKind::Removed => Change::Removed,
        }
    }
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

/// The environment variables colour detection and the key notation (D070) read; `None` is unset. The caller fills it from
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
    /// `LC_TERMINAL`, which iTerm2 sets and SSH usually forwards (D070).
    pub lc_terminal: Option<String>,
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
    fn unknown(path: &Path, theme: &ThemeName) -> ThemeError {
        ThemeError {
            path: path.to_path_buf(),
            line: theme.line,
            message: format!("unknown theme '{}'", theme.name),
        }
    }

    /// The configuration file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The 1-based line of the setting.
    pub fn line(&self) -> Option<usize> {
        self.line
    }

    /// The problem, naming the theme.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.display();
        match self.line {
            Some(line) => write!(f, "{path}:{line}: {}", self.message),
            None => write!(f, "{path}: {}", self.message),
        }
    }
}

impl std::error::Error for ThemeError {}

/// One value per kind of change.
#[derive(Clone, Copy, Debug)]
struct PerChange<C> {
    changed: C,
    added: C,
    removed: C,
}

impl<C: Copy> PerChange<C> {
    fn get(&self, change: Change) -> C {
        match change {
            Change::Changed => self.changed,
            Change::Added => self.added,
            Change::Removed => self.removed,
        }
    }

    fn map<D>(&self, f: impl Fn(C) -> D) -> PerChange<D> {
        PerChange {
            changed: f(self.changed),
            added: f(self.added),
            removed: f(self.removed),
        }
    }
}

/// The foreground hues of the status codes (D011, D063).
#[derive(Clone, Copy, Debug)]
struct Hues<C> {
    blue: C,
    green: C,
    magenta: C,
    cyan: C,
    grey: C,
    orange: C,
    yellow: C,
}

impl<C: Copy> Hues<C> {
    fn map<D>(&self, f: impl Fn(C) -> D) -> Hues<D> {
        Hues {
            blue: f(self.blue),
            green: f(self.green),
            magenta: f(self.magenta),
            cyan: f(self.cyan),
            grey: f(self.grey),
            orange: f(self.orange),
            yellow: f(self.yellow),
        }
    }

    fn for_code(&self, code: char) -> Option<C> {
        match code {
            'M' | 'T' => Some(self.blue),
            'A' | '✓' => Some(self.green),
            'D' => Some(self.magenta),
            'R' | 'C' => Some(self.cyan),
            '?' => Some(self.grey),
            'U' => Some(self.orange),
            '!' => Some(self.yellow),
            _ => None,
        }
    }
}

/// The diff and conflict backgrounds; ours uses the changed line colour (D042, D063).
#[derive(Clone, Copy, Debug)]
struct Backgrounds<C> {
    line: PerChange<C>,
    word: PerChange<C>,
    theirs: C,
    ancestor: C,
}

impl<C: Copy> Backgrounds<C> {
    fn map<D>(&self, f: impl Fn(C) -> D) -> Backgrounds<D> {
        Backgrounds {
            line: self.line.map(&f),
            word: self.word.map(&f),
            theirs: f(self.theirs),
            ancestor: f(self.ancestor),
        }
    }
}

/// A whole palette in one kind of colour value.
#[derive(Clone, Copy, Debug)]
struct Palette<C> {
    bg: Backgrounds<C>,
    hues: Hues<C>,
}

const fn hex(value: u32) -> Rgb {
    Rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

/// The `two-face` theme that draws with the terminal's own 16 colours (D053).
const ANSI_THEME: &str = "ansi";

/// The truecolor palette, dark set (AC12, AC13).
const DARK: Palette<Rgb> = Palette {
    bg: Backgrounds {
        line: PerChange {
            changed: hex(0x1f2f4a),
            added: hex(0x1e3a28),
            removed: hex(0x3a1f3a),
        },
        word: PerChange {
            changed: hex(0x33507d),
            added: hex(0x2f6a43),
            removed: hex(0x6a2f6a),
        },
        theirs: hex(0x4a341f),
        ancestor: hex(0x2e2e2e),
    },
    hues: Hues {
        blue: hex(0x6ea8fe),
        green: hex(0x7ee2a8),
        magenta: hex(0xe08ae0),
        cyan: hex(0x6fd6e0),
        grey: hex(0x9aa0a6),
        orange: hex(0xf0a35e),
        yellow: hex(0xe6d36a),
    },
};

/// The truecolor palette, light set (AC12, AC13).
const LIGHT: Palette<Rgb> = Palette {
    bg: Backgrounds {
        line: PerChange {
            changed: hex(0xdde8fb),
            added: hex(0xddf3e3),
            removed: hex(0xf5dff3),
        },
        word: PerChange {
            changed: hex(0xb9cff5),
            added: hex(0xb2e2bf),
            removed: hex(0xe8b9e3),
        },
        theirs: hex(0xfbe8d6),
        ancestor: hex(0xececec),
    },
    hues: Hues {
        blue: hex(0x1f5fbf),
        green: hex(0x1b7f3b),
        magenta: hex(0x9b2f9b),
        cyan: hex(0x1b7f8a),
        grey: hex(0x5f6368),
        orange: hex(0xb35900),
        yellow: hex(0x8a7400),
    },
};

/// The fixed 256-colour backgrounds, dark set (AC18): the faint tints map to greys.
const DARK_256: Backgrounds<u8> = Backgrounds {
    line: PerChange {
        changed: 17,
        added: 22,
        removed: 53,
    },
    word: PerChange {
        changed: 25,
        added: 28,
        removed: 90,
    },
    theirs: 58,
    ancestor: 236,
};

/// The fixed 256-colour backgrounds, light set (AC18).
const LIGHT_256: Backgrounds<u8> = Backgrounds {
    line: PerChange {
        changed: 189,
        added: 194,
        removed: 225,
    },
    word: PerChange {
        changed: 153,
        added: 151,
        removed: 182,
    },
    theirs: 224,
    ancestor: 254,
};

/// The 16-colour set (AC3). Words are the bright variant on a dark background and the normal
/// one on a light background, so they stand out from the line in both.
fn palette_16(set: Background) -> Palette<Color> {
    let (normal, bright) = (
        PerChange {
            changed: Color::Blue,
            added: Color::Green,
            removed: Color::Magenta,
        },
        PerChange {
            changed: Color::LightBlue,
            added: Color::LightGreen,
            removed: Color::LightMagenta,
        },
    );
    match set {
        Background::Dark => Palette {
            bg: Backgrounds {
                line: normal,
                word: bright,
                theirs: Color::Yellow,
                ancestor: Color::DarkGray,
            },
            hues: Hues {
                blue: Color::LightBlue,
                green: Color::LightGreen,
                magenta: Color::LightMagenta,
                cyan: Color::LightCyan,
                grey: Color::Gray,
                orange: Color::LightRed,
                yellow: Color::LightYellow,
            },
        },
        Background::Light => Palette {
            bg: Backgrounds {
                line: bright,
                word: normal,
                theirs: Color::LightYellow,
                ancestor: Color::Gray,
            },
            hues: Hues {
                blue: Color::Blue,
                green: Color::Green,
                magenta: Color::Magenta,
                cyan: Color::Cyan,
                grey: Color::DarkGray,
                orange: Color::Red,
                yellow: Color::Yellow,
            },
        },
    }
}

/// The palette of a depth and set; `None` without colour.
fn palette(depth: Depth, set: Background) -> Option<Palette<Color>> {
    let (rgb, fixed) = match set {
        Background::Dark => (DARK, DARK_256),
        Background::Light => (LIGHT, LIGHT_256),
    };
    let true_rgb = |c: Rgb| Color::Rgb(c.0, c.1, c.2);
    match depth {
        Depth::Truecolor => Some(Palette {
            bg: rgb.bg.map(true_rgb),
            hues: rgb.hues.map(true_rgb),
        }),
        Depth::Colors256 => Some(Palette {
            bg: fixed.map(Color::Indexed),
            hues: rgb.hues.map(|c| Color::Indexed(rgb_to_256(c))),
        }),
        Depth::Colors16 => Some(palette_16(set)),
        Depth::None => None,
    }
}

/// The styles every widget draws with.
#[derive(Clone, Debug)]
pub struct Styles {
    /// `None` when no colour is used (D053).
    palette: Option<Palette<Color>>,
    coloured_underline: bool,
}

impl Styles {
    /// The styles of one palette; `coloured_underline` gives the empty-side underline the colour
    /// of its change.
    pub fn new(depth: Depth, set: Background, coloured_underline: bool) -> Styles {
        Styles {
            palette: palette(depth, set),
            coloured_underline,
        }
    }

    /// A whole changed line (background).
    pub fn line(&self, change: Change) -> Style {
        match &self.palette {
            Some(p) => Style::new().bg(p.bg.line.get(change)),
            None => Style::new().add_modifier(Modifier::BOLD),
        }
    }

    /// The border and title of the focused pane or sidebar: bold in the terminal palette's ANSI
    /// cyan, bold only with colour off (D063).
    pub fn focused_border(&self) -> Style {
        let bold = Style::new().add_modifier(Modifier::BOLD);
        if self.coloured() {
            bold.fg(Color::Cyan)
        } else {
            bold
        }
    }

    /// Whether any colour is used; `false` with colour off (D053).
    pub fn coloured(&self) -> bool {
        self.palette.is_some()
    }

    /// The colour of a gutter band: its change's line colour, which bands use as foreground
    /// (D063); `None` with colour off.
    pub fn band(&self, change: Change) -> Option<Color> {
        self.palette.as_ref().map(|p| p.bg.line.get(change))
    }

    /// A changed word (background, stronger than the line).
    pub fn word(&self, change: Change) -> Style {
        match &self.palette {
            Some(p) => Style::new().bg(p.bg.word.get(change)),
            None => Style::new().add_modifier(Modifier::REVERSED),
        }
    }

    /// A status code (foreground): `M A D R C T ? U ! ✓`.
    pub fn status(&self, code: char) -> Style {
        match self.palette.and_then(|p| p.hues.for_code(code)) {
            Some(color) => Style::new().fg(color),
            None => Style::new(),
        }
    }

    /// A section of a conflict block (background).
    pub fn conflict(&self, section: Section) -> Style {
        match &self.palette {
            Some(p) => Style::new().bg(match section {
                Section::Ours => p.bg.line.changed,
                Section::Ancestor => p.bg.ancestor,
                Section::Theirs => p.bg.theirs,
            }),
            None => Style::new(),
        }
    }

    /// The row above the gap on the empty side of a change: underlined.
    pub fn empty_side(&self, change: Change) -> Style {
        let plain = Style::new().add_modifier(Modifier::UNDERLINED);
        match &self.palette {
            Some(p) if self.coloured_underline => plain.underline_color(p.bg.word.get(change)),
            _ => plain,
        }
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

/// Whether `NO_COLOR` is set to a non-empty value; an empty one is ignored (D053).
fn no_color_set(env: &Env) -> bool {
    env.no_color.as_deref().is_some_and(|v| !v.is_empty())
}

/// The colour depth from the environment alone (D053).
pub fn detect_depth(env: &Env) -> Depth {
    if no_color_set(env) {
        Depth::None
    } else if matches!(env.colorterm.as_deref(), Some("truecolor" | "24bit")) {
        Depth::Truecolor
    } else if env.term.as_deref().is_some_and(|t| t.contains("256color")) {
        Depth::Colors256
    } else {
        Depth::Colors16
    }
}

/// The colour depth with the `color` setting applied (D053, D031).
pub fn resolve_depth(env: &Env, setting: ColorSetting) -> Depth {
    if no_color_set(env) {
        return Depth::None;
    }
    match setting {
        ColorSetting::Auto => detect_depth(env),
        ColorSetting::Truecolor => Depth::Truecolor,
        ColorSetting::Colors256 => Depth::Colors256,
        ColorSetting::Colors16 => Depth::Colors16,
        ColorSetting::None => Depth::None,
    }
}

/// The colour of an xterm palette entry from 16 to 255: the 6x6x6 cube, then 24 greys.
fn xterm_256(index: u8) -> Rgb {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let level = |n: u8| LEVELS[usize::from(n % 6)];
    if index >= 232 {
        let grey = 8 + 10 * (index - 232);
        Rgb(grey, grey, grey)
    } else {
        let n = index.saturating_sub(16);
        Rgb(level(n / 36), level(n / 6), level(n))
    }
}

/// The nearest of the xterm palette entries 16 to 255 (D053, D063).
pub fn rgb_to_256(color: Rgb) -> u8 {
    let distance = |index: u8| {
        let entry = xterm_256(index);
        let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
        d(color.0, entry.0) + d(color.1, entry.1) + d(color.2, entry.2)
    };
    // `min_by_key` keeps the first of equal minima: the lowest index wins a tie.
    (16..=255).min_by_key(|&i| distance(i)).unwrap_or(16)
}

/// The background named by the last field of `COLORFGBG` (D063).
pub fn background_from_colorfgbg(value: &str) -> Option<Background> {
    let last = value.rsplit(';').next()?;
    if last.is_empty() || !last.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match last.parse::<u8>().ok()? {
        0..=6 | 8 => Some(Background::Dark),
        7 | 9..=15 => Some(Background::Light),
        _ => None,
    }
}

/// Whether a colour is dark: relative luminance below 0.5 (D063).
pub fn is_dark(color: Rgb) -> bool {
    let linear = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(color.0) + 0.7152 * linear(color.1) + 0.0722 * linear(color.2);
    luminance < 0.5
}

/// The background a colour answer means: dark or light by [`is_dark`] (D030).
pub fn background_of(color: Rgb) -> Background {
    if is_dark(color) {
        Background::Dark
    } else {
        Background::Light
    }
}

/// Whether the terminal should be asked for its background colour (D030): only when `theme` is
/// unset, since a set `theme` is used on any background. This is the single place that decides
/// it; the caller (S045) asks this instead of testing the configuration itself.
pub fn needs_background_query(config: &Config) -> bool {
    config.theme.is_none()
}

/// Terminals known to support coloured underlines when terminfo is silent (D063).
fn known_underline_terminal(env: &Env) -> bool {
    matches!(
        env.term_program.as_deref(),
        Some("iTerm.app" | "WezTerm" | "ghostty")
    ) || matches!(
        env.term.as_deref(),
        Some("xterm-kitty" | "xterm-ghostty" | "foot")
    ) || env.vte_version.is_some()
}

/// Whether coloured underlines are used (D031, D060, D063).
pub fn coloured_underlines(setting: UnderlineColor, terminfo: &Terminfo, env: &Env) -> bool {
    match setting {
        UnderlineColor::On => true,
        UnderlineColor::Off => false,
        UnderlineColor::Auto => {
            terminfo.smulx || terminfo.setulc || env.tmux.is_some() || known_underline_terminal(env)
        }
    }
}

/// The `two-face` theme of a configured name, or an error for an unknown name (D030).
fn find_theme<'t>(
    themes: &'t LazyThemeSet,
    theme: &ThemeName,
    config_path: &Path,
) -> Result<&'t Theme, ThemeError> {
    themes
        .get(&theme.name)
        .ok_or_else(|| ThemeError::unknown(config_path, theme))
}

/// The diff set of a forced `theme`, from its own background colour (D063). A theme without a
/// background colour is not dark, so it takes the light set.
fn set_of_theme(background: Option<Rgb>) -> Background {
    background.map_or(Background::Light, set_of)
}

/// The set of a colour judged by luminance.
fn set_of(color: Rgb) -> Background {
    if is_dark(color) {
        Background::Dark
    } else {
        Background::Light
    }
}

/// Checks that every theme name of `config`, read from `config_path`, is known (D030): an
/// unknown one is a configuration error, found before the terminal is asked anything.
pub fn check_themes(config: &Config, config_path: &Path) -> Result<(), ThemeError> {
    let themes = LazyThemeSet::from(two_face::theme::extra());
    check_themes_in(&themes, config, config_path)
}

/// Every configured name is checked on every run (AC19); only the name is looked up.
fn check_themes_in(
    themes: &LazyThemeSet,
    config: &Config,
    config_path: &Path,
) -> Result<(), ThemeError> {
    for theme in [
        Some(&config.theme_dark),
        Some(&config.theme_light),
        config.theme.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        find_theme(themes, theme, config_path)?;
    }
    Ok(())
}

/// Decide depth, syntax theme, diff set and styles.
pub fn resolve(inputs: &Inputs<'_>) -> Result<Resolved, ThemeError> {
    let config = inputs.config;
    let depth = resolve_depth(inputs.env, config.color);
    let themes = LazyThemeSet::from(two_face::theme::extra());
    check_themes_in(&themes, config, inputs.config_path)?;
    let (syntax_theme, set) = match &config.theme {
        Some(theme) => {
            let found = find_theme(&themes, theme, inputs.config_path)?;
            let background = found.settings.background.map(|c| Rgb(c.r, c.g, c.b));
            (theme.name.clone(), set_of_theme(background))
        }
        None => {
            let set = inputs
                .background
                .map(set_of)
                .or_else(|| {
                    inputs
                        .env
                        .colorfgbg
                        .as_deref()
                        .and_then(background_from_colorfgbg)
                })
                .unwrap_or(Background::Dark);
            let name = if depth == Depth::Colors16 {
                ANSI_THEME.to_string()
            } else {
                let theme = match set {
                    Background::Dark => &config.theme_dark,
                    Background::Light => &config.theme_light,
                };
                theme.name.clone()
            };
            (name, set)
        }
    };
    let coloured = coloured_underlines(config.underline_color, &inputs.terminfo, inputs.env);
    Ok(Resolved {
        depth,
        syntax_theme,
        set,
        styles: Styles::new(depth, set, coloured),
    })
}

#[cfg(test)]
mod tests;
