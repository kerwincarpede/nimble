use std::time::Duration;

use super::{super::opt_in::Changed, Connection, speed::Counters};

pub(super) const IDLE_EVERY: Option<Duration> = None;
pub(super) const READS_ON_TICK: bool = false;

pub(super) struct Native;

impl Native {
    pub fn start(_: Changed) -> Self {
        Self
    }

    pub fn connection(&mut self) -> Option<Connection> {
        None
    }

    pub fn wifi_on(&mut self) -> Option<bool> {
        None
    }

    pub fn counters(&mut self) -> Option<Counters> {
        None
    }
}

pub(super) fn set_wifi_on(_: bool) -> bool {
    false
}

pub(super) fn open_settings(_: bool) -> Result<(), String> {
    Err("Could not open network settings.".into())
}
