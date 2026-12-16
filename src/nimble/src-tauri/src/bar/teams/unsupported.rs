use tauri::AppHandle;

use super::{Probe, unread::Unread};

pub(super) struct Native;

impl Native {
    pub fn start() -> Self {
        Self
    }
}

impl Probe for Native {
    fn running(&mut self) -> Option<bool> {
        None
    }

    fn in_call(&mut self) -> Option<bool> {
        None
    }

    fn unread(&mut self) -> Option<Unread> {
        None
    }
}

pub(super) fn open(_: &AppHandle) -> Result<(), String> {
    Err("Could not open Microsoft Teams.".into())
}
