use std::{fs, os::unix::fs::MetadataExt};

use gio::{AppInfo, prelude::AppInfoExt};

use super::windows::{Form, form_of_class};

const PROCESS: &str = "teams-for-linux";
const OWNER_KEYS: [&str; 4] = [
    "application.process.binary",
    "application.name",
    "application.id",
    "pipewire.access.portal.app_id",
];

pub(super) fn app_is_running() -> bool {
    let Ok(uid) = fs::metadata("/proc/self").map(|own| own.uid()) else {
        return false;
    };
    let Ok(processes) = fs::read_dir("/proc") else {
        return false;
    };
    processes.flatten().any(|process| {
        process
            .file_name()
            .to_string_lossy()
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            && fs::read_to_string(process.path().join("comm"))
                .is_ok_and(|name| name.trim_end() == PROCESS)
            && process.metadata().is_ok_and(|own| own.uid() == uid)
    })
}

pub(super) fn recorded_by_app(properties: &[(String, String)]) -> bool {
    properties.iter().any(|(key, value)| {
        OWNER_KEYS.contains(&key.as_str()) && form_of_class(value) == Some(Form::App)
    })
}

pub(super) fn installed() -> Option<String> {
    AppInfo::all()
        .into_iter()
        .filter_map(|info| {
            let id = info.id()?;
            let id = id.strip_suffix(".desktop").unwrap_or(&id).to_owned();
            let command = info
                .commandline()
                .map(|command| command.to_string_lossy().into_owned())
                .unwrap_or_default();
            Some((form_of_entry(&id, &command)?, id))
        })
        .min()
        .map(|(_, id)| id)
}

fn form_of_entry(id: &str, command: &str) -> Option<Form> {
    form_of_class(id).or_else(|| form_of_class(command))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn properties(entries: &[(&str, &str)]) -> Vec<(String, String)> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn a_recording_counts_only_when_the_teams_app_makes_it() {
        let recorded = |entries: &[(&str, &str)]| recorded_by_app(&properties(entries));
        assert!(recorded(&[
            ("application.name", "Chromium input"),
            ("application.process.binary", "teams-for-linux"),
        ]));
        assert!(recorded(&[(
            "pipewire.access.portal.app_id",
            "com.github.IsmaelMartinez.teams_for_linux"
        )]));
        assert!(!recorded(&[("application.process.binary", "chrome")]));
        assert!(!recorded(&[("media.name", "teams-for-linux")]));
        assert!(!recorded(&[]));
    }

    #[test]
    fn finds_the_app_and_the_installed_web_app_by_their_entries() {
        let pwa = "chrome-cifhbcnohmdccbgoicgdjpfamggdegmo-Default";
        assert_eq!(form_of_entry("teams-for-linux", ""), Some(Form::App));
        assert_eq!(form_of_entry(pwa, ""), Some(Form::WebApp));
        assert_eq!(
            form_of_entry("my-teams", "chromium --app=https://teams.microsoft.com"),
            Some(Form::WebApp)
        );
        assert_eq!(form_of_entry("firefox", "firefox %u"), None);
    }
}
