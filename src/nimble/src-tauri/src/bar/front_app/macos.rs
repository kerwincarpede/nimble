use std::path::Path;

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
    autoreleasepool(|_| {
        let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
            return Vec::new();
        };
        names_of(&app)
    })
}

fn names_of(app: &NSRunningApplication) -> Vec<String> {
    let installed = app
        .bundleURL()
        .and_then(|url| url.path())
        .map(|path| crate::workspace::names_at(Path::new(&path.to_string())));
    [app.localizedName(), app.bundleIdentifier()]
        .into_iter()
        .flatten()
        .map(|name| name.to_string())
        .chain(installed.into_iter().flatten())
        .collect()
}

#[cfg(test)]
mod tests {
    use objc2_app_kit::NSApplicationActivationPolicy;

    use super::*;

    #[test]
    fn a_running_app_answers_to_its_bundle_id_and_the_name_of_its_file() {
        autoreleasepool(|_| {
            for app in NSWorkspace::sharedWorkspace().runningApplications() {
                if app.activationPolicy() != NSApplicationActivationPolicy::Regular {
                    continue;
                }
                let Some(path) = app.bundleURL().and_then(|url| url.path()) else {
                    continue;
                };
                let path = path.to_string();
                let (Some(file), Some(id)) = (
                    Path::new(&path)
                        .file_name()
                        .and_then(|file| file.to_str()?.strip_suffix(".app")),
                    app.bundleIdentifier(),
                ) else {
                    continue;
                };
                let names = names_of(&app);
                for name in [file.to_owned(), id.to_string()] {
                    assert!(names.contains(&name), "{path}: {names:?}");
                }
            }
        });
    }
}
