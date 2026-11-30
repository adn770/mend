//! The real capability probe (S045; D030, D036, D058, D060, D063, D066): the terminal queries are
//! thin calls into crossterm, terminal-colorsaurus and the terminfo crate; turning their answers
//! into capabilities is done by the pure functions here.

use std::time::Duration;

use terminal_colorsaurus::{Color, QueryOptions};
use terminfo::Database;

use super::Probe;
use crate::ui::colors::{Env, Rgb, Terminfo};

/// Asks the process's terminal what it supports.
pub struct TerminalProbe {
    /// `$TERM`, naming the terminfo entry.
    term: Option<String>,
}

impl TerminalProbe {
    /// A probe for the terminal described by `env`.
    pub fn new(env: &Env) -> Self {
        TerminalProbe {
            term: env.term.clone(),
        }
    }
}

impl Probe for TerminalProbe {
    fn kitty_keyboard(&mut self) -> bool {
        // A terminal that cannot be asked counts as not supporting it: legacy keys (S034).
        crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false)
    }

    fn background(&mut self, timeout: Duration) -> Option<Rgb> {
        terminal_colorsaurus::background_color(query_options(timeout))
            .ok()
            .map(|color| rgb_of(&color))
    }

    fn terminfo(&mut self) -> Terminfo {
        let entry = self
            .term
            .as_deref()
            .and_then(|term| Database::from_name(term).ok());
        terminfo_of(entry.as_ref())
    }
}

/// The colour query's options: wait at most `timeout` (D030, D063).
pub fn query_options(timeout: Duration) -> QueryOptions {
    // The options are non-exhaustive, so they are built from the default.
    let mut options = QueryOptions::default();
    options.timeout = timeout;
    options
}

/// A 16-bit-per-channel answer scaled to 8 bits per channel.
pub fn rgb_of(color: &Color) -> Rgb {
    let (r, g, b) = color.scale_to_8bit();
    Rgb(r, g, b)
}

/// The coloured-underline entries of a terminfo entry: `Smulx` and `Setulc`; no entry means
/// neither, which is not an error (D066).
pub fn terminfo_of(entry: Option<&Database>) -> Terminfo {
    entry.map_or_else(Terminfo::default, |db| Terminfo {
        smulx: db.raw("Smulx").is_some(),
        setulc: db.raw("Setulc").is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::capabilities::BACKGROUND_QUERY_TIMEOUT;

    fn entry(caps: &[&str]) -> Database {
        let mut builder = Database::new();
        builder.name("fake");
        for cap in caps {
            builder.raw(*cap, "\x1b[4:%p1%dm");
        }
        builder.build().expect("a valid fake entry")
    }

    #[test]
    fn ac12_colour_query_waits_200_ms() {
        assert_eq!(
            query_options(BACKGROUND_QUERY_TIMEOUT).timeout,
            Duration::from_millis(200)
        );
    }

    #[test]
    fn ac7_colour_answer_is_scaled_to_8_bits() {
        assert_eq!(rgb_of(&Color::rgb(0, 0, 0)), Rgb(0, 0, 0));
        assert_eq!(
            rgb_of(&Color::rgb(0xffff, 0xffff, 0xffff)),
            Rgb(255, 255, 255)
        );
        assert_eq!(
            rgb_of(&Color::rgb(0x8080, 0x1010, 0xffff)),
            Rgb(128, 16, 255)
        );
    }

    fn pair(t: Terminfo) -> (bool, bool) {
        (t.smulx, t.setulc)
    }

    #[test]
    fn ac8_terminfo_smulx_or_setulc_from_the_entry() {
        assert_eq!(pair(terminfo_of(Some(&entry(&["Smulx"])))), (true, false));
        assert_eq!(pair(terminfo_of(Some(&entry(&["Setulc"])))), (false, true));
        assert_eq!(
            pair(terminfo_of(Some(&entry(&["Smulx", "Setulc"])))),
            (true, true)
        );
        assert_eq!(pair(terminfo_of(Some(&entry(&[])))), (false, false));
    }

    #[test]
    fn ac8_missing_terminfo_entry_is_not_an_error() {
        assert_eq!(pair(terminfo_of(None)), (false, false));
        let mut no_term = TerminalProbe::new(&Env::default());
        assert_eq!(pair(no_term.terminfo()), (false, false));
        let mut unknown = TerminalProbe::new(&Env {
            term: Some("mend-no-such-terminal".to_string()),
            ..Env::default()
        });
        assert_eq!(pair(unknown.terminfo()), (false, false));
    }
}
