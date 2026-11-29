//! The core of mend: everything that needs no terminal, kept free of ratatui, crossterm and
//! edtui so it can be tested without one (D027).

pub mod compare;
pub mod config;
pub mod git;
pub mod keymap;
pub mod review;
