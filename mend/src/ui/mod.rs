//! The terminal user interface: colours and, later, the widgets (D027).

// The conflict colours wait for S056; `ThemeError`'s parts and `Resolved::set` are read by tests.
#[allow(dead_code)]
pub mod colors;
pub mod gutter;
pub(crate) mod input;
// The keys overlay is wired by S060.
#[allow(dead_code)]
pub mod keys;
pub mod pane;
pub mod screen;
pub mod sidebar;
// Find and go-to-line (S055), conflicts (S056) and disk changes (S053) come later.
#[allow(dead_code)]
pub mod status;
// The `no changes` notice is shown when a refresh empties the list (S053).
#[allow(dead_code)]
pub mod summary;
mod text;

use ratatui::widgets::Block;

use colors::Styles;

/// The terminal width from which the sidebar is shown at start (D012) and `auto` gives the wider
/// gutter (D035).
pub const WIDE_TERMINAL: u16 = 120;

/// The border of a pane or the sidebar titled `title`, in the focus style when `focused` (D063).
pub fn bordered<'t>(title: &'t str, focused: bool, styles: &Styles) -> Block<'t> {
    let block = Block::bordered().title(title);
    if focused {
        let style = styles.focused_border();
        block.border_style(style).title_style(style)
    } else {
        block
    }
}
