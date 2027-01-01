use std::{
    env,
    path::{Path, PathBuf},
};

use objc2::{
    rc::{Retained, autoreleasepool},
    runtime::AnyObject,
};
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use objc2_foundation::{
    NSArray, NSBundle, NSDictionary, NSLocale, NSMutableDictionary, NSString, NSURL,
};

use crate::runtime::action::AppId;

use super::{InstalledApp, Presence, app_bundles, bundle_name};

const FINDER: &str = "/System/Library/CoreServices/Finder.app";
const NAME_KEYS: [&str; 3] = [
    "CFBundleDisplayName-macos",
    "CFBundleDisplayName",
    "CFBundleName",
];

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

fn all_bundles() -> Vec<PathBuf> {
    let mut bundles = app_bundles(&search_folders());
    bundles.push(PathBuf::from(FINDER));
    bundles
}

pub(super) fn installed() -> Vec<InstalledApp> {
    autoreleasepool(|_| listed(&all_bundles(), &NSLocale::preferredLanguages()))
}

fn listed(bundles: &[PathBuf], languages: &NSArray<NSString>) -> Vec<InstalledApp> {
    bundles
        .iter()
        .filter_map(|path| {
            let file_name = bundle_name(path)?;
            let bundle = NSBundle::bundleWithPath(&NSString::from_str(path.to_str()?))?;
            let id = bundle.bundleIdentifier()?.to_string();
            let name = shown_name(&bundle, &file_name, languages);
            let mut other_names = own_names(&bundle, languages);
            other_names.retain(|own| *own != name && *own != file_name);
            Some(InstalledApp {
                file_name: (name != file_name).then_some(file_name),
                other_names,
                name,
                app: AppId::BundleId { id },
                args: Vec::new(),
            })
        })
        .collect()
}

fn shown_name(bundle: &NSBundle, file_name: &str, languages: &NSArray<NSString>) -> String {
    if unlocalized_name(bundle).is_some_and(|name| name != file_name) {
        return file_name.to_owned();
    }
    localized_name(bundle, languages).unwrap_or_else(|| file_name.to_owned())
}

fn unlocalized_name(bundle: &NSBundle) -> Option<String> {
    let info = bundle.infoDictionary()?;
    NAME_KEYS
        .iter()
        .find_map(|key| text(info.objectForKey(&NSString::from_str(key))))
}

