use std::time::Duration;

use super::{super::opt_in::Changed, Reading};

pub(super) const IDLE_EVERY: Option<Duration> = None;
pub(super) const READS_ON_TICK: bool = false;

pub(super) struct Native;

impl Native {
    pub fn start(_: Changed) -> Self {
        Self
    }

    pub fn read(&mut self) -> Reading {
        None
    }
}

pub(super) fn set_connected(_: &str, _: bool) -> bool {
    false
}

pub(super) fn set_on(_: bool) -> bool {
    false
}

pub(super) fn open_settings() -> Result<(), String> {
    Err("Could not open Bluetooth settings.".into())
}
