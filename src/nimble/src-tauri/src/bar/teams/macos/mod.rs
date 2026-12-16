mod dock;

use std::path::PathBuf;

use objc2::rc::autoreleasepool;
use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;
use tauri::AppHandle;

use super::{super::device::recording_apps, Probe, launch, unread::Unread};
use crate::{
    manager::{DeskOutcome, activate_leader_app},
    runtime::action::AppId,
};

const APP: &str = "com.microsoft.teams2";

pub(super) struct Native {
    bundle: Option<PathBuf>,
}

impl Native {
    pub fn start() -> Self {
        Self { bundle: None }
    }
}

impl Probe for Native {
    fn running(&mut self) -> Option<bool> {
        autoreleasepool(|_| {
            let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(
                &NSString::from_str(APP),
            );
            let app = apps.iter().find(|app| !app.isTerminated());
            self.bundle = app
                .as_ref()
                .and_then(|app| app.bundleURL()?.path())
                .map(|path| PathBuf::from(path.to_string()));
            Some(app.is_some())
        })
    }

    fn in_call(&mut self) -> Option<bool> {
        Some(recording_apps()?.iter().any(|app| belongs_to_teams(app)))
    }

    fn unread(&mut self) -> Option<Unread> {
        autoreleasepool(|_| dock::unread(self.bundle.as_deref()?))
    }
}

fn belongs_to_teams(bundle_id: &str) -> bool {
    bundle_id
        .strip_prefix(APP)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

pub(super) fn open(_: &AppHandle) -> Result<(), String> {
    if activate_leader_app(APP)? == DeskOutcome::Done {
        return Ok(());
    }
    launch(AppId::BundleId { id: APP.into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn teams_and_its_helpers_count_as_teams() {
        assert!(belongs_to_teams("com.microsoft.teams2"));
        assert!(belongs_to_teams("com.microsoft.teams2.modulehost"));
        assert!(!belongs_to_teams("com.microsoft.teams20"));
        assert!(!belongs_to_teams("us.zoom.xos"));
    }
}
