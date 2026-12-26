use crate::runtime::action::{Action, AppId, Platform, Target};

pub fn app_of(action: &Action, platform: Platform) -> Option<&AppId> {
    match action.targets.for_platform(platform) {
        Target::App {
            app,
            folder: None,
            args,
        } if platform != Platform::Windows || args.is_empty() => Some(app),
        _ => None,
    }
}

pub fn opens_on_app(action: &Action, platform: Platform) -> Option<&AppId> {
    match action.targets.for_platform(platform) {
        Target::App {
            app, folder: None, ..
        } => Some(app),
        _ => None,
    }
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn opens_elsewhere(
    opens_on: Option<String>,
    put_away: impl FnOnce() -> bool,
) -> Option<String> {
    opens_on.filter(|_| !put_away())
}

#[cfg(any(target_os = "macos", test))]
pub fn same_bundle(left: &str, right: &str) -> bool {
    let (left, right) = (left.trim(), right.trim());
    !left.is_empty() && left.eq_ignore_ascii_case(right)
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn turns_hidden(
    wanted: bool,
    request: impl FnOnce() -> bool,
    hidden: impl Fn() -> bool,
) -> bool {
    let _ = request();
    super::wait_for(
        || hidden() == wanted,
        std::time::Duration::from_millis(250),
        std::time::Duration::from_millis(10),
    )
}

#[cfg(target_os = "macos")]
pub(super) fn hide_frontmost(id: &str) -> bool {
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::NSWorkspace;

    autoreleasepool(|_| {
        let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
            return false;
        };
        let Some(bundle) = front.bundleIdentifier() else {
            return false;
        };
        same_bundle(&bundle.to_string(), id)
            && crate::tiling::macos::front_window_visible(front.processIdentifier())
            && front.isActive()
            && turns_hidden(true, || front.hide(), || front.isHidden())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::action::PlatformTargets;

    fn action(macos: Target) -> Action {
        Action {
            id: "a".into(),
            label: "A".into(),
            targets: PlatformTargets {
                windows: Target::Unavailable,
                macos,
                linux: Target::Unavailable,
            },
        }
    }

    #[test]
    fn finds_the_app_an_action_opens() {
        let app = AppId::BundleId {
            id: "com.example.App".into(),
        };
        let opens = action(Target::App {
            app: app.clone(),
            folder: None,
            args: Vec::new(),
        });
        assert_eq!(app_of(&opens, Platform::Macos), Some(&app));
        assert_eq!(app_of(&opens, Platform::Linux), None);
        let folder = action(Target::Folder {
            path: "/tmp".into(),
        });
        assert_eq!(app_of(&folder, Platform::Macos), None);
    }

    #[test]
    fn opens_folders_and_windows_app_arguments_without_reusing_a_window() {
        let app = AppId::Exe {
            path: "Browser.exe".into(),
        };
        let mut cut = action(Target::Unavailable);
        cut.targets.windows = Target::App {
            app: app.clone(),
            folder: None,
            args: Vec::new(),
        };
        assert_eq!(app_of(&cut, Platform::Windows), Some(&app));
        cut.targets.windows = Target::App {
            app: app.clone(),
            folder: None,
            args: vec!["--profile=Work".into()],
        };
        assert_eq!(app_of(&cut, Platform::Windows), None);
        cut.targets.windows = Target::App {
            app,
            folder: Some("C:\\Work".into()),
            args: Vec::new(),
        };
        assert_eq!(app_of(&cut, Platform::Windows), None);
        cut.targets.linux = Target::App {
            app: AppId::DesktopId {
                id: "example-editor".into(),
            },
            folder: Some("/tmp".into()),
            args: Vec::new(),
        };
        assert_eq!(app_of(&cut, Platform::Linux), None);
    }

    #[test]
    fn an_app_cut_without_a_folder_follows_opens_on() {
        let opens = |folder: Option<&str>, args: Vec<String>| {
            let mut cut = action(Target::Unavailable);
            cut.targets.windows = Target::App {
                app: AppId::Exe {
                    path: "Browser.exe".into(),
                },
                folder: folder.map(str::to_owned),
                args,
            };
            opens_on_app(&cut, Platform::Windows).is_some()
        };
        assert!(opens(None, Vec::new()));
        assert!(opens(None, vec!["--profile=Work".into()]));
        assert!(!opens(Some("C:\\Work"), Vec::new()));
        assert_eq!(
            opens_on_app(&action(Target::Unavailable), Platform::Windows),
            None
        );
    }

    #[test]
    fn an_app_that_is_only_put_away_comes_back_where_it_was() {
        let workspace = || Some("2".to_owned());
        assert_eq!(opens_elsewhere(workspace(), || true), None);
        assert_eq!(opens_elsewhere(workspace(), || false), workspace());
        let unasked = || panic!("Only a cut with an Opens on Workspace looks at the app.");
        assert_eq!(opens_elsewhere(None, unasked), None);
    }

    #[test]
    fn an_app_counts_as_hidden_or_shown_by_its_state_and_not_by_the_answer() {
        for wanted in [true, false] {
            for answer in [true, false] {
                let hidden = std::cell::Cell::new(!wanted);
                let request = || {
                    hidden.set(wanted);
                    answer
                };
                assert!(turns_hidden(wanted, request, || hidden.get()));
                assert!(!turns_hidden(wanted, || answer, || !wanted));
            }
        }
    }

    #[test]
    fn matches_bundle_ids_without_case() {
        assert!(same_bundle(
            "com.mitchellh.ghostty",
            "com.mitchellh.Ghostty"
        ));
        assert!(same_bundle(" com.a.b ", "com.a.b"));
        assert!(!same_bundle("com.a.b", "com.a.c"));
        assert!(!same_bundle("", ""));
    }
}
