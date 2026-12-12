#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use serde::Serialize;

#[cfg(target_os = "linux")]
pub(crate) use linux::{report, wanted};
#[cfg(target_os = "macos")]
pub(in crate::bar) use macos::{current_front_app, is_running};
#[cfg(target_os = "windows")]
pub(in crate::bar) use windows::{current_front_app, executable, is_running};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct FrontApp {
    pub pid: i32,
    pub name: String,
    pub bundle_id: Option<String>,
    pub icon: Option<String>,
}

pub(super) fn shown_after(
    previous: &Option<FrontApp>,
    current: Option<FrontApp>,
    own_pid: i32,
    running: impl Fn(i32) -> bool,
) -> Option<FrontApp> {
    match current {
        Some(app) if app.pid == own_pid => previous.clone().filter(|app| running(app.pid)),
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
    fn nimble_never_replaces_the_app_that_was_in_front() {
        let calculator = Some(app(7, "Calculator"));
        let alive = |_| true;
        assert_eq!(
            shown_after(&calculator, Some(app(1, "Nimble")), 1, alive),
            calculator
        );
        assert_eq!(shown_after(&None, Some(app(1, "Nimble")), 1, alive), None);
        assert_eq!(
            shown_after(&calculator, Some(app(9, "Notes")), 1, alive),
            Some(app(9, "Notes"))
        );
        assert_eq!(shown_after(&calculator, None, 1, alive), None);
    }

    #[test]
    fn the_kept_app_is_dropped_once_it_quits_while_nimble_is_in_front() {
        let notes = Some(app(7, "Notes"));
        let nimble = || Some(app(1, "Nimble"));
        assert_eq!(shown_after(&notes, nimble(), 1, |pid| pid == 7), notes);
        assert_eq!(shown_after(&notes, nimble(), 1, |_| false), None);
        assert_eq!(
            shown_after(&notes, Some(app(9, "Safari")), 1, |_| false),
            Some(app(9, "Safari"))
        );
    }
}
