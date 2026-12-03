//! Reading and validating mend's TOML configuration (D028, D029, D030, D031, D035, D037, D051,
//! D053, D057, D063). Pure: the functions take the file's text and the environment as arguments.

mod error;
mod parse;

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::keymap::KeySequence;

pub use error::ConfigError;

/// Which editing keymap is selected (D029).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeymapName {
    /// The default, GUI-editor style keymap.
    Meld,
    /// The vim-style keymap.
    Vim,
}

/// A theme name as written, with the line it was written on (`None` for a default).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeName {
    /// The name, exactly as written in the file.
    pub name: String,
    /// The 1-based line of the setting, for the caller's own error reports (D063).
    pub line: Option<usize>,
}

/// The `underline_color` setting (D031).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnderlineColor {
    /// Decide from the terminal.
    Auto,
    /// Always coloured underlines.
    On,
    /// Never coloured underlines.
    Off,
}

/// The `gutter_width` setting (D035).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GutterWidth {
    /// 5 or 3 columns depending on the terminal.
    Auto,
    /// A fixed width, 3 to 9.
    Columns(u8),
}

/// The `band_style` setting (D069): how the gutter's connector bands are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandStyle {
    /// Sextants and smooth diagonal wedges (Unicode 13), the default.
    Smooth,
    /// Half blocks only.
    Blocks,
}

/// The names of the band styles (D069), as the `band_style` setting and the `--band-style`
/// option spell them, in the order they are listed.
pub const BAND_STYLES: [(&str, BandStyle); 2] =
    [("smooth", BandStyle::Smooth), ("blocks", BandStyle::Blocks)];

/// The `clipboard` setting (D073): whether copies reach the system clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardMode {
    /// The system clipboard, mend's register and OSC 52 (D049); the default.
    Auto,
    /// Mend's register and OSC 52 only; the system clipboard is never reached.
    Terminal,
}

/// The names of the clipboard modes (D073), as the `clipboard` setting and the `--clipboard`
/// option spell them, in the order they are listed.
pub const CLIPBOARD_MODES: [(&str, ClipboardMode); 2] = [
    ("auto", ClipboardMode::Auto),
    ("terminal", ClipboardMode::Terminal),
];

/// The `key_symbols` setting (D070): how keys are written on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySymbols {
    /// Mac symbols on a Mac keyboard, the configuration notation elsewhere; the default.
    Auto,
    /// Always the Mac symbols (`⌃`, `⌥`, `⇧`).
    Mac,
    /// Always the notation of the configuration file (D031).
    Plain,
}

/// The names of the key symbol settings (D070), in the order they are listed.
pub const KEY_SYMBOLS: [(&str, KeySymbols); 3] = [
    ("auto", KeySymbols::Auto),
    ("mac", KeySymbols::Mac),
    ("plain", KeySymbols::Plain),
];

/// The `color` setting (D053).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSetting {
    /// Detect from the environment.
    Auto,
    /// 24-bit colour.
    Truecolor,
    /// 256 colours.
    Colors256,
    /// 16 colours.
    Colors16,
    /// No colour.
    None,
}

/// The `indent` setting (D057).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentSetting {
    /// Detect per file.
    Auto,
    /// Force spaces.
    Spaces,
    /// Force tabs.
    Tabs,
}

/// The section of `[keys.*]` an override came from (D031).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySection {
    /// `[keys.meld]`.
    Meld,
    /// `[keys.vim.normal]`.
    VimNormal,
    /// `[keys.vim.insert]`.
    VimInsert,
    /// `[keys.vim.visual]`.
    VimVisual,
}

/// One key override: a key sequence bound to an action name, not yet validated (D063).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyOverride {
    /// The section it was written in.
    pub section: KeySection,
    /// The keys.
    pub keys: KeySequence,
    /// The action name as text; `"none"` marks removal.
    pub action: String,
    /// The 1-based line it was written on.
    pub line: usize,
}

/// The typed settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// `keymap`.
    pub keymap: KeymapName,
    /// `theme_dark`.
    pub theme_dark: ThemeName,
    /// `theme_light`.
    pub theme_light: ThemeName,
    /// `theme`, unset by default.
    pub theme: Option<ThemeName>,
    /// `underline_color`.
    pub underline_color: UnderlineColor,
    /// `gutter_width`.
    pub gutter_width: GutterWidth,
    /// `band_style`.
    pub band_style: BandStyle,
    /// `clipboard`.
    pub clipboard: ClipboardMode,
    /// `key_symbols`.
    pub key_symbols: KeySymbols,
    /// `color`.
    pub color: ColorSetting,
    /// `indent`.
    pub indent: IndentSetting,
    /// `indent_width`, 1 to 16.
    pub indent_width: u8,
    /// `tab_width`, 1 to 16.
    pub tab_width: u8,
    /// `mouse`.
    pub mouse: bool,
    /// `navigator_height`, 20 to 80: the commit navigator's share of the screen's rows, in
    /// percent (D076).
    pub navigator_height: u8,
    /// All key overrides, in the order written, across the four sections.
    pub key_overrides: Vec<KeyOverride>,
}

/// The default configuration path (D028): `$XDG_CONFIG_HOME/mend/config.toml` when the variable
/// is set and non-empty, else `<home>/.config/mend/config.toml`, on every platform.
pub fn config_path(xdg_config_home: Option<&OsStr>, home: &Path) -> PathBuf {
    let base = match xdg_config_home {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => home.join(".config"),
    };
    base.join("mend").join("config.toml")
}

/// Parse and validate the text of the configuration file at `path` (used in errors only);
/// `None` means the file is absent and gives the defaults.
pub fn parse_config(path: &Path, text: Option<&str>) -> Result<Config, ConfigError> {
    let mut config = Config::default();
    let Some(text) = text else {
        return Ok(config);
    };
    parse::apply(path, text, &mut config)?;
    Ok(config)
}

/// Read and parse the file at `path`. A missing file gives the defaults only when `explicit` is
/// false (the default path), including one under a path component that is not a directory; a
/// file named with `--config` that cannot be read is an error whose message is
/// `cannot read config <path>: <reason>` (D051, D063).
pub fn load_config(path: &Path, explicit: bool) -> Result<Config, ConfigError> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse_config(path, Some(&text)),
        Err(e)
            if !explicit && matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
        {
            parse_config(path, None)
        }
        Err(e) => Err(ConfigError::read(path, e.to_string())),
    }
}

impl Default for Config {
    /// The defaults of `design/mend.md` §9 (D029, D030, D031, D035, D037, D053, D057).
    fn default() -> Config {
        let default_theme = |name: &str| ThemeName {
            name: name.to_string(),
            line: None,
        };
        Config {
            keymap: KeymapName::Meld,
            theme_dark: default_theme("Monokai Extended"),
            theme_light: default_theme("Monokai Extended Light"),
            theme: None,
            underline_color: UnderlineColor::Auto,
            gutter_width: GutterWidth::Auto,
            band_style: BandStyle::Smooth,
            clipboard: ClipboardMode::Auto,
            key_symbols: KeySymbols::Auto,
            color: ColorSetting::Auto,
            indent: IndentSetting::Auto,
            indent_width: 2,
            tab_width: 4,
            navigator_height: 33,
            mouse: true,
            key_overrides: Vec::new(),
        }
    }
}
