#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use serde::Serialize;

#[cfg(target_os = "linux")]
use linux::front_names;
#[cfg(target_os = "linux")]
pub(crate) use linux::{front_window, note, report, wanted};
#[cfg(target_os = "macos")]
use macos::front_names;
#[cfg(target_os = "macos")]
pub(in crate::bar) use macos::{current_front_app, is_running};
#[cfg(target_os = "windows")]
use windows::front_names;
#[cfg(target_os = "windows")]
pub(in crate::bar) use windows::{current_front_app, executable, is_running};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FrontApp {
    pub pid: i32,
    pub name: String,
    pub bundle_id: Option<String>,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownFrontApp {
    pub pid: i32,
    pub name: String,
    pub bundle_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<Option<String>>,
}

pub(crate) fn names() -> Vec<String> {
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    let found = front_names();
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let found = Vec::new();
    without_repeats(found)
}

fn without_repeats(found: Vec<String>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in found {
        let name = name.trim();
        if !name.is_empty() && !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

impl FrontApp {
    pub(super) fn shown(&self, with_icon: bool) -> ShownFrontApp {
        ShownFrontApp {
            pid: self.pid,
            name: self.name.clone(),
            bundle_id: self.bundle_id.clone(),
            icon: with_icon.then(|| self.icon.clone()),
        }
    }
}

/// The app the bar shows once `current` is in front. While Nimble's own
/// windows or panels are in front, the bar keeps the last other app, as long
/// as it still runs; with no such app it shows Nimble, which really is in
/// front, rather than nothing.
pub(super) fn shown_after(
    previous: &Option<FrontApp>,
    current: Option<FrontApp>,
    own_pid: i32,
    running: impl Fn(i32) -> bool,
) -> Option<FrontApp> {
    match current {
        Some(app) if app.pid == own_pid => previous
            .clone()
            .filter(|kept| running(kept.pid))
            .or(Some(app)),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(pid: i32, name: &str) -> FrontApp {
        FrontApp {
            pid,
            name: name.into(),
            bundle_id: None,
            icon: None,
        }
    }

    #[test]
    fn an_app_is_sent_with_its_icon_or_without_the_field() {
        let mut zed = app(7, "Zed");
        zed.icon = Some("data:image/png;base64,AAA".into());
        assert_eq!(
            serde_json::to_value(zed.shown(true)).unwrap(),
            serde_json::json!({
                "pid": 7,
                "name": "Zed",
                "bundleId": null,
                "icon": "data:image/png;base64,AAA",
            })
        );
        assert_eq!(
            serde_json::to_value(zed.shown(false)).unwrap(),
            serde_json::json!({ "pid": 7, "name": "Zed", "bundleId": null })
        );
        assert_eq!(
            serde_json::to_value(app(9, "Notes").shown(true)).unwrap(),
            serde_json::json!({ "pid": 9, "name": "Notes", "bundleId": null, "icon": null })
        );
    }

    #[test]
    fn a_front_app_s_names_are_listed_once_with_the_shown_name_first() {
        let names = ["Slack", "", " slack ", "Slack"].map(String::from);
        assert_eq!(without_repeats(names.to_vec()), ["Slack", "slack"]);
    }

    #[test]
    fn nimble_never_replaces_the_app_that_was_in_front() {
        let calculator = Some(app(7, "Calculator"));
        let alive = |_| true;
        assert_eq!(
            shown_after(&calculator, Some(app(1, "Nimble")), 1, alive),
            calculator
        );
        assert_eq!(
            shown_after(&None, Some(app(1, "Nimble")), 1, alive),
            Some(app(1, "Nimble")),
            "with no earlier app, the app really in front is Nimble"
        );
        assert_eq!(
            shown_after(&calculator, Some(app(9, "Notes")), 1, alive),
            Some(app(9, "Notes"))
        );
        assert_eq!(shown_after(&calculator, None, 1, alive), None);
    }

    #[test]
    fn once_another_app_was_in_front_nimble_keeps_showing_it() {
        let nimble = || Some(app(1, "Nimble"));
        let alive = |_| true;
        let first = shown_after(&None, nimble(), 1, alive);
        let notes = shown_after(&first, Some(app(7, "Notes")), 1, alive);
        assert_eq!(notes, Some(app(7, "Notes")));
        assert_eq!(shown_after(&notes, nimble(), 1, alive), notes);
        assert_eq!(shown_after(&first, nimble(), 1, alive), first);
    }

    #[test]
    fn the_kept_app_is_dropped_once_it_quits_while_nimble_is_in_front() {
        let notes = Some(app(7, "Notes"));
        let nimble = || Some(app(1, "Nimble"));
        assert_eq!(shown_after(&notes, nimble(), 1, |pid| pid == 7), notes);
        assert_eq!(
            shown_after(&notes, nimble(), 1, |_| false),
            nimble(),
            "once the kept app quits, Nimble is what is in front"
        );
        assert_eq!(
            shown_after(&notes, Some(app(9, "Safari")), 1, |_| false),
            Some(app(9, "Safari"))
        );
    }
}
