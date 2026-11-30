//! The capabilities mend finds out at start-up (S045; D030, D036, D058, D060, D063): what the
//! terminal is asked through a [`Probe`], and the fallbacks used when an answer is missing.

use std::time::Duration;

use mend_core::config::Config;

use crate::ui::colors::{
    Background, Env, Rgb, Terminfo, background_from_colorfgbg, background_of,
    needs_background_query,
};

/// The longest the background colour query waits for an answer (D030, D063).
pub const BACKGROUND_QUERY_TIMEOUT: Duration = Duration::from_millis(200);

/// What the terminal is asked about at start-up (D036, D060, D066). Focus reporting is not asked:
/// no terminal can be asked for it, so it is always enabled (D063).
pub trait Probe {
    /// Whether the terminal supports the kitty keyboard protocol.
    fn kitty_keyboard(&mut self) -> bool;
    /// The terminal's background colour, waiting at most `timeout`; `None` for no answer.
    fn background(&mut self, timeout: Duration) -> Option<Rgb>;
    /// Whether terminfo has `Smulx` or `Setulc`.
    fn terminfo(&mut self) -> Terminfo;
}

/// The capabilities gathered at start, handed to the colours (S037) and the event loop (S046).
/// The default is a terminal that supports nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Capabilities {
    /// The kitty keyboard protocol is supported.
    pub kitty_keyboard: bool,
    /// The terminal's background, `None` when it did not answer or was not asked.
    pub background: Option<Background>,
    /// The coloured-underline entries of terminfo.
    pub terminfo: Terminfo,
    /// `$TMUX` is set.
    pub tmux: bool,
    /// Focus reporting is enabled at set-up; [`gather`] always sets it (D063).
    pub focus_reporting: bool,
}

impl Capabilities {
    /// The background set to use: the terminal's answer, else `COLORFGBG`, else dark (D060).
    pub fn effective_background(&self, env: &Env) -> Background {
        self.background
            .or_else(|| env.colorfgbg.as_deref().and_then(background_from_colorfgbg))
            .unwrap_or(Background::Dark)
    }

    /// Whether regaining focus refreshes the list (D058): only with focus reporting. This is the
    /// AC8 fallback the event loop asks for (S053), kept apart from the raw capability so the rule
    /// lives with the capabilities.
    pub fn refresh_on_focus(&self) -> bool {
        self.focus_reporting
    }
}

/// Gathers the capabilities; asks for the background only when `theme` is unset (D030). Focus
/// reporting is always on: a terminal without it sends no focus events, which is its fallback
/// (D058, D060, D063).
pub fn gather(config: &Config, env: &Env, probe: &mut dyn Probe) -> Capabilities {
    let background = if needs_background_query(config) {
        probe
            .background(BACKGROUND_QUERY_TIMEOUT)
            .map(background_of)
    } else {
        None
    };
    Capabilities {
        kitty_keyboard: probe.kitty_keyboard(),
        background,
        terminfo: probe.terminfo(),
        tmux: env.tmux.is_some(),
        focus_reporting: true,
    }
}
