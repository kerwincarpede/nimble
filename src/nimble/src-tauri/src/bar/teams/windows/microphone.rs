use ::windows::{
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, RRF_RT_REG_QWORD, RegCloseKey, RegGetValueW,
            RegOpenKeyExW,
        },
    },
    core::{HSTRING, PCWSTR, w},
};

use super::FAMILY;

const USES: PCWSTR = w!(
    "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone"
);
const STARTED: PCWSTR = w!("LastUsedTimeStart");
const STOPPED: PCWSTR = w!("LastUsedTimeStop");

struct Key(HKEY);

impl Key {
    fn open() -> Option<Self> {
        let mut key = HKEY::default();
        let result =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, USES, None, KEY_QUERY_VALUE, &mut key) };
        (result == ERROR_SUCCESS).then_some(Self(key))
    }

    fn time(&self, app: &HSTRING, name: PCWSTR) -> Option<u64> {
        let mut time = 0_u64;
        let mut size = size_of::<u64>() as u32;
        let result = unsafe {
            RegGetValueW(
                self.0,
                app,
                name,
                RRF_RT_REG_QWORD,
                None,
                Some((&raw mut time).cast()),
                Some(&mut size),
            )
        };
        (result == ERROR_SUCCESS).then_some(time)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

pub(super) fn in_use() -> Option<bool> {
    let key = Key::open()?;
    let app = HSTRING::from(FAMILY);
    Some(still_open(key.time(&app, STARTED), key.time(&app, STOPPED)))
}

fn still_open(started: Option<u64>, stopped: Option<u64>) -> bool {
    started.is_some_and(|time| time > 0) && stopped == Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_lasts_until_windows_records_when_the_microphone_stopped() {
        assert!(still_open(Some(133_000), Some(0)));
        assert!(!still_open(Some(133_000), Some(133_900)));
        assert!(!still_open(None, None), "Teams never used the microphone");
        assert!(!still_open(Some(0), Some(0)));
    }
}
