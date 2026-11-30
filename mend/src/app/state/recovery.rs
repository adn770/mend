//! Recovery copies in the application (S052; D044, D063, D067). Signatures only.

use std::time::{Duration, SystemTime};

use jiff::tz::TimeZone;
use mend_core::review::{RecoveredFile, RecoveryStore};

use super::App;
use crate::app::RecoveryHook;

/// How often the copies of buffers with unsaved edits are written (D044).
pub(super) const RECOVERY_INTERVAL: Duration = Duration::from_secs(30);

/// The title of the left pane of a `!` entry (D063, D067).
pub(super) fn recovered_title(_modified: SystemTime, _zone: &TimeZone) -> String {
    todo!("S052")
}

/// The copies of the buffers with unsaved edits, shared with the hook (D044).
#[derive(Clone, Default)]
pub struct RecoveryCopies;

impl RecoveryCopies {
    /// The hook of S045 that writes the copies at once.
    pub fn hook(&self) -> RecoveryHook {
        todo!("S052")
    }
}

impl App {
    /// Tells the application where its recovery copies go and offers the `copies` found there.
    pub fn set_recovery(
        &mut self,
        _store: RecoveryStore,
        _copies: Vec<RecoveredFile>,
        _shared: RecoveryCopies,
    ) {
        todo!("S052")
    }

    /// The hook that writes the copies this application publishes (S045).
    #[cfg(test)]
    pub fn recovery_hook(&self) -> RecoveryHook {
        todo!("S052")
    }

    /// Replaces the time zone of the `recovered` title; only tests do.
    #[cfg(test)]
    pub fn set_time_zone(&mut self, _zone: TimeZone) {
        todo!("S052")
    }
}
