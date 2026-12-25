#[cfg(any(test, windows))]
fn parent_name(processes: &[(u32, u32, String)], process: u32) -> Option<&str> {
    let parent = processes.iter().find(|(id, ..)| *id == process)?.1;
    processes
        .iter()
        .find(|(id, ..)| *id == parent)
        .map(|(.., name)| name.as_str())
}

#[cfg(any(test, windows))]
fn signs_in(parent: Option<&str>) -> bool {
    parent.is_some_and(|name| name.eq_ignore_ascii_case("explorer.exe"))
}

#[cfg(windows)]
fn processes() -> Option<Vec<(u32, u32, String)>> {
    use windows::{
        Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        core::Owned,
    };

    let snapshot = unsafe { Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut processes = Vec::new();
    let mut found = unsafe { Process32FirstW(*snapshot, &mut entry) };
    while found.is_ok() {
        let name = entry.szExeFile.split(|unit| *unit == 0).next();
        processes.push((
            entry.th32ProcessID,
            entry.th32ParentProcessID,
            String::from_utf16_lossy(name.unwrap_or_default()),
        ));
        found = unsafe { Process32NextW(*snapshot, &mut entry) };
    }
    Some(processes)
}

#[cfg(windows)]
pub(super) fn restarted_after_update() -> bool {
    let processes = processes().unwrap_or_default();
    !signs_in(parent_name(&processes, std::process::id()))
}

#[cfg(any(test, target_os = "linux"))]
fn just_changed(changed: i64, now: i64) -> bool {
    (0..120).contains(&(now - changed))
}

#[cfg(target_os = "linux")]
pub(super) fn restarted_after_update() -> bool {
    use std::os::unix::fs::MetadataExt;

    let program = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_exe().ok());
    let changed = program.and_then(|file| Some(file.metadata().ok()?.ctime()));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |now| now.as_secs() as i64);
    changed.is_some_and(|changed| just_changed(changed, now))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(super) fn restarted_after_update() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn processes(parent: &str) -> Vec<(u32, u32, String)> {
        vec![
            (4, 0, "System".into()),
            (40, 4, parent.into()),
            (400, 40, "nimble.exe".into()),
        ]
    }

    #[test]
    fn explorer_starts_nimble_at_sign_in_and_the_installer_after_an_update() {
        for (parent, expected) in [
            ("explorer.exe", true),
            ("Explorer.EXE", true),
            ("msiexec.exe", false),
        ] {
            let processes = processes(parent);
            assert_eq!(signs_in(parent_name(&processes, 400)), expected, "{parent}");
        }
    }

    #[test]
    fn an_installer_that_has_ended_is_not_a_sign_in() {
        let mut processes = processes("msiexec.exe");
        processes.remove(1);
        assert!(!signs_in(parent_name(&processes, 400)));
        assert!(!signs_in(parent_name(&[], 400)));
    }

    #[test]
    fn a_program_file_changed_in_the_last_two_minutes_was_just_updated() {
        for (age, expected) in [(0, true), (119, true), (120, false), (-1, false)] {
            assert_eq!(just_changed(1_000, 1_000 + age), expected, "{age}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_program_that_started_this_one_is_found() {
        assert!(parent_name(&super::processes().unwrap(), std::process::id()).is_some());
    }
}
