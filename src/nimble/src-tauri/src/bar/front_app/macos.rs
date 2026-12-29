use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};

use super::FrontApp;
use crate::app_icon::{cached_icon, macos_png};

fn icon(app: &NSRunningApplication, bundle_id: &str) -> Option<String> {
    cached_icon(bundle_id, || app.icon().and_then(|icon| macos_png(&icon)))
}

pub(in crate::bar) fn is_running(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .is_some_and(|app| !app.isTerminated())
}

pub(in crate::bar) fn current_front_app() -> Option<FrontApp> {
    autoreleasepool(|_| {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        let pid = app.processIdentifier();
        let bundle_id = app.bundleIdentifier().map(|id| id.to_string());
        let name = app
            .localizedName()
            .map(|name| name.to_string())
            .or_else(|| bundle_id.clone())?;
        Some(FrontApp {
            pid,
            icon: bundle_id.as_deref().and_then(|id| icon(&app, id)),
            name,
            bundle_id,
        })
    })
}

pub(super) fn front_names() -> Vec<String> {
    current_front_app().map_or_else(Vec::new, |app| {
        [Some(app.name), app.bundle_id]
            .into_iter()
            .flatten()
            .collect()
    })
}
