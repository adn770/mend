//! The terminal user interface: colours and, later, the widgets (D027).

// `ThemeError`'s parts and `Resolved::set` are read by tests.
#[allow(dead_code)]
pub mod colors;
pub mod gutter;
pub(crate) mod input;
// The keys overlay is wired by S060.
#[allow(dead_code)]
pub mod keys;
pub mod navigator;
pub mod pane;
pub mod screen;
pub mod sidebar;
pub mod status;
// The `no changes` notice is shown when a refresh empties the list (S053).
#[allow(dead_code)]
pub mod summary;
mod text;

use ratatui::style::Style;
use ratatui::widgets::Block;

use colors::Styles;

/// The terminal width from which the sidebar is shown at start (D012) and `auto` gives the wider
/// gutter (D035).
pub const WIDE_TERMINAL: u16 = 120;

/// The border of a pane or the sidebar titled `title`, in the focus style when `focused` (D063).
pub fn bordered<'t>(title: &'t str, focused: bool, styles: &Styles) -> Block<'t> {
    let style = border_style(focused, styles);
    Block::bordered()
        .title(title)
        .border_style(style)
        .title_style(style)
}

/// The style of a border: the focus style when `focused`, plain otherwise (D063).
pub fn border_style(focused: bool, styles: &Styles) -> Style {
    if focused {
        styles.focused_border()
    } else {
        Style::new()
    }
}
