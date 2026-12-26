use std::{env, path::PathBuf};

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSBundle, NSString};

use crate::runtime::action::AppId;

use super::{InstalledApp, Presence, app_bundles, bundle_name, is_helper};

pub(super) fn presence(app: &AppId) -> Presence {
    let AppId::BundleId { id } = app else {
        return Presence::default();
    };
    autoreleasepool(|_| {
        let pids: Vec<i32> =
            NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id))
                .iter()
                .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
                .map(|app| app.processIdentifier())
                .collect();
        Presence {
            in_dock: !pids.is_empty(),
            on_screen: pids
                .iter()
                .any(|pid| crate::tiling::macos::has_window_on_screen(*pid)),
        }
    })
}

fn search_folders() -> Vec<PathBuf> {
    let mut folders = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
    ];
    if let Some(home) = env::var_os("HOME") {
        folders.push(PathBuf::from(home).join("Applications"));
    }
    folders
}

pub(super) fn installed() -> Vec<InstalledApp> {
    app_bundles(&search_folders())
        .into_iter()
        .filter_map(|path| {
            let name = bundle_name(&path)?;
            if is_helper(&name) {
                return None;
            }
            let id = autoreleasepool(|_| {
                NSBundle::bundleWithPath(&NSString::from_str(path.to_str()?))?
                    .bundleIdentifier()
                    .map(|id| id.to_string())
            })?;
            Some(InstalledApp {
                name,
                app: AppId::BundleId { id },
            })
        })
        .collect()
}

pub(crate) fn bundle_path(id: &str) -> Option<String> {
    autoreleasepool(|_| {
        app_bundles(&search_folders()).into_iter().find_map(|path| {
            let path = path.to_str()?;
            let bundle = NSBundle::bundleWithPath(&NSString::from_str(path))?;
            (bundle.bundleIdentifier()?.to_string() == id).then(|| path.to_owned())
        })
    })
}

pub(super) fn check(apps: &[AppId]) -> Vec<bool> {
    autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        apps.iter()
            .map(|app| match app {
                AppId::BundleId { id } if !id.trim().is_empty() => workspace
                    .URLForApplicationWithBundleIdentifier(&NSString::from_str(id))
                    .is_some(),
                _ => false,
            })
            .collect()
    })
}

pub(super) fn bundle_names(bundle_ids: &[String]) -> Vec<Option<String>> {
    autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        bundle_ids
            .iter()
            .map(|id| {
                let id = id.trim();
                if id.is_empty() || id.contains('\0') {
                    return None;
                }
                let url =
                    workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(id))?;
                let path = url.path()?.to_string();
                bundle_name(std::path::Path::new(&path))
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::bundle_names;

    #[test]
    fn resolves_finder_and_preserves_unknown_bundle_ids_as_misses() {
        let names = bundle_names(&[
            "com.apple.finder".to_owned(),
            "com.nimble.test.nonexistent-app-7ab10d5".to_owned(),
        ]);
        assert_eq!(names, [Some("Finder".to_owned()), None]);
    }
}
