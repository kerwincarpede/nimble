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
        core::{HSTRING, w},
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
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run"),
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

#[cfg(not(windows))]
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
    fn an_app_windows_does_not_know_is_not_turned_off() {
        assert!(!turned_off("Nimble startup app that does not exist"));
    }
}
