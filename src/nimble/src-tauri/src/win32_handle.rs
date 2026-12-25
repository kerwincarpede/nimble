//! One owner for the process and snapshot handles Nimble opens on Windows.
//! Each handle closes when its owner goes out of scope, so no read can
//! leak one on an early return.

use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    UI::WindowsAndMessaging::{HHOOK, UnhookWindowsHookEx},
};

pub(crate) struct OwnedHandle(pub(crate) HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Opens a process for limited queries (its path, times, token and exit
/// code), the only access Nimble asks for, or nothing when Windows refuses.
pub(crate) fn open_process(pid: u32) -> Option<OwnedHandle> {
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .ok()
        .map(OwnedHandle)
}

pub(crate) fn renew_hook(hook: &mut HHOOK, install: impl FnOnce() -> windows::core::Result<HHOOK>) {
    if let Ok(renewed) = install() {
        let _ = unsafe { UnhookWindowsHookEx(std::mem::replace(hook, renewed)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, SetWindowsHookExW, WH_GETMESSAGE,
    };

    unsafe extern "system" fn pass(code: i32, first: WPARAM, second: LPARAM) -> LRESULT {
        unsafe { CallNextHookEx(None, code, first, second) }
    }

    fn install() -> windows::core::Result<HHOOK> {
        unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(pass), None, GetCurrentThreadId()) }
    }

    fn installed(hook: HHOOK) -> bool {
        unsafe { UnhookWindowsHookEx(hook) }.is_ok()
    }

    #[test]
    fn renewing_installs_a_new_hook_and_removes_the_old_one() {
        let old = install().unwrap();
        let mut hook = old;
        renew_hook(&mut hook, install);
        assert!(!installed(old));
        assert!(installed(hook));

        renew_hook(&mut hook, install);
        assert!(installed(hook));
    }

    #[test]
    fn a_hook_stays_when_windows_refuses_a_new_one() {
        let old = install().unwrap();
        let mut hook = old;
        renew_hook(&mut hook, || Err(windows::core::Error::empty()));
        assert_eq!(hook, old);
        assert!(installed(old));
    }
}
