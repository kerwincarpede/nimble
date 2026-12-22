use std::path::Path;

use serde::{Deserialize, Serialize};

use super::counts::Counts;
use super::summary::{Dates, Route};

const RETRY_AFTER_SECONDS: i64 = 5 * 60;
const TRIES_PER_DAY: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Attempts {
    pub day: i64,
    pub failed: u8,
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Record {
    pub confirmed: bool,
    pub installed: Option<i64>,
    pub route: Option<Route>,
    pub last_sent: Option<i64>,
    pub attempts: Option<Attempts>,
    pub running: bool,
    pub counts: Counts,
}

impl Record {
    pub fn load(path: &Path, installed: Option<i64>) -> (Self, bool) {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_or_else(|_| (Self::default(), false), |record| (record, true)),
            Err(_) => (
                Self {
                    installed,
                    ..Self::default()
                },
                false,
            ),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        crate::runtime::config::write_atomic(path, &bytes).map_err(|error| error.to_string())
    }

    pub const fn dates(&self, today: i64) -> Dates {
        Dates {
            today,
            installed: self.installed,
            last_sent: self.last_sent,
        }
    }

    pub fn due(&self, today: i64, now: i64) -> bool {
        let new_day = self
            .last_sent
            .is_none_or(|sent| today > sent || sent > today + 1);
        let may_try = self
            .attempts
            .filter(|attempts| attempts.day == today)
            .is_none_or(|attempts| {
                attempts.failed < TRIES_PER_DAY && (now - attempts.at).abs() >= RETRY_AFTER_SECONDS
            });
        new_day && may_try
    }

    pub fn failed_to_connect(&mut self, today: i64, now: i64) {
        let failed = self
            .attempts
            .filter(|attempts| attempts.day == today)
            .map_or(0, |attempts| attempts.failed);
        self.attempts = Some(Attempts {
            day: today,
            failed: failed.saturating_add(1),
            at: now,
        });
    }
}
