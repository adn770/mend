//! Indentation detection: tabs or spaces, and the width of a level (D057, D063).

use std::cmp::Reverse;
use std::collections::BTreeMap;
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

impl From<crate::config::IndentSetting> for IndentSetting {
    /// The `indent` setting as the configuration file reads it.
    fn from(setting: crate::config::IndentSetting) -> Self {
        match setting {
            crate::config::IndentSetting::Auto => IndentSetting::Auto,
            crate::config::IndentSetting::Spaces => IndentSetting::Spaces,
            crate::config::IndentSetting::Tabs => IndentSetting::Tabs,
        }
    }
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
        Self {
            indent: DEFAULT_INDENT,
            indent_width: DEFAULT_INDENT_WIDTH,
            tab_width: DEFAULT_TAB_WIDTH,
        }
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
        self.to_string()
    }
}

impl fmt::Display for Indent {
    /// Writes the label of the style in use: `spaces:<width>` or `tabs:<tab_width>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.style {
            IndentStyle::Spaces => write!(f, "spaces:{}", self.width),
            IndentStyle::Tabs => write!(f, "tabs:{}", self.width),
        }
    }
}

/// The most indented lines detection looks at (D063).
const MAX_INDENTED_LINES: usize = 1000;

/// What the examined lines of a text show.
struct Survey {
    /// Examined lines whose first character is a tab.
    tab_lines: usize,
    /// Examined lines whose first character is a space.
    space_lines: usize,
    /// The most common increase in indentation, ties to the smaller.
    step: Option<usize>,
}

/// Examines the non-blank lines of `text` up to its first [`MAX_INDENTED_LINES`] indented ones.
fn survey(text: &str) -> Survey {
    let mut tab_lines = 0;
    let mut space_lines = 0;
    let mut increases: BTreeMap<usize, usize> = BTreeMap::new();
    let mut previous: Option<usize> = None;
    let non_blank = text
        .lines()
        .filter(|line| !line.chars().all(|c| c == ' ' || c == '\t'));
    for line in non_blank {
        if tab_lines + space_lines == MAX_INDENTED_LINES {
            break;
        }
        match line.chars().next() {
            Some('\t') => tab_lines += 1,
            Some(' ') => space_lines += 1,
            _ => {}
        }
        let depth = line.len() - line.trim_start_matches([' ', '\t']).len();
        if let Some(before) = previous
            && depth > before
        {
            *increases.entry(depth - before).or_default() += 1;
        }
        previous = Some(depth);
    }
    // The highest count wins; among equal counts, the smaller step.
    let step = increases
        .iter()
        .min_by_key(|(step, count)| (Reverse(**count), **step))
        .map(|(step, _)| *step);
    Survey {
        tab_lines,
        space_lines,
        step,
    }
}

/// Decides the indentation from the right side's text, or the left side's when the right has no
/// indented lines, under `settings`.
pub fn detect_indent(right: &str, left: &str, settings: &IndentSettings) -> Indent {
    let tabs = Indent {
        style: IndentStyle::Tabs,
        width: settings.tab_width,
    };
    let fallback = Indent {
        style: IndentStyle::Spaces,
        width: settings.indent_width,
    };
    let mut found = survey(right);
    if found.tab_lines + found.space_lines == 0 {
        found = survey(left);
    }
    let detected = if found.tab_lines > found.space_lines {
        tabs
    } else if found.space_lines > found.tab_lines {
        Indent {
            style: IndentStyle::Spaces,
            width: found.step.unwrap_or(settings.indent_width),
        }
    } else {
        fallback
    };
    match settings.indent {
        IndentSetting::Auto => detected,
        IndentSetting::Tabs => tabs,
        IndentSetting::Spaces if detected.style == IndentStyle::Spaces => detected,
        IndentSetting::Spaces => fallback,
    }
}
