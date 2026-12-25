#[cfg(any(test, windows))]
fn marks_off(value: &[u8]) -> bool {
    value.len() >= 8 && value.iter().rev().take(8).any(|byte| *byte != 0)
}

#[cfg(windows)]
pub(super) fn turned_off(name: &str) -> bool {
    use windows::{
        Win32::{
            Foundation::ERROR_SUCCESS,
            System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW},
        },
        core::{HSTRING, w},
    };

    let mut value = [0_u8; 12];
    let mut size = size_of_val(&value) as u32;
    let name = HSTRING::from(name);
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run"),
            &name,
            RRF_RT_REG_BINARY,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    result == ERROR_SUCCESS && marks_off(&value[..value.len().min(size as usize)])
}

#[cfg(not(windows))]
pub(super) fn turned_off(_: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_startup_app_is_off_once_windows_records_when_it_was_turned_off() {
        assert!(!marks_off(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(marks_off(&[3, 0, 0, 0, 9, 8, 7, 6, 5, 4, 218, 1]));
        assert!(!marks_off(&[]));
        assert!(!marks_off(&[3, 0, 0, 0]));
    }

    #[test]
    fn an_app_windows_does_not_know_is_not_turned_off() {
        assert!(!turned_off("Nimble startup app that does not exist"));
    }
}
