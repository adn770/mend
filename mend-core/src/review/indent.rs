//! Indentation detection: tabs or spaces, and the width of a level (D057, D063).

use std::fmt;

/// The `indent` setting: detect per file, or force a style (D031).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentSetting {
    /// Detect the style from the text.
    Auto,
    /// Force spaces.
    Spaces,
    /// Force tabs.
    Tabs,
}

/// The indentation style of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentStyle {
    /// Indented with spaces.
    Spaces,
    /// Indented with tab characters.
    Tabs,
}

/// Default of the `indent` setting.
pub const DEFAULT_INDENT: IndentSetting = IndentSetting::Auto;
/// Default of the `indent_width` setting.
pub const DEFAULT_INDENT_WIDTH: usize = 2;
/// Default of the `tab_width` setting.
pub const DEFAULT_TAB_WIDTH: usize = 4;

/// The three indentation settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndentSettings {
    /// The `indent` setting.
    pub indent: IndentSetting,
    /// The `indent_width` setting: spaces per level when not detected.
    pub indent_width: usize,
    /// The `tab_width` setting: columns a tab takes on screen.
    pub tab_width: usize,
}

impl Default for IndentSettings {
    fn default() -> Self {
        todo!("S023")
    }
}

/// The indentation in use for a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Indent {
    /// Tabs or spaces.
    pub style: IndentStyle,
    /// Spaces per level for spaces, `tab_width` for tabs.
    pub width: usize,
}

impl Indent {
    /// The label of the style in use: `spaces:<width>` or `tabs:<tab_width>`.
    pub fn label(&self) -> String {
        todo!("S023")
    }
}

impl fmt::Display for Indent {
    /// Writes the label of the style in use: `spaces:<width>` or `tabs:<tab_width>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("S023")
    }
}

/// Decides the indentation from the right side's text, or the left side's when the right has no
/// indented lines, under `settings`.
pub fn detect_indent(right: &str, left: &str, settings: &IndentSettings) -> Indent {
    let _ = (right, left, settings);
    todo!("S023")
}
