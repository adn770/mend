//! The `mend` binary: the terminal side-by-side diff viewer and editor, built on ratatui,
//! crossterm and the edtui fork over `mend-core` (D027).

#[allow(dead_code)] // used by the event loop (S046)
mod app;

#[allow(dead_code)] // used by the event loop (S046)
mod cli;

#[allow(dead_code)] // used by the widgets (S038 onwards)
mod ui;

fn main() {}