fn own_names(bundle: &NSBundle, languages: &NSArray<NSString>) -> Vec<String> {
    let mut names = Vec::new();
    for name in [localized_name(bundle, languages), unlocalized_name(bundle)]
        .into_iter()
        .flatten()
    {
        if !name.trim().is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

pub(crate) fn names_at(path: &Path) -> Vec<String> {
    autoreleasepool(|_| {
        listed(&[path.to_owned()], &NSLocale::preferredLanguages())
            .into_iter()
            .flat_map(|app| {
                [Some(app.name), app.file_name]
                    .into_iter()
                    .flatten()
                    .chain(app.other_names)
            })
            .collect()
    })
}

fn localized_name(bundle: &NSBundle, languages: &NSArray<NSString>) -> Option<String> {
    let language = NSBundle::preferredLocalizationsFromArray_forPreferences(
        &bundle.localizations(),
        Some(languages),
    )
    .firstObject()?;
    let table = NSString::from_str("InfoPlist");
    let strings = bundle
        .pathForResource_ofType_inDirectory_forLocalization(
            Some(&table),
            Some(&NSString::from_str("strings")),
            None,
            Some(&language),
        )
        .and_then(|path| dictionary(&path));
    let strings = match strings {
        Some(strings) => strings,
        None => {
            let path = bundle
                .pathForResource_ofType(Some(&table), Some(&NSString::from_str("loctable")))?;
            dictionary(&path)?
                .objectForKey(&language)?
                .downcast::<NSDictionary>()
                .ok()?
        }
    };
    NAME_KEYS.iter().find_map(|key| {
        text(strings.objectForKey(&NSString::from_str(key))).filter(|name| !name.trim().is_empty())
    })
}

fn dictionary(path: &NSString) -> Option<Retained<NSDictionary>> {
    let url = NSURL::fileURLWithPath(path);
    unsafe { NSMutableDictionary::dictionaryWithContentsOfURL(&url) }.map(Retained::into_super)
}

fn text(value: Option<Retained<AnyObject>>) -> Option<String> {
    let value = value?.downcast::<NSString>().ok()?;
    Some(value.to_string())
}

pub(crate) fn bundle_path(id: &str) -> Option<String> {
    autoreleasepool(|_| {
        all_bundles().into_iter().find_map(|path| {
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
        let languages = NSLocale::preferredLanguages();
        bundle_ids
            .iter()
            .map(|id| {
                let id = id.trim();
                if id.is_empty() || id.contains('\0') {
                    return None;
                }
                let url =
                    workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(id))?;
                let file_name = bundle_name(Path::new(&url.path()?.to_string()))?;
                let bundle = NSBundle::bundleWithURL(&url)?;
                Some(shown_name(&bundle, &file_name, &languages))
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn bundle(folder: &Path, file_name: &str, id: &str, plist_name: &str) -> PathBuf {
        let path = folder.join(format!("{file_name}.app"));
        let resources = path.join("Contents/Resources");
        for language in ["en", "de"] {
            fs::create_dir_all(resources.join(format!("{language}.lproj"))).unwrap();
        }
        fs::write(
            path.join("Contents/Info.plist"),
            plist(&format!(
                "<key>CFBundleIdentifier</key><string>{id}</string>\
                 <key>CFBundlePackageType</key><string>APPL</string>\
                 <key>CFBundleDevelopmentRegion</key><string>en</string>\
                 <key>CFBundleName</key><string>{plist_name}</string>"
            )),
        )
        .unwrap();
        path
    }

    fn plist(entries: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <plist version=\"1.0\"><dict>{entries}</dict></plist>"
        )
    }

    fn names(bundles: &[PathBuf], language: &str) -> Vec<(String, Option<String>)> {
        listed(
            bundles,
            &NSArray::from_retained_slice(&[NSString::from_str(language)]),
        )
        .into_iter()
        .map(|app| (app.name, app.file_name))
        .collect()
    }

    fn named(name: &str) -> (String, Option<String>) {
        (name.to_owned(), None)
    }

    fn renamed(name: &str, file_name: &str) -> (String, Option<String>) {
        (name.to_owned(), Some(file_name.to_owned()))
    }

    #[test]
    fn apps_are_listed_whatever_words_their_names_contain() {
        let root = tempfile::tempdir().unwrap();
        let bundles = ["App Cleaner & Uninstaller", "HelpWire Operator"]
            .map(|name| bundle(root.path(), name, "com.test.app", "App"));
        assert_eq!(
            names(&bundles, "en"),
            [
                named("App Cleaner & Uninstaller"),
                named("HelpWire Operator")
            ]
        );
    }

    #[test]
    fn apps_have_the_name_macos_shows_in_the_users_language() {
        let root = tempfile::tempdir().unwrap();
        let strings = bundle(root.path(), "Notes", "com.test.notes", "Notes");
        fs::write(
            strings.join("Contents/Resources/de.lproj/InfoPlist.strings"),
            "CFBundleName = \"Notizen\";",
        )
        .unwrap();
        let table = bundle(root.path(), "Music", "com.test.music", "Music");
        fs::write(
            table.join("Contents/Resources/InfoPlist.loctable"),
            plist(
                "<key>de</key><dict><key>CFBundleDisplayName</key><string>Musik</string></dict>\
                 <key>en</key><dict><key>CFBundleDisplayName</key><string>Music</string></dict>",
            ),
        )
        .unwrap();
        let bundles = [strings, table];
        assert_eq!(
            names(&bundles, "de-DE"),
            [renamed("Notizen", "Notes"), renamed("Musik", "Music")]
        );
        assert_eq!(names(&bundles, "en-GB"), [named("Notes"), named("Music")]);
    }

    #[test]
    fn an_app_whose_file_was_renamed_keeps_the_file_name() {
        let root = tempfile::tempdir().unwrap();
        let code = bundle(root.path(), "Visual Studio Code", "com.test.code", "Code");
        fs::write(
            code.join("Contents/Resources/de.lproj/InfoPlist.strings"),
            "CFBundleName = \"Code\";",
        )
        .unwrap();
        assert_eq!(
            names(std::slice::from_ref(&code), "de"),
            [named("Visual Studio Code")]
        );
        assert_eq!(names_at(&code), ["Visual Studio Code", "Code"]);
    }

    #[test]
    fn finder_is_listed_with_the_installed_apps() {
        assert!(installed().iter().any(|app| app.app
            == AppId::BundleId {
                id: "com.apple.finder".into()
            }));
    }

    #[test]
    fn resolves_finder_and_preserves_unknown_bundle_ids_as_misses() {
        let names = bundle_names(&[
            "com.apple.finder".to_owned(),
            "com.nimble.test.nonexistent-app-7ab10d5".to_owned(),
        ]);
        assert_eq!(names, [Some("Finder".to_owned()), None]);
    }
}
