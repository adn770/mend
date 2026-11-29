//! The terminal user interface: colours and, later, the widgets (D027).

pub mod colors;
pub mod gutter;
mod input;
pub mod keys;
pub mod pane;
pub mod screen;
pub mod sidebar;
pub mod status;
pub mod summary;
mod text;

/// The terminal width from which the sidebar is shown at start (D012) and `auto` gives the wider
/// gutter (D035).
pub const WIDE_TERMINAL: u16 = 120;
