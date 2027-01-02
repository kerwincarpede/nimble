#[cfg(windows)]
const RUN: windows::core::PCWSTR =
    windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
#[cfg(windows)]
const APPROVED: windows::core::PCWSTR = windows::core::w!(
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run"
);

#[cfg(any(test, windows))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Registered {
    ForUser,
    ForEveryone,
}

#[cfg(any(test, windows))]
fn marks_off(value: &[u8]) -> bool {
    value.len() >= 8 && value.iter().rev().take(8).any(|byte| *byte != 0)
}

#[cfg(any(test, windows))]
fn off_in_either(approval: impl Fn(Registered) -> Option<Vec<u8>>) -> bool {
    [Registered::ForUser, Registered::ForEveryone]
        .into_iter()
        .filter_map(approval)
        .any(|value| marks_off(&value))
}

#[cfg(windows)]
fn approval(name: &str, registered: Registered) -> Option<Vec<u8>> {
    use windows::{
        Win32::{
            Foundation::ERROR_SUCCESS,
            System::Registry::{
                HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RegGetValueW,
            },
        },
        core::HSTRING,
    };

    let root = match registered {
        Registered::ForUser => HKEY_CURRENT_USER,
        Registered::ForEveryone => HKEY_LOCAL_MACHINE,
    };
    let mut value = vec![0_u8; 12];
    let mut size = value.len() as u32;
    let name = HSTRING::from(name);
    let result = unsafe {
        RegGetValueW(
            root,
            APPROVED,
            &name,
            RRF_RT_REG_BINARY,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    value.truncate(size as usize);
    (result == ERROR_SUCCESS).then_some(value)
}

#[cfg(windows)]
pub(super) fn turned_off(name: &str) -> bool {
    off_in_either(|registered| approval(name, registered))
}

#[cfg(any(test, windows))]
fn opens(command: &str, program: &str) -> bool {
    let command = command.trim_start().trim_start_matches('"').to_lowercase();
    command
        .strip_prefix(&program.to_lowercase())
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['"', ' ']))
}

#[cfg(windows)]
fn command(name: &windows::core::HSTRING, root: windows::Win32::System::Registry::HKEY) -> String {
    use windows::Win32::System::Registry::{RRF_RT_REG_SZ, RegGetValueW};

    let mut text = vec![0_u16; 2048];
    let mut size = size_of_val(text.as_slice()) as u32;
    let result = unsafe {
        RegGetValueW(
            root,
            RUN,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if result.is_err() {
        return String::new();
    }
    String::from_utf16_lossy(text.split(|unit| *unit == 0).next().unwrap_or_default())
}

#[cfg(windows)]
pub(crate) fn remove(name: &str, program: &str) {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RegDeleteKeyValueW,
    };

    let name = windows::core::HSTRING::from(name);
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        if opens(&command(&name, root), program) {
            for key in [RUN, APPROVED] {
                let _ = unsafe { RegDeleteKeyValueW(root, key, &name) };
            }
        }
    }
}

#[cfg(any(target_os = "macos", all(test, not(windows))))]
pub(super) fn turned_off(_: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: [u8; 12] = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    const OFF: [u8; 12] = [3, 0, 0, 0, 9, 8, 7, 6, 5, 4, 218, 1];

    #[test]
    fn a_startup_app_is_off_once_windows_records_when_it_was_turned_off() {
        assert!(!marks_off(&ON));
        assert!(marks_off(&OFF));
        assert!(!marks_off(&[]));
        assert!(!marks_off(&[3, 0, 0, 0]));
    }

    #[test]
    fn an_app_registered_for_the_user_or_everyone_can_be_turned_off() {
        for registered in [Registered::ForUser, Registered::ForEveryone] {
            let only = |value: [u8; 12]| {
                off_in_either(move |place| (place == registered).then(|| value.to_vec()))
            };
            assert!(only(OFF), "{registered:?}");
            assert!(!only(ON), "{registered:?}");
        }
        assert!(!off_in_either(|_| None));
    }

    #[test]
    fn only_an_entry_that_opens_this_nimble_is_removed_with_it() {
        let program = r"C:\Program Files\Nimble\nimble.exe";
        for command in [
            r"C:\Program Files\Nimble\nimble.exe --nimble-login-item",
            r#""c:\program files\nimble\NIMBLE.exe" --nimble-login-item"#,
            program,
        ] {
            assert!(opens(command, program), "{command}");
        }
        for command in [
            "",
            r"D:\Nimble\nimble.exe",
            r"C:\Program Files\Nimble\nimble.exe.old",
        ] {
            assert!(!opens(command, program), "{command}");
        }
    }

    #[test]
    fn an_app_windows_does_not_know_is_not_turned_off() {
        assert!(!turned_off("Nimble startup app that does not exist"));
    }
}
